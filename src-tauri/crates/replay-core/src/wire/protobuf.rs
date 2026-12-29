//! Protobuf wire helpers: raw field lookup and in-place bytes-field replacement,
//! mirroring Go `getPB` / `setPB` / `vi` in offline.go.
//!
//! These operate on the raw wire format so unknown fields, repeated order and
//! explicit-zero distinctions are preserved — we only replace the target field.

use super::WireError;
use crate::limits::checked_add;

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
            checked_add(klen, n).ok_or(WireError::BadInput("field length overflow"))?
        }
        WIRE_FIXED64 => checked_add(klen, 8).ok_or(WireError::BadInput("field length overflow"))?,
        WIRE_BYTES => {
            let (len, n) = consume_varint(b, klen)?;
            let len_usize =
                usize::try_from(len).map_err(|_| WireError::BadInput("bytes length overflow"))?;
            checked_add(klen, n)
                .and_then(|s| checked_add(s, len_usize))
                .ok_or(WireError::BadInput("bytes length overflow"))?
        }
        WIRE_FIXED32 => checked_add(klen, 4).ok_or(WireError::BadInput("field length overflow"))?,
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
        if s == 63 && (c & 0x7f) > 1 {
            return Err(WireError::BadInput("varint overflows uint64"));
        }
        x |= ((c & 0x7f) as u64) << s;
        if c < 0x80 {
            let n = i
                .checked_sub(from)
                .ok_or(WireError::BadInput("varint offset underflow"))?;
            return Ok((x, n));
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
    let len_usize =
        usize::try_from(len).map_err(|_| WireError::BadInput("bytes length overflow"))?;
    let start = checked_add(from, n).ok_or(WireError::BadInput("bytes offset overflow"))?;
    let end = checked_add(start, len_usize).ok_or(WireError::Eof)?;
    let slice = b.get(start..end).ok_or(WireError::Eof)?;
    let consumed = checked_add(n, len_usize).ok_or(WireError::Eof)?;
    Ok((slice, consumed))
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
        rest = rest.get(l..)?;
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
            let cap = checked_add(b.len(), body.len())
                .ok_or(WireError::BadInput("protobuf message too large"))?;
            let mut out = Vec::with_capacity(cap);
            let key_end =
                checked_add(i, klen).ok_or(WireError::BadInput("protobuf offset overflow"))?;
            let next = checked_add(i, l).ok_or(WireError::BadInput("protobuf offset overflow"))?;
            let head = b.get(..key_end).ok_or(WireError::Eof)?;
            let tail = b.get(next..).ok_or(WireError::Eof)?;
            out.extend_from_slice(head);
            // AppendBytes: varint length + body.
            append_varint(&mut out, body.len() as u64);
            out.extend_from_slice(body);
            out.extend_from_slice(tail);
            return Ok(out);
        }
        i = checked_add(i, l).ok_or(WireError::BadInput("protobuf offset overflow"))?;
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
    *k = checked_add(*k, n).ok_or(WireError::BadInput("varint offset overflow"))?;
    Ok(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_varints_and_lengths_return_errors() {
        // Unterminated varint.
        assert!(consume_varint(&[0x80, 0x80], 0).is_err());
        // 11-byte overlong varint.
        assert!(consume_varint(&[0x80; 11], 0).is_err());
        // 10th byte overflows u64.
        let mut over = vec![0xFFu8; 9];
        over.extend_from_slice(&[0x7F, 0x00]);
        assert!(consume_varint(&over, 0).is_err());
        assert!(consume_varint(&[0x01], 5).is_err());

        // Length-delimited field declaring huge length (u64::MAX or > usize).
        for len_var in [
            vec![0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x01],
            vec![0x80, 0x80, 0x80, 0x80, 0x10], // 2^28? plus bigger below
            vec![0x80, 0x80, 0x80, 0x80, 0x80, 0x01], // 2^35
        ] {
            let mut msg = vec![0x0Au8]; // field 1, wire type 2
            msg.extend_from_slice(&len_var);
            assert!(consume_field(&msg).is_err(), "len_var={len_var:?}");
            assert!(get_pb(&msg, 1).is_none());
            assert!(set_pb(&msg, 1, b"x").is_err());
        }

        // Length prefix itself overflows on addition.
        let mut msg = vec![0x0A];
        msg.extend_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF, 0x0F]); // 0xFFFFFFFF
        msg.extend_from_slice(&[1, 2, 3]);
        assert!(consume_bytes(&msg, 1).is_err());
        assert!(get_pb(&msg, 1).is_none());
    }

    #[test]
    fn fixed_width_fields_respect_bounds() {
        assert!(consume_field(&[0x09, 1, 2]).is_err()); // fixed64 truncated
        assert!(consume_field(&[0x0D, 1, 2]).is_err()); // fixed32 truncated
        assert!(consume_field(&[0x0B]).is_err()); // group unsupported
        assert!(consume_field(&[0x07]).is_err()); // wire type 7 invalid
    }
}
