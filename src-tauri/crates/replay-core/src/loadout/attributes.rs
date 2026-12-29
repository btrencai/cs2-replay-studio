//! Econ attribute decoding/decorating, ported from Go `attributes.go`.

use std::collections::BTreeMap;

use crate::entity::lookup::{num, read_f32};
use crate::entity::state::Entity;
use crate::limits::MAX_ATTRIBUTE_ITEMS;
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
/// For write-path safety use `try_read_attributes` so an over-limit list is
/// never confused with an empty attribute list.
pub fn read_attributes(schema: &Schema, e: &Entity, path: &str) -> Vec<ItemAttribute> {
    try_read_attributes(schema, e, path).unwrap_or_default()
}

/// Fallible attribute reader: returns `Err` when the attribute count exceeds
/// `MAX_ATTRIBUTE_ITEMS` so write callers never mistake an over-limit failure
/// for an empty attribute list and wipe the item's real attributes.
pub fn try_read_attributes(
    schema: &Schema,
    e: &Entity,
    path: &str,
) -> Result<Vec<ItemAttribute>, String> {
    let n = crate::entity::lookup::nvec(schema, e, path);
    if n > MAX_ATTRIBUTE_ITEMS {
        return Err(format!(
            "属性数量 {n} 超过上限 {MAX_ATTRIBUTE_ITEMS}，拒绝覆盖属性列表"
        ));
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let pre = format!("{path}.{i:04}.");
        let id = num(schema, e, &format!("{pre}m_iAttributeDefinitionIndex"));
        let x = read_f32(schema, e, &format!("{pre}m_iRawValue32")).unwrap_or(0.0);
        let y = read_f32(schema, e, &format!("{pre}m_flInitialValue")).unwrap_or(0.0);
        let refund = num(schema, e, &format!("{pre}m_nRefundableCurrency"))
            .clamp(0, i64::from(i32::MAX)) as i32;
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
    Ok(out)
}

/// `CWeaponM4A1` (M4A4) omits `m_iAttributeDefinitionIndex` for the leading
/// paint-kit / seed / wear entries and some sticker-id entries. Recover the
/// standard ordering only when the surrounding list has the expected skin
/// attribute layout, so non-skin attributes are never rewritten into skins.
fn recover_missing_attribute_ids(out: &mut [ItemAttribute]) {
    if out.len() < 3 {
        return;
    }
    let known_ids: Vec<i32> = out.iter().map(|a| a.id).filter(|&id| id >= 0).collect();
    let mut to_fill: Vec<usize> = Vec::with_capacity(3);
    for j in 0..3 {
        let target = [6, 7, 8][j];
        if out[j].id >= 0 {
            if out[j].id != target {
                // Leading slot already holds a different known id: not a 6/7/8 header.
                return;
            }
            continue;
        }
        if known_ids.contains(&target) {
            return;
        }
        let raw = out[j].raw;
        let plausible = match target {
            // Paint kit is an integer paint index.
            6 => raw.is_finite() && raw.fract() == 0.0 && (0.0..=1_000_000.0).contains(&raw),
            // Seed is numeric in 0..=100000 (fractional seeds occur); reject int-bit
            // subnormals but allow every normal float value including 0.
            7 => (0.0..=100_000.0).contains(&raw) && (raw == 0.0 || raw >= f32::MIN_POSITIVE),
            // Wear is a normalized [0, 1] float, including ultra-low floats (~1e-7).
            8 => (0.0..=1.0).contains(&raw) && (raw == 0.0 || raw >= f32::MIN_POSITIVE),
            _ => false,
        };
        if !plausible {
            // Atomic check: commit nothing if the triple is not fully consistent.
            return;
        }
        to_fill.push(j);
    }
    for j in to_fill {
        out[j].id = [6, 7, 8][j];
    }

    // Sticker-id recovery requires a confirmed 6/7/8 skin header and only runs
    // in the sticker slot block right after it / near existing sticker attrs.
    if out.len() <= 3 || out[0].id != 6 || out[1].id != 7 || out[2].id != 8 {
        return;
    }
    let mut used: Vec<i32> = out
        .iter()
        .filter(|a| (113..=136).contains(&a.id))
        .map(|a| a.id)
        .collect();
    for idx in 3..out.len() {
        if out[idx].id >= 0 {
            continue;
        }
        let bits = out[idx].raw.to_bits();
        if bits == 0 || bits > 100_000 {
            continue;
        }
        let near_sticker_context = out[..idx].iter().any(|prev| (113..=136).contains(&prev.id))
            || out[idx + 1..]
                .iter()
                .take(2)
                .any(|next| (113..=136).contains(&next.id))
            || idx < 8;
        if !near_sticker_context {
            continue;
        }
        if let Some(slot) = (0..5u32).find(|s| !used.contains(&(113 + 4 * (*s as i32)))) {
            out[idx].id = 113 + 4 * slot as i32;
            used.push(out[idx].id);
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
        let mut seen_slots: Vec<u8> = Vec::with_capacity(5);
        for s in stickers {
            // Validate slot range (0..5), deduplicate by slot and cap at 5 slots.
            if s.slot >= 5 || seen_slots.contains(&s.slot) || seen_slots.len() >= 5 {
                continue;
            }
            seen_slots.push(s.slot);
            let base = 113 + i32::from(s.slot) * 4;
            result.push(uniform_attribute(base, f32::from_bits(s.id)));
            if s.wear != 0.0 {
                result.push(uniform_attribute(base + 1, s.wear));
            }
            if s.rotation != 0.0 {
                result.push(uniform_attribute(base + 3, s.rotation));
            }
            result.push(uniform_attribute(
                290 + i32::from(s.slot),
                f32::from_bits(u32::from(s.slot)),
            ));
        }
    }
    if clear_or_replace {
        result.sort_by_key(|a| a.id); // stable sort (sort.SliceStable)
    }
    result
}

/// Go `attributes(c, e, path, k, on)` — write the full attribute list.
/// Returns `Err` (without touching `c`) when the existing attribute list cannot
/// be safely read, preventing an over-limit list from being overwritten as empty.
pub fn attributes(
    c: &mut Changes,
    schema: &Schema,
    e: &Entity,
    path: &str,
    k: &AttrSelection,
    on: bool,
) -> Result<(), String> {
    let orig = try_read_attributes(schema, e, path)?;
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
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity::field_state::FieldState;
    use crate::entity::state::Entity;
    use crate::schema::decoder::Value;
    use crate::schema::model::{FieldModel, Schema, ServerClass};
    use crate::types::Sticker;

    fn sticker(slot: u8, id: u32) -> Sticker {
        Sticker {
            slot,
            id,
            wear: 0.0,
            rotation: 0.0,
        }
    }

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

    #[test]
    fn recovery_does_not_turn_non_skin_attributes_into_stickers() {
        // No 6/7/8 skin header: leading values are implausible for kit/seed/wear
        // and later tiny-bit values must stay unrecovered rather than stickers.
        let mut attrs = vec![
            uniform_attribute(-1, 0.5),
            uniform_attribute(-1, 1.5),
            uniform_attribute(-1, -0.25),
            uniform_attribute(-1, f32::from_bits(500)),
        ];
        recover_missing_attribute_ids(&mut attrs);
        assert!(attrs.iter().all(|a| a.id < 0));

        // A list whose ids are already known non-skin ids and one negative value
        // after non-skin context must not receive 6/7/8 or sticker ids.
        let mut non_skin = vec![
            uniform_attribute(100, 3.0),
            uniform_attribute(-1, f32::from_bits(1200)),
            uniform_attribute(101, 1.0),
        ];
        recover_missing_attribute_ids(&mut non_skin);
        assert_eq!(non_skin[1].id, -1);

        // Ultra-low wear and fractional seed still recover as a valid triple.
        let mut ultra_low = vec![
            uniform_attribute(-1, 1266.0),
            uniform_attribute(-1, 0.25),
            uniform_attribute(-1, 0.000002),
        ];
        recover_missing_attribute_ids(&mut ultra_low);
        assert_eq!(
            ultra_low.iter().map(|a| a.id).collect::<Vec<_>>(),
            vec![6, 7, 8]
        );

        // Atomicity: a plausible slot 0 alone never commits a lone id=6 when slot
        // 1 fails validation (500000 is out of seed range).
        let mut partial = vec![
            uniform_attribute(-1, 1266.0),
            uniform_attribute(-1, 500_000.0),
            uniform_attribute(-1, 0.1),
        ];
        recover_missing_attribute_ids(&mut partial);
        assert!(partial.iter().all(|a| a.id < 0));
    }

    #[test]
    fn decorate_filters_invalid_and_duplicate_sticker_slots() {
        let k = AttrSelection {
            kit: 10,
            seed: 2,
            wear: 0.1,
            stickers: StickerPolicy::Replace(vec![
                sticker(7, 1111), // out of range -> dropped
                sticker(5, 2222), // out of range -> dropped
                sticker(1, 3333), // valid
                sticker(1, 4444), // duplicate slot -> dropped
                sticker(3, 5555), // valid
            ]),
        };
        let out = decorate(&[], &k);
        let st0_ids: Vec<i32> = out.iter().map(|a| a.id).collect();
        // base for slot 1 = 117, slot 3 = 125; slot 7 would be 141 (not allowed)
        assert!(st0_ids.contains(&117));
        assert!(st0_ids.contains(&125));
        assert!(!st0_ids.contains(&141));
        assert!(!st0_ids.contains(&145));
        // Exactly one sticker-id attribute per valid slot:
        let id_attrs: Vec<i32> = out
            .iter()
            .map(|a| a.id)
            .filter(|&id| (113..=136).contains(&id) && (id - 113) % 4 == 0)
            .collect();
        assert_eq!(id_attrs, vec![117, 125]);
    }

    fn attr_test_entity() -> (Schema, Entity) {
        use crate::schema::field_type::FieldType;
        use crate::schema::model::{Field, SerializerId};

        fn add_field(
            schema: &mut Schema,
            name: &str,
            model: FieldModel,
            serializer: Option<SerializerId>,
        ) -> usize {
            let fid = schema.fields.len();
            schema.fields.push(Field {
                var_name: name.into(),
                name: name.into(),
                var_type: "uint32".into(),
                send_node: String::new(),
                serializer_name: String::new(),
                encoder: String::new(),
                encode_flags: None,
                bit_count: None,
                low_value: None,
                high_value: None,
                field_type: FieldType {
                    base_type: "uint32".into(),
                    generic_type: None,
                    pointer: false,
                    count: 0,
                },
                serializer,
                model,
                poly_types: Vec::new(),
                poly_serializer_id: -1,
                decoder: None,
                base_decoder: None,
                child_decoder: None,
            });
            fid
        }

        let mut schema = Schema::new();
        let item_sid = schema.new_serializer("Item".into());
        for name in [
            "m_iAttributeDefinitionIndex",
            "m_iRawValue32",
            "m_flInitialValue",
            "m_nRefundableCurrency",
            "m_bSetBonus",
        ] {
            let fid = add_field(&mut schema, name, FieldModel::Simple, None);
            schema.add_field(item_sid, fid);
        }
        let root_sid = schema.new_serializer("Root".into());
        let fid = add_field(
            &mut schema,
            "m_Attributes",
            FieldModel::VariableTable,
            Some(item_sid),
        );
        schema.add_field(root_sid, fid);
        schema.classes.insert(
            1,
            ServerClass {
                class_id: 1,
                name: "Weapon".into(),
                serializer: Some(root_sid),
                poly_count: 0,
            },
        );
        let e = Entity {
            index: 0,
            serial: 1,
            class_id: 1,
            active: true,
            state: FieldState::new(),
            poly_serializers: Vec::new(),
            budget_slots: 0,
        };
        (schema, e)
    }

    #[test]
    fn over_limit_attributes_error_instead_of_clearing() {
        let path = "m_Attributes";
        let (schema, mut e) = attr_test_entity();
        // Build a nested list of 257 items (index 256 exists -> nvec == 257).
        for i in 0..=256 {
            e.state
                .set(&[0, i, 0], Value::U32(if i == 0 { 6 } else { 100 }));
        }
        assert_eq!(crate::entity::lookup::nvec(&schema, &e, path), 257);
        assert!(try_read_attributes(&schema, &e, path).is_err());
        let mut c = Changes::new();
        assert!(attributes(&mut c, &schema, &e, path, &AttrSelection::default(), true).is_err());
        assert!(
            c.is_empty(),
            "over-limit failure must not emit attribute wipes"
        );
    }

    #[test]
    fn write_attributes_preserves_non_skin_attributes() {
        let path = "m_Attributes";
        let (schema, mut e) = attr_test_entity();
        // Two entries: kit 6=500 and unrelated non-skin attribute id=999.
        e.state.set(&[0, 0, 0], Value::U32(6));
        e.state.set(&[0, 0, 1], Value::F32(500.0));
        e.state.set(&[0, 1, 0], Value::U32(999));
        e.state.set(&[0, 1, 1], Value::F32(42.0));
        e.state.set(&[0, 1, 3], Value::U32(3));
        e.state.set(&[0, 1, 4], Value::Bool(true));

        let mut c = Changes::new();
        let sel = AttrSelection {
            kit: 700,
            seed: 1,
            wear: 0.1,
            stickers: StickerPolicy::Replace(vec![sticker(0, 8546)]),
        };
        attributes(&mut c, &schema, &e, path, &sel, true).expect("attributes ok");
        // orig non-skin id 999 must survive in the written list.
        let mut found_999 = false;
        for i in 0..6 {
            let key = format!("{path}.{i:04}.m_iAttributeDefinitionIndex");
            if let Some(crate::rewrite::delta::SpecVal::U(v)) = c.get(&key) {
                if *v == 999 {
                    found_999 = true;
                }
            }
        }
        assert!(found_999, "non-skin attribute 999 was lost: {c:?}");
    }
}
