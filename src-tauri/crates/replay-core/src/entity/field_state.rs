//! Field state tree, ported from Go `field_state.go`.
//!
//! A `FieldState` is a sparse vector of slots; a slot is either a scalar
//! `Value` or a nested `FieldState`. Go stores `any` values; here we use a
//! recursive enum.

use crate::schema::decoder::Value;

#[derive(Debug, Clone, PartialEq)]
pub enum Slot {
    Empty,
    Value(Value),
    Nested(FieldState),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct FieldState {
    pub state: Vec<Slot>,
}

pub const MAX_FIELD_INDEX: usize = crate::limits::MAX_FIELD_INDEX;
const MAX_STATE_CAP: usize = MAX_FIELD_INDEX + 2;

/// Go `grownCap(old, need) = max(need, min(2*old, maxStateCap))` (saturating on overflow).
pub fn grown_cap(old: usize, need: usize) -> usize {
    need.max(old.saturating_mul(2).min(MAX_STATE_CAP))
}

/// Convert a signed path index to a bounded `usize`, rejecting negatives and
/// indices beyond `MAX_FIELD_INDEX` (so no caller can trigger huge allocations).
fn slot_index(zi: i32) -> Option<usize> {
    usize::try_from(zi).ok().filter(|&z| z <= MAX_FIELD_INDEX)
}

impl FieldState {
    pub fn new() -> Self {
        Self { state: Vec::new() }
    }

    pub fn with_capacity(cap: usize) -> Self {
        Self {
            state: Vec::with_capacity(cap.min(MAX_STATE_CAP)),
        }
    }

    pub fn validate_field_index(z: i64) -> bool {
        (0..=MAX_FIELD_INDEX as i64).contains(&z)
    }

    /// Go `get`: walk the path; returns a Slot reference (Empty if missing or invalid).
    pub fn get(&self, path: &[i32]) -> &Slot {
        let mut cur = self;
        for (i, &zi) in path.iter().enumerate() {
            let Some(z) = slot_index(zi) else {
                return &Slot::Empty;
            };
            let Some(slot) = cur.state.get(z) else {
                return &Slot::Empty;
            };
            if i == path.len() - 1 {
                return slot;
            }
            match slot {
                Slot::Nested(n) => cur = n,
                _ => return &Slot::Empty,
            }
        }
        &Slot::Empty
    }

    /// Get a scalar value at path, if any.
    pub fn get_value(&self, path: &[i32]) -> Option<&Value> {
        match self.get(path) {
            Slot::Value(v) => Some(v),
            _ => None,
        }
    }

    /// Get a nested state's length at path (Go `nvec` returns len(fieldState.state)).
    pub fn nested_len(&self, path: &[i32]) -> Option<usize> {
        match self.get(path) {
            Slot::Nested(fs) => Some(fs.state.len()),
            _ => None,
        }
    }

    /// Go `set`: sets `v` at `path`.
    /// Returns (allocated slots, freed slots). Never replaces a nested field state.
    /// Invalid (negative or oversized) indices are a no-op returning `(0, 0)` deltas.
    pub fn set(&mut self, path: &[i32], v: Value) -> (usize, usize) {
        let mut allocated = 0usize;
        let mut freed = 0usize;
        let mut cur: &mut FieldState = self;
        for (i, &zi) in path.iter().enumerate() {
            let Some(z) = slot_index(zi) else {
                return (allocated, freed);
            };
            let Some(need_len) = z.checked_add(1) else {
                return (allocated, freed);
            };
            if cur.state.len() < need_len {
                let Some(cap_need) = z.checked_add(2) else {
                    return (allocated, freed);
                };
                if cap_need > cur.state.capacity() {
                    let new_cap = grown_cap(cur.state.capacity(), cap_need).min(MAX_STATE_CAP);
                    let old_cap = cur.state.capacity();
                    if new_cap > cur.state.len() {
                        cur.state.reserve(new_cap - cur.state.len());
                    }
                    allocated += cur.state.capacity().saturating_sub(old_cap);
                    freed += old_cap;
                }
                if need_len > cur.state.capacity() {
                    // Never allocate unbounded capacity outside our cap policy.
                    cur.state.reserve(need_len - cur.state.len());
                }
                cur.state.resize(need_len, Slot::Empty);
            }
            let is_last = i == path.len() - 1;
            if is_last {
                if let Some(slot) = cur.state.get_mut(z) {
                    if !matches!(slot, Slot::Nested(_)) {
                        *slot = Slot::Value(v);
                    }
                }
                return (allocated, freed);
            }
            let need_nested = !matches!(cur.state.get(z), Some(Slot::Nested(_)));
            if need_nested {
                if let Some(slot) = cur.state.get_mut(z) {
                    *slot = Slot::Nested(FieldState::new());
                    allocated += 16; // newFieldStateSlots
                } else {
                    return (allocated, freed);
                }
            }
            cur = match cur.state.get_mut(z) {
                Some(Slot::Nested(n)) => n,
                _ => return (allocated, freed),
            };
        }
        (allocated, freed)
    }

    /// Go `readFields`'s variable-collection resize: ensure `state[path]` is a
    /// nested FieldState whose `state.len() == new_len`.
    /// `new_len` is bounded by MAX_FIELD_INDEX; larger values are ignored safely.
    pub fn ensure_collection(&mut self, path: &[i32], new_len: usize) {
        if new_len > MAX_FIELD_INDEX {
            return;
        }
        let cur = match self.get(path) {
            Slot::Nested(fs) => Some(fs.state.len()),
            _ => None,
        };
        match cur {
            None => {
                // First update: allocate with initial cap max(newLen, 8).
                let mut fs = FieldState::with_capacity(new_len.clamp(8, MAX_STATE_CAP));
                fs.state.resize(new_len, Slot::Empty);
                // Store the nested state at the path (must replace empty/scalar slot).
                self.set_nested_at(path, fs);
            }
            Some(cur_len) => {
                let Some(fs) = self.get_mut_nested(path) else {
                    return;
                };
                if new_len < cur_len {
                    fs.state.truncate(new_len);
                } else if new_len > cur_len {
                    if new_len <= fs.state.capacity() {
                        fs.state.resize(new_len, Slot::Empty);
                    } else {
                        let new_cap = grown_cap(fs.state.capacity(), new_len).min(MAX_STATE_CAP);
                        let mut new_state =
                            Vec::with_capacity(new_cap.max(new_len).min(MAX_STATE_CAP));
                        new_state.append(&mut fs.state);
                        new_state.resize(new_len, Slot::Empty);
                        fs.state = new_state;
                    }
                }
            }
        }
    }

    /// Store a Nested field state exactly at `path` (replaces regardless).
    pub fn set_nested_at(&mut self, path: &[i32], nested: FieldState) {
        let mut cur: &mut FieldState = self;
        for (i, &zi) in path.iter().enumerate() {
            let Some(z) = slot_index(zi) else {
                return;
            };
            let Some(need_len) = z.checked_add(1) else {
                return;
            };
            if cur.state.len() < need_len {
                cur.state.resize(need_len, Slot::Empty);
            }
            if i == path.len() - 1 {
                if let Some(slot) = cur.state.get_mut(z) {
                    *slot = Slot::Nested(nested);
                }
                return;
            }
            if !matches!(cur.state.get(z), Some(Slot::Nested(_))) {
                if let Some(slot) = cur.state.get_mut(z) {
                    *slot = Slot::Nested(FieldState::new());
                } else {
                    return;
                }
            }
            cur = match cur.state.get_mut(z) {
                Some(Slot::Nested(n)) => n,
                _ => return,
            };
        }
    }

    pub fn get_mut_nested(&mut self, path: &[i32]) -> Option<&mut FieldState> {
        let mut cur = self;
        for (i, &zi) in path.iter().enumerate() {
            let z = slot_index(zi)?;
            let is_last = i == path.len() - 1;
            let slot = cur.state.get_mut(z)?;
            if is_last {
                return match slot {
                    Slot::Nested(n) => Some(n),
                    _ => None,
                };
            }
            cur = match slot {
                Slot::Nested(n) => n,
                _ => return None,
            };
        }
        None
    }

    /// Count cap of this state plus nested (Go `slots()`).
    pub fn slots(&self) -> usize {
        let mut n = self.state.capacity();
        for s in &self.state {
            if let Slot::Nested(nested) = s {
                n = n.saturating_add(nested.slots());
            }
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negative_and_oversized_indices_never_panic_or_allocate() {
        let mut fs = FieldState::new();
        let bad_paths: Vec<Vec<i32>> = vec![
            vec![-1],
            vec![i32::MIN],
            vec![0, -1],
            vec![0, -1, 3],
            vec![i32::MAX],
            vec![MAX_FIELD_INDEX as i32 + 1],
        ];
        for p in bad_paths.iter().filter(|p| p.len() == 1) {
            assert_eq!(fs.set(p, Value::I32(7)), (0, 0));
        }
        for p in &bad_paths {
            assert!(matches!(fs.get(p), Slot::Empty));
            // Multi-segment bad paths may allocate valid ancestors before the bad
            // component, but must never panic or write at the invalid target.
            fs.set(p, Value::I32(7));
            fs.set_nested_at(p, FieldState::new());
            fs.ensure_collection(p, 4);
            assert!(matches!(fs.get(p), Slot::Empty));
            assert!(fs.get_mut_nested(p).is_none());
        }

        // Empty path never panics.
        assert!(matches!(fs.get(&[]), Slot::Empty));
        assert_eq!(fs.set(&[], Value::Bool(true)), (0, 0));

        // Valid indices still work.
        fs.set(&[0, 2], Value::I32(42));
        assert!(matches!(fs.get_value(&[0, 2]), Some(Value::I32(42))));
        fs.ensure_collection(&[0, 2], 100);
        assert_eq!(fs.nested_len(&[0, 2]), Some(100));
        assert!(fs.slots() < 10 * MAX_STATE_CAP);

        assert_eq!(grown_cap(usize::MAX, 8), MAX_STATE_CAP);
    }
}
