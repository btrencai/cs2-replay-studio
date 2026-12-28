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
            Decoder::Ammo => Ok(Value::I32(r.read_var_uint32()? as i32 - 1)),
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
                let mut v = [0f32; 4];
                for slot in v.iter_mut().take(*n) {
                    *slot = inner.decode(r)?.as_f32().unwrap_or(0.0);
                }
                if *n == 4 {
                    Ok(Value::Vec4(v))
                } else {
                    Ok(Value::Vec3([v[0], v[1], v[2]]))
                }
            }
            Decoder::FixedWidth { bits, kind } => match kind {
                FixedWidthKind::Raw => Ok(Value::U64(r.read_bits(*bits)? as u64)),
                FixedWidthKind::Signed => {
                    let shift = 32 - *bits;
                    Ok(Value::I32(((r.read_bits(*bits)? as i32) << shift) >> shift))
                }
                FixedWidthKind::Unsigned => Ok(Value::U64(r.read_bits(*bits)? as u64)),
            },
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
