//! Loadout inspection: collect per-player "own" inventories and names, ported
//! from Go `studio.go: observe` and `Inspect`.
//!
//! Works on the "inspect" walk: after each entity field block is decoded and
//! `watch` says the entity matters, `observe` updates the actor inventory.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::ownership::*;
use crate::entity::lookup::{field_path_for_name, num, nvec, read_prop};
use crate::entity::state::{Entity, EntityStore};
use crate::schema::model::Schema;
use crate::types::WeaponSlots;

/// Per-player (by steam id) inventory of owned item slots and the player name.
#[derive(Debug, Default, Clone)]
pub struct Inventory {
    pub name: String,
    pub own: HashSet<(u8, u16)>, // (team, item id)
    /// (team, item id) -> the skin the owned item wears in this match
    pub skins: HashMap<(u8, u16), crate::types::WornSkin>,
}

/// Collected actors by steam id; also `loose` drop tracking (stage 5 will need `drops`).
#[derive(Debug, Default)]
pub struct ObserveState {
    pub actors: HashMap<i64, Inventory>,
    slots: HashMap<i64, WeaponSlots>,
    /// loose keys: (entity index, serial) -> (packet, entity id)  (Go `loose`)
    pub loose: HashMap<(i32, i32), (usize, i32)>,
    pub drops: HashSet<(usize, i32)>,
    pub packets: usize,
    pub kind_full_snapshot: bool,
}

/// A watch candidate produced after `read_field_paths` — mirrors Go `deltaLog`.
#[derive(Debug, Clone)]
pub struct DeltaLog {
    pub e_idx: i32,
    pub created: bool,
    pub start: i64,
    /// (field path) list captured (from read paths)
    pub paths: Vec<Vec<i32>>,
    pub names: Vec<String>,
}

impl ObserveState {
    pub fn new() -> Self {
        Self::default()
    }

    // The controller carries the buy-menu overrides for BOTH teams. Never
    // mix these into own: only verified weapon entities are safe to export.
    pub fn observe_slots(
        &mut self,
        schema: &Schema,
        e: &Entity,
        created: bool,
        paths: &[Vec<i32>],
    ) {
        const BASE: &str = "m_pInventoryServices.m_vecServerAuthoritativeWeaponSlots";
        let Some(root) = field_path_for_name(schema, e, BASE) else {
            return;
        };
        // Some controllers receive a Steam ID after the inventory snapshot.
        if !created
            && !paths.iter().any(|p| p.starts_with(&root))
            && !field_path_for_name(schema, e, "m_steamID").is_some_and(|id| paths.contains(&id))
        {
            return;
        }
        let user = num(schema, e, "m_steamID");
        let count = nvec(schema, e, BASE);
        if user <= 0 || !(1..=128).contains(&count) {
            return;
        }
        let mut slots = WeaponSlots::new();
        for i in 0..count {
            let field = |key: &str| num(schema, e, &format!("{BASE}.{i:04}.{key}"));
            let (team, slot, item) = (field("unClass"), field("unSlot"), field("unItemDefIdx"));
            if matches!(team, 2 | 3)
                && matches!(slot, 2..=6 | 8..=12 | 14..=18)
                && (1..=65535).contains(&item)
            {
                slots
                    .entry(team as u8)
                    .or_default()
                    .insert(slot as u8, item as u16);
            }
        }
        if !slots.is_empty() {
            self.slots.insert(user, slots);
        }
    }

    /// Go `observe(d, p)` — only the "inspect" behavior (no write mode).
    /// `full_snapshot` == kind == 13 (`d.created` true).
    pub fn observe(
        &mut self,
        schema: &Schema,
        store: &EntityStore,
        d: &DeltaLog,
        full_snapshot: bool,
    ) {
        let Some(e) = store.entities.get(&d.e_idx) else {
            return;
        };
        let cname = e_class_name(schema, e);

        let (id, user): (i32, i64) = if cname == PAWN {
            (5030, pawn_owner(schema, store, d.e_idx)) // Gloves
        } else {
            let id = num(schema, e, DEF).clamp(0, i64::from(i32::MAX)) as i32;
            let user = who(schema, store, d.e_idx);
            if !full_snapshot {
                let key = (d.e_idx, e.serial);
                if d.created {
                    self.loose.remove(&key);
                }
                if user <= 0 {
                    if !self.loose.contains_key(&key) && !d.created && nvec(schema, e, ATTR_W) == 0
                    {
                        self.loose.insert(key, (self.packets, d.e_idx));
                    }
                } else if let Some(drop) = self.loose.remove(&key) {
                    self.drops.insert(drop);
                }
            }
            (id, user)
        };

        if user <= 0 || id <= 0 {
            return;
        }
        let a = self.actors.entry(user).or_default();

        let team = side(schema, store, d.e_idx);
        let is_pawn = cname == PAWN;
        if (team == 2 || team == 3) && (is_pawn || original_matches(schema, e, user)) {
            a.own.insert((team as u8, id as u16));
            let attrs = crate::loadout::attributes::read_attributes(
                schema,
                e,
                if is_pawn { ATTR_G } else { ATTR_W },
            );
            if let Some(w) = crate::loadout::attributes::worn_skin(&attrs) {
                a.skins.insert((team as u8, id as u16), w);
            }
        }

        if a.name.is_empty() {
            // Figure out the controller and read m_iszPlayerName.
            let ctrl_id = controller_for(schema, store, d.e_idx);
            if let Some(cid) = ctrl_id {
                if let Some(n) = crate::entity::lookup::read_string(
                    schema,
                    &store.entities[&cid],
                    "m_iszPlayerName",
                ) {
                    a.name = n.trim().to_string();
                }
            }
        }
    }

    /// Go `Inspect` result: players sorted by name then id; `Own` map 2/3 sorted.
    pub fn players(&self) -> Vec<PlayerOwn> {
        let mut out: Vec<PlayerOwn> = self
            .actors
            .iter()
            .map(|(id, a)| {
                let mut own2: Vec<u16> = a
                    .own
                    .iter()
                    .filter(|(t, _)| *t == 2)
                    .map(|(_, i)| *i)
                    .collect();
                let mut own3: Vec<u16> = a
                    .own
                    .iter()
                    .filter(|(t, _)| *t == 3)
                    .map(|(_, i)| *i)
                    .collect();
                own2.sort();
                own3.sort();
                let mut skins: BTreeMap<u8, BTreeMap<u16, crate::types::WornSkin>> =
                    BTreeMap::new();
                for (&(t, i), w) in &a.skins {
                    skins.entry(t).or_default().insert(i, w.clone());
                }
                PlayerOwn {
                    id: *id,
                    name: if a.name.is_empty() {
                        id.to_string()
                    } else {
                        a.name.clone()
                    },
                    slots: self.slots.get(id).cloned().unwrap_or_default(),
                    own: BTreeMap::from([(2u8, own2), (3u8, own3)]),
                    skins,
                }
            })
            .collect();
        out.sort_by(|a, b| {
            let an = a.name.to_lowercase();
            let bn = b.name.to_lowercase();
            an.cmp(&bn).then_with(|| a.id.cmp(&b.id))
        });
        out
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlayerOwn {
    pub id: i64,
    pub name: String,
    pub own: BTreeMap<u8, Vec<u16>>,
    pub slots: WeaponSlots,
    pub skins: BTreeMap<u8, BTreeMap<u16, crate::types::WornSkin>>,
}

/// Find the controller entity index for an entity (pawn -> m_hDefaultController;
/// else owner entity -> m_hController; or own controller).
pub fn controller_for(schema: &Schema, store: &EntityStore, e_idx: i32) -> Option<i32> {
    let e = store.entities.get(&e_idx)?;
    let is_pawn = e_class_name(schema, e) == PAWN;
    let owner_idx: i32 = if is_pawn {
        e_idx
    } else {
        {
            let o = resolve(schema, store, num(schema, e, "m_hOwnerEntity"))?;
            o.index
        }
    };
    let field = if is_pawn {
        "m_hDefaultController"
    } else {
        "m_hController"
    };
    let c = resolve(
        schema,
        store,
        num(schema, &store.entities[&owner_idx], field),
    )?;
    Some(c.index)
}

/// Go `watch(e, create, paths)`: whether an entity's update is "watched" for
/// the inspection (field-path name check; a creation is always watched).
pub fn watch(schema: &Schema, e: &Entity, paths: &[Vec<i32>], create: bool) -> bool {
    if paths.is_empty() {
        return false;
    }
    if create {
        return true;
    }
    for fp in paths {
        if let Some(name) = get_name_for_field_path(schema, e, fp) {
            match name.as_str() {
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
                    if name.starts_with(BG) || name.starts_with(ATTR_W) || name.starts_with(ATTR_G)
                    {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// Whether an entity class is one the inspect cares about (Go `tap` class check).
pub fn watched_class(name: &str) -> bool {
    name == PAWN
        || name == "CAK47"
        || name == "CDEagle"
        || name == "CKnife"
        || name.starts_with("CWeapon")
}

/// Resolve a field path to its dotted field name (Go `getNameForFieldPath`).
/// Uses schema serializer names; returns None if cannot resolve.
pub fn get_name_for_field_path(schema: &Schema, e: &Entity, fp: &[i32]) -> Option<String> {
    if fp.is_empty() {
        return None;
    }
    let cls = schema.classes.get(&e.class_id)?;
    let sid = cls.serializer?;
    let mut out = Vec::new();
    name_in_serializer(schema, e, sid, fp, 0, &mut out)?;
    Some(out.join("."))
}

fn name_in_serializer(
    schema: &Schema,
    e: &Entity,
    sid: usize,
    fp: &[i32],
    pos: usize,
    out: &mut Vec<String>,
) -> Option<()> {
    let fp_idx = usize::try_from(*fp.get(pos)?).ok()?;
    let fid = *schema.serializers.get(sid)?.fields.get(fp_idx)?;
    name_in_field(schema, e, fid, fp, pos + 1, out)
}

fn name_in_field(
    schema: &Schema,
    e: &Entity,
    fid: usize,
    fp: &[i32],
    pos: usize,
    out: &mut Vec<String>,
) -> Option<()> {
    use crate::schema::model::FieldModel;
    let f = schema.fields.get(fid)?;
    out.push(f.name.clone());
    let last = fp.len() - 1;
    match f.model {
        FieldModel::FixedArray | FieldModel::VariableArray => {
            if last == pos {
                out.push(format!("{:04}", fp[pos]));
            }
        }
        FieldModel::FixedTable => {
            if last >= pos {
                let ser = if f.poly_serializer_id >= 0
                    && (f.poly_serializer_id as usize) < e.poly_serializers.len()
                {
                    e.poly_serializers[f.poly_serializer_id as usize]
                } else {
                    f.serializer
                };
                if let Some(ser) = ser {
                    name_in_serializer(schema, e, ser, fp, pos, out)?;
                }
            }
        }
        FieldModel::VariableTable => {
            if last != pos.saturating_sub(1) {
                out.push(format!("{:04}", fp[pos]));
                if last != pos {
                    name_in_serializer(schema, e, f.serializer?, fp, pos + 1, out)?;
                }
            }
        }
        FieldModel::Simple => {}
    }
    Some(())
}

/// Convenience: does `field_path_for_name` resolve? (public re-export used by tests)
pub fn has_name(schema: &Schema, e: &Entity, name: &str) -> bool {
    field_path_for_name(schema, e, name).is_some()
}

#[allow(dead_code)]
fn _unused(schema: &Schema, e: &Entity) -> bool {
    read_prop(schema, e, "x").is_some()
}
