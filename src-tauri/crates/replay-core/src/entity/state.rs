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
    let fid = *schema.serializers[sid]
        .fields
        .get(*path.get(pos)? as usize)?;
    let f = &schema.fields[fid];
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
    let (span, paths, _) = read_fields_impl(schema, store, e_idx, r, None)?;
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
    let (span, paths, _) = read_fields_impl(schema, store, e_idx, r, Some(&mut vlogs))?;
    Ok((span, paths, vlogs))
}

fn read_fields_impl(
    schema: &Schema,
    store: &mut EntityStore,
    e_idx: i32,
    r: &mut Reader,
    mut trace: Option<&mut Vec<crate::rewrite::delta::VLog>>,
) -> Result<(FieldSpan, Vec<Vec<i32>>, ()), String> {
    let start_bit = r.bit_pos();

    let mut paths = std::mem::take(&mut store.path_cache);
    let n = read_field_paths(r, &mut paths).map_err(|e| e.to_string())?;
    let captured: Vec<Vec<i32>> = paths.iter().take(n).map(|p| p.active().to_vec()).collect();

    for fp in paths.iter().take(n) {
        let active = fp.active().to_vec();
        let pre_bit = r.bit_pos();
        let e = store.entities.get(&e_idx).ok_or("missing entity")?;
        let (decoder, update_collection) = match get_decoder_and_collection(schema, e, &active) {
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
            let e = store.entities.get_mut(&e_idx).unwrap();
            if *poly_id >= 0 && (*poly_id as usize) < e.poly_serializers.len() {
                e.poly_serializers[*poly_id as usize] = chosen;
            }
            e.state
                .set(&active, crate::schema::decoder::Value::Bool(is_active));
            if let Some(t) = trace.as_deref_mut() {
                let e = store.entities.get(&e_idx).unwrap();
                let name = crate::loadout::observe::get_name_for_field_path(schema, e, &active)
                    .unwrap_or_default();
                t.push(crate::rewrite::delta::VLog {
                    path: active.clone(),
                    name,
                    a: pre_bit,
                    b: r.bit_pos(),
                });
            }
            continue;
        }

        let val = decoder.decode(r).map_err(|e| e.to_string())?;
        if let Some(t) = trace.as_deref_mut() {
            let e = store.entities.get(&e_idx).unwrap();
            let name = crate::loadout::observe::get_name_for_field_path(schema, e, &active)
                .unwrap_or_default();
            t.push(crate::rewrite::delta::VLog {
                path: active.clone(),
                name,
                a: pre_bit,
                b: r.bit_pos(),
            });
        }

        let e = store.entities.get_mut(&e_idx).unwrap();
        if update_collection {
            let new_len = match val.as_u64() {
                Some(v) if v as usize <= super::field_state::MAX_FIELD_INDEX => v as usize,
                _ => {
                    return Err(format!(
                        "variable collection size out of range (path {active:?})"
                    ))
                }
            };
            e.state.ensure_collection(&active, new_len);
        } else {
            e.state.set(&active, val);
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
        let e = store.entities.get_mut(&index).unwrap();
        e.state = FieldState::new();
        e.poly_serializers = vec![None; cls.poly_count];
    }

    // Decode the class instance baseline (Go: `if baseline := p.classBaselines[classID]; baseline != nil`).
    if let Some(baseline) = store.baselines.get(&class_id).cloned() {
        let mut br = Reader::new(&baseline);
        let _ = read_fields(schema, store, index, &mut br)?;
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
    let data = m.entity_data.clone().unwrap_or_default();
    let entries = m.updated_entries.unwrap_or(0);
    let mut r = Reader::new(&data);
    let mut spans: Vec<FieldSpan> = Vec::new();
    let mut index: i32 = -1;

    for _ in 0..entries {
        index += r.read_ubit_var().map_err(|e| e.to_string())? as i32 + 1;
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
                store.entities.get_mut(&index).unwrap().active = true;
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
                store.entities.get_mut(&index).unwrap().active = false;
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
    use crate::loadout::observe::{watch, watched_class};
    let data = m.entity_data.clone().unwrap_or_default();
    let entries = m.updated_entries.unwrap_or(0);
    let mut r = Reader::new(&data);
    let mut spans: Vec<FieldSpan> = Vec::new();
    let mut deltas: Vec<crate::rewrite::apply::WriteDelta> = Vec::new();
    let mut index: i32 = -1;

    let accept = |schema: &Schema,
                  store: &EntityStore,
                  e_idx: i32,
                  created: bool,
                  paths: &Vec<Vec<i32>>,
                  vals: Vec<crate::rewrite::delta::VLog>,
                  span: &FieldSpan|
     -> Option<crate::rewrite::apply::WriteDelta> {
        let e = store.entities.get(&e_idx)?;
        let cname = crate::loadout::ownership::e_class_name(schema, e);
        if !watched_class(cname) {
            return None;
        }
        if !watch(schema, e, paths, created) {
            return None;
        }
        let names = vals.iter().map(|v| v.name.clone()).collect();
        Some(crate::rewrite::apply::WriteDelta {
            e_idx,
            created,
            start: span.begin,
            paths: paths.clone(),
            names,
            vals,
            nbits: span.nbits,
        })
    };

    for _ in 0..entries {
        index += r.read_ubit_var().map_err(|e| e.to_string())? as i32 + 1;
        let cmd = r.read_bits(2).map_err(|e| e.to_string())?;
        if cmd == 2 {
            let class_id = r
                .read_bits(schema.class_id_size)
                .map_err(|e| e.to_string())? as i32;
            let serial = r.read_bits(17).map_err(|e| e.to_string())? as i32;
            let _baseline_tag = r.read_var_uint32().map_err(|e| e.to_string())?;
            read_creation(schema, store, index, serial, class_id)?;
            let (span, paths, vals) = read_fields_traced(schema, store, index, &mut r)?;
            if let Some(d) = accept(schema, store, index, true, &paths, vals, &span) {
                deltas.push(d);
            }
            spans.push(span);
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
                store.entities.get_mut(&index).unwrap().active = true;
                let (span, paths, vals) = read_fields_traced(schema, store, index, &mut r)?;
                if let Some(d) = accept(schema, store, index, false, &paths, vals, &span) {
                    deltas.push(d);
                }
                spans.push(span);
            }
            1 => {}
            3 => {
                store.entities.get_mut(&index).unwrap().active = false;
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
