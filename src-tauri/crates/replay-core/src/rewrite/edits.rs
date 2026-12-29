//! Write-mode edit generators, ported from Go `edit.go` (`pawnEdit`,
//! `weaponEdit`, `restoreItem`, `resetMesh`).

use std::collections::{HashMap, HashSet};

use super::delta::{ch_flag, ch_sint, ch_uint, Changes, SpecVal};
use crate::entity::lookup::{num, nvec};
use crate::entity::state::EntityStore;
use crate::loadout::attributes::{attributes, AttrSelection};
use crate::loadout::ownership::*;
use crate::schema::model::Schema;
use crate::types::{Selection, GLOVES_SLOT, KNIFE_SLOT};

/// Go global write-mode state.
#[derive(Debug, Default)]
pub struct WriteState {
    /// (team, item) -> selection — the user's palette (Go `palette`).
    pub palette: HashMap<(i32, i32), Selection>,
    pub me: i64,
    pub changed_any: bool,
    /// per-entity current selection (Go `playing map[*Entity]Selection`).
    pub playing: HashMap<i32, Selection>,
    pub awaiting_clear: HashSet<i32>,
    /// per-entity gloves team written this write walk (Go `hands map[*Entity]int`).
    pub hands: HashMap<i32, i32>,
    /// Go `src.drops` (drop restore) and `src.baselines` (class name -> kit)
    pub drops: HashSet<(usize, i32)>,
    /// class name -> fallback kit for a dropped blank item
    pub baselines: HashMap<String, i32>,
    /// current packet counter (Go `nPackets`)
    pub packets: usize,
}

impl WriteState {
    pub fn new(me: i64, palette: HashMap<(i32, i32), Selection>) -> Self {
        Self {
            palette,
            me,
            ..Default::default()
        }
    }
}

fn sel_attr(k: &Selection) -> AttrSelection {
    AttrSelection {
        kit: k.kit,
        seed: k.seed,
        wear: k.wear,
        stickers: k.stickers.clone(),
    }
}

/// Go `restoreItem(c, e)`.
fn restore_item(c: &mut Changes, schema: &Schema, e: &crate::entity::state::Entity) {
    for f in [HIGH, LOW, ACC] {
        ch_uint(c, f, num(schema, e, f).max(0));
    }
    ch_sint(c, QUALITY, num(schema, e, QUALITY).max(0));
}

/// Go `resetMesh(c, e)`.
fn reset_mesh(c: &mut Changes, schema: &Schema, e: &crate::entity::state::Entity) {
    // num() returns -1 when a field is absent; never encode that as u64::MAX.
    c.insert(MASK.to_string(), SpecVal::Q(num(schema, e, MASK).max(0)));
    let n = nvec(schema, e, BG);
    for i in 0..n {
        let f = format!("{BG}.{i:04}");
        ch_sint(c, &f, num(schema, e, &f).max(0));
    }
}

/// Go `pawnEdit(p, d, c)` — gloves.
#[allow(clippy::too_many_arguments)]
pub fn pawn_edit(
    ws: &mut WriteState,
    schema: &Schema,
    store: &EntityStore,
    e_idx: i32,
    created: bool,
    full_snapshot: bool,
    names: &[String],
    c: &mut Changes,
) -> Result<(), String> {
    let e = store
        .entities
        .get(&e_idx)
        .ok_or_else(|| format!("缺少手套实体 {e_idx}"))?;
    let team = side(schema, store, e_idx);
    let slot = (team, GLOVES_SLOT as i32);
    let k = ws.palette.get(&slot).cloned();
    let mut old = 0i32;
    if !full_snapshot && !created {
        old = *ws.hands.get(&e_idx).unwrap_or(&0);
    }
    if pawn_owner(schema, store, e_idx) != ws.me || k.is_none() {
        if !full_snapshot {
            ws.hands.remove(&e_idx);
        }
        if old == 0 {
            return Ok(());
        }
        reset_mesh(c, schema, e);
        restore_item(c, schema, e);
        for f in [DEF, "m_iEntityLevel", POSITION, CHANGED] {
            ch_uint(c, f, num(schema, e, f).max(0));
        }
        ch_flag(c, "m_bInitialized", num(schema, e, "m_bInitialized").max(0));
        let empty = AttrSelection::default();
        attributes(c, schema, e, ATTR_G, &empty, false)?;
        return Ok(());
    }
    let k = k.ok_or_else(|| "缺少手套配置".to_string())?;
    if !full_snapshot {
        ws.hands.insert(e_idx, team);
    }
    let mut mesh = created || old != team;
    let mut update = created || old != team;
    for name in names {
        if name == MASK || name.starts_with(BG) {
            mesh = true;
        }
        if name == DEF
            || name == CHANGED
            || name == HIGH
            || name == LOW
            || name == ACC
            || name == "m_bInitialized"
        {
            update = true;
        }
        if name.starts_with(ATTR_G) {
            update = true;
        }
    }
    if mesh && matches!(num(schema, e, DEF), 0 | 5028 | 5029) {
        match num(schema, e, MASK) {
            5 | 6 => {
                ch_uint(c, MASK, num(schema, e, MASK) + 4);
                ch_sint(c, &format!("{BG}.0001"), 1);
            }
            1 => {
                ch_uint(c, MASK, 2);
                ch_sint(c, &format!("{BG}.0000"), 1);
            }
            2 | 9 | 10 | 17 | 18 | 33 | 34 => {}
            x => return Err(format!("暂不支持这个角色的手部模型（{x}），请保留原手套。")),
        }
    }
    if update {
        ch_uint(c, DEF, k.model as i64);
        ch_sint(c, QUALITY, 3);
        ch_uint(c, "m_iEntityLevel", 1);
        ch_uint(c, HIGH, synthetic(team, GLOVES_SLOT as i32) as i64);
        ch_uint(c, LOW, k.model as i64);
        ch_uint(c, ACC, ws.me & 0xffffffff);
        ch_uint(c, POSITION, 35);
        ch_flag(c, "m_bInitialized", 1);
        let ka = sel_attr(&k);
        attributes(c, schema, e, ATTR_G, &ka, true)?;
        ch_uint(c, CHANGED, num(schema, e, CHANGED).max(1));
        ws.changed_any = true;
    }
    Ok(())
}

/// Go `weaponEdit(p, d, c)`.
#[allow(clippy::too_many_arguments)]
pub fn weapon_edit(
    ws: &mut WriteState,
    schema: &Schema,
    store: &EntityStore,
    e_idx: i32,
    created: bool,
    full_snapshot: bool,
    c: &mut Changes,
) -> Result<(), String> {
    let e = store
        .entities
        .get(&e_idx)
        .ok_or_else(|| format!("缺少武器实体 {e_idx}"))?;
    let cname = e_class_name(schema, e);
    let knife = cname == "CKnife";
    let def_num = num(schema, e, DEF);
    if def_num < 0 {
        // Missing definition index (-1 sentinel) cannot match a valid item slot.
        return Ok(());
    }
    let mut id = def_num.min(i64::from(i32::MAX)) as i32;
    if knife {
        id = KNIFE_SLOT as i32;
    }
    let slot = (side(schema, store, e_idx), id);
    let enabled = ws.palette.get(&slot).cloned();
    let active = enabled.is_some()
        && original_matches(schema, e, ws.me)
        && who(schema, store, e_idx) == ws.me;
    let prev = ws.playing.get(&e_idx).cloned();
    let mut was = prev.is_some();
    if full_snapshot || created {
        was = false;
    }
    if !full_snapshot {
        if let Some(ref en) = enabled {
            if active {
                ws.playing.insert(e_idx, en.clone());
            } else {
                ws.playing.remove(&e_idx);
            }
        } else {
            ws.playing.remove(&e_idx);
        }
    }
    if ws.awaiting_clear.contains(&e_idx) {
        ws.awaiting_clear.remove(&e_idx);
        if !active && !created {
            ch_uint(c, ATTR_W, 0);
            return Ok(());
        }
    }
    if !active && !was {
        return Ok(());
    }
    if active {
        ws.changed_any = true;
        let k = enabled
            .clone()
            .ok_or_else(|| "缺少武器外观配置".to_string())?;
        ch_uint(c, HIGH, synthetic(slot.0, id) as i64);
        ch_uint(c, ACC, ws.me & 0xffffffff);
        ch_uint(
            c,
            LOW,
            (((e.serial.max(0) as i64) << 14) + i64::from(e_idx.max(0))).max(0),
        );
        ch_sint(c, QUALITY, 4);
        if knife {
            ch_sint(c, QUALITY, 3);
            ch_uint(c, LOW, i64::from(k.model.max(0)));
            if num(schema, e, DEF) != k.model as i64 {
                ch_uint(c, DEF, i64::from(k.model.max(0)));
                ch_uint(c, SUBCLASS_FIELD, i64::from(k.subclass));
                c.insert(
                    RESOURCE_FIELD.to_string(),
                    SpecVal::Q((k.resource.min(i64::MAX as u64)) as i64),
                );
            }
        } else if k.body >= 0 {
            ch_uint(c, MASK, (k.body + 1) as i64);
            ch_sint(c, &format!("{BG}.0000"), k.body as i64);
        }
    } else {
        restore_item(c, schema, e);
        let k = prev
            .clone()
            .ok_or_else(|| "缺少原武器外观配置".to_string())?;
        if knife && num(schema, e, DEF) != k.model as i64 {
            ch_uint(c, DEF, num(schema, e, DEF).max(0));
            ch_uint(c, SUBCLASS_FIELD, num(schema, e, SUBCLASS_FIELD).max(0));
            c.insert(
                RESOURCE_FIELD.to_string(),
                SpecVal::Q(num(schema, e, RESOURCE_FIELD).max(0)),
            );
        } else if !knife && k.body >= 0 {
            reset_mesh(c, schema, e);
        }
    }
    // Drop-restore special case (Go: `if !active && nvec(e, attrW)==0 && who==0 && src.drops[..]`)
    let drop_key = (ws.packets, e_idx);
    if !active
        && nvec(schema, e, ATTR_W) == 0
        && who(schema, store, e_idx) == 0
        && ws.drops.contains(&drop_key)
    {
        let kit = ws.baselines.get(cname).copied().unwrap_or(0);
        let ka = AttrSelection {
            kit,
            ..Default::default()
        };
        attributes(c, schema, e, ATTR_W, &ka, true)?;
        ws.awaiting_clear.insert(e_idx);
    } else {
        let kk = if active {
            enabled.ok_or_else(|| "缺少武器外观配置".to_string())?
        } else {
            prev.ok_or_else(|| "缺少原武器外观配置".to_string())?
        };
        let ka = sel_attr(&kk);
        attributes(c, schema, e, ATTR_W, &ka, active)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_state_drop_key_uses_shared_entity_packet_counter() {
        // ObserveState records drops keyed by (entity_packet_index, entity_index).
        let mut ws = WriteState::new(76561198000000000, HashMap::new());
        let mut drops = HashSet::new();
        drops.insert((7usize, 42i32));
        ws.drops = drops;

        // Before write_walk advances ws.packets (the bug left it at 0) the key misses.
        assert!(!ws.drops.contains(&(ws.packets, 42)));
        // Once write_walk syncs ws.packets to the same entity-packet ordinal, it matches.
        ws.packets = 7;
        assert!(ws.drops.contains(&(ws.packets, 42)));
        assert!(!ws.drops.contains(&(ws.packets, 43)));
    }
}
