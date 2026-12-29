//! End-of-match preview rewrite (Go `endItems` in edit.go).

use std::collections::HashMap;

use crate::loadout::ownership::{is_knife, synthetic};
use crate::types::{Selection, StickerPolicy, GLOVES_SLOT, KNIFE_SLOT};
use crate::wire::c_econ_item_preview_data_block::Sticker as PreviewSticker;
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
                it.defindex = Some(k.model.max(0) as u32);
                it.rarity = Some(6);
                it.quality = Some(3);
                it.origin = Some(4);
                it.itemid = Some(
                    ((synthetic(team, id) as u64) << 32) | (k.model.max(0) as u64 & 0xffffffff),
                );
            }
            it.paintindex = Some(k.kit.max(0) as u32);
            it.paintwear = Some(k.wear.to_bits());
            it.paintseed = Some(k.seed.max(0) as u32);

            // Keep 保留原贴纸数组不动（与 Go 基线逐字节一致）；Clear/Replace 同步预览贴纸。
            match &k.stickers {
                StickerPolicy::Keep => {}
                StickerPolicy::Clear => {
                    it.stickers.clear();
                }
                StickerPolicy::Replace(stickers) => {
                    let mut out: Vec<PreviewSticker> = Vec::with_capacity(5);
                    let mut seen = Vec::with_capacity(5);
                    for s in stickers {
                        if s.slot >= 5 || seen.contains(&s.slot) || seen.len() >= 5 {
                            continue;
                        }
                        seen.push(s.slot);
                        out.push(PreviewSticker {
                            slot: Some(u32::from(s.slot)),
                            sticker_id: Some(s.id),
                            wear: Some(s.wear),
                            scale: None,
                            rotation: Some(s.rotation),
                            tint_id: None,
                            offset_x: None,
                            offset_y: None,
                            offset_z: None,
                            pattern: None,
                            highlight_reel: None,
                            wrapped_sticker: None,
                        });
                    }
                    out.sort_by_key(|s| s.slot.unwrap_or(0));
                    it.stickers = out;
                }
            }
            done = true;
        }
    }
    if done {
        Some(prost::Message::encode_to_vec(&m))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Sticker;
    use crate::wire::CEconItemPreviewDataBlock;

    fn sample_eom() -> Vec<u8> {
        let m = CcsUsrMsgEndOfMatchAllPlayersData {
            allplayerdata: vec![
                crate::wire::ccs_usr_msg_end_of_match_all_players_data::PlayerData {
                    slot: None,
                    xuid: Some(1001),
                    name: None,
                    teamnumber: Some(2),
                    nomination: None,
                    items: vec![CEconItemPreviewDataBlock {
                        defindex: Some(7),
                        paintindex: Some(10),
                        stickers: vec![PreviewSticker {
                            slot: Some(0),
                            sticker_id: Some(555),
                            wear: Some(0.1),
                            scale: None,
                            rotation: Some(0.0),
                            tint_id: None,
                            offset_x: None,
                            offset_y: None,
                            offset_z: None,
                            pattern: None,
                            highlight_reel: None,
                            wrapped_sticker: None,
                        }],
                        ..Default::default()
                    }],
                    playercolor: None,
                    isbot: None,
                },
            ],
            scene: None,
        };
        prost::Message::encode_to_vec(&m)
    }

    fn palette_with(policy: StickerPolicy) -> HashMap<(i32, i32), Selection> {
        HashMap::from([(
            (2, 7),
            Selection {
                kit: 777,
                wear: 0.2,
                seed: 12,
                stickers: policy,
                ..Default::default()
            },
        )])
    }

    #[test]
    fn keep_preserves_existing_stickers_clear_and_replace_update_them() {
        let src = sample_eom();
        let keep = end_items(&src, 1001, &palette_with(StickerPolicy::Keep)).unwrap();
        let m: CcsUsrMsgEndOfMatchAllPlayersData = prost::Message::decode(&keep[..]).unwrap();
        assert_eq!(m.allplayerdata[0].items[0].stickers.len(), 1);
        assert_eq!(
            m.allplayerdata[0].items[0].stickers[0].sticker_id,
            Some(555)
        );
        assert_eq!(m.allplayerdata[0].items[0].paintindex, Some(777));

        let clear = end_items(&src, 1001, &palette_with(StickerPolicy::Clear)).unwrap();
        let m: CcsUsrMsgEndOfMatchAllPlayersData = prost::Message::decode(&clear[..]).unwrap();
        assert!(m.allplayerdata[0].items[0].stickers.is_empty());

        let rep = end_items(
            &src,
            1001,
            &palette_with(StickerPolicy::Replace(vec![
                Sticker {
                    slot: 2,
                    id: 900,
                    wear: 0.3,
                    rotation: 15.0,
                },
                Sticker {
                    slot: 9,
                    id: 901,
                    wear: 0.0,
                    rotation: 0.0,
                },
            ])),
        )
        .unwrap();
        let m: CcsUsrMsgEndOfMatchAllPlayersData = prost::Message::decode(&rep[..]).unwrap();
        assert_eq!(m.allplayerdata[0].items[0].stickers.len(), 1);
        assert_eq!(m.allplayerdata[0].items[0].stickers[0].slot, Some(2));
        assert_eq!(
            m.allplayerdata[0].items[0].stickers[0].sticker_id,
            Some(900)
        );
    }
}
