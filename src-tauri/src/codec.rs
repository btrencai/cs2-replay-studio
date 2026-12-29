//! The replay codec is now the in-process pure-Rust `replay-core` library.
//! One matching session at a time can be exported. The unmodified source lives
//! in the session so it need not be read again for each configuration.
use crate::Result;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Player {
    pub id: String,
    pub name: String,
    pub own: BTreeMap<u8, Vec<u16>>,
    #[serde(default)]
    pub slots: replay_core::types::WeaponSlots,
    /// team -> item id -> the skin this player's owned item wears in this match.
    #[serde(default)]
    pub skins: BTreeMap<u8, BTreeMap<u16, WornSkin>>,
}
#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct WornSkin {
    pub kit: i32,
    pub seed: f32,
    pub wear: f32,
    pub stickers: Vec<WornSticker>,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct WornSticker {
    pub slot: u8,
    pub id: u32,
    pub wear: f32,
    pub rotation: f32,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Info {
    pub key: String,
    pub map: String,
    pub patch: i32,
    pub players: Vec<Player>,
}
pub struct Session {
    inner: replay_core::ReplaySession,
    pub info: Info,
    pub file: String,
}

fn to_player(p: &replay_core::Player) -> Player {
    Player {
        id: p.id.to_string(),
        name: p.name.clone(),
        own: p.own.clone(),
        slots: p.slots.clone(),
        skins: p
            .skins
            .iter()
            .map(|(team, items)| {
                (
                    *team,
                    items
                        .iter()
                        .map(|(id, w)| {
                            (
                                *id,
                                WornSkin {
                                    kit: w.kit,
                                    seed: w.seed,
                                    wear: w.wear,
                                    stickers: w
                                        .stickers
                                        .iter()
                                        .map(|s| WornSticker {
                                            slot: s.slot,
                                            id: s.id,
                                            wear: s.wear,
                                            rotation: s.rotation,
                                        })
                                        .collect(),
                                },
                            )
                        })
                        .collect(),
                )
            })
            .collect(),
    }
}

fn to_info(i: &replay_core::ReplayInfo) -> Info {
    Info {
        key: i.key.clone(),
        map: i.map.clone(),
        patch: i.patch,
        players: i.players.iter().map(to_player).collect(),
    }
}

impl Session {
    /// Open a replay from the decompressed bytes (after `files::input`).
    pub fn open(
        bytes: Vec<u8>,
        file: String,
        mut progress: impl FnMut(replay_core::Progress),
    ) -> Result<Self> {
        let inner =
            replay_core::ReplaySession::open(bytes, &mut progress).map_err(|e| e.to_string())?;
        let info = to_info(inner.info());
        Ok(Self { inner, info, file })
    }

    /// Render the edits for `player` (decimal steam id string).
    /// `changes` are the typed edits prepared by `plan::Plan::prepare`.
    pub fn render(
        &self,
        player: &str,
        changes: Vec<replay_core::Edit>,
        mut progress: impl FnMut(replay_core::Progress),
    ) -> Result<Vec<u8>> {
        let id: u64 = player.parse().map_err(|_| "找不到所选玩家。".to_string())?;
        let out = self
            .inner
            .render(replay_core::SteamId(id), &changes, &mut progress)
            .map_err(|e| e.to_string())?;
        Ok(out.bytes)
    }
}
