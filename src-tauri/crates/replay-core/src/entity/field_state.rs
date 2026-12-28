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

pub const MAX_FIELD_INDEX: usize = 1 << 16;
const MAX_STATE_CAP: usize = MAX_FIELD_INDEX + 2;

/// Go `grownCap(old, need) = max(need, min(2*old, maxStateCap))`.
pub fn grown_cap(old: usize, need: usize) -> usize {
    need.max((2 * old).min(MAX_STATE_CAP))
}

impl FieldState {
    pub fn new() -> Self {
        Self { state: Vec::new() }
    }

    pub fn with_capacity(cap: usize) -> Self {
        Self {
            state: Vec::with_capacity(cap),
        }
    }

    pub fn validate_field_index(z: i64) -> bool {
        (0..=MAX_FIELD_INDEX as i64).contains(&z)
    }

    /// Go `get`: walk the path; returns a Slot reference (Empty if missing).
    pub fn get(&self, path: &[i32]) -> &Slot {
        let mut cur = self;
        for (i, &z) in path.iter().enumerate() {
            let z = z as usize;
            if cur.state.len() < z + 1 {
                return &Slot::Empty;
            }
            if i == path.len() - 1 {
                return &cur.state[z];
            }
            match &cur.state[z] {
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
    pub fn set(&mut self, path: &[i32], v: Value) -> (usize, usize) {
        let mut allocated = 0usize;
        let mut freed = 0usize;
        let mut cur: &mut FieldState = self;
        for (i, &zi) in path.iter().enumerate() {
            let z = zi as usize;
            if cur.state.len() <= z {
                if z + 2 > cur.state.capacity() {
                    let new_cap = grown_cap(cur.state.capacity(), z + 2);
                    let old_cap = cur.state.capacity();
                    cur.state.reserve(new_cap - cur.state.len());
                    allocated += cur.state.capacity() - old_cap;
                    freed += old_cap;
                }
                cur.state.resize(z + 1, Slot::Empty);
            }
            if i == path.len() - 1 {
                if !matches!(cur.state[z], Slot::Nested(_)) {
                    cur.state[z] = Slot::Value(v);
                }
                return (allocated, freed);
            }
            if !matches!(cur.state[z], Slot::Nested(_)) {
                cur.state[z] = Slot::Nested(FieldState::new());
                allocated += 16; // newFieldStateSlots
            }
            cur = match &mut cur.state[z] {
                Slot::Nested(n) => n,
                _ => unreachable!(),
            };
        }
        (allocated, freed)
    }

    /// Go `readFields`'s variable-collection resize: ensure `state[path]` is a
    /// nested FieldState whose `state.len() == new_len`.
    /// `new_len` is bounded by MAX_FIELD_INDEX by the caller.
    pub fn ensure_collection(&mut self, path: &[i32], new_len: usize) {
        let cur = match self.get(path) {
            Slot::Nested(fs) => Some(fs.state.len()),
            _ => None,
        };
        match cur {
            None => {
                // First update: allocate with initial cap max(newLen, 8).
                let mut fs = FieldState::with_capacity(new_len.max(8));
                fs.state.resize(new_len, Slot::Empty);
                // Store the nested state at the path (must replace empty/scalar slot).
                self.set_nested_at(path, fs);
            }
            Some(cur_len) => {
                let fs = self.get_mut_nested(path).unwrap();
                if new_len < cur_len {
                    fs.state.truncate(new_len);
                } else if new_len > cur_len {
                    if new_len <= fs.state.capacity() {
                        fs.state.resize(new_len, Slot::Empty);
                    } else {
                        let new_cap = grown_cap(fs.state.capacity(), new_len);
                        let mut new_state = Vec::with_capacity(new_cap);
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
            let z = zi as usize;
            if cur.state.len() <= z {
                cur.state.resize(z + 1, Slot::Empty);
            }
            if i == path.len() - 1 {
                cur.state[z] = Slot::Nested(nested);
                return;
            }
            if !matches!(cur.state[z], Slot::Nested(_)) {
                cur.state[z] = Slot::Nested(FieldState::new());
            }
            cur = match &mut cur.state[z] {
                Slot::Nested(n) => n,
                _ => unreachable!(),
            };
        }
    }

    pub fn get_mut_nested(&mut self, path: &[i32]) -> Option<&mut FieldState> {
        let mut cur = self;
        for (i, &zi) in path.iter().enumerate() {
            let z = zi as usize;
            if cur.state.len() <= z {
                return None;
            }
            if i == path.len() - 1 {
                return match &mut cur.state[z] {
                    Slot::Nested(n) => Some(n),
                    _ => None,
                };
            }
            cur = match &mut cur.state[z] {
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
                n += nested.slots();
            }
        }
        n
    }
}
