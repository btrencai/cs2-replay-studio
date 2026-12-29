//! Name-based entity field access, ported from Go `readProp` / `num` / `nvec`.

use std::fmt::Write as _;

use super::field_state::Slot;
use super::state::Entity;
use crate::schema::decoder::Value;
use crate::schema::model::{FieldModel, Schema, SerializerId};

/// Go `e.fieldPathFor(name)`: resolve through the entity's poly serializers.
pub fn field_path_for_name(schema: &Schema, e: &Entity, name: &str) -> Option<Vec<i32>> {
    let cls = schema.classes.get(&e.class_id)?;
    let sid = cls.serializer?;
    schema.field_path_for_name(sid, name, &e.poly_serializers)
}

/// Go `e.readProp(name)` — a reference to the slot value.
pub fn read_prop<'a>(schema: &Schema, e: &'a Entity, name: &str) -> Option<&'a Slot> {
    let path = field_path_for_name(schema, e, name)?;
    Some(e.state.get(&path))
}

/// Go `e.num(name)` — numeric view of a property (-1 when absent).
/// Go's int is 64-bit; steam IDs need the full width.
pub fn num(schema: &Schema, e: &Entity, name: &str) -> i64 {
    match read_prop(schema, e, name) {
        None => -1,
        Some(Slot::Empty) => -1,
        Some(Slot::Nested(_)) => -1,
        Some(Slot::Value(v)) => value_num(v),
    }
}

fn value_num(v: &Value) -> i64 {
    match v {
        Value::U64(x) => *x as i64,
        Value::U32(x) => *x as i64,
        Value::I32(x) => *x as i64,
        Value::Bool(b) => {
            if *b {
                1
            } else {
                0
            }
        }
        Value::F32(f) => *f as i64,
        _ => 0,
    }
}

/// Go `nvec(e, name)`: length of a nested FieldState at that name (0 if missing).
pub fn nvec(schema: &Schema, e: &Entity, name: &str) -> usize {
    let Some(path) = field_path_for_name(schema, e, name) else {
        return 0;
    };
    match e.state.get(&path) {
        Slot::Nested(fs) => fs.state.len(),
        _ => 0,
    }
}

/// Go `e.readProp(name).(float32)` helper (value as f32 if it is F32).
pub fn read_f32(schema: &Schema, e: &Entity, name: &str) -> Option<f32> {
    match read_prop(schema, e, name)? {
        Slot::Value(Value::F32(v)) => Some(*v),
        _ => None,
    }
}

/// Go `e.readProp(name).(string)`.
pub fn read_string(schema: &Schema, e: &Entity, name: &str) -> Option<String> {
    match read_prop(schema, e, name)? {
        Slot::Value(Value::Str(s)) => Some(s.clone()),
        _ => None,
    }
}

/// Append the dotted field-path name into `out` (assumed already cleared).
///
/// Same resolution rules as `loadout::observe::get_name_for_field_path`, but
/// writes segments directly into one reusable `String` instead of allocating a
/// `Vec<String>` plus one owned `String` per path segment on every field.
pub fn field_name_into(schema: &Schema, e: &Entity, fp: &[i32], out: &mut String) -> Option<()> {
    if fp.is_empty() {
        return None;
    }
    let cls = schema.classes.get(&e.class_id)?;
    let sid = cls.serializer?;
    let mut parts = 0usize;
    name_in_ser(schema, e, sid, fp, 0, out, &mut parts)
}

fn push_sep(out: &mut String, parts: &mut usize) {
    if *parts > 0 {
        out.push('.');
    }
    *parts += 1;
}

fn name_in_ser(
    schema: &Schema,
    e: &Entity,
    sid: SerializerId,
    fp: &[i32],
    pos: usize,
    out: &mut String,
    parts: &mut usize,
) -> Option<()> {
    let &idx = fp.get(pos)?;
    if idx < 0 {
        return None;
    }
    let fid = *schema.serializers.get(sid)?.fields.get(idx as usize)?;
    name_in_field(schema, e, fid, fp, pos + 1, out, parts)
}

fn name_in_field(
    schema: &Schema,
    e: &Entity,
    fid: usize,
    fp: &[i32],
    pos: usize,
    out: &mut String,
    parts: &mut usize,
) -> Option<()> {
    let f = schema.fields.get(fid)?;
    push_sep(out, parts);
    out.push_str(&f.name);
    let last = fp.len() - 1;
    match f.model {
        FieldModel::FixedArray | FieldModel::VariableArray => {
            if last == pos {
                push_sep(out, parts);
                let _ = write!(out, "{:04}", fp[pos]);
            }
        }
        FieldModel::FixedTable => {
            if last >= pos {
                let ser = if f.poly_serializer_id >= 0
                    && (f.poly_serializer_id as usize) < e.poly_serializers.len()
                {
                    e.poly_serializers[f.poly_serializer_id as usize]
                } else {
                    f.serializer
                };
                if let Some(ser) = ser {
                    name_in_ser(schema, e, ser, fp, pos, out, parts)?;
                }
            }
        }
        FieldModel::VariableTable => {
            if last != pos.saturating_sub(1) {
                push_sep(out, parts);
                let _ = write!(out, "{:04}", fp[pos]);
                if last != pos {
                    name_in_ser(schema, e, f.serializer?, fp, pos + 1, out, parts)?;
                }
            }
        }
        FieldModel::Simple => {}
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity::state::Entity;
    use crate::schema::field_type::FieldType;
    use crate::schema::model::{Field, ServerClass};

    fn add_test_field(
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

    #[test]
    fn field_name_into_matches_reference_resolution() {
        let mut schema = Schema::new();
        let sub = schema.new_serializer("Sub".into());
        let sf = add_test_field(&mut schema, "m_subField", FieldModel::Simple, None);
        schema.add_field(sub, sf);

        let vt_sub = schema.new_serializer("VtSub".into());
        let vsf = add_test_field(&mut schema, "m_vtSub", FieldModel::Simple, None);
        schema.add_field(vt_sub, vsf);

        let root = schema.new_serializer("Root".into());
        for (name, model, ser) in [
            ("m_iTeamNum", FieldModel::Simple, None),
            ("m_arr", FieldModel::FixedArray, None),
            ("m_tbl", FieldModel::FixedTable, Some(sub)),
            ("m_varr", FieldModel::VariableArray, None),
            ("m_vtbl", FieldModel::VariableTable, Some(vt_sub)),
        ] {
            let fid = add_test_field(&mut schema, name, model, ser);
            schema.add_field(root, fid);
        }
        schema.classes.insert(
            7,
            ServerClass {
                class_id: 7,
                name: "TestClass".into(),
                serializer: Some(root),
                poly_count: 0,
            },
        );
        let e = Entity {
            index: 1,
            serial: 1,
            class_id: 7,
            active: true,
            state: Default::default(),
            poly_serializers: Vec::new(),
            budget_slots: 0,
        };

        let cases: Vec<&[i32]> = vec![
            &[0],
            &[1, 5],
            &[1, 12345],
            &[2],
            &[2, 3],
            &[3, 42],
            &[3, 0],
            &[4],
            &[4, 12],
            &[4, 12, 0],
            &[999],
            &[-1],
        ];
        for fp in cases {
            let mut buf = String::from("stale");
            buf.clear();
            let r = field_name_into(&schema, &e, fp, &mut buf);
            let expected = crate::loadout::observe::get_name_for_field_path(&schema, &e, fp);
            assert_eq!(
                r.map(|_| buf.as_str()),
                expected.as_deref(),
                "mismatch for path {fp:?}"
            );
        }
        // Empty paths: reference resolver indexes fp[0] unchecked; our helper
        // must return None without panicking.
        let mut buf = String::new();
        assert_eq!(field_name_into(&schema, &e, &[], &mut buf), None);
        assert!(buf.is_empty());
    }
}
