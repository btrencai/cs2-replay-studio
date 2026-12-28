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
        &self.path[..=self.last]
    }

    fn pop(&mut self, n: usize) {
        for _ in 0..n {
            if self.last == 0 {
                break;
            }
            self.path[self.last] = 0;
            self.last -= 1;
        }
    }
}

/// Weights in the exact order of Go `fieldPathTable`.
pub const FIELD_PATH_WEIGHTS: [i32; 40] = [
    36271, 10334, 1375, 646, 4128, 35, 3, 521, 2942, 560, 471, 10530, 251, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 310, 2, 0, 1837, 149, 300, 634, 0, 0, 1, 76, 271, 99, 25474,
];

/// Apply the op at index `op` to `fp`. Returns a possible read error from the
/// bit reader. `read_ubit_var_fp` is Go's `readUBitVarFieldPath`.
fn apply(op: usize, r: &mut Reader, fp: &mut FieldPath) -> Result<(), crate::wire::WireError> {
    use crate::wire::WireError;
    match op {
        0 => fp.path[fp.last] += 1,
        1 => fp.path[fp.last] += 2,
        2 => fp.path[fp.last] += 3,
        3 => fp.path[fp.last] += 4,
        4 => fp.path[fp.last] += r.read_ubit_var_fp()? as i32 + 5,
        5 => {
            fp.last += 1;
            fp.path[fp.last] = 0;
        }
        6 => {
            fp.last += 1;
            fp.path[fp.last] = r.read_ubit_var_fp()? as i32;
        }
        7 => {
            fp.path[fp.last] += 1;
            fp.last += 1;
            fp.path[fp.last] = 0;
        }
        8 => {
            fp.path[fp.last] += 1;
            fp.last += 1;
            fp.path[fp.last] = r.read_ubit_var_fp()? as i32;
        }
        9 => {
            fp.path[fp.last] += r.read_ubit_var_fp()? as i32;
            fp.last += 1;
            fp.path[fp.last] = 0;
        }
        10 => {
            fp.path[fp.last] += r.read_ubit_var_fp()? as i32 + 2;
            fp.last += 1;
            fp.path[fp.last] = r.read_ubit_var_fp()? as i32 + 1;
        }
        11 => {
            fp.path[fp.last] += r.read_bits(3)? as i32 + 2;
            fp.last += 1;
            fp.path[fp.last] = r.read_bits(3)? as i32 + 1;
        }
        12 => {
            fp.path[fp.last] += r.read_bits(4)? as i32 + 2;
            fp.last += 1;
            fp.path[fp.last] = r.read_bits(4)? as i32 + 1;
        }
        13 => {
            fp.last += 1;
            fp.path[fp.last] += r.read_ubit_var_fp()? as i32;
            fp.last += 1;
            fp.path[fp.last] += r.read_ubit_var_fp()? as i32;
        }
        14 => {
            fp.last += 1;
            fp.path[fp.last] = r.read_bits(5)? as i32;
            fp.last += 1;
            fp.path[fp.last] = r.read_bits(5)? as i32;
        }
        15 => {
            fp.last += 1;
            fp.path[fp.last] += r.read_ubit_var_fp()? as i32;
            fp.last += 1;
            fp.path[fp.last] += r.read_ubit_var_fp()? as i32;
            fp.last += 1;
            fp.path[fp.last] += r.read_ubit_var_fp()? as i32;
        }
        16 => {
            fp.last += 1;
            fp.path[fp.last] = r.read_bits(5)? as i32;
            fp.last += 1;
            fp.path[fp.last] = r.read_bits(5)? as i32;
            fp.last += 1;
            fp.path[fp.last] = r.read_bits(5)? as i32;
        }
        17 => {
            fp.path[fp.last] += 1;
            fp.last += 1;
            fp.path[fp.last] += r.read_ubit_var_fp()? as i32;
            fp.last += 1;
            fp.path[fp.last] += r.read_ubit_var_fp()? as i32;
        }
        18 => {
            fp.path[fp.last] += 1;
            fp.last += 1;
            fp.path[fp.last] += r.read_bits(5)? as i32;
            fp.last += 1;
            fp.path[fp.last] += r.read_bits(5)? as i32;
        }
        19 => {
            fp.path[fp.last] += 1;
            fp.last += 1;
            fp.path[fp.last] += r.read_ubit_var_fp()? as i32;
            fp.last += 1;
            fp.path[fp.last] += r.read_ubit_var_fp()? as i32;
            fp.last += 1;
            fp.path[fp.last] += r.read_ubit_var_fp()? as i32;
        }
        20 => {
            fp.path[fp.last] += 1;
            fp.last += 1;
            fp.path[fp.last] += r.read_bits(5)? as i32;
            fp.last += 1;
            fp.path[fp.last] += r.read_bits(5)? as i32;
            fp.last += 1;
            fp.path[fp.last] += r.read_bits(5)? as i32;
        }
        21 => {
            fp.path[fp.last] += r.read_ubit_var()? as i32 + 2;
            fp.last += 1;
            fp.path[fp.last] += r.read_ubit_var_fp()? as i32;
            fp.last += 1;
            fp.path[fp.last] += r.read_ubit_var_fp()? as i32;
        }
        22 => {
            fp.path[fp.last] += r.read_ubit_var()? as i32 + 2;
            fp.last += 1;
            fp.path[fp.last] += r.read_bits(5)? as i32;
            fp.last += 1;
            fp.path[fp.last] += r.read_bits(5)? as i32;
        }
        23 => {
            fp.path[fp.last] += r.read_ubit_var()? as i32 + 2;
            fp.last += 1;
            fp.path[fp.last] += r.read_ubit_var_fp()? as i32;
            fp.last += 1;
            fp.path[fp.last] += r.read_ubit_var_fp()? as i32;
            fp.last += 1;
            fp.path[fp.last] += r.read_ubit_var_fp()? as i32;
        }
        24 => {
            fp.path[fp.last] += r.read_ubit_var()? as i32 + 2;
            fp.last += 1;
            fp.path[fp.last] += r.read_bits(5)? as i32;
            fp.last += 1;
            fp.path[fp.last] += r.read_bits(5)? as i32;
            fp.last += 1;
            fp.path[fp.last] += r.read_bits(5)? as i32;
        }
        25 => {
            let n = r.read_ubit_var()? as i32;
            fp.path[fp.last] += r.read_ubit_var()? as i32;
            for _ in 0..n {
                fp.last += 1;
                fp.path[fp.last] += r.read_ubit_var_fp()? as i32;
            }
        }
        26 => {
            for i in 0..=fp.last {
                if r.read_boolean()? {
                    fp.path[i] += r.read_var_int32()? + 1;
                }
            }
            let count = r.read_ubit_var()? as i32;
            for _ in 0..count {
                fp.last += 1;
                fp.path[fp.last] = r.read_ubit_var_fp()? as i32;
            }
        }
        27 => {
            fp.pop(1);
            fp.path[fp.last] += 1;
        }
        28 => {
            fp.pop(1);
            fp.path[fp.last] += r.read_ubit_var_fp()? as i32 + 1;
        }
        29 => {
            fp.pop(fp.last);
            fp.path[0] += 1;
        }
        30 => {
            fp.pop(fp.last);
            fp.path[0] += r.read_ubit_var_fp()? as i32 + 1;
        }
        31 => {
            fp.pop(fp.last);
            fp.path[0] += r.read_bits(3)? as i32 + 1;
        }
        32 => {
            fp.pop(fp.last);
            fp.path[0] += r.read_bits(6)? as i32 + 1;
        }
        33 => {
            fp.pop(r.read_ubit_var_fp()? as usize);
            fp.path[fp.last] += 1;
        }
        34 => {
            fp.pop(r.read_ubit_var_fp()? as usize);
            fp.path[fp.last] += r.read_var_int32()?;
        }
        35 => {
            fp.pop(r.read_ubit_var_fp()? as usize);
            for i in 0..=fp.last {
                if r.read_boolean()? {
                    fp.path[i] += r.read_var_int32()?;
                }
            }
        }
        36 => {
            for i in 0..=fp.last {
                if r.read_boolean()? {
                    fp.path[i] += r.read_var_int32()?;
                }
            }
        }
        37 => {
            fp.path[fp.last - 1] += 1;
        }
        38 => {
            for i in 0..=fp.last {
                if r.read_boolean()? {
                    fp.path[i] += r.read_bits(4)? as i32 - 7;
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
    let h = field_path_huffman();
    let mut fp = FieldPath::default();
    let mut i = 0usize;

    while !fp.done {
        let peek = r.peek_bits(FPHUFF_BITS) as usize;
        let lut = h.lut[peek];
        let mut node = lut.node;
        r.skip_bits(lut.consumed)?;

        let mut op: i16 = -1;
        while op < 0 {
            if node < 0 {
                op = !node; // leaf resolved by the LUT
                break;
            }
            let next = if r.read_boolean()? {
                h.nodes[node as usize].right
            } else {
                h.nodes[node as usize].left
            };
            if h.nodes[next as usize].left < 0 {
                op = h.nodes[next as usize].value;
                break;
            }
            node = next;
        }

        apply(op as usize, r, &mut fp)?;

        if !fp.done {
            if out.len() <= i {
                out.push(fp.clone());
            } else {
                out[i].last = fp.last;
                out[i].done = fp.done;
                out[i].path = fp.path;
            }
            i += 1;
        }
    }

    let _ = FPHUFF_LEAF_MARKER; // documented constant
    Ok(i)
}
