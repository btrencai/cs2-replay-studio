//! Field decoder functions, ported from Go `field_decoder.go`.
//!
//! Go builds these closures at field-setup time from `fieldType`/encoder.
//! Rust stores the choice as a small enum and reads parameters from the field.

use crate::schema::quantized::QuantizedFloatDecoder;
use crate::wire::bits::Reader;
use crate::wire::WireError;

/// A decoded leaf value. Mirrors Go's `any` values: float32, [3]float32,
/// uint64/int32/bool/string/bytes and fieldState for variable collections.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    F32(f32),
    Vec3([f32; 3]),
    Vec4([f32; 4]),
    /// Vector of `n` float components for widths other than 3/4 (e.g. `CTransform` = 6).
    VecN(Vec<f32>),
    U64(u64),
    I32(i32),
    Bool(bool),
    Str(String),
    Bytes(Vec<u8>),
    /// A variable-collection size update (represents `fieldState` sizing).
    U32(u32),
}

impl Value {
    pub fn as_f32(&self) -> Option<f32> {
        match self {
            Value::F32(v) => Some(*v),
            _ => None,
        }
    }
    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Value::U64(v) => Some(*v),
            Value::U32(v) => Some(*v as u64),
            _ => None,
        }
    }
    pub fn as_i32(&self) -> Option<i32> {
        match self {
            Value::I32(v) => Some(*v),
            Value::U64(v) => Some(*v as i32),
            Value::U32(v) => Some(*v as i32),
            _ => None,
        }
    }
}

/// The decoder choices we need for the CS2 fields touched by this editor.
#[derive(Debug, Clone)]
pub enum Decoder {
    Noscale,
    Float32Quantized(QuantizedFloatDecoder),
    FloatCoord,
    SimTime,
    RuneTime,
    Bool,
    Signed,
    Unsigned, // readVarUint32 -> U64
    Unsigned64,
    Fixed64,
    String,
    BinaryBlock,
    Default,        // readVarUint32 -> U32
    Ammo,           // readVarUint32 - 1
    Component,      // readBits(1)
    ReadAngle(u32), // qangle with bitCount: 3x readAngle(n)
    QAngleNoscale,  // 3 x noscale float32 (bitCount >= 32)
    QAnglePrecise,  // qangle_precise
    QAngleCoord,    // bool x3 + readCoord
    VectorNormal,   // read3BitNormal
    Vector {
        n: usize,
        inner: Box<Decoder>,
    }, // n elements of the inner float decoder
    FixedWidth {
        bits: u32,
        kind: FixedWidthKind,
    },
    FixedArray(Box<Decoder>), // same as scalar (decoder is chosen already)
    Vector3(Box<Decoder>),
    /// Polymorphic pointer base: bool then (if true) ubitvar index into poly_types.
    PolyPtr {
        poly_id: i32,
        poly_types: Vec<usize>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixedWidthKind {
    Raw,
    Signed,
    Unsigned,
}

impl Decoder {
    pub fn decode(&self, r: &mut Reader) -> Result<Value, WireError> {
        match self {
            Decoder::Noscale => {
                let bits = r.read_le_uint32()?;
                if bits == 0 {
                    Ok(Value::F32(0.0))
                } else {
                    Ok(Value::F32(f32::from_bits(bits)))
                }
            }
            Decoder::Float32Quantized(q) => Ok(Value::F32(q.decode(r)?)),
            Decoder::FloatCoord => Ok(Value::F32(r.read_coord()?)),
            Decoder::SimTime => {
                let t = r.read_var_uint32()?;
                Ok(Value::F32(t as f32 * (1.0 / 64.0)))
            }
            Decoder::RuneTime => {
                let b = r.read_bits(4)?;
                Ok(Value::F32(f32::from_bits(b)))
            }
            Decoder::Bool => Ok(Value::Bool(r.read_boolean()?)),
            Decoder::Signed => Ok(Value::I32(r.read_var_int32()?)),
            Decoder::Unsigned => Ok(Value::U64(r.read_var_uint32()? as u64)),
            Decoder::Unsigned64 => Ok(Value::U64(r.read_var_uint64()?)),
            Decoder::Fixed64 => Ok(Value::U64(r.read_le_uint64()?)),
            Decoder::String => Ok(Value::Str(r.read_string()?)),
            Decoder::BinaryBlock => {
                let n = r.read_var_uint32()? as usize;
                Ok(Value::Bytes(r.read_bytes_owned(n)?))
            }
            Decoder::Default => Ok(Value::U32(r.read_var_uint32()?)),
            Decoder::Ammo => Ok(Value::I32((r.read_var_uint32()? as i32).wrapping_sub(1))),
            Decoder::Component => Ok(Value::U64(r.read_bits(1)? as u64)),
            Decoder::ReadAngle(n) => Ok(Value::Vec3([
                r.read_angle(*n)?,
                r.read_angle(*n)?,
                r.read_angle(*n)?,
            ])),
            Decoder::QAngleNoscale => Ok(Value::Vec3([
                f32::from_bits(r.read_le_uint32()?),
                f32::from_bits(r.read_le_uint32()?),
                f32::from_bits(r.read_le_uint32()?),
            ])),
            Decoder::QAnglePrecise => {
                let has_x = r.read_boolean()?;
                let has_y = r.read_boolean()?;
                let has_z = r.read_boolean()?;
                let mut v = [0f32; 3];
                if has_x {
                    v[0] = r.read_angle(20)? - 180.0;
                }
                if has_y {
                    v[1] = r.read_angle(20)? - 180.0;
                }
                if has_z {
                    v[2] = r.read_angle(20)? - 180.0;
                }
                Ok(Value::Vec3(v))
            }
            Decoder::QAngleCoord => {
                let rx = r.read_boolean()?;
                let ry = r.read_boolean()?;
                let rz = r.read_boolean()?;
                let mut v = [0f32; 3];
                if rx {
                    v[0] = r.read_coord()?;
                }
                if ry {
                    v[1] = r.read_coord()?;
                }
                if rz {
                    v[2] = r.read_coord()?;
                }
                Ok(Value::Vec3(v))
            }
            Decoder::VectorNormal => {
                let v = r.read_3bit_normal()?;
                Ok(Value::Vec3(v))
            }
            Decoder::Vector { n, inner } => {
                // Each component uses the field's float decoder (Go vectorFactory).
                // `CTransform` carries 6 components on the wire; reading only 4
                // desynchronises the whole entity bit stream.
                if *n == 0 || *n > 64 {
                    return Err(WireError::BadInput("unsupported vector component count"));
                }
                let mut vals = Vec::with_capacity(*n);
                for _ in 0..*n {
                    vals.push(inner.decode(r)?.as_f32().unwrap_or(0.0));
                }
                match *n {
                    3 => Ok(Value::Vec3([vals[0], vals[1], vals[2]])),
                    4 => Ok(Value::Vec4([vals[0], vals[1], vals[2], vals[3]])),
                    _ => Ok(Value::VecN(vals)),
                }
            }
            Decoder::FixedWidth { bits, kind } => {
                if *bits == 0 || *bits > 32 {
                    return Err(WireError::BadInput("invalid fixed-width bit count"));
                }
                match kind {
                    FixedWidthKind::Raw => Ok(Value::U64(r.read_bits(*bits)? as u64)),
                    FixedWidthKind::Signed => {
                        let shift = 32 - *bits;
                        Ok(Value::I32(
                            ((r.read_bits(*bits)? as i32).wrapping_shl(shift)) >> shift,
                        ))
                    }
                    FixedWidthKind::Unsigned => Ok(Value::U64(r.read_bits(*bits)? as u64)),
                }
            }
            Decoder::FixedArray(d) => d.decode(r),
            Decoder::Vector3(d) => Ok(Value::Vec3([
                d.decode(r)?.as_f32().unwrap_or(0.0),
                d.decode(r)?.as_f32().unwrap_or(0.0),
                d.decode(r)?.as_f32().unwrap_or(0.0),
            ])),
            // PolyPtr is handled specially in entity::state::read_fields.
            Decoder::PolyPtr { .. } => Err(WireError::BadInput("PolyPtr decoded via read_fields")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::field_type::FieldType;
    use crate::schema::model::{Field, FieldModel, Schema};
    use crate::wire::bits::Writer;

    fn schema_for(base_type: &str, bit_count: Option<i32>) -> (Schema, usize) {
        let mut schema = Schema::new();
        let sid = schema.new_serializer("Test".into());
        let fid = schema.fields.len();
        schema.fields.push(Field {
            var_name: "m_transform".into(),
            name: "m_transform".into(),
            var_type: base_type.into(),
            send_node: String::new(),
            serializer_name: String::new(),
            encoder: String::new(),
            encode_flags: None,
            bit_count,
            low_value: Some(0.0),
            high_value: Some(1.0),
            field_type: FieldType {
                base_type: base_type.into(),
                generic_type: None,
                pointer: false,
                count: 0,
            },
            serializer: None,
            model: FieldModel::Simple,
            poly_types: Vec::new(),
            poly_serializer_id: -1,
            decoder: None,
            base_decoder: None,
            child_decoder: None,
        });
        schema.set_model(fid, FieldModel::Simple);
        schema.add_field(sid, fid);
        (schema, fid)
    }

    #[test]
    fn ctransform_reads_six_floats_and_preserves_following_bit_position() {
        let (schema, fid) = schema_for("CTransform", None);
        let dec = schema.fields[fid].decoder.as_ref().expect("decoder");
        assert!(matches!(dec, Decoder::Vector { n: 6, .. }));

        let floats = [1.5f32, -2.25, 3.125, 0.5, -0.75, 42.0];
        let mut w = Writer::new();
        for f in floats {
            w.put(f.to_bits() as u64, 32);
        }
        w.put(0xBEEF, 16);
        let mut r = Reader::new(&w.out);
        let v = dec.decode(&mut r).expect("decode CTransform");
        match v {
            Value::VecN(vals) => assert_eq!(vals, floats.to_vec()),
            other => panic!("expected VecN(6), got {other:?}"),
        }
        assert_eq!(
            r.bit_pos(),
            6 * 32,
            "CTransform must consume exactly 192 bits"
        );
        assert_eq!(r.read_bits(16).unwrap(), 0xBEEF);

        // 4 floats (the old buggy consumption width) is not a complete CTransform.
        let mut short_w = Writer::new();
        for f in &floats[..4] {
            short_w.put(f.to_bits() as u64, 32);
        }
        let mut short_r = Reader::new(&short_w.out);
        assert!(dec.decode(&mut short_r).is_err());
    }

    #[test]
    fn ctransform_quantized_components_read_exact_bit_count() {
        let (schema, fid) = schema_for("CTransform", Some(10));
        let dec = schema.fields[fid].decoder.as_ref().expect("decoder");
        let mut w = Writer::new();
        for code in 0..6u64 {
            w.put(100 + code, 10);
        }
        w.put(1, 3);
        let mut r = Reader::new(&w.out);
        let v = dec.decode(&mut r).expect("decode quantized CTransform");
        assert!(matches!(v, Value::VecN(ref vals) if vals.len() == 6));
        assert_eq!(r.bit_pos(), 60);
        assert_eq!(r.read_bits(3).unwrap(), 1);
    }
}
