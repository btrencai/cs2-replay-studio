//! Entity state and the per-entity bookkeeping, ported from Go `entity.go`.
//!
//! `EntityStore` owns all entities. The decode flow mirrors Go's
//! `OnPacketEntities` -> `readCreation` / `readFields`.

use std::collections::HashMap;

use super::field_path::{read_field_paths, FieldPath};
use super::field_state::FieldState;
use crate::schema::decoder::Decoder;
use crate::schema::model::{FieldModel, Schema, SerializerId};
use crate::wire::bits::Reader;
use crate::{ReplayError, Stage};

/// Advance the running entity index by `delta + 1` with checked arithmetic
/// (untrusted `ubit_var` deltas must never wrap `i32`).
fn advance_entity_index(index: &mut i32, delta: u32) -> Result<(), String> {
    let next = i64::from(*index)
        .checked_add(i64::from(delta) + 1)
        .and_then(|v| i32::try_from(v).ok())
        .filter(|&v| v >= 0)
        .ok_or_else(|| {
            ReplayError::new(
                Stage::Entities,
                format!("entity index overflow (from {index}, delta {delta})"),
            )
            .to_string()
        })?;
    *index = next;
    Ok(())
}

#[derive(Debug, Clone, Default)]
pub struct Entity {
    pub index: i32,
    pub serial: i32,
    pub class_id: i32,
    pub active: bool,
    pub state: FieldState,
    /// per-entity polymorphic serializer choice, indexed by poly_serializer_id.
    pub poly_serializers: Vec<Option<SerializerId>>,
    pub budget_slots: i64,
}

#[derive(Debug, Default)]
pub struct EntityStore {
    pub entities: HashMap<i32, Entity>,
    pub path_cache: Vec<FieldPath>,
    /// instance baselines from CDemoStringTables "instancebaseline" (class id -> bytes)
    pub baselines: HashMap<i32, Vec<u8>>,
}

impl EntityStore {
    pub fn new() -> Self {
        Self::default()
    }
}

/// One entity's field block: `(id, begin_bit, bit_len)` (Go `fieldSpan`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldSpan {
    pub id: i32,
    pub begin: i64,
    pub nbits: i64,
}

/// Go `getDecoderAndCollection`.
pub fn get_decoder_and_collection(
    schema: &Schema,
    e: &Entity,
    path: &[i32],
) -> Option<(Decoder, bool)> {
    let cls = schema.classes.get(&e.class_id)?;
    let sid = cls.serializer?;
    get_decoder_in_serializer(schema, e, sid, path, 0)
}

fn get_decoder_in_serializer(
    schema: &Schema,
    e: &Entity,
    sid: SerializerId,
    path: &[i32],
    pos: usize,
) -> Option<(Decoder, bool)> {
    let fid = *schema
        .serializers
        .get(sid)?
        .fields
        .get(*path.get(pos)? as usize)?;
    let f = schema.fields.get(fid)?;
    let last = path.len() - 1;
    match f.model {
        FieldModel::FixedArray => f.decoder.clone().map(|d| (d, false)),
        FieldModel::FixedTable => {
            // Go: field.getDecoderAndCollection(fp, pos+1, ps) checks fp.last == pos
            // (`pos` there is the field index), i.e. the pointer itself has no sub-path.
            if last == pos {
                return f.base_decoder.clone().map(|d| (d, false));
            }
            let ser = if f.poly_serializer_id >= 0
                && (f.poly_serializer_id as usize) < e.poly_serializers.len()
            {
                e.poly_serializers[f.poly_serializer_id as usize]
            } else {
                f.serializer
            };
            get_decoder_in_serializer(schema, e, ser?, path, pos + 1)
        }
        FieldModel::VariableArray => {
            // Go: field-level pos = index+1; `fp.last == pos` -> element, else collection size.
            if last == pos + 1 {
                f.child_decoder.clone().map(|d| (d, false))
            } else {
                f.base_decoder.clone().map(|d| (d, true))
            }
        }
        FieldModel::VariableTable => {
            // Go: `if fp.last >= pos+1` with pos=index+1 -> last >= index+2.
            // On the longer path the next component is the table key (skipped);
            // the sub-field index is at index+2 -> call with pos+2.
            if last >= pos + 2 {
                get_decoder_in_serializer(schema, e, f.serializer?, path, pos + 2)
            } else {
                f.base_decoder.clone().map(|d| (d, true))
            }
        }
        FieldModel::Simple => f.decoder.clone().map(|d| (d, false)),
    }
}

/// Decode one entity's field block: read field paths, then values (Go `readFields`).
/// Returns the span and the field paths read (used by the inspect hook).
pub fn read_fields(
    schema: &Schema,
    store: &mut EntityStore,
    e_idx: i32,
    r: &mut Reader,
) -> Result<(FieldSpan, Vec<Vec<i32>>), String> {
    let (span, paths, _) = read_fields_impl(schema, store, e_idx, r, None, true)?;
    Ok((span, paths))
}

/// Same as `read_fields` but also captures the per-field bit ranges (Go `d.vals`,
/// needed by the write path's `replace`).
/// Result of a traced field-block read: (span, active paths, per-value bit logs).
pub type TracedRead = (FieldSpan, Vec<Vec<i32>>, Vec<crate::rewrite::delta::VLog>);

pub fn read_fields_traced(
    schema: &Schema,
    store: &mut EntityStore,
    e_idx: i32,
    r: &mut Reader,
) -> Result<TracedRead, String> {
    let mut vlogs = Vec::new();
    let (span, paths, _) = read_fields_impl(schema, store, e_idx, r, Some(&mut vlogs), true)?;
    Ok((span, paths, vlogs))
}

/// Read one field block. When `trace` is `Some`, also collects per-field bit
/// logs; when `capture_paths` is `false`, skips materializing `Vec<Vec<i32>>`
/// path lists for callers that only need the span and decoded state.
fn read_fields_impl(
    schema: &Schema,
    store: &mut EntityStore,
    e_idx: i32,
    r: &mut Reader,
    mut trace: Option<&mut Vec<crate::rewrite::delta::VLog>>,
    capture_paths: bool,
) -> Result<(FieldSpan, Vec<Vec<i32>>, ()), String> {
    let start_bit = r.bit_pos();

    let mut paths = std::mem::take(&mut store.path_cache);
    let n = read_field_paths(r, &mut paths).map_err(|e| e.to_string())?;
    let captured: Vec<Vec<i32>> = if capture_paths {
        paths.iter().take(n).map(|p| p.active().to_vec()).collect()
    } else {
        Vec::new()
    };
    let mut name_buf = String::new();

    for fp in paths.iter().take(n) {
        let active: &[i32] = fp.active();
        let pre_bit = r.bit_pos();
        let e = store.entities.get(&e_idx).ok_or("missing entity")?;
        let (decoder, update_collection) = match get_decoder_and_collection(schema, e, active) {
            Some(x) => x,
            None => {
                return Err(format!(
                    "no serializer for polymorphic pointer at field path {active:?} (class {}, poly_serializers={:?}, len={})",
                    e.class_id,
                    e.poly_serializers,
                    e.poly_serializers.len()
                ))
            }
        };

        // Polymorphic pointer base: bool; if true a ubitvar picks the serializer.
        if let Decoder::PolyPtr {
            poly_id,
            poly_types,
        } = &decoder
        {
            let is_active = r.read_boolean().map_err(|e| e.to_string())?;
            let chosen = if is_active {
                let idx = r.read_ubit_var().map_err(|e| e.to_string())? as usize;
                let Some(&sid) = poly_types.get(idx) else {
                    return Err(format!("polymorphic serializer index {idx} out of range"));
                };
                Some(sid)
            } else {
                None
            };
            let e = store.entities.get_mut(&e_idx).ok_or("missing entity")?;
            if *poly_id >= 0 && (*poly_id as usize) < e.poly_serializers.len() {
                e.poly_serializers[*poly_id as usize] = chosen;
            }
            e.state
                .set(active, crate::schema::decoder::Value::Bool(is_active));
            if let Some(t) = trace.as_deref_mut() {
                let e = store.entities.get(&e_idx).ok_or("missing entity")?;
                let name = field_name_owned(schema, e, active, &mut name_buf);
                t.push(crate::rewrite::delta::VLog {
                    path: active.to_vec(),
                    name,
                    a: pre_bit,
                    b: r.bit_pos(),
                });
            }
            continue;
        }

        let val = decoder.decode(r).map_err(|e| e.to_string())?;
        if let Some(t) = trace.as_deref_mut() {
            let e = store.entities.get(&e_idx).ok_or("missing entity")?;
            let name = field_name_owned(schema, e, active, &mut name_buf);
            t.push(crate::rewrite::delta::VLog {
                path: active.to_vec(),
                name,
                a: pre_bit,
                b: r.bit_pos(),
            });
        }

        let e = store.entities.get_mut(&e_idx).ok_or("missing entity")?;
        if update_collection {
            let new_len = match val.as_u64() {
                Some(v) if v as usize <= super::field_state::MAX_FIELD_INDEX => v as usize,
                _ => {
                    return Err(format!(
                        "variable collection size out of range (path {active:?})"
                    ))
                }
            };
            e.state.ensure_collection(active, new_len);
        } else {
            e.state.set(active, val);
        }
    }

    paths.clear();
    store.path_cache = paths;

    let span = FieldSpan {
        id: e_idx,
        begin: start_bit,
        nbits: r.bit_pos() - start_bit,
    };
    Ok((span, captured, ()))
}

/// Resolve a field name into a reusable buffer, returning one owned String for
/// the `VLog` entry (identical to `get_name_for_field_path(..).unwrap_or_default()`).
fn field_name_owned(schema: &Schema, e: &Entity, path: &[i32], buf: &mut String) -> String {
    buf.clear();
    if super::lookup::field_name_into(schema, e, path, buf).is_some() {
        buf.clone()
    } else {
        String::new()
    }
}

/// Same decision as `observe::watch(schema, e, paths, create)`, evaluated on the
/// already-resolved `VLog` names so we do not resolve/allocate every name twice.
/// Unresolvable names were stored as `""`, which matches none of the watch names
/// or non-empty prefixes.
fn watch_from_vlogs(vals: &[crate::rewrite::delta::VLog], create: bool) -> bool {
    use crate::loadout::ownership::{
        ACC, ATTR_G, ATTR_W, BG, CHANGED, DEF, HIGH, LOW, MASK, POSITION, QUALITY,
    };
    if vals.is_empty() {
        return false;
    }
    if create {
        return true;
    }
    for v in vals {
        match v.name.as_str() {
            "m_iTeamNum"
            | "m_hController"
            | "m_hDefaultController"
            | "m_hOwnerEntity"
            | DEF
            | QUALITY
            | HIGH
            | LOW
            | ACC
            | POSITION
            | "m_iEntityLevel"
            | "m_bInitialized"
            | CHANGED
            | MASK
            | "m_OriginalOwnerXuidLow"
            | "m_OriginalOwnerXuidHigh"
            | "m_nFallbackPaintKit"
            | "m_nFallbackSeed"
            | "m_flFallbackWear"
            | "m_nFallbackStatTrak" => return true,
            _ => {
                if v.name.starts_with(BG)
                    || v.name.starts_with(ATTR_W)
                    || v.name.starts_with(ATTR_G)
                {
                    return true;
                }
            }
        }
    }
    false
}

/// Create/reset an entity at `index` (Go `readCreation`), return its index.
pub fn read_creation(
    schema: &Schema,
    store: &mut EntityStore,
    index: i32,
    serial: i32,
    class_id: i32,
) -> Result<(), String> {
    let cls = schema
        .classes
        .get(&class_id)
        .ok_or_else(|| format!("unable to find new class {class_id}"))?;

    let keep_identity = match store.entities.get(&index) {
        Some(e) => e.active && e.serial == serial && e.class_id == class_id,
        None => false,
    };

    if !keep_identity {
        store.entities.insert(
            index,
            Entity {
                index,
                serial,
                class_id,
                active: true,
                state: FieldState::new(),
                poly_serializers: vec![None; cls.poly_count],
                budget_slots: 0,
            },
        );
    } else {
        let e = store
            .entities
            .get_mut(&index)
            .ok_or_else(|| format!("missing entity {index}"))?;
        e.state = FieldState::new();
        e.poly_serializers = vec![None; cls.poly_count];
    }

    // Decode the class instance baseline (Go: `if baseline := p.classBaselines[classID]; baseline != nil`).
    // Temporarily move the baseline bytes out of the map instead of cloning them
    // per creation; always put them back (even on decode error).
    if let Some(baseline) = store.baselines.remove(&class_id) {
        let res = {
            let mut br = Reader::new(&baseline);
            read_fields(schema, store, index, &mut br)
        };
        store.baselines.insert(class_id, baseline);
        res?;
    }
    Ok(())
}

/// An observation callback invoked after each decoded field block. Receives
/// the entity index, whether it was a creation (cmd 2), the fields read.
pub type ObserveHook<'a> = dyn FnMut(i32, bool, &[Vec<i32>]) + 'a;

/// Go `OnPacketEntities` — the loop over `updated_entries`.
/// Returns the field spans (id, begin, nbits) for the length-table check.
/// `obs` (optional) is called for every decoded field block (inspect mode).
pub fn on_packet_entities(
    schema: &Schema,
    store: &mut EntityStore,
    m: &crate::wire::CsvcMsgPacketEntities,
    pvs: bool,
    obs: Option<&mut ObserveHook<'_>>,
) -> Result<Vec<FieldSpan>, String> {
    on_packet_entities_with_end(schema, store, m, pvs, obs).map(|(spans, _)| spans)
}

/// Same decode as [`on_packet_entities`], also returning the end bit position
/// of the entity-data stream (`end_ent_bits`) so callers can run the
/// layout-only verification in the same pass.
pub fn on_packet_entities_with_end(
    schema: &Schema,
    store: &mut EntityStore,
    m: &crate::wire::CsvcMsgPacketEntities,
    pvs: bool,
    mut obs: Option<&mut ObserveHook<'_>>,
) -> Result<(Vec<FieldSpan>, i64), String> {
    let data: &[u8] = m.entity_data.as_deref().unwrap_or_default();
    let entries = m.updated_entries.unwrap_or(0);
    let mut r = Reader::new(data);
    let mut spans: Vec<FieldSpan> = Vec::new();
    let mut index: i32 = -1;

    for _ in 0..entries {
        let delta = r.read_ubit_var().map_err(|e| e.to_string())?;
        advance_entity_index(&mut index, delta)?;
        let cmd = r.read_bits(2).map_err(|e| e.to_string())?;
        if cmd == 2 {
            let class_id = r
                .read_bits(schema.class_id_size)
                .map_err(|e| e.to_string())? as i32;
            let serial = r.read_bits(17).map_err(|e| e.to_string())? as i32;
            let _baseline_tag = r.read_var_uint32().map_err(|e| e.to_string())?;
            read_creation(schema, store, index, serial, class_id)?;
            // read the baseline fields then the actual update
            // (baseline handling in the caller since it needs baselines map)
            let (span, paths) = read_fields(schema, store, index, &mut r)?;
            if let Some(h) = obs.as_deref_mut() {
                h(index, true, &paths);
            }
            spans.push(span);
            continue;
        }
        if cmd == 0 && pvs {
            let skipped = r.read_bits(2).map_err(|e| e.to_string())? & 1 != 0;
            if skipped {
                // this entry has no field data
                continue;
            }
        }
        if !store.entities.contains_key(&index) {
            return Err(format!("unable to find existing entity {index}"));
        }
        match cmd {
            0 => {
                store
                    .entities
                    .get_mut(&index)
                    .ok_or_else(|| format!("unable to find existing entity {index}"))?
                    .active = true;
                let (span, paths) = read_fields(schema, store, index, &mut r)?;
                if let Some(h) = obs.as_deref_mut() {
                    h(index, false, &paths);
                }
                spans.push(span);
            }
            1 => {
                // Leaving visibility set: keeps fields & serial.
            }
            3 => {
                store
                    .entities
                    .get_mut(&index)
                    .ok_or_else(|| format!("unable to find existing entity {index}"))?
                    .active = false;
            }
            _ => return Err("bad entity command".into()),
        }
    }
    Ok((spans, r.bit_pos()))
}

/// Result of a write-mode traced `on_packet_entities` decode.
pub struct TracedPacketDecode {
    pub spans: Vec<FieldSpan>,
    pub end_ent_bits: i64,
    /// one per tap-watched block (Go `pathsNow`)
    pub deltas: Vec<crate::rewrite::apply::WriteDelta>,
}

/// Traced variant of `on_packet_entities` for the write path: same loop plus
/// capture of per-field bit ranges; tap-watched blocks become WriteDeltas.
pub fn on_packet_entities_traced(
    schema: &Schema,
    store: &mut EntityStore,
    m: &crate::wire::CsvcMsgPacketEntities,
    pvs: bool,
) -> Result<TracedPacketDecode, String> {
    use crate::loadout::observe::watched_class;
    use crate::loadout::ownership::e_class_name;
    let data: &[u8] = m.entity_data.as_deref().unwrap_or_default();
    let entries = m.updated_entries.unwrap_or(0);
    let mut r = Reader::new(data);
    let mut spans: Vec<FieldSpan> = Vec::new();
    let mut deltas: Vec<crate::rewrite::apply::WriteDelta> = Vec::new();
    let mut index: i32 = -1;

    let is_watched = |store: &EntityStore, e_idx: i32| -> bool {
        store
            .entities
            .get(&e_idx)
            .is_some_and(|e| watched_class(e_class_name(schema, e)))
    };

    let accept = |e_idx: i32,
                  created: bool,
                  paths: &[Vec<i32>],
                  vals: Vec<crate::rewrite::delta::VLog>,
                  span: &FieldSpan|
     -> Option<crate::rewrite::apply::WriteDelta> {
        if !watch_from_vlogs(&vals, created) {
            return None;
        }
        let names = vals.iter().map(|v| v.name.clone()).collect();
        Some(crate::rewrite::apply::WriteDelta {
            e_idx,
            created,
            start: span.begin,
            paths: paths.to_vec(),
            names,
            vals,
            nbits: span.nbits,
        })
    };

    for _ in 0..entries {
        let delta = r.read_ubit_var().map_err(|e| e.to_string())?;
        advance_entity_index(&mut index, delta)?;
        let cmd = r.read_bits(2).map_err(|e| e.to_string())?;
        if cmd == 2 {
            let class_id = r
                .read_bits(schema.class_id_size)
                .map_err(|e| e.to_string())? as i32;
            let serial = r.read_bits(17).map_err(|e| e.to_string())? as i32;
            let _baseline_tag = r.read_var_uint32().map_err(|e| e.to_string())?;
            read_creation(schema, store, index, serial, class_id)?;
            if is_watched(store, index) {
                let (span, paths, vals) = read_fields_traced(schema, store, index, &mut r)?;
                if let Some(d) = accept(index, true, &paths, vals, &span) {
                    deltas.push(d);
                }
                spans.push(span);
            } else {
                // Non-watched classes never produce WriteDeltas: skip tracing,
                // VLog, field-name strings and captured path allocations.
                let (span, _, _) = read_fields_impl(schema, store, index, &mut r, None, false)?;
                spans.push(span);
            }
            continue;
        }
        if cmd == 0 && pvs {
            let skipped = r.read_bits(2).map_err(|e| e.to_string())? & 1 != 0;
            if skipped {
                continue;
            }
        }
        if !store.entities.contains_key(&index) {
            return Err(format!("unable to find existing entity {index}"));
        }
        match cmd {
            0 => {
                store
                    .entities
                    .get_mut(&index)
                    .ok_or_else(|| format!("unable to find existing entity {index}"))?
                    .active = true;
                if is_watched(store, index) {
                    let (span, paths, vals) = read_fields_traced(schema, store, index, &mut r)?;
                    if let Some(d) = accept(index, false, &paths, vals, &span) {
                        deltas.push(d);
                    }
                    spans.push(span);
                } else {
                    let (span, _, _) = read_fields_impl(schema, store, index, &mut r, None, false)?;
                    spans.push(span);
                }
            }
            1 => {}
            3 => {
                store
                    .entities
                    .get_mut(&index)
                    .ok_or_else(|| format!("unable to find existing entity {index}"))?
                    .active = false;
            }
            _ => return Err("bad entity command".into()),
        }
    }
    Ok(TracedPacketDecode {
        spans,
        end_ent_bits: r.bit_pos(),
        deltas,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity::path_write::{write_op, write_step};
    use crate::schema::field_type::FieldType;
    use crate::schema::model::Field;
    use crate::wire::bits::Writer;

    fn put_ubit_var(w: &mut Writer, v: u32) {
        if v < 16 {
            w.put(u64::from(v), 6);
        } else if v < 256 {
            w.put(u64::from(v & 15) | 16, 6);
            w.put(u64::from(v >> 4), 4);
        } else if v < 4096 {
            w.put(u64::from(v & 15) | 32, 6);
            w.put(u64::from(v >> 4), 8);
        } else {
            w.put(u64::from(v & 15) | 48, 6);
            w.put(u64::from(v >> 4), 28);
        }
    }

    #[test]
    fn advance_entity_index_checks_overflow() {
        let mut idx = -1;
        advance_entity_index(&mut idx, 0).unwrap();
        assert_eq!(idx, 0);

        // -1 + (u32::MAX + 1) = u32::MAX, exceeds i32::MAX -> Err, no wrap to -1.
        let mut idx = -1;
        assert!(advance_entity_index(&mut idx, u32::MAX).is_err());
        assert_eq!(idx, -1, "failed advance must not mutate index");

        // Exact i32::MAX is allowed.
        let mut idx = -1;
        advance_entity_index(&mut idx, i32::MAX as u32).unwrap();
        assert_eq!(idx, i32::MAX);
        // One more positive step overflows i32::MAX.
        assert!(advance_entity_index(&mut idx, 0).is_err());
    }

    #[test]
    fn packet_entities_reject_wrapping_entity_index() {
        let schema = Schema::new();
        let mut w = Writer::new();
        put_ubit_var(&mut w, u32::MAX);
        w.put(1, 2); // cmd = 1
        let m = crate::wire::CsvcMsgPacketEntities {
            updated_entries: Some(1),
            entity_data: Some(w.out),
            ..Default::default()
        };
        let err = on_packet_entities(&schema, &mut EntityStore::new(), &m, false, None)
            .expect_err("overflowing index must fail");
        assert!(
            err.contains("entity index overflow"),
            "unexpected err: {err}"
        );

        let err2 = on_packet_entities_traced(&schema, &mut EntityStore::new(), &m, false)
            .map(|_| ())
            .expect_err("traced decode must also reject overflowing index");
        assert!(
            err2.contains("entity index overflow"),
            "unexpected err: {err2}"
        );
    }

    fn mini_field(name: &str) -> Field {
        Field {
            var_name: name.into(),
            name: name.into(),
            var_type: "uint32".into(),
            send_node: String::new(),
            serializer_name: String::new(),
            encoder: String::new(),
            encode_flags: None,
            bit_count: None,
            low_value: None,
            high_value: None,
            field_type: FieldType {
                base_type: "uint32".into(),
                generic_type: None,
                pointer: false,
                count: 0,
            },
            serializer: None,
            model: FieldModel::Simple,
            poly_types: Vec::new(),
            poly_serializer_id: -1,
            decoder: None,
            base_decoder: None,
            child_decoder: None,
        }
    }

    fn mini_schema() -> Schema {
        let mut schema = Schema::new();
        schema.class_id_size = 1;
        let sid = schema.new_serializer("TestSer".into());
        let fid = schema.fields.len();
        schema.fields.push(mini_field("m_iItemDefinitionIndex"));
        schema.set_model(fid, FieldModel::Simple);
        schema.add_field(sid, fid);
        schema.classes.insert(
            0,
            crate::schema::model::ServerClass {
                class_id: 0,
                name: "CWorld".into(),
                serializer: Some(sid),
                poly_count: 0,
            },
        );
        schema.classes.insert(
            1,
            crate::schema::model::ServerClass {
                class_id: 1,
                name: "CAK47".into(),
                serializer: Some(sid),
                poly_count: 0,
            },
        );
        schema
    }

    /// Encode two entities: index 0 (unwatched CWorld, field value 7) and
    /// index 1 (watched CAK47, field value 123), each with path [0].
    fn mini_packet_data() -> Vec<u8> {
        let mut w = Writer::new();
        // entry 1: delta 0 -> index 0, cmd 2 (create)
        put_ubit_var(&mut w, 0);
        w.put(2, 2);
        w.put(0, 1); // class_id 0
        w.put(0, 17); // serial
        w.uvar(0); // baseline tag
        write_step(&mut w, &[-1], &[0]);
        write_op(&mut w, 39);
        w.uvar(7);
        // entry 2: delta 0 -> index 1, cmd 2 (create)
        put_ubit_var(&mut w, 0);
        w.put(2, 2);
        w.put(1, 1); // class_id 1
        w.put(0, 17);
        w.uvar(0);
        write_step(&mut w, &[-1], &[0]);
        write_op(&mut w, 39);
        w.uvar(123);
        w.out
    }

    #[test]
    fn traced_decode_skips_unwatched_entities_and_preserves_watched_deltas() {
        let schema = mini_schema();
        let m = crate::wire::CsvcMsgPacketEntities {
            updated_entries: Some(2),
            entity_data: Some(mini_packet_data()),
            ..Default::default()
        };
        let mut plain_store = EntityStore::new();
        let (spans, end_bits) =
            on_packet_entities_with_end(&schema, &mut plain_store, &m, false, None)
                .expect("plain decode");
        let mut traced_store = EntityStore::new();
        let dec = on_packet_entities_traced(&schema, &mut traced_store, &m, false)
            .expect("traced decode");

        assert_eq!(dec.spans, spans);
        assert_eq!(dec.end_ent_bits, end_bits);
        assert_eq!(
            plain_store.entities[&0].state.get_value(&[0]),
            Some(&crate::schema::decoder::Value::U64(7))
        );
        assert_eq!(
            dec.deltas.len(),
            1,
            "only watched CAK47 produces a WriteDelta"
        );
        let d = &dec.deltas[0];
        assert_eq!(d.e_idx, 1);
        assert!(d.created);
        assert_eq!(d.names, vec!["m_iItemDefinitionIndex".to_string()]);
        assert_eq!(d.paths, vec![vec![0]]);
        assert_eq!(d.vals.len(), 1);
        assert_eq!(d.vals[0].name, "m_iItemDefinitionIndex");
        assert_eq!(d.vals[0].b - d.vals[0].a, 8, "varint 123 is 8 bits");
    }

    #[test]
    fn watch_from_vlogs_matches_observe_watch() {
        let schema = mini_schema();
        let e = Entity {
            index: 0,
            serial: 0,
            class_id: 1,
            active: true,
            state: FieldState::new(),
            poly_serializers: Vec::new(),
            budget_slots: 0,
        };
        let paths = vec![vec![0], vec![1]];
        let vals: Vec<crate::rewrite::delta::VLog> = paths
            .iter()
            .map(|p| {
                let e_name = field_name_owned(&schema, &e, p, &mut String::new());
                crate::rewrite::delta::VLog {
                    path: p.clone(),
                    name: e_name,
                    a: 0,
                    b: 1,
                }
            })
            .collect();
        for create in [false, true] {
            assert_eq!(
                watch_from_vlogs(&vals, create),
                crate::loadout::observe::watch(&schema, &e, &paths, create)
            );
        }
        assert!(!watch_from_vlogs(&[], true));
        // Unresolvable field path -> empty name, must not match watch list.
        let unresolved = vec![crate::rewrite::delta::VLog {
            path: vec![999],
            name: String::new(),
            a: 0,
            b: 1,
        }];
        assert!(!watch_from_vlogs(&unresolved, false));
        assert!(watch_from_vlogs(&unresolved, true));
    }
}
