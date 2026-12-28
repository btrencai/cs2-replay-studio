//! Econ attribute decoding/decorating, ported from Go `attributes.go`.

use std::collections::BTreeMap;

use crate::entity::lookup::{num, read_f32};
use crate::entity::state::Entity;
use crate::rewrite::delta::{ch_fl, ch_flag, ch_sint, ch_uint, Changes};
use crate::schema::model::Schema;
use crate::types::{Sticker, StickerPolicy, WornSkin};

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
    if out.iter().any(|a| a.id < 0) {
        recover_missing_attribute_ids(&mut out);
    }
    out
}

/// `CWeaponM4A1` (M4A4) omits `m_iAttributeDefinitionIndex` for the leading
/// paint-kit / seed / wear entries and some sticker-id entries. Recover the
/// standard ordering when those ids are missing (values still arrive).
fn recover_missing_attribute_ids(out: &mut [ItemAttribute]) {
    for j in 0..3.min(out.len()) {
        if out[j].id < 0 {
            out[j].id = [6, 7, 8][j];
        }
    }
    let mut used: Vec<i32> = out
        .iter()
        .filter(|a| (113..=136).contains(&a.id))
        .map(|a| a.id)
        .collect();
    for a in out.iter_mut().skip(3) {
        if a.id >= 0 {
            continue;
        }
        let bits = a.raw.to_bits();
        if bits == 0 || bits > 100_000 {
            continue;
        }
        if let Some(slot) = (0..5).find(|s| !used.contains(&(113 + 4 * *s as i32))) {
            a.id = 113 + 4 * slot as i32;
            used.push(a.id);
        }
    }
}

/// Go `stickerAttribute(id)`.
pub fn sticker_attribute(id: i32) -> bool {
    (113..=136).contains(&id) || (278..=295).contains(&id)
}

/// Read the current skin from an item's econ attribute list.
///
/// Attribute 6 = paint kit, 7 = pattern seed, 8 = wear. Sticker slot `s`
/// occupies attributes `113 + s*4` (id as a float32 bit pattern), `+1` wear,
/// `+3` rotation. Returns `None` when the list carries no skin data (e.g. a
/// default knife with no attributes).
pub fn worn_skin(attrs: &[ItemAttribute]) -> Option<WornSkin> {
    let mut kit = None;
    let mut seed = None;
    let mut wear = None;
    let mut stickers: BTreeMap<u8, Sticker> = BTreeMap::new();

    for a in attrs {
        match a.id {
            6 => kit = Some(a.raw as i32),
            7 => seed = Some(a.raw),
            8 => wear = Some(a.raw),
            113..=136 => {
                let rel = (a.id - 113) as u32;
                let slot = (rel / 4) as u8;
                if slot < 5 {
                    let st = stickers.entry(slot).or_insert(Sticker {
                        slot,
                        id: 0,
                        wear: 0.0,
                        rotation: 0.0,
                    });
                    match rel % 4 {
                        0 => st.id = a.raw.to_bits(),
                        1 => st.wear = a.raw,
                        3 => st.rotation = a.raw,
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    if kit.is_none() && wear.is_none() && stickers.is_empty() {
        return None;
    }
    Some(WornSkin {
        kit: kit.unwrap_or(0),
        seed: seed.unwrap_or(0.0),
        wear: wear.unwrap_or(0.0),
        stickers: stickers.into_values().filter(|s| s.id > 0).collect(),
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worn_skin_reads_kit_seed_wear_and_stickers() {
        let attrs = vec![
            uniform_attribute(6, 799.0),
            uniform_attribute(7, 818.98553),
            uniform_attribute(8, 0.0008994148),
            uniform_attribute(113, f32::from_bits(5172)),
            uniform_attribute(114, 0.12),
            uniform_attribute(116, 30.0),
            uniform_attribute(117, f32::from_bits(5157)),
            uniform_attribute(120, 90.0),
        ];
        let w = worn_skin(&attrs).expect("skin");
        assert_eq!(w.kit, 799);
        assert!((w.seed - 818.98553).abs() < 0.01);
        assert!((w.wear - 0.0008994148).abs() < 1e-8);
        assert_eq!(w.stickers.len(), 2);
        assert_eq!(w.stickers[0].slot, 0);
        assert_eq!(w.stickers[0].id, 5172);
        assert!((w.stickers[0].wear - 0.12).abs() < 1e-6);
        assert_eq!(w.stickers[0].rotation, 30.0);
        assert_eq!(w.stickers[1].slot, 1);
        assert_eq!(w.stickers[1].id, 5157);
        assert_eq!(w.stickers[1].rotation, 90.0);
    }

    #[test]
    fn worn_skin_returns_none_without_skin_attributes() {
        assert!(worn_skin(&[]).is_none());
        assert!(worn_skin(&[uniform_attribute(1, 1.0)]).is_none());
    }

    #[test]
    fn recovers_missing_m4a4_attribute_ids() {
        let mut attrs = vec![
            uniform_attribute(-1, 1266.0),
            uniform_attribute(-1, 648.0039),
            uniform_attribute(-1, 0.08435818),
            uniform_attribute(-1, f32::from_bits(8546)),
            uniform_attribute(-1, f32::from_bits(8534)),
            uniform_attribute(-1, f32::from_bits(8538)),
            uniform_attribute(-1, f32::from_bits(6688)),
            uniform_attribute(129, f32::from_bits(6676)),
        ];
        recover_missing_attribute_ids(&mut attrs);
        assert_eq!(
            attrs.iter().map(|a| a.id).collect::<Vec<_>>(),
            [6, 7, 8, 113, 117, 121, 125, 129]
        );
        let w = worn_skin(&attrs).expect("M4A4 skin");
        assert_eq!(w.kit, 1266);
        assert_eq!(w.stickers.len(), 5);
        assert_eq!(w.stickers[0].id, 8546);
        assert_eq!(w.stickers[4].id, 6676);
    }
}
