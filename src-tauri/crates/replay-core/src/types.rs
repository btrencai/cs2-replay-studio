//! Public data types shared with the desktop layer.

use std::collections::BTreeMap;
use std::fmt;

/// 64-bit Steam ID. Always a decimal string at the UI boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SteamId(pub u64);

impl SteamId {
    pub fn parse(text: &str) -> Option<Self> {
        text.parse::<u64>().ok().map(SteamId)
    }
    pub fn as_u64(self) -> u64 {
        self.0
    }
}

impl fmt::Display for SteamId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// A player found in the replay, with the per-team list of item ids they owned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Player {
    pub id: SteamId,
    pub name: String,
    /// team (2 = T, 3 = CT) -> ordered list of item ids (weapon/knife/glove slots).
    pub own: BTreeMap<u8, Vec<u16>>,
}

/// Replay summary returned by `ReplaySession::info`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayInfo {
    /// SHA-256 hex of the source demo bytes.
    pub key: String,
    pub map: String,
    pub patch: i32,
    pub players: Vec<Player>,
}

/// Progress event sent to the UI (`stage` events).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub label: &'static str,
    pub percent: u8,
}

/// Team numbers used across the codebase: T = 2, CT = 3.
pub const TEAM_T: u8 = 2;
pub const TEAM_CT: u8 = 3;

/// Internal knife slot shared by default knives (42, 59) and knife types.
pub const KNIFE_SLOT: u16 = 42;
/// Gloves slot.
pub const GLOVES_SLOT: u16 = 5030;
