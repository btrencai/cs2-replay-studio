//! Player/ownership helpers ported from Go `ownership.go`, `studio.go`
//! (`pawnOwner`) and `edit.go` (`side`, `original`).

use crate::entity::lookup::num;
use crate::entity::state::EntityStore;
use crate::schema::decoder::Value;
use crate::schema::model::Schema;

pub const CTL: &str = "CCSPlayerController";
pub const PAWN: &str = "CCSPlayerPawn";

pub const ATTR_G: &str = "m_EconGloves.m_NetworkedDynamicAttributes.m_Attributes";
pub const ATTR_W: &str = "m_AttributeManager.m_Item.m_NetworkedDynamicAttributes.m_Attributes";
pub const MASK: &str = "CBodyComponent.m_MeshGroupMask";
pub const BG: &str = "CBodyComponent.m_nBodyGroupChoices";
pub const DEF: &str = "m_iItemDefinitionIndex";
pub const HIGH: &str = "m_iItemIDHigh";
pub const LOW: &str = "m_iItemIDLow";
pub const ACC: &str = "m_iAccountID";
pub const CHANGED: &str = "m_nEconGlovesChanged";
pub const QUALITY: &str = "m_iEntityQuality";
pub const POSITION: &str = "m_iInventoryPosition";
pub const TEAM_FIELD: &str = "m_iTeamNum";
pub const RESOURCE_FIELD: &str = "CBodyComponent.m_hModel";
pub const SUBCLASS_FIELD: &str = "m_nSubclassID";

/// Go `resolve(p, h)`: entity from a handle (low 14 bits index, compare serial low 10 bits).
pub fn resolve<'a>(
    schema: &Schema,
    store: &'a EntityStore,
    h: i64,
) -> Option<&'a crate::entity::state::Entity> {
    let _ = schema;
    if h <= 0 || h == 16777215 {
        return None;
    }
    let idx = (h & 16383) as i32;
    let e = store.entities.get(&idx)?;
    if (e.serial & 1023) != ((h >> 14) & 1023) as i32 {
        return None;
    }
    Some(e)
}

/// Go `who(p, e)`: steam id of the owner/controller of an entity.
pub fn who(schema: &Schema, store: &EntityStore, e_idx: i32) -> i64 {
    let Some(e) = store.entities.get(&e_idx) else {
        return 0;
    };
    if e_class_name(schema, e) != PAWN {
        // follow m_hOwnerEntity
        let h = num(schema, e, "m_hOwnerEntity");
        return match resolve(schema, store, h) {
            Some(owner) => who_on_pawn(schema, store, owner.index),
            None => 0,
        };
    }
    who_on_pawn(schema, store, e_idx)
}

fn who_on_pawn(schema: &Schema, store: &EntityStore, e_idx: i32) -> i64 {
    let Some(e) = store.entities.get(&e_idx) else {
        return 0;
    };
    if e_class_name(schema, e) != PAWN {
        return 0;
    }
    let ctrl_h = num(schema, e, "m_hController");
    let Some(ctrl) = resolve(schema, store, ctrl_h) else {
        return 0;
    };
    if e_class_name(schema, ctrl) != CTL {
        return 0;
    }
    num(schema, ctrl, "m_steamID")
}

pub fn e_class_name<'a>(schema: &'a Schema, e: &crate::entity::state::Entity) -> &'a str {
    schema
        .classes
        .get(&e.class_id)
        .map(|c| c.name.as_str())
        .unwrap_or("")
}

/// Go `pawnOwner(p, e)`: steam id of the controller bound to this pawn.
pub fn pawn_owner(schema: &Schema, store: &EntityStore, e_idx: i32) -> i64 {
    let Some(e) = store.entities.get(&e_idx) else {
        return 0;
    };
    let h = num(schema, e, "m_hDefaultController");
    let Some(ctrl) = resolve(schema, store, h) else {
        return 0;
    };
    if e_class_name(schema, ctrl) != CTL {
        return 0;
    }
    // resolve(ctrl.num("m_hPlayerPawn")) == e
    let p2 = resolve(schema, store, num(schema, ctrl, "m_hPlayerPawn"));
    if p2.map(|x| x.index) == Some(e_idx) {
        num(schema, ctrl, "m_steamID")
    } else {
        0
    }
}

/// Go `side(p, e)`: team number 2/3.
pub fn side(schema: &Schema, store: &EntityStore, e_idx: i32) -> i32 {
    let Some(e0) = store.entities.get(&e_idx) else {
        return 0;
    };
    let e = if e_class_name(schema, e0) != PAWN {
        match resolve(schema, store, num(schema, e0, "m_hOwnerEntity")) {
            Some(o) => o,
            None => return 0,
        }
    } else {
        e0
    };
    let t = num(schema, e, TEAM_FIELD) as i32;
    if t == 2 || t == 3 {
        return t;
    }
    if let Some(c) = resolve(schema, store, num(schema, e, "m_hDefaultController")) {
        return num(schema, c, TEAM_FIELD) as i32;
    }
    0
}

/// Go `original(e)`: XUID high<<32 | low.
pub fn original(schema: &Schema, e: &crate::entity::state::Entity) -> i64 {
    let lo = num(schema, e, "m_OriginalOwnerXuidLow");
    let hi = num(schema, e, "m_OriginalOwnerXuidHigh");
    if lo < 0 || hi < 0 {
        return 0;
    }
    (((hi as u64) & 0xffff_ffff) << 32 | ((lo as u64) & 0xffff_ffff)) as i64
}

/// Whether `user` is the original owner of `e`.
///
/// Some weapon classes (e.g. `CWeaponM4A1` / M4A4) do not expose
/// `m_OriginalOwnerXuidHigh` (num returns -1), but its Low field still equals
/// the Steam ID's low 32 bits. Accept that form instead of dropping the gun.
pub fn original_matches(schema: &Schema, e: &crate::entity::state::Entity, user: i64) -> bool {
    let lo = num(schema, e, "m_OriginalOwnerXuidLow");
    if lo < 0 {
        return false;
    }
    let hi = num(schema, e, "m_OriginalOwnerXuidHigh");
    if hi >= 0 {
        return ((((hi as u64) & 0xffff_ffff) << 32) | ((lo as u64) & 0xffff_ffff)) as i64 == user;
    }
    (lo as u32 as i64) == (user as u32 as i64)
}

/// Go `isKnife(id)`.
pub fn is_knife(id: i32) -> bool {
    id == 42 || id == 59 || (500..530).contains(&id)
}

/// Go `synthetic(team, id)`.
pub fn synthetic(team: i32, id: i32) -> i32 {
    4096 + team * 128 + id % 128
}

/// Read an attribute (as float32 bit pattern) helper for the "num bits" style.
pub fn as_bits(v: &Value) -> i32 {
    match v {
        Value::F32(f) => f.to_bits() as i32,
        _ => 0,
    }
}
