//! `applyItems` — apply write-mode edits to one packet's entity data (Go edit.go).

use super::delta::{replace, VLog};
use super::edits::{pawn_edit, weapon_edit, WriteState};
use crate::entity::state::{EntityStore, FieldSpan};
use crate::loadout::observe::get_name_for_field_path;
use crate::loadout::ownership::e_class_name;
use crate::schema::model::Schema;
use crate::wire::bits::Writer;
use crate::wire::CsvcMsgPacketEntities;

/// One delta log for a write-mode packet (Go `deltaLog`).
#[derive(Debug, Clone)]
pub struct WriteDelta {
    pub e_idx: i32,
    pub created: bool,
    pub start: i64,
    pub paths: Vec<Vec<i32>>,
    pub names: Vec<String>,
    pub vals: Vec<VLog>,
    /// bit length of this entity's field block (from the read pass span)
    pub nbits: i64,
}

/// Go `review`: one written change set recorded for the read-back audit
/// (`auditChanges`): packet counter, entity index, and name -> expected value.
#[derive(Debug, Clone)]
pub struct Assertion {
    pub packet: usize,
    pub ent: i32,
    pub changes: super::delta::Changes,
}

/// Go `applyItems(p, m)`: returns new entity data when anything changed.
/// `spans` is mutated in place (nbits updated for changed entities).
/// `end_ent_bits` = `bpos(r)` after the entity loop (Go `endEntBits`).
/// `packet` = the Go `nPackets` counter for this packet; each applied change set
/// is pushed to `assertions` for the read-back audit.
#[allow(clippy::too_many_arguments)]
pub fn apply_items(
    ws: &mut WriteState,
    schema: &Schema,
    store: &EntityStore,
    m: &CsvcMsgPacketEntities,
    spans: &mut [FieldSpan],
    deltas: &[WriteDelta],
    end_ent_bits: usize,
    packet: usize,
    assertions: &mut Vec<Assertion>,
) -> Result<Option<Vec<u8>>, String> {
    let src: &[u8] = m.entity_data.as_deref().unwrap_or_default();
    let mut w = Writer::new();
    let mut last = 0usize;

    for d in deltas {
        let e = store.entities.get(&d.e_idx).ok_or("missing entity")?;
        let mut c = super::delta::Changes::new();
        if e_class_name(schema, e) == crate::loadout::ownership::PAWN {
            pawn_edit(
                ws, schema, store, d.e_idx, d.created, false, &d.names, &mut c,
            )?;
        } else {
            weapon_edit(ws, schema, store, d.e_idx, d.created, false, &mut c)?;
        }
        if c.is_empty() {
            continue;
        }
        let start_usize =
            usize::try_from(d.start).map_err(|_| format!("invalid span start {}", d.start))?;
        w.span(src, last, start_usize).map_err(|e| e.to_string())?;
        let before = w.pos;
        let end = match replace(
            &mut w,
            src,
            d.start,
            d.vals.clone(),
            &c,
            &|name: &str| crate::entity::lookup::field_path_for_name(schema, e, name),
            &|path: &[i32]| get_name_for_field_path(schema, e, path),
        ) {
            Ok(x) => x,
            Err(err) => {
                return Err(format!(
                    "{err} (entity {} class {}, names {:?})",
                    d.e_idx,
                    e_class_name(schema, e),
                    &d.names[..d.names.len().min(12)]
                ))
            }
        };
        last = usize::try_from(end).map_err(|_| format!("invalid end bit {end}"))?;
        // find span by begin and update its nbits
        let mut found = false;
        for sp in spans.iter_mut() {
            if sp.begin != d.start {
                continue;
            }
            if sp.id != d.e_idx || sp.nbits != end - d.start {
                return Err("entity boundary mismatch".into());
            }
            sp.nbits = (w.pos - before) as i64;
            found = true;
            break;
        }
        if !found {
            return Err("missing length".into());
        }
        assertions.push(Assertion {
            packet,
            ent: d.e_idx,
            changes: c,
        });
    }
    if last == 0 {
        return Ok(None);
    }
    w.span(src, last, end_ent_bits).map_err(|e| e.to_string())?;
    Ok(Some(w.out))
}
