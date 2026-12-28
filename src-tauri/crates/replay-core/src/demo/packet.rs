//! Message-stream reader for a `CSVCMsg_PacketEntities`-like body.
//!
//! Mirrors the loop in Go `stream.packet` (offline.go:243-256): the message
//! stream lives in proto field 3 of the frame body; each message is
//! `UBitVar(type)` + `varuint32(size)` + `size` bytes.

use crate::wire::bits::Reader;
use crate::wire::protobuf::get_pb;

/// Count messages in the message stream (no decoding of message bodies).
pub fn count_messages(body: &[u8]) -> usize {
    let Some(data) = get_pb(body, 3) else {
        return 0;
    };
    let mut r = Reader::new(data);
    let mut n = 0usize;
    while (data.len() as i64) * 8 - r.bit_pos() >= 14 {
        let Ok(_mt) = r.read_ubit_var() else { break };
        let Ok(size) = r.read_var_uint32() else { break };
        let after = r.bit_pos();
        if (size as i64) * 8 + after > (data.len() as i64) * 8 {
            break;
        }
        if r.read_bytes_owned(size as usize).is_err() {
            break;
        }
        n += 1;
    }
    n
}

/// Iterate message headers: (type, size, payload slice) until the stream ends.
pub fn messages(body: &[u8]) -> Vec<(u32, usize)> {
    let Some(data) = get_pb(body, 3) else {
        return Vec::new();
    };
    let mut r = Reader::new(data);
    let mut out = Vec::new();
    while (data.len() as i64) * 8 - r.bit_pos() >= 14 {
        let Ok(mt) = r.read_ubit_var() else { break };
        let Ok(size) = r.read_var_uint32() else { break };
        let after = r.bit_pos();
        if (size as i64) * 8 + after > (data.len() as i64) * 8 {
            break;
        }
        if r.read_bytes_owned(size as usize).is_err() {
            break;
        }
        out.push((mt, size as usize));
    }
    out
}
