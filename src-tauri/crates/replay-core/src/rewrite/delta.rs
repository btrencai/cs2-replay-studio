//! Rewrite layer: change sets (`changes`), the `replace` bit-stream rewriter
//! and helpers, ported from Go `paths_write.go`.

use std::collections::BTreeMap;

use crate::entity::path_write::{write_op, write_sint, write_step};
use crate::wire::bits::Writer;

/// A value to write: `u` uvar, `s` sint (zigzag), `f` 32-bit float bits,
/// `b` boolean bit, `q` uvarint as raw bytes (Go `specVal`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpecVal {
    U(i64),
    S(i64),
    F(u32),
    B(i64),
    Q(i64),
}

/// One write change: dotted field name -> value. Go `changes map[string]specVal`.
pub type Changes = BTreeMap<String, SpecVal>;

/// Go `changes` helpers.
pub fn ch_uint(c: &mut Changes, name: &str, x: i64) {
    c.insert(name.to_string(), SpecVal::U(x));
}
pub fn ch_sint(c: &mut Changes, name: &str, x: i64) {
    c.insert(name.to_string(), SpecVal::S(x));
}
pub fn ch_fl(c: &mut Changes, name: &str, x: f32) {
    c.insert(name.to_string(), SpecVal::F(x.to_bits()));
}
pub fn ch_flag(c: &mut Changes, name: &str, x: i64) {
    c.insert(name.to_string(), SpecVal::B(x));
}

pub fn write_val(w: &mut Writer, v: SpecVal) {
    match v {
        SpecVal::Q(x) => {
            // binary.AppendUvarint: variable-length varint as whole bytes
            let mut buf = Vec::new();
            let mut y = x as u64;
            loop {
                let b = (y & 0x7f) as u8;
                y >>= 7;
                if y == 0 {
                    buf.push(b);
                    break;
                }
                buf.push(b | 0x80);
            }
            for b in buf {
                w.put(b as u64, 8);
            }
        }
        SpecVal::U(x) => w.uvar(x as u64),
        SpecVal::S(x) => write_sint(w, x),
        SpecVal::F(x) => w.put(x as u64, 32),
        SpecVal::B(x) => w.put(x as u64, 1),
    }
}

/// One captured value range from the read pass: Go `vlog { fp, name, a, b }`.
#[derive(Debug, Clone)]
pub struct VLog {
    pub path: Vec<i32>,
    pub name: String,
    pub a: i64,
    pub b: i64,
}

/// Go `bitsOut.replace`: rewrite one entity's field block.
///
/// `src` = the original entity data bit buffer; `start` = d.start bit;
/// `vals` = the vlog list captured during the read pass (Go `d.vals`);
/// `ed` = the change set (name -> value); `resolve(name)` maps a dotted name
/// to its field path; `check_name(path)` gives the canonical name back.
/// Returns the end bit (Go `end`).
pub fn replace(
    w: &mut Writer,
    src: &[u8],
    start: i64,
    mut vals: Vec<VLog>,
    ed: &Changes,
    resolve: &dyn Fn(&str) -> Option<Vec<i32>>,
    check_name: &dyn Fn(&[i32]) -> Option<String>,
) -> Result<i64, String> {
    if vals.is_empty() {
        return Err("unexpected zero fields".into());
    }
    let end = vals
        .last()
        .ok_or_else(|| "unexpected zero fields".to_string())?
        .b;
    let mut rebuild = false;

    // Remove obsolete children when a new sticker list is shorter.
    for attr in [
        "m_AttributeManager.m_Item.m_NetworkedDynamicAttributes.m_Attributes",
        "m_EconGloves.m_NetworkedDynamicAttributes.m_Attributes",
    ] {
        if let Some(sz) = ed.get(attr) {
            let size = match sz {
                SpecVal::U(x) | SpecVal::S(x) | SpecVal::B(x) | SpecVal::Q(x) => *x,
                SpecVal::F(_) => continue,
            };
            let limit = format!("{}.{:04}.", attr, size);
            let mut kept: Vec<VLog> = Vec::new();
            for v in vals.into_iter() {
                if v.name.starts_with(&format!("{attr}.")) && v.name.as_str() >= limit.as_str() {
                    rebuild = true;
                    continue;
                }
                kept.push(v);
            }
            vals = kept;
        }
    }

    let mut left: Vec<String> = ed
        .keys()
        .filter(|n| !vals.iter().any(|v| &v.name == *n))
        .cloned()
        .collect();
    left.sort();

    if left.is_empty() && !rebuild {
        w.span(src, start as usize, vals[0].a as usize)
            .map_err(|e| e.to_string())?;
    } else {
        // New paths appended. Resolve each name to its field path via `resolve`.
        for name in &left {
            let Some(path) = resolve(name) else {
                return Err(format!("unknown field {name}"));
            };
            let v = check_name(&path).unwrap_or_default();
            if v != *name {
                return Err(format!("{name} resolved to {v}"));
            }
            vals.push(VLog {
                path,
                name: name.clone(),
                a: 0,
                b: 0,
            });
        }
        vals.sort_by(|a, b| a.path.cmp(&b.path));
        let mut prev = vec![-1i32];
        let old = w.pos;
        let mut scratch = Writer::new();
        for v in &vals {
            if v.path.cmp(&prev) != std::cmp::Ordering::Greater {
                return Err(format!("duplicate path {}", v.name));
            }
            write_step(&mut scratch, &prev, &v.path);
            prev = v.path.clone();
        }
        write_op(&mut scratch, 39);
        w.span(&scratch.out, 0, scratch.pos)
            .map_err(|e| e.to_string())?;
        // Cross-check every path with the stock decoder before using it.
        let mut r = crate::wire::bits::Reader::new(&scratch.out);
        let mut check: Vec<crate::entity::field_path::FieldPath> = Vec::new();
        let n = crate::entity::field_path::read_field_paths(&mut r, &mut check)
            .map_err(|e| e.to_string())?;
        if n != vals.len() || r.bit_pos() != (w.pos - old) as i64 {
            return Err("field path count".into());
        }
        for (i, v) in vals.iter().enumerate() {
            if v.path.as_slice() != check[i].active() {
                return Err("field paths not equal".into());
            }
        }
    }
    for v in &vals {
        if let Some(rep) = ed.get(&v.name) {
            write_val(w, *rep);
        } else {
            if v.b == 0 {
                return Err("no original bits".into());
            }
            w.span(src, v.a as usize, v.b as usize)
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(end)
}
