//! replay-core — pure-Rust Source 2 demo reader/writer for CS2 Replay Studio.
//!
//! This crate must not depend on Tauri, windowing, the game directory or the
//! network. Everything works on in-memory bytes.
//!
//! Stage 1 skeleton: public surface (types, errors, progress) is in place.
//!
//! `prost`, `snap` and `sha2` are declared for stage 2; the skeleton itself
//! does not call them yet.
#![allow(unused_crate_dependencies)]

mod error;
pub mod limits;
mod session;
pub mod types;
pub mod wire;

pub mod demo;
pub mod entity;
pub mod loadout;
pub mod rewrite;
pub mod schema;
pub mod verify;

pub use error::{ReplayError, Stage};
pub use session::{ReplaySession, VerifiedDemo};
pub use types::{
    Edit, Player, Progress, ReplayInfo, Selection, SteamId, Sticker, StickerPolicy, GLOVES_SLOT,
    KNIFE_SLOT, TEAM_CT, TEAM_T,
};
