//! Resolve a dotted field name to a field path, ported from Go
//! `serializer.getFieldPathForName` + `field.getFieldPathForName`.

use super::model::{FieldModel, Schema, SerializerId};

/// Go `atoi4`: exactly 4 ASCII digits.
fn atoi4(s: &str) -> Option<i32> {
    if s.len() != 4 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<i32>().ok()
}

impl Schema {
    /// Resolve a dotted name from a serializer (Go `serializer.getFieldPathForName`).
    /// `ps` = per-entity poly serializer choices (indexed by poly_serializer_id).
    pub fn field_path_for_name(
        &self,
        sid: SerializerId,
        name: &str,
        ps: &[Option<SerializerId>],
    ) -> Option<Vec<i32>> {
        let s = &self.serializers[sid];
        if let Some(&pos) = s.field_indexes.get(name) {
            return Some(vec![pos as i32]);
        }

        // Fields disambiguated with their sendNode contain dots in their own
        // name; try each dot position and backtrack on failure.
        let bytes = name.as_bytes();
        let mut start = 0usize;
        while let Some(rel) = name[start..].find('.') {
            let dot = start + rel;
            let before = &name[..dot];
            if let Some(&pos) = s.field_indexes.get(before) {
                let fid = s.fields[pos];
                let mut path = vec![pos as i32];
                if self.field_path_for_name_in_field(fid, &name[dot + 1..], ps, &mut path) {
                    return Some(path);
                }
            }
            start = dot + 1;
            let _ = bytes;
        }
        None
    }

    /// Go `field.getFieldPathForName`: extend `path` for the remainder after this field.
    fn field_path_for_name_in_field(
        &self,
        fid: usize,
        name: &str,
        ps: &[Option<SerializerId>],
        path: &mut Vec<i32>,
    ) -> bool {
        let f = &self.fields[fid];
        match f.model {
            FieldModel::FixedArray | FieldModel::VariableArray => {
                let Some(i) = atoi4(name) else { return false };
                path.push(i);
                true
            }
            FieldModel::FixedTable => {
                let ser = if f.poly_serializer_id >= 0 && (f.poly_serializer_id as usize) < ps.len()
                {
                    ps[f.poly_serializer_id as usize]
                } else {
                    f.serializer
                };
                match ser {
                    Some(ser) => {
                        if let Some(mut rest) = self.field_path_for_name(ser, name, ps) {
                            path.append(&mut rest);
                            return true;
                        }
                        false
                    }
                    None => false,
                }
            }
            FieldModel::VariableTable => {
                if name.len() < 6 || name.as_bytes()[4] != b'.' {
                    return false;
                }
                let Some(i) = atoi4(&name[..4]) else {
                    return false;
                };
                path.push(i);
                let Some(ser) = f.serializer else {
                    return false;
                };
                if let Some(mut rest) = self.field_path_for_name(ser, &name[5..], ps) {
                    path.append(&mut rest);
                    true
                } else {
                    path.pop();
                    false
                }
            }
            FieldModel::Simple => false,
        }
    }
}
