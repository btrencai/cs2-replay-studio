//! Hard limits inherited from the Go implementation (plan section 7).
//!
//! Keep these literals identical to the baseline so guard behaviour does not
//! change during migration.

/// Raw and decompressed input cap: 768 MiB.
pub const MAX_INPUT: usize = 768 << 20;

/// Single-frame Snappy decompressed cap: 96 MiB.
pub const MAX_SNAPPY_FRAME: usize = 96 << 20;

/// Output cap: 900 MiB.
pub const MAX_OUTPUT: usize = 900 << 20;

/// Minimal valid demo length (17 bytes header).
pub const MIN_DEMO: usize = 17;

/// Per-instance field index cap.
pub const MAX_FIELD_INDEX: usize = 1 << 16;

/// Max items read from a single attribute list.
pub const MAX_ATTRIBUTE_ITEMS: usize = 256;

/// Max polymorphic fields added per field definition table.
pub const MAX_POLYMORPHIC_FIELDS: usize = 64;

/// Max cumulative polymorphic slot IDs for a whole match.
pub const MAX_POLYMORPHIC_SLOTS: usize = 4096;

/// Checked addition helper: `None` on overflow.
pub fn checked_add(a: usize, b: usize) -> Option<usize> {
    a.checked_add(b)
}

/// Checked multiply helper: `None` on overflow.
pub fn checked_mul(a: usize, b: usize) -> Option<usize> {
    a.checked_mul(b)
}
