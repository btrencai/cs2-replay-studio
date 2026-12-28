//! End-of-match preview rewrite (Go `endItems` in edit.go).

use std::collections::HashMap;

use crate::loadout::ownership::{is_knife, synthetic};
use crate::types::{Selection, GLOVES_SLOT, KNIFE_SLOT};
use crate::wire::CcsUsrMsgEndOfMatchAllPlayersData;

/// Go `endItems(data)` — rewrite `CCSUsrMsg_EndOfMatchAllPlayersData` for `me`.
/// Returns new message bytes when something changed, else None.
pub fn end_items(
    data: &[u8],
    me: i64,
    palette: &HashMap<(i32, i32), Selection>,
) -> Option<Vec<u8>> {
    let mut m: CcsUsrMsgEndOfMatchAllPlayersData = prost::Message::decode(data).ok()?;
    let mut done = false;
    for p in &mut m.allplayerdata {
        if p.xuid.unwrap_or(0) != me as u64 {
            continue;
        }
        let team = p.teamnumber.unwrap_or(0);
        for it in &mut p.items {
            let mut id = it.defindex.unwrap_or(0) as i32;
            if (5027..=5035).contains(&id) {
                id = GLOVES_SLOT as i32;
            } else if is_knife(id) {
                id = KNIFE_SLOT as i32;
            }
            let Some(k) = palette.get(&(team, id)) else {
                continue;
            };
            let is_glove_or_knife = id == GLOVES_SLOT as i32 || id == KNIFE_SLOT as i32;
            if is_glove_or_knife {
                it.defindex = Some(k.model as u32);
                it.rarity = Some(6);
                it.quality = Some(3);
                it.origin = Some(4);
                it.itemid =
                    Some(((synthetic(team, id) as u64) << 32) | (k.model as u64 & 0xffffffff));
            }
            it.paintindex = Some(k.kit as u32);
            it.paintwear = Some(k.wear.to_bits());
            it.paintseed = Some(k.seed as u32);
            done = true;
        }
    }
    if done {
        Some(prost::Message::encode_to_vec(&m))
    } else {
        None
    }
}
