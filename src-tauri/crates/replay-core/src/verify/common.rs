//! Shared helpers for the read-back and layout verification walks.
//!
//! Both verification passes walk the same frame metadata (send tables, class
//! info, string tables), build one `Schema` on the first entity packet, and
//! iterate the bit-packed message stream in field 3 of each packet body.

use std::collections::HashMap;

use prost::Message;

use crate::demo::frame::FrameKind;
use crate::demo::walk::read_string_tables_checked;
use crate::entity::state::EntityStore;
use crate::schema::model::Schema;
use crate::wire::bits::Reader;
use crate::wire::protobuf::{get_pb, read_varint};
use crate::wire::{CDemoClassInfo, CsvcMsgFlattenedSerializer, CsvcMsgServerInfo};
use crate::{ReplayError, Stage};

pub(crate) const MT_SERVER_INFO: u32 = 40;
pub(crate) const MT_PACKET_ENTITIES: u32 = 55;

/// Read a varint length followed by `len` bytes at `*pos`, advancing `*pos`.
/// All offset arithmetic uses `checked_add` and `.get()` so malformed lengths
/// return `Err` instead of overflowing `usize` or panicking on a slice index.
pub(crate) fn read_len_prefixed<'a>(buf: &'a [u8], pos: &mut usize) -> Result<&'a [u8], String> {
    let len = read_varint(buf, pos).map_err(|e| e.to_string())?;
    let len_usize = usize::try_from(len)
        .map_err(|_| format!("message length {len} exceeds addressable size"))?;
    let start = *pos;
    let end = start
        .checked_add(len_usize)
        .ok_or_else(|| format!("slice end overflow (start {start}, len {len_usize})"))?;
    let slice = buf.get(start..end).ok_or_else(|| {
        format!(
            "message slice {start}..{end} out of bounds (buffer len {})",
            buf.len()
        )
    })?;
    *pos = end;
    Ok(slice)
}

/// Parse the length-prefixed `CsvcMsgFlattenedSerializer` in `send` into `s`.
/// Malformed varints, out-of-range lengths and broken protobuf payloads all
/// propagate `Err` rather than silently skipping schema initialization.
pub(crate) fn parse_send_tables(send: &[u8], s: &mut Schema) -> Result<(), String> {
    if send.is_empty() {
        return Ok(());
    }
    let mut k = 0usize;
    let msg_bytes = read_len_prefixed(send, &mut k)?;
    let msg: CsvcMsgFlattenedSerializer = prost::Message::decode(msg_bytes).map_err(|e| {
        ReplayError::new(
            Stage::Schema,
            format!("FlattenedSerializer decode failed: {e}"),
        )
        .to_string()
    })?;
    s.parse_flattened_serializer(&msg)
}

/// Absorb per-frame schema-relevant metadata (send tables, class info, string
/// tables). Corrupted `CDemoClassInfo` is reported as an error instead of being
/// silently dropped via `decode(..).ok()`.
/// Returns `(schema_changed, baselines_changed)` for this frame.
pub(crate) fn absorb_frame_meta(
    kind: FrameKind,
    tick: i32,
    data: &[u8],
    send: &mut Vec<u8>,
    classes: &mut Option<CDemoClassInfo>,
    baselines: &mut HashMap<i32, Vec<u8>>,
) -> Result<(bool, bool), String> {
    let mut schema_changed = false;
    let mut baselines_changed = false;
    match kind {
        FrameKind::SendTables => {
            if let Some(p) = get_pb(data, 1) {
                if send.as_slice() != p {
                    send.clear();
                    send.extend_from_slice(p);
                    schema_changed = true;
                }
            }
        }
        FrameKind::ClassInfo => {
            let ci = CDemoClassInfo::decode(data).map_err(|e| {
                ReplayError::new(Stage::Schema, format!("CDemoClassInfo decode failed: {e}"))
                    .with_tick(tick)
                    .to_string()
            })?;
            *classes = Some(ci);
            schema_changed = true;
        }
        FrameKind::StringTables => {
            baselines_changed = read_string_tables_checked(data, baselines)?;
        }
        FrameKind::FullSnapshot => {
            if let Some(t) = get_pb(data, 1) {
                baselines_changed = read_string_tables_checked(t, baselines)?;
            }
        }
        _ => {}
    }
    Ok((schema_changed, baselines_changed))
}

/// Build the schema on first use or when schema inputs changed, and refresh
/// `store.baselines` when string tables updated baselines in between.
#[allow(clippy::too_many_arguments)]
pub(crate) fn ensure_schema<'a>(
    schema: &'a mut Option<Schema>,
    store: &mut EntityStore,
    server: &Option<CsvcMsgServerInfo>,
    send: &[u8],
    classes: &Option<CDemoClassInfo>,
    baselines: &HashMap<i32, Vec<u8>>,
    schema_dirty: &mut bool,
    baselines_dirty: &mut bool,
) -> Result<&'a Schema, String> {
    if schema.is_none() || *schema_dirty {
        let mut s = Schema::new();
        if let Some(si) = server.as_ref() {
            s.on_server_info(si);
        }
        parse_send_tables(send, &mut s)?;
        if let Some(ci) = classes.as_ref() {
            s.on_demo_class_info(ci);
        }
        store.baselines = baselines.clone();
        *schema = Some(s);
        *schema_dirty = false;
        *baselines_dirty = false;
    } else if *baselines_dirty {
        store.baselines = baselines.clone();
        *baselines_dirty = false;
    }
    schema
        .as_ref()
        .ok_or_else(|| ReplayError::new(Stage::Schema, "schema unavailable").to_string())
}

/// Advance `r` to the next message in a packet's bit stream.
/// Mirrors Go / `walk.rs`: stops (`Ok(None)`) when fewer than 14 bits remain or
/// the trailing header bytes are incomplete. Checked arithmetic guards the
/// declared message byte length.
pub(crate) fn next_stream_message(
    r: &mut Reader<'_>,
    stream_len: usize,
) -> Result<Option<(u32, Vec<u8>)>, String> {
    let total_bits = (stream_len as i64).saturating_mul(8);
    if total_bits - r.bit_pos() < 14 {
        return Ok(None);
    }
    let Ok(mt) = r.read_ubit_var() else {
        return Ok(None);
    };
    let Ok(size) = r.read_var_uint32() else {
        return Ok(None);
    };
    let after = r.bit_pos();
    let end_bits = i64::from(size)
        .checked_mul(8)
        .and_then(|bits| bits.checked_add(after));
    if end_bits.is_none_or(|end| end > total_bits) {
        return Ok(None);
    }
    let n = usize::try_from(size).map_err(|_| format!("message size {size} out of range"))?;
    let raw = r.read_bytes_owned(n).map_err(|e| e.to_string())?;
    Ok(Some((mt, raw)))
}

/// Decode `CsvcMsgServerInfo` (mt 40) once; propagate corrupt payload errors.
pub(crate) fn decode_server_info(
    server: &mut Option<CsvcMsgServerInfo>,
    raw: &[u8],
) -> Result<bool, String> {
    if server.is_none() {
        *server = Some(CsvcMsgServerInfo::decode(raw).map_err(|e| {
            ReplayError::new(Stage::Schema, format!("ServerInfo decode failed: {e}")).to_string()
        })?);
        return Ok(true);
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ensure_schema_tracks_baseline_and_schema_dirty_flags() {
        let mut schema = None;
        let mut store = EntityStore::new();
        let mut baselines = HashMap::from([(1i32, vec![1u8])]);
        let (mut sd, mut bd) = (false, false);
        ensure_schema(
            &mut schema,
            &mut store,
            &None,
            &[],
            &None,
            &baselines,
            &mut sd,
            &mut bd,
        )
        .expect("initial schema");
        assert_eq!(store.baselines.get(&1), Some(&vec![1u8]));

        // Baseline-only update must refresh store.baselines without a schema rebuild.
        if let Some(s) = schema.as_mut() {
            s.new_serializer("Sentinel".to_string());
        }
        let serializer_count = schema.as_ref().map(|s| s.serializers.len()).unwrap_or(0);
        baselines.insert(2, vec![2u8]);
        bd = true;
        ensure_schema(
            &mut schema,
            &mut store,
            &None,
            &[],
            &None,
            &baselines,
            &mut sd,
            &mut bd,
        )
        .expect("baseline refresh");
        assert_eq!(store.baselines.get(&2), Some(&vec![2u8]));
        assert_eq!(
            schema.as_ref().map(|s| s.serializers.len()),
            Some(serializer_count)
        );
        assert!(!bd);

        // Schema dirty rebuilds and adopts current baselines.
        sd = true;
        baselines.insert(3, vec![3u8]);
        ensure_schema(
            &mut schema,
            &mut store,
            &None,
            &[],
            &None,
            &baselines,
            &mut sd,
            &mut bd,
        )
        .expect("schema rebuild");
        assert_eq!(store.baselines.get(&3), Some(&vec![3u8]));
        assert_eq!(
            schema.as_ref().map(|s| s.serializers.len()),
            Some(0),
            "dirty schema rebuilds fresh Schema without sentinel"
        );
        assert!(!sd && !bd);
    }

    #[test]
    fn read_len_prefixed_rejects_oob_and_overflow_lengths() {
        // varint declaring 500 bytes but only 2 bytes present
        let mut buf = vec![0xf4, 0x03];
        buf.extend_from_slice(&[1, 2]);
        let mut pos = 0usize;
        assert!(read_len_prefixed(&buf, &mut pos).is_err());
        assert_eq!(
            pos, 2,
            "varint itself was consumed before failing bounds check"
        );

        // Huge varint length (u64::MAX-ish) must not wrap when adding to offset
        let huge = [0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f];
        let mut pos = 0usize;
        assert!(read_len_prefixed(&huge, &mut pos).is_err());

        // Valid slice still works and advances position exactly
        let ok = [3u8, 10, 20, 30, 1, 99];
        let mut pos = 0usize;
        assert_eq!(read_len_prefixed(&ok, &mut pos).unwrap(), &[10, 20, 30]);
        assert_eq!(pos, 4);
        assert_eq!(read_len_prefixed(&ok, &mut pos).unwrap(), &[99]);
        assert_eq!(pos, 6);
    }

    #[test]
    fn parse_send_tables_propagates_corrupt_varint_and_protobuf() {
        let mut s = Schema::new();
        // Unterminated varint: must Err, not silently skip
        assert!(parse_send_tables(&[0x80, 0x80], &mut s).is_err());
        // Valid length prefix but garbage protobuf payload: must Err
        let bad_pb = [4u8, 0xff, 0xff, 0xff, 0xff];
        assert!(parse_send_tables(&bad_pb, &mut s).is_err());
        // Empty send tables is allowed (matches schema builder behavior)
        assert!(parse_send_tables(&[], &mut s).is_ok());
    }

    #[test]
    fn decode_server_info_rejects_corrupt_message() {
        let mut server = None;
        // Tag with wire type 7 is invalid protobuf
        assert!(decode_server_info(&mut server, &[0x0f]).is_err());
        assert!(server.is_none());
    }
}
