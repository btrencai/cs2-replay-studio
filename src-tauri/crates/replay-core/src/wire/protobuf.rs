//! Protobuf wire helpers: raw field lookup and in-place bytes-field replacement,
//! mirroring Go `getPB` / `setPB` / `vi` in offline.go.
//!
//! These operate on the raw wire format so unknown fields, repeated order and
//! explicit-zero distinctions are preserved — we only replace the target field.

use super::WireError;

pub const WIRE_VARINT: u8 = 0;
pub const WIRE_FIXED64: u8 = 1;
pub const WIRE_BYTES: u8 = 2;
pub const WIRE_START_GROUP: u8 = 3;
pub const WIRE_END_GROUP: u8 = 4;
pub const WIRE_FIXED32: u8 = 5;

/// Result of consuming one field: (field number, wire type, total length).
fn consume_field(b: &[u8]) -> Result<(u64, u8, usize), WireError> {
    let (key, klen) = consume_tag(b)?;
    let num = key >> 3;
    let wire_type = (key & 7) as u8;
    let l = match wire_type {
        WIRE_VARINT => {
            let (_, n) = consume_varint(b, klen)?;
            klen + n
        }
        WIRE_FIXED64 => klen + 8,
        WIRE_BYTES => {
            let (len, n) = consume_varint(b, klen)?;
            klen + n + len as usize
        }
        WIRE_FIXED32 => klen + 4,
        WIRE_START_GROUP | WIRE_END_GROUP => {
            return Err(WireError::BadInput("group not supported"))
        }
        _ => return Err(WireError::BadInput("invalid wire type")),
    };
    if l > b.len() {
        return Err(WireError::Eof);
    }
    Ok((num, wire_type, l))
}

/// Consume a varint starting at `from`; returns (value, number of bytes consumed).
pub fn consume_varint(b: &[u8], from: usize) -> Result<(u64, usize), WireError> {
    let mut x: u64 = 0;
    let mut s: u32 = 0;
    let mut i = from;
    while i < b.len() && s < 64 {
        let c = b[i];
        i += 1;
        if s < 64 {
            x |= ((c & 0x7f) as u64) << s;
        }
        if c < 0x80 {
            return Ok((x, i - from));
        }
        s += 7;
    }
    Err(WireError::BadInput("invalid varint"))
}

/// Consume just a tag at the start of `b`.
pub fn consume_tag(b: &[u8]) -> Result<(u64, usize), WireError> {
    consume_varint(b, 0)
}

/// Consume a length-delimited payload; returns (payload, bytes consumed after tag).
pub fn consume_bytes(b: &[u8], from: usize) -> Result<(&[u8], usize), WireError> {
    let (len, n) = consume_varint(b, from)?;
    let end = from + n + len as usize;
    if end > b.len() {
        return Err(WireError::Eof);
    }
    Ok((&b[from + n..end], n + len as usize))
}

/// Raw `getPB`: find the first occurrence of bytes field `id` and return its content.
pub fn get_pb(b: &[u8], id: u64) -> Option<&[u8]> {
    let mut rest = b;
    while !rest.is_empty() {
        let (num, t, l) = consume_field(rest).ok()?;
        if num == id && t == WIRE_BYTES {
            let (_, klen) = consume_tag(rest).ok()?;
            let (payload, _) = consume_bytes(rest, klen).ok()?;
            return Some(payload);
        }
        rest = &rest[l..];
    }
    None
}

/// Raw `setPB`: replace the first occurrence of bytes field `id` with `body`.
/// Mirrors Go behaviour (panics when the field is missing) → `None`.
pub fn set_pb(b: &[u8], id: u64, body: &[u8]) -> Result<Vec<u8>, WireError> {
    let mut i = 0;
    while i < b.len() {
        let (num, t, l) = consume_field(&b[i..])?;
        if num == id && t == WIRE_BYTES {
            let (_, klen) = consume_tag(&b[i..])?;
            let mut out = Vec::with_capacity(b.len() + body.len());
            out.extend_from_slice(&b[..i + klen]);
            // AppendBytes: varint length + body.
            append_varint(&mut out, body.len() as u64);
            out.extend_from_slice(body);
            out.extend_from_slice(&b[i + l..]);
            return Ok(out);
        }
        i += l;
    }
    Err(WireError::BadInput("field not found"))
}

pub fn append_varint(out: &mut Vec<u8>, mut x: u64) {
    while x >= 128 {
        out.push((x as u8) | 128);
        x >>= 7;
    }
    out.push(x as u8);
}

/// Go `vi`: read a uvarint from `b[*k..]` advancing `*k`; invalid → error.
pub fn read_varint(b: &[u8], k: &mut usize) -> Result<u64, WireError> {
    let (x, n) = consume_varint(b, *k)?;
    if n == 0 {
        return Err(WireError::BadInput("invalid varint"));
    }
    *k += n;
    Ok(x)
}
