//! Rewrite layer: change sets and bit-stream replacement (stage 5).

pub mod delta;
pub mod edits;

pub use delta::{Changes, SpecVal, VLog};
