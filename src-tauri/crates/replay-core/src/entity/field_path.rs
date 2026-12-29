//! FieldPath decode: the 40-op table and `read_field_paths`, ported from Go
//! `field_path.go`.

use super::huffman::{FieldPathHuffman, FPHUFF_BITS, FPHUFF_LEAF_MARKER};
use crate::wire::bits::Reader;

/// Go's fieldPath: path [7]int with -1 at [0] on reset, `last` counts the current depth.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldPath {
    pub path: [i32; 7],
    pub last: usize,
    pub done: bool,
}

pub const FP_RESET: [i32; 7] = [-1, 0, 0, 0, 0, 0, 0];

impl Default for FieldPath {
    fn default() -> Self {
        Self {
            path: FP_RESET,
            last: 0,
            done: false,
        }
    }
}

impl FieldPath {
    pub fn reset(&mut self) {
        self.path = FP_RESET;
        self.last = 0;
        self.done = false;
    }

    pub fn active(&self) -> &[i32] {
        let last = self.last.min(self.path.len() - 1);
        &self.path[..=last]
    }

    fn pop(&mut self, n: usize) {
        self.last = self.last.min(self.path.len() - 1);
        for _ in 0..n {
            if self.last == 0 {
                break;
            }
            if let Some(slot) = self.path.get_mut(self.last) {
                *slot = 0;
            }
            self.last -= 1;
        }
    }
}

fn bad(msg: &'static str) -> crate::wire::WireError {
    crate::wire::WireError::BadInput(msg)
}

/// Validate `last` and return it as an in-bounds index into `path`.
fn last_idx(fp: &FieldPath) -> Result<usize, crate::wire::WireError> {
    if fp.last < fp.path.len() {
        Ok(fp.last)
    } else {
        Err(bad("field path depth out of bounds"))
    }
}

/// Increment `last` by one level after checking it stays inside the 7-slot array.
fn push_depth(fp: &mut FieldPath) -> Result<usize, crate::wire::WireError> {
    let cur = last_idx(fp)?;
    let next = cur
        .checked_add(1)
        .ok_or_else(|| bad("field path depth overflow"))?;
    if next >= fp.path.len() {
        return Err(bad("field path exceeds maximum depth"));
    }
    fp.last = next;
    Ok(next)
}

fn add_at(fp: &mut FieldPath, idx: usize, delta: i64) -> Result<(), crate::wire::WireError> {
    let slot = fp
        .path
        .get_mut(idx)
        .ok_or_else(|| bad("field path index out of bounds"))?;
    let v = (*slot as i64)
        .checked_add(delta)
        .and_then(|x| i32::try_from(x).ok())
        .ok_or_else(|| bad("field path index value overflow"))?;
    *slot = v;
    Ok(())
}

fn set_at(fp: &mut FieldPath, idx: usize, val: i64) -> Result<(), crate::wire::WireError> {
    let v = i32::try_from(val).map_err(|_| bad("field path index value overflow"))?;
    let slot = fp
        .path
        .get_mut(idx)
        .ok_or_else(|| bad("field path index out of bounds"))?;
    *slot = v;
    Ok(())
}

fn add_cur(fp: &mut FieldPath, delta: i64) -> Result<(), crate::wire::WireError> {
    let idx = last_idx(fp)?;
    add_at(fp, idx, delta)
}

fn set_cur(fp: &mut FieldPath, val: i64) -> Result<(), crate::wire::WireError> {
    let idx = last_idx(fp)?;
    set_at(fp, idx, val)
}

/// Weights in the exact order of Go `fieldPathTable`.
pub const FIELD_PATH_WEIGHTS: [i32; 40] = [
    36271, 10334, 1375, 646, 4128, 35, 3, 521, 2942, 560, 471, 10530, 251, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 310, 2, 0, 1837, 149, 300, 634, 0, 0, 1, 76, 271, 99, 25474,
];

/// Apply the op at index `op` to `fp`. Returns a possible read error from the
/// bit reader. All path writes and depth changes are bounds-checked so malformed
/// op sequences return `Err` rather than panicking.
fn apply(op: usize, r: &mut Reader, fp: &mut FieldPath) -> Result<(), crate::wire::WireError> {
    use crate::wire::WireError;
    last_idx(fp)?;
    match op {
        0 => add_cur(fp, 1)?,
        1 => add_cur(fp, 2)?,
        2 => add_cur(fp, 3)?,
        3 => add_cur(fp, 4)?,
        4 => {
            let d = r.read_ubit_var_fp()? as i64 + 5;
            add_cur(fp, d)?;
        }
        5 => {
            push_depth(fp)?;
            set_cur(fp, 0)?;
        }
        6 => {
            let v = r.read_ubit_var_fp()? as i64;
            push_depth(fp)?;
            set_cur(fp, v)?;
        }
        7 => {
            add_cur(fp, 1)?;
            push_depth(fp)?;
            set_cur(fp, 0)?;
        }
        8 => {
            let v = r.read_ubit_var_fp()? as i64;
            add_cur(fp, 1)?;
            push_depth(fp)?;
            set_cur(fp, v)?;
        }
        9 => {
            let d = r.read_ubit_var_fp()? as i64;
            add_cur(fp, d)?;
            push_depth(fp)?;
            set_cur(fp, 0)?;
        }
        10 => {
            let d = r.read_ubit_var_fp()? as i64 + 2;
            let child = r.read_ubit_var_fp()? as i64 + 1;
            add_cur(fp, d)?;
            push_depth(fp)?;
            set_cur(fp, child)?;
        }
        11 => {
            let d = r.read_bits(3)? as i64 + 2;
            let child = r.read_bits(3)? as i64 + 1;
            add_cur(fp, d)?;
            push_depth(fp)?;
            set_cur(fp, child)?;
        }
        12 => {
            let d = r.read_bits(4)? as i64 + 2;
            let child = r.read_bits(4)? as i64 + 1;
            add_cur(fp, d)?;
            push_depth(fp)?;
            set_cur(fp, child)?;
        }
        13 => {
            let v1 = r.read_ubit_var_fp()? as i64;
            let v2 = r.read_ubit_var_fp()? as i64;
            push_depth(fp)?;
            add_cur(fp, v1)?;
            push_depth(fp)?;
            add_cur(fp, v2)?;
        }
        14 => {
            let v1 = r.read_bits(5)? as i64;
            let v2 = r.read_bits(5)? as i64;
            push_depth(fp)?;
            set_cur(fp, v1)?;
            push_depth(fp)?;
            set_cur(fp, v2)?;
        }
        15 => {
            let v1 = r.read_ubit_var_fp()? as i64;
            let v2 = r.read_ubit_var_fp()? as i64;
            let v3 = r.read_ubit_var_fp()? as i64;
            push_depth(fp)?;
            add_cur(fp, v1)?;
            push_depth(fp)?;
            add_cur(fp, v2)?;
            push_depth(fp)?;
            add_cur(fp, v3)?;
        }
        16 => {
            let v1 = r.read_bits(5)? as i64;
            let v2 = r.read_bits(5)? as i64;
            let v3 = r.read_bits(5)? as i64;
            push_depth(fp)?;
            set_cur(fp, v1)?;
            push_depth(fp)?;
            set_cur(fp, v2)?;
            push_depth(fp)?;
            set_cur(fp, v3)?;
        }
        17 => {
            let v1 = r.read_ubit_var_fp()? as i64;
            let v2 = r.read_ubit_var_fp()? as i64;
            add_cur(fp, 1)?;
            push_depth(fp)?;
            add_cur(fp, v1)?;
            push_depth(fp)?;
            add_cur(fp, v2)?;
        }
        18 => {
            let v1 = r.read_bits(5)? as i64;
            let v2 = r.read_bits(5)? as i64;
            add_cur(fp, 1)?;
            push_depth(fp)?;
            add_cur(fp, v1)?;
            push_depth(fp)?;
            add_cur(fp, v2)?;
        }
        19 => {
            let v1 = r.read_ubit_var_fp()? as i64;
            let v2 = r.read_ubit_var_fp()? as i64;
            let v3 = r.read_ubit_var_fp()? as i64;
            add_cur(fp, 1)?;
            push_depth(fp)?;
            add_cur(fp, v1)?;
            push_depth(fp)?;
            add_cur(fp, v2)?;
            push_depth(fp)?;
            add_cur(fp, v3)?;
        }
        20 => {
            let v1 = r.read_bits(5)? as i64;
            let v2 = r.read_bits(5)? as i64;
            let v3 = r.read_bits(5)? as i64;
            add_cur(fp, 1)?;
            push_depth(fp)?;
            add_cur(fp, v1)?;
            push_depth(fp)?;
            add_cur(fp, v2)?;
            push_depth(fp)?;
            add_cur(fp, v3)?;
        }
        21 => {
            let d0 = r.read_ubit_var()? as i64 + 2;
            let d1 = r.read_ubit_var_fp()? as i64;
            let d2 = r.read_ubit_var_fp()? as i64;
            add_cur(fp, d0)?;
            push_depth(fp)?;
            add_cur(fp, d1)?;
            push_depth(fp)?;
            add_cur(fp, d2)?;
        }
        22 => {
            let d0 = r.read_ubit_var()? as i64 + 2;
            let d1 = r.read_bits(5)? as i64;
            let d2 = r.read_bits(5)? as i64;
            add_cur(fp, d0)?;
            push_depth(fp)?;
            add_cur(fp, d1)?;
            push_depth(fp)?;
            add_cur(fp, d2)?;
        }
        23 => {
            let d0 = r.read_ubit_var()? as i64 + 2;
            let d1 = r.read_ubit_var_fp()? as i64;
            let d2 = r.read_ubit_var_fp()? as i64;
            let d3 = r.read_ubit_var_fp()? as i64;
            add_cur(fp, d0)?;
            push_depth(fp)?;
            add_cur(fp, d1)?;
            push_depth(fp)?;
            add_cur(fp, d2)?;
            push_depth(fp)?;
            add_cur(fp, d3)?;
        }
        24 => {
            let d0 = r.read_ubit_var()? as i64 + 2;
            let d1 = r.read_bits(5)? as i64;
            let d2 = r.read_bits(5)? as i64;
            let d3 = r.read_bits(5)? as i64;
            add_cur(fp, d0)?;
            push_depth(fp)?;
            add_cur(fp, d1)?;
            push_depth(fp)?;
            add_cur(fp, d2)?;
            push_depth(fp)?;
            add_cur(fp, d3)?;
        }
        25 => {
            let n = r.read_ubit_var()?;
            let d = r.read_ubit_var()? as i64;
            add_cur(fp, d)?;
            // `push_depth` errors once depth exceeds 6, bounding this loop to <= 6 iterations.
            for _ in 0..n {
                push_depth(fp)?;
                let v = r.read_ubit_var_fp()? as i64;
                add_cur(fp, v)?;
            }
        }
        26 => {
            let depth = last_idx(fp)?;
            for i in 0..=depth {
                if r.read_boolean()? {
                    let dv = r.read_var_int32()? as i64 + 1;
                    add_at(fp, i, dv)?;
                }
            }
            let count = r.read_ubit_var()?;
            for _ in 0..count {
                push_depth(fp)?;
                let v = r.read_ubit_var_fp()? as i64;
                set_cur(fp, v)?;
            }
        }
        27 => {
            fp.pop(1);
            add_cur(fp, 1)?;
        }
        28 => {
            fp.pop(1);
            let d = r.read_ubit_var_fp()? as i64 + 1;
            add_cur(fp, d)?;
        }
        29 => {
            fp.pop(fp.last);
            add_at(fp, 0, 1)?;
        }
        30 => {
            fp.pop(fp.last);
            let d = r.read_ubit_var_fp()? as i64 + 1;
            add_at(fp, 0, d)?;
        }
        31 => {
            fp.pop(fp.last);
            let d = r.read_bits(3)? as i64 + 1;
            add_at(fp, 0, d)?;
        }
        32 => {
            fp.pop(fp.last);
            let d = r.read_bits(6)? as i64 + 1;
            add_at(fp, 0, d)?;
        }
        33 => {
            let n = r.read_ubit_var_fp()? as usize;
            fp.pop(n);
            add_cur(fp, 1)?;
        }
        34 => {
            let n = r.read_ubit_var_fp()? as usize;
            fp.pop(n);
            let d = r.read_var_int32()? as i64;
            add_cur(fp, d)?;
        }
        35 => {
            let n = r.read_ubit_var_fp()? as usize;
            fp.pop(n);
            let depth = last_idx(fp)?;
            for i in 0..=depth {
                if r.read_boolean()? {
                    let dv = r.read_var_int32()? as i64;
                    add_at(fp, i, dv)?;
                }
            }
        }
        36 => {
            let depth = last_idx(fp)?;
            for i in 0..=depth {
                if r.read_boolean()? {
                    let dv = r.read_var_int32()? as i64;
                    add_at(fp, i, dv)?;
                }
            }
        }
        37 => {
            // Parent of current slot: requires last >= 1 and last - 1 < 7.
            let parent = last_idx(fp)?
                .checked_sub(1)
                .ok_or_else(|| bad("field path op 37 at root depth"))?;
            add_at(fp, parent, 1)?;
        }
        38 => {
            let depth = last_idx(fp)?;
            for i in 0..=depth {
                if r.read_boolean()? {
                    let dv = r.read_bits(4)? as i64 - 7;
                    add_at(fp, i, dv)?;
                }
            }
        }
        39 => fp.done = true,
        _ => return Err(WireError::BadInput("unknown field path op")),
    }
    Ok(())
}

/// Global huffman table (lazily built once).
pub fn field_path_huffman() -> &'static FieldPathHuffman {
    static TAB: std::sync::OnceLock<FieldPathHuffman> = std::sync::OnceLock::new();
    TAB.get_or_init(|| FieldPathHuffman::build(&FIELD_PATH_WEIGHTS))
}

/// Go `readFieldPaths`: decode paths from the stream; returns the paths read.
pub fn read_field_paths(
    r: &mut Reader,
    out: &mut Vec<FieldPath>,
) -> Result<usize, crate::wire::WireError> {
    use crate::wire::WireError;
    let h = field_path_huffman();
    let mut fp = FieldPath::default();
    let mut i = 0usize;

    while !fp.done {
        let peek = r.peek_bits(FPHUFF_BITS) as usize;
        let lut = *h
            .lut
            .get(peek)
            .ok_or(WireError::BadInput("field path LUT index out of bounds"))?;
        if lut.consumed == 0 {
            return Err(WireError::BadInput("field path LUT entry consumed 0 bits"));
        }
        let mut node = lut.node;
        r.skip_bits(lut.consumed)?;

        let mut op: i16 = -1;
        while op < 0 {
            if node < 0 {
                op = !node; // leaf resolved by the LUT
                break;
            }
            let node_u = usize::try_from(node)
                .map_err(|_| WireError::BadInput("invalid huffman node index"))?;
            let hn = *h
                .nodes
                .get(node_u)
                .ok_or(WireError::BadInput("huffman node out of bounds"))?;
            let next = if r.read_boolean()? { hn.right } else { hn.left };
            if next < 0 {
                return Err(WireError::BadInput("invalid huffman child index"));
            }
            let next_u = usize::try_from(next)
                .map_err(|_| WireError::BadInput("invalid huffman child index"))?;
            let hn_next = *h
                .nodes
                .get(next_u)
                .ok_or(WireError::BadInput("huffman child out of bounds"))?;
            if hn_next.left < 0 {
                op = hn_next.value;
                break;
            }
            node = next;
        }

        let op_usize =
            usize::try_from(op).map_err(|_| WireError::BadInput("invalid field path op"))?;
        apply(op_usize, r, &mut fp)?;

        if !fp.done {
            if out.len() <= i {
                out.push(fp.clone());
            } else if let Some(dst) = out.get_mut(i) {
                dst.last = fp.last;
                dst.done = fp.done;
                dst.path = fp.path;
            }
            i = i
                .checked_add(1)
                .ok_or(WireError::BadInput("field path count overflow"))?;
        }
    }

    let _ = FPHUFF_LEAF_MARKER; // documented constant
    Ok(i)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::bits::Writer;
    use crate::wire::WireError;

    #[test]
    fn op37_and_depth_overflow_return_err_not_panic() {
        let mut buf = Reader::new(&[0u8; 64]);
        let mut fp = FieldPath::default();
        // Op 37 at last == 0 must fail (last - 1 would underflow).
        assert!(apply(37, &mut buf, &mut fp).is_err());
        assert_eq!(fp.last, 0);

        // Six depth pushes reach last == 6 (valid); the 7th must fail.
        for _ in 0..6 {
            apply(5, &mut buf, &mut fp).expect("push up to depth 6");
        }
        assert_eq!(fp.last, 6);
        assert_eq!(fp.active().len(), 7);
        for op in [5usize, 6, 7, 9, 10, 13, 15, 17, 21] {
            assert!(
                apply(op, &mut buf, &mut fp).is_err(),
                "op {op} at max depth"
            );
        }

        // Corrupted `last` out of range is rejected everywhere.
        fp.last = 7;
        assert!(apply(0, &mut buf, &mut fp).is_err());
        assert_eq!(fp.active().len(), 7); // clamped, no panic
        fp.last = usize::MAX;
        assert!(apply(1, &mut buf, &mut fp).is_err());
    }

    #[test]
    fn op25_and_op26_huge_counts_stop_at_depth_limit() {
        // Encode ubit_var for a huge value (48-prefix + 28 bits = 0xFFFFFFF -> large u32).
        let mut w = Writer::new();
        w.put(0x30, 6); // ubit_var prefix 48
        w.put(0x0FFFFFFF, 28); // 2^32 - 1 low 28 bits -> huge count
        w.put(1, 6); // op 25 second arg ubit_var ~ 1
        let mut bytes = w.out.clone();
        // Pad with zero bytes so child-index reads succeed and the depth guard itself fires.
        bytes.resize(64, 0);
        let mut r = Reader::new(&bytes);
        let mut fp = FieldPath::default();
        let err = apply(25, &mut r, &mut fp).unwrap_err();
        assert!(matches!(err, WireError::BadInput(_)));
        assert!(fp.last < 7);

        // op 26: depth 0 -> 1 boolean bit, then count via ubit_var with 48-prefix.
        let mut w2 = Writer::new();
        w2.put(0, 1);
        w2.put(0x30, 6);
        w2.put(0x0FFFFFFF, 28);
        let bytes2 = w2.out.clone();
        let mut r2 = Reader::new(&bytes2);
        assert!(apply(26, &mut r2, &mut fp2_default()).is_err());
    }

    fn fp2_default() -> FieldPath {
        FieldPath::default()
    }

    #[test]
    fn value_overflow_and_extreme_int32_deltas_do_not_wrap() {
        let mut w = Writer::new();
        // op 34: pop(ubit_var_fp=0), then var_int32 with huge negative/positive value
        write_fp_uvar(&mut w, 0);
        // zigzag varint for i32::MIN -> 0xFFFFFFFF (5 bytes)
        for b in [0xFF, 0xFF, 0xFF, 0xFF, 0x0F] {
            w.put(b as u64, 8);
        }
        let bytes = w.out.clone();
        let mut r = Reader::new(&bytes);
        let mut fp = FieldPath {
            path: [i32::MIN, 0, 0, 0, 0, 0, 0],
            last: 0,
            done: false,
        };
        assert!(apply(34, &mut r, &mut fp).is_err());
    }

    fn write_fp_uvar(w: &mut Writer, x: u64) {
        if x < 4 {
            w.put(1, 1);
            w.put(x, 2);
        } else {
            w.put(0, 1);
            w.put(0, 1);
            w.put(1, 1);
            w.put(x, 10);
        }
    }

    #[test]
    fn fuzz_read_field_paths_random_and_mutated_streams_never_panic() {
        // Deterministic xorshift PRNG; exercise random bitstreams and biased op streams.
        let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for _ in 0..500 {
            let len = (next() % 64) as usize;
            let data: Vec<u8> = (0..len).map(|_| (next() & 0xFF) as u8).collect();
            let mut r = Reader::new(&data);
            let mut out = Vec::new();
            let _ = read_field_paths(&mut r, &mut out);
            for p in &out {
                assert!(p.last < 7);
                assert!(!p.active().is_empty());
            }
        }
    }
}
