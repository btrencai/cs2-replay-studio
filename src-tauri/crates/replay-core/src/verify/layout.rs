//! Stage 6 verification: an independent layout-only walk over an entity
//! update, mirroring Go `verifyLayout` (layout.go).
//!
//! It advances the cursor by entity header + the serialized length table only
//! (no field decoders), compares with the spans from the normal decode path,
//! and builds the per-frame structural digest.

use crate::entity::state::FieldSpan;
use crate::wire::bits::Reader;
use crate::wire::CsvcMsgPacketEntities;
use crate::{ReplayError, Stage};

#[derive(Debug)]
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
    let data: &[u8] = m.entity_data.as_deref().unwrap_or_default();
    let b: &[u8] = m.serialized_entities.as_deref().unwrap_or_default();
    let mut r = Reader::new(data);
    let mut off = 0usize;
    let mut i = 0usize;
    let mut prev: i64 = -1;
    let mut frame: Vec<u8> = Vec::new();
    let mut headers = 0usize;

    crate::wire::protobuf::append_varint(&mut frame, tick as u32 as u64);
    crate::wire::protobuf::append_varint(&mut frame, kind as u64);
    crate::wire::protobuf::append_varint(&mut frame, m.updated_entries.unwrap_or(0) as u64);

    for _ in 0..m.updated_entries.unwrap_or(0) {
        let delta = i64::from(r.read_ubit_var().map_err(|e| e.to_string())?);
        prev = prev
            .checked_add(1)
            .and_then(|p| p.checked_add(delta))
            .filter(|&p| (0..=i64::from(i32::MAX)).contains(&p))
            .ok_or_else(|| {
                ReplayError::new(
                    Stage::Verify,
                    format!("entity index overflow (delta {delta})"),
                )
                .with_tick(tick)
                .to_string()
            })?;
        let cmd = r.read_bits(2).map_err(|e| e.to_string())? as i64;
        crate::wire::protobuf::append_varint(&mut frame, ((prev as u64) << 2) | (cmd as u64));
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
        let n_raw = crate::wire::protobuf::read_varint(b, &mut off).map_err(|e| e.to_string())?;
        let n = i64::try_from(n_raw).map_err(|_| {
            ReplayError::new(
                Stage::Verify,
                format!("serialized length {n_raw} exceeds i64::MAX"),
            )
            .with_tick(tick)
            .to_string()
        })?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::bits::Writer;
    use crate::wire::protobuf::append_varint;

    #[test]
    fn verify_layout_borrows_and_rejects_bad_offsets_and_lengths() {
        // Missing entity_data with declared entries -> clean Err (EOF), not panic.
        let m = CsvcMsgPacketEntities {
            updated_entries: Some(1),
            entity_data: None,
            serialized_entities: Some(vec![]),
            ..Default::default()
        };
        assert!(verify_layout(&m, &[], 8, 100, 7, 0).is_err());

        // One entity header (index 0, cmd 0, no pvs bits), but huge length varint
        // (> i64::MAX) in serialized_entities -> checked i64 conversion fails.
        let mut w = Writer::new();
        w.put(0, 6); // ubit_var 0 (index 0)
        w.put(0, 2); // cmd 0
        let mut lengths = Vec::new();
        append_varint(&mut lengths, u64::MAX);
        let m = CsvcMsgPacketEntities {
            updated_entries: Some(1),
            entity_data: Some(w.out.clone()),
            serialized_entities: Some(lengths),
            ..Default::default()
        };
        let spans = [FieldSpan {
            id: 0,
            begin: 8,
            nbits: 0,
        }];
        assert!(verify_layout(&m, &spans, 8, 100, 7, 10).is_err());

        // Truncated length-table varint -> Err from read_varint, no slice panic.
        let m_trunc = CsvcMsgPacketEntities {
            serialized_entities: Some(vec![0x80]),
            ..m.clone()
        };
        assert!(verify_layout(&m_trunc, &spans, 8, 100, 7, 10).is_err());

        // Overflowing index delta in layout walk -> checked Err with tick context.
        let mut w2 = Writer::new();
        w2.put(0x3f, 6);
        w2.put(0x0fffffff, 28); // ubit_var u32::MAX
        let m_idx = CsvcMsgPacketEntities {
            updated_entries: Some(1),
            entity_data: Some(w2.out),
            serialized_entities: Some(vec![]),
            ..Default::default()
        };
        let err = verify_layout(&m_idx, &[], 8, 42, 7, 0).expect_err("index overflow");
        assert!(err.contains("entity index overflow"), "err: {err}");
        assert!(err.contains("tick 42"), "tick context attached: {err}");

        // Empty packet (0 updated entries, 0 spans) still verifies cleanly.
        let m_empty = CsvcMsgPacketEntities {
            updated_entries: Some(0),
            entity_data: Some(Vec::new()),
            serialized_entities: Some(Vec::new()),
            ..Default::default()
        };
        let chk = verify_layout(&m_empty, &[], 8, 1, 7, 0).expect("empty layout ok");
        assert_eq!(chk.headers, 0);
    }
}
