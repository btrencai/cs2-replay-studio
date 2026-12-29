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

/// The skin currently worn by an owned item in this match, read from its
/// econ attributes: paint kit, pattern seed, wear and stickers.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WornSkin {
    pub kit: i32,
    pub seed: f32,
    pub wear: f32,
    pub stickers: Vec<Sticker>,
}

/// Team -> loadout position -> item definition. These are server overrides
/// of the default buy menu, independent of entities seen in the replay.
pub type WeaponSlots = BTreeMap<u8, BTreeMap<u8, u16>>;

/// A player found in the replay, with the per-team list of item ids they owned.
#[derive(Debug, Clone, PartialEq)]
pub struct Player {
    pub id: SteamId,
    pub name: String,
    /// team (2 = T, 3 = CT) -> ordered list of item ids (weapon/knife/glove slots).
    pub own: BTreeMap<u8, Vec<u16>>,
    pub slots: WeaponSlots,
    /// team -> item id -> the skin this player's owned item wears in this match.
    pub skins: BTreeMap<u8, BTreeMap<u16, WornSkin>>,
}

/// Replay summary returned by `ReplaySession::info`.
#[derive(Debug, Clone, PartialEq)]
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

/// A sticker placed in one of the up-to-five slots of a weapon.
#[derive(Debug, Clone, PartialEq)]
pub struct Sticker {
    pub slot: u8,
    pub id: u32,
    pub wear: f32,
    pub rotation: f32,
}

/// Explicit sticker policy: `Keep` = null, `Clear` = [], `Replace` = non-empty list.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum StickerPolicy {
    /// Preserve every sticker attribute from the replay.
    #[default]
    Keep,
    /// Remove all stickers.
    Clear,
    /// Use a custom list of stickers.
    Replace(Vec<Sticker>),
}

/// The per-item appearance selection. Mirrors the Go `st.Selection` struct.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Selection {
    pub kit: i32,
    pub seed: i32,
    /// Negative means "do not change".
    pub body: i32,
    pub wear: f32,
    pub model: i32,
    pub resource: u64,
    pub subclass: u32,
    pub stickers: StickerPolicy,
}

/// One edit request: a team + the item slot it applies to, plus the selection.
#[derive(Debug, Clone, PartialEq)]
pub struct Edit {
    pub team: u8,
    pub item: u16,
    pub selection: Selection,
}
