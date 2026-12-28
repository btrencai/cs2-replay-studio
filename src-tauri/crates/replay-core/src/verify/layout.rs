//! Stage 6 verification: an independent layout-only walk over an entity
//! update, mirroring Go `verifyLayout` (layout.go).
//!
//! It advances the cursor by entity header + the serialized length table only
//! (no field decoders), compares with the spans from the normal decode path,
//! and builds the per-frame structural digest.

use crate::entity::state::FieldSpan;
use crate::wire::bits::Reader;
use crate::wire::CsvcMsgPacketEntities;

pub struct LayoutCheck {
    /// number of entity headers walked
    pub headers: usize,
    /// the per-frame structural digest input
    pub digest_bytes: Vec<u8>,
}

/// Go `verifyLayout`: walk the same entity packet using only the length table.
/// `spans` = spans from the regular decode (from `on_packet_entities*`),
/// `end_ent_bits` = end bit (= bpos after normal decode).
pub fn verify_layout(
    m: &CsvcMsgPacketEntities,
    spans: &[FieldSpan],
    class_id_size: u32,
    tick: i32,
    kind: i32,
    end_ent_bits: i64,
) -> Result<LayoutCheck, String> {
    let data = m.entity_data.clone().unwrap_or_default();
    let b = m.serialized_entities.clone().unwrap_or_default();
    let mut r = Reader::new(&data);
    let mut off = 0usize;
    let mut i = 0usize;
    let mut prev: i64 = -1;
    let mut frame: Vec<u8> = Vec::new();
    let mut headers = 0usize;

    crate::wire::protobuf::append_varint(&mut frame, tick as u32 as u64);
    crate::wire::protobuf::append_varint(&mut frame, kind as u64);
    crate::wire::protobuf::append_varint(&mut frame, m.updated_entries.unwrap_or(0) as u64);

    for _ in 0..m.updated_entries.unwrap_or(0) {
        prev += 1 + r.read_ubit_var().map_err(|e| e.to_string())? as i64;
        let cmd = r.read_bits(2).map_err(|e| e.to_string())? as i64;
        crate::wire::protobuf::append_varint(&mut frame, ((prev << 2) as u64) | (cmd as u64));
        headers += 1;
        if cmd & 1 == 1 {
            continue;
        }
        if cmd == 2 {
            let cl = r.read_bits(class_id_size).map_err(|e| e.to_string())?;
            let serial = r.read_bits(17).map_err(|e| e.to_string())?;
            let base = r.read_var_uint32().map_err(|e| e.to_string())?;
            for x in [cl, serial, base] {
                crate::wire::protobuf::append_varint(&mut frame, x as u64);
            }
        } else if m.has_pvs_vis_bits_deprecated.unwrap_or(0) != 0
            && r.read_bits(2).map_err(|e| e.to_string())? & 1 != 0
        {
            continue;
        }
        let n = crate::wire::protobuf::read_varint(&b, &mut off).map_err(|e| e.to_string())? as i64;
        if i >= spans.len()
            || n != spans[i].nbits
            || r.bit_pos() != spans[i].begin
            || prev != spans[i].id as i64
        {
            return Err(format!("invalid boundary tick {tick} id {prev}"));
        }
        i += 1;
        let mut n = n;
        while n >= 32 {
            r.read_bits(32).map_err(|e| e.to_string())?;
            n -= 32;
        }
        if n > 0 {
            r.read_bits(n as u32).map_err(|e| e.to_string())?;
        }
    }
    if off != b.len() || r.bit_pos() != end_ent_bits || i != spans.len() {
        return Err("end offset mismatch".into());
    }
    Ok(LayoutCheck {
        headers,
        digest_bytes: frame,
    })
}

/// sha256 of all per-frame digests (Go `headerSum.Sum(nil)`).
pub fn header_digest(parts: &[Vec<u8>]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    for p in parts {
        h.update(p);
    }
    h.finalize().into()
}
