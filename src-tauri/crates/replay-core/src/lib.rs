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

pub use error::{ReplayError, Stage};
pub use session::ReplaySession;
pub use types::{Player, Progress, ReplayInfo, SteamId};
