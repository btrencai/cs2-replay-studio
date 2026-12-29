//! Field-path writer: Go `paths_write.go` — Huffman op codes and the `step`
//! path-delta encoder, plus the small helpers on `bitsOut`.

use crate::entity::field_path::field_path_huffman;
use crate::wire::bits::Writer;
use std::cmp::Ordering;

/// Huffman code per op (value, bit length), built once from the tree.
fn op_codes() -> &'static [(u64, u32); 40] {
    use std::sync::OnceLock;
    static CODES: OnceLock<[(u64, u32); 40]> = OnceLock::new();
    CODES.get_or_init(|| {
        let h = field_path_huffman();
        let mut hc = [(0u64, 0u32); 40];
        fn tree(
            nodes: &[crate::entity::huffman::HuffNode],
            i: usize,
            v: u64,
            b: u32,
            hc: &mut [(u64, u32); 40],
        ) {
            let n = nodes[i];
            if n.left < 0 {
                hc[n.value as usize] = (v, b);
                return;
            }
            tree(nodes, n.left as usize, v, b + 1, hc);
            tree(nodes, n.right as usize, v | (1 << b), b + 1, hc);
        }
        tree(&h.nodes, 0, 0, 0, &mut hc);
        hc
    })
}

/// Go `w.op(o)`: write the Huffman code for field path op `o`.
pub fn write_op(w: &mut Writer, o: usize) {
    let (v, b) = op_codes()[o];
    w.put(v, b);
}

/// Go `w.sint(x)` — zigzag-encoded varint.
pub fn write_sint(w: &mut Writer, x: i64) {
    let z = ((x << 1) ^ (x >> 63)) as u64;
    w.uvar(z);
}

/// Go `w.small(x)` — the "small" variable index encoding used by PushN.
pub fn write_small(w: &mut Writer, x: i64) {
    if x < 0 {
        return; // Go panics; callers ensure non-negative
    }
    if x < 16 {
        w.put(x as u64, 6);
    } else if x < 256 {
        w.put((x as u64 & 15) | 16, 6);
        w.put((x >> 4) as u64, 4);
    } else if x < 4096 {
        w.put((x as u64 & 15) | 32, 6);
        w.put((x >> 4) as u64, 8);
    } else {
        w.put((x as u64 & 15) | 48, 6);
        w.put((x >> 4) as u64, 28);
    }
}

/// Go `w.fpint(x)` — field-path encoded unsigned int (1-2-10-17-31 bits).
pub fn write_fpint(w: &mut Writer, x: i64) {
    if x < 0 {
        return;
    }
    for n in [2u32, 4, 10, 17] {
        if (x as u64) < (1u64 << n) {
            w.put(1, 1);
            w.put(x as u64, n);
            return;
        }
        w.put(0, 1);
    }
    w.put(x as u64, 31);
}

fn cmp_slice(a: &[i32], b: &[i32]) -> Ordering {
    a.cmp(b)
}

/// Go `w.step(a, b)` — write the delta between two field paths.
pub fn write_step(w: &mut Writer, a: &[i32], b: &[i32]) {
    let n = a.len();
    let m = b.len();
    if n == 0 || m == 0 {
        return;
    }
    let l = n.min(m) - 1;
    let d: i64 = b[l] as i64 - a[l] as i64;
    let same = a[..l] == b[..l];

    if same && m == n && d > 0 {
        if d <= 4 {
            write_op(w, (d - 1) as usize);
        } else {
            write_op(w, 4);
            write_fpint(w, d - 5);
        }
        return;
    }
    if same && m > n && d >= 0 {
        if m == n + 1 && d < 2 {
            let x = b[n] as i64;
            let mut k = 5 + 2 * d;
            if x > 0 {
                k += 1;
            }
            write_op(w, k as usize);
            if x > 0 {
                write_fpint(w, x);
            }
        } else if m == n + 1 && b[n] == 0 {
            write_op(w, 9);
            write_fpint(w, d);
        } else if m == n + 1 && (2..10).contains(&d) && b[n] > 0 && b[n] <= 8 {
            write_op(w, 11);
            w.put((d - 2) as u64, 3);
            w.put((b[n] - 1) as u64, 3);
        } else {
            write_op(w, 25);
            write_small(w, (m - n) as i64);
            write_small(w, d);
            for &x in &b[n..] {
                write_fpint(w, x as i64);
            }
        }
        return;
    }
    if same && m == 1 && m < n && d > 0 {
        if d == 1 {
            write_op(w, 29);
        } else if d <= 8 {
            write_op(w, 31);
            w.put((d - 1) as u64, 3);
        } else if d <= 64 {
            write_op(w, 32);
            w.put((d - 1) as u64, 6);
        } else {
            write_op(w, 30);
            write_fpint(w, d - 1);
        }
        return;
    }
    if same && m < n && d > 0 {
        if d == 1 {
            write_op(w, 33);
            write_fpint(w, (n - m) as i64);
        } else {
            write_op(w, 34);
            write_fpint(w, (n - m) as i64);
            write_sint(w, d);
        }
        return;
    }
    if m == n && m > 1 && a[..n - 2] == b[..n - 2] && b[n - 2] == a[n - 2] + 1 && d == 0 {
        write_op(w, 37);
        return;
    }
    // default: NonTopoComplex etc.
    let mut adj: i64 = 0;
    if m > n {
        write_op(w, 26);
        adj = 1;
    } else if m < n {
        write_op(w, 35);
        write_fpint(w, (n - m) as i64);
    } else {
        write_op(w, 36);
    }
    for i in 0..n.min(m) {
        if a[i] == b[i] {
            w.put(0, 1);
        } else {
            w.put(1, 1);
            write_sint(w, b[i] as i64 - a[i] as i64 - adj);
        }
    }
    if m > n {
        write_small(w, (m - n) as i64);
        for &x in &b[n..] {
            write_fpint(w, x as i64);
        }
    }
}

/// Compare helper for the sorted path check.
pub fn path_cmp(a: &[i32], b: &[i32]) -> Ordering {
    cmp_slice(a, b)
}
