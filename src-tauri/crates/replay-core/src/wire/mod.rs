//! Wire-level helpers: bit streams, varints, protobuf wire reading, Snappy.
//!
//! Ported from the Go `internal/sendtables` reader and offline container code.

pub mod bits;
pub mod protobuf;
pub mod snappy;

/// prost-built protobuf bindings generated from `proto/replay.proto`.
#[allow(dead_code, clippy::all)]
mod generated;

pub use generated::*;

/// Low-level wire error. Higher layers map this into `ReplayError` with location.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WireError {
    Eof,
    BadInput(&'static str),
}

impl std::fmt::Display for WireError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WireError::Eof => f.write_str("unexpected end of data"),
            WireError::BadInput(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for WireError {}
