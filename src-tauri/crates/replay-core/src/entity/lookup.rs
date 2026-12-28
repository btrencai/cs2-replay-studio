//! Name-based entity field access, ported from Go `readProp` / `num` / `nvec`.

use super::field_state::Slot;
use super::state::Entity;
use crate::schema::decoder::Value;
use crate::schema::model::Schema;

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
