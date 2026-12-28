//! Wire-level helpers: bit streams, varints, protobuf wire reading, Snappy.
//!
//! Stage 1 skeleton only; implementations land in stage 2.

/// prost-built protobuf bindings generated from `proto/replay.proto`.
#[allow(dead_code, clippy::all)]
mod generated;

pub use generated::*;

/// Bit reader over an in-memory slice (to be implemented in stage 2).
pub struct BitReader<'a> {
    data: &'a [u8],
    bit_pos: usize,
}

impl<'a> BitReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, bit_pos: 0 }
    }

    pub fn bit_pos(&self) -> usize {
        self.bit_pos
    }

    pub fn remaining_bits(&self) -> usize {
        self.data.len() * 8 - self.bit_pos
    }

    /// Read `n` bits (LSB-first), or `None` if out of range.
    pub fn read_bits(&mut self, n: usize) -> Option<u64> {
        if n > 64 || self.remaining_bits() < n {
            return None;
        }
        let mut out = 0u64;
        for i in 0..n {
            let byte = self.data[(self.bit_pos + i) / 8];
            let bit = (byte >> ((self.bit_pos + i) % 8)) & 1;
            out |= (bit as u64) << i;
        }
        self.bit_pos += n;
        Some(out)
    }
}
