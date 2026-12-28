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
    pub fn open(bytes: Vec<u8>, file: String, progress: impl Fn(u16)) -> Result<Self> {
        let mut cb = |p: replay_core::Progress| progress(p.percent as u16);
        let inner = replay_core::ReplaySession::open(bytes, &mut cb).map_err(|e| e.to_string())?;
        let info = to_info(inner.info());
        Ok(Self { inner, info, file })
    }

    /// Render the edits for `player` (decimal steam id string).
    /// `changes` are the typed edits prepared by `plan::Plan::prepare`.
    pub fn render(
        &self,
        player: &str,
        changes: Vec<replay_core::Edit>,
        progress: impl Fn(u16),
    ) -> Result<Vec<u8>> {
        let id: u64 = player.parse().map_err(|_| "找不到所选玩家。".to_string())?;
        let mut cb = |p: replay_core::Progress| progress(p.percent as u16);
        let out = self
            .inner
            .render(replay_core::SteamId(id), &changes, &mut cb)
            .map_err(|e| e.to_string())?;
        Ok(out.bytes)
    }
}
