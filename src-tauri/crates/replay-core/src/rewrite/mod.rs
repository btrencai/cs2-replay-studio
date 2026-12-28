//! Rewrite layer: change sets and bit-stream replacement (stage 5).

pub mod apply;
pub mod delta;
pub mod edits;
pub mod end_match;

pub use delta::{Changes, SpecVal, VLog};
