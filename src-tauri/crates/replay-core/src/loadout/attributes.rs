//! Econ attribute decoding/decorating, ported from Go `attributes.go`.

use crate::entity::lookup::{num, read_f32};
use crate::entity::state::Entity;
use crate::rewrite::delta::{ch_fl, ch_flag, ch_sint, ch_uint, Changes};
use crate::schema::model::Schema;
use crate::types::StickerPolicy;

/// Go `itemAttribute`.
#[derive(Debug, Clone, Copy)]
pub struct ItemAttribute {
    pub id: i32,
    pub raw: f32,
    pub initial: f32,
    pub refund: i32,
    pub bonus: i32,
}

pub fn uniform_attribute(id: i32, x: f32) -> ItemAttribute {
    ItemAttribute {
        id,
        raw: x,
        initial: x,
        refund: 0,
        bonus: 0,
    }
}

/// Go `readAttributes(e, path)`.
pub fn read_attributes(schema: &Schema, e: &Entity, path: &str) -> Vec<ItemAttribute> {
    let n = crate::entity::lookup::nvec(schema, e, path);
    if n > 256 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let pre = format!("{path}.{i:04}.");
        let id = num(schema, e, &format!("{pre}m_iAttributeDefinitionIndex"));
        if id < 0 {
            return Vec::new();
        }
        let x = read_f32(schema, e, &format!("{pre}m_iRawValue32")).unwrap_or(0.0);
        let y = read_f32(schema, e, &format!("{pre}m_flInitialValue")).unwrap_or(0.0);
        let refund = num(schema, e, &format!("{pre}m_nRefundableCurrency")) as i32;
        let bonus = num(schema, e, &format!("{pre}m_bSetBonus")).max(0) as i32;
        out.push(ItemAttribute {
            id: id as i32,
            raw: x,
            initial: y,
            refund,
            bonus,
        });
    }
    out
}

/// Go `stickerAttribute(id)`.
pub fn sticker_attribute(id: i32) -> bool {
    (113..=136).contains(&id) || (278..=295).contains(&id)
}

/// The values a `Selection` carries for the attribute rewrite.
#[derive(Debug, Clone, Default)]
pub struct AttrSelection {
    pub kit: i32,
    pub seed: i32,
    pub wear: f32,
    pub stickers: StickerPolicy,
}

/// A sticker in the policy (slot, id, wear, rotation) — mirror `types::Sticker`.
/// Go `decorate(orig, k)`.
pub fn decorate(orig: &[ItemAttribute], k: &AttrSelection) -> Vec<ItemAttribute> {
    let mut result = vec![
        uniform_attribute(6, k.kit as f32),
        uniform_attribute(7, k.seed as f32),
        uniform_attribute(8, k.wear),
    ];
    let clear_or_replace = !matches!(k.stickers, StickerPolicy::Keep);
    for v in orig {
        if (6..=8).contains(&v.id) || (clear_or_replace && sticker_attribute(v.id)) {
            continue;
        }
        result.push(*v);
    }
    if let StickerPolicy::Replace(stickers) = &k.stickers {
        for s in stickers {
            let base = 113 + (s.slot as i32) * 4;
            result.push(uniform_attribute(base, f32::from_bits(s.id)));
            if s.wear != 0.0 {
                result.push(uniform_attribute(base + 1, s.wear));
            }
            if s.rotation != 0.0 {
                result.push(uniform_attribute(base + 3, s.rotation));
            }
            result.push(uniform_attribute(
                290 + s.slot as i32,
                f32::from_bits(s.slot as u32),
            ));
        }
    }
    if clear_or_replace {
        result.sort_by_key(|a| a.id); // stable sort (sort.SliceStable)
    }
    result
}

/// Go `attributes(c, e, path, k, on)` — write the full attribute list.
pub fn attributes(
    c: &mut Changes,
    schema: &Schema,
    e: &Entity,
    path: &str,
    k: &AttrSelection,
    on: bool,
) {
    let orig = read_attributes(schema, e, path);
    let out: Vec<ItemAttribute> = if on { decorate(&orig, k) } else { orig };
    ch_uint(c, path, out.len() as i64);
    for (i, a) in out.iter().enumerate() {
        let pre = format!("{path}.{i:04}.");
        ch_uint(c, &format!("{pre}m_iAttributeDefinitionIndex"), a.id as i64);
        ch_fl(c, &format!("{pre}m_iRawValue32"), a.raw);
        ch_fl(c, &format!("{pre}m_flInitialValue"), a.initial);
        ch_sint(c, &format!("{pre}m_nRefundableCurrency"), a.refund as i64);
        ch_flag(c, &format!("{pre}m_bSetBonus"), a.bonus as i64);
    }
}
