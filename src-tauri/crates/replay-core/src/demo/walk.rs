//! Full DEM walk: drives the Schema + EntityStore over the frame stream
//! (the read-only "inspect" path). Mirrors Go offline.go `walk` with mode=inspect.
//!
//! Decodes every entity packet, verifies the entity length table
//! (`CSVCMsg_PacketEntities.serialized_entities`) against consumed bit lengths,
//! and streams frames through `FrameIter` so decompressed bodies are not buffered
//! for the whole demo at once.

use std::collections::HashMap;

use sha2::{Digest, Sha256};

use super::frame::{parse_header, raw_frames_iter, FrameKind, HEADER_LEN};
use crate::entity::state::{on_packet_entities_with_end, EntityStore, FieldSpan};
use crate::loadout::observe::ObserveState;
use crate::schema::model::Schema;
use crate::wire::protobuf::{get_pb, read_varint};
use crate::wire::CsvcMsgPacketEntities;

/// The closure that rebuilds a fresh Schema from accumulated send tables/class info.
type NewParserFn<'a> = dyn FnMut(
        &Option<crate::wire::CsvcMsgServerInfo>,
        &[u8],
        &Option<crate::wire::CDemoClassInfo>,
    ) -> Result<Schema, String>
    + 'a;

/// Walk result for stage 3 (read-only).
#[derive(Debug, Default)]
pub struct WalkStats {
    pub frames: usize,
    pub packets: usize,
    pub entity_packets: usize,
    pub full_snapshots: usize,
    pub spans: usize,
    pub entities_seen: usize,
    pub end_tick: i32,
    pub full_packets: usize,
    pub headers: usize,
    pub digest: [u8; 32],
}

/// Parse a `CDemoStringTables` into the `instancebaseline` map (empty string keys
/// skipped). Returns `true` when at least one baseline entry changed.
pub(crate) fn read_string_tables_checked(
    data: &[u8],
    baselines: &mut HashMap<i32, Vec<u8>>,
) -> Result<bool, String> {
    let tt = <crate::wire::CDemoStringTables as prost::Message>::decode(data)
        .map_err(|e| format!("CDemoStringTables 解码失败：{e}"))?;
    let mut changed = false;
    for tab in &tt.tables {
        if tab.table_name.as_deref() == Some("instancebaseline") {
            for item in &tab.items {
                let Some(s) = item.str.as_deref() else {
                    continue;
                };
                let Ok(id) = s.parse::<i32>() else { continue };
                if let Some(v) = &item.data {
                    if !v.is_empty()
                        && baselines.get(&id).map(|cur| cur.as_slice()) != Some(v.as_slice())
                    {
                        baselines.insert(id, v.clone());
                        changed = true;
                    }
                }
            }
        }
    }
    Ok(changed)
}

/// Parse a `CDemoStringTables` into the `instancebaseline` map (empty string keys skipped).
/// Lenient wrapper kept for external read-only callers; walk paths use
/// `read_string_tables_checked` to surface malformed table errors.
pub fn read_string_tables(data: &[u8], baselines: &mut HashMap<i32, Vec<u8>>) {
    let _ = read_string_tables_checked(data, baselines);
}

/// Decode the `CSVCMsg_FlattenedSerializer` carried in a SendTables payload
/// (`field 1` of the frame): `[varint msg_len][protobuf bytes]`.
/// Checks varint success, non-negative/overflow-free length and slice bounds.
pub(crate) fn decode_flattened_send_tables(
    send: &[u8],
) -> Result<Option<crate::wire::CsvcMsgFlattenedSerializer>, String> {
    if send.is_empty() {
        return Ok(None);
    }
    let mut k = 0usize;
    let len_u64 = read_varint(send, &mut k).map_err(|e| format!("SendTables 长度头无效：{e}"))?;
    let len = usize::try_from(len_u64).map_err(|_| "SendTables 长度溢出。".to_string())?;
    let end = k
        .checked_add(len)
        .ok_or_else(|| "SendTables 长度溢出。".to_string())?;
    let msg_bytes = send
        .get(k..end)
        .ok_or_else(|| "SendTables 切片越界。".to_string())?;
    let msg: crate::wire::CsvcMsgFlattenedSerializer = prost::Message::decode(msg_bytes)
        .map_err(|e| format!("FlattenedSerializer 解码失败：{e}"))?;
    Ok(Some(msg))
}

/// Read-only full walk. Returns stats; errors are strings (first desync location).
pub fn walk(data: &[u8]) -> Result<WalkStats, String> {
    let mut obs: Option<ObserveState> = None;
    let (stats, _, _) = walk_inner(data, &mut obs, None, &mut |_| {})?;
    Ok(stats)
}

/// Inspect walk (stage 4): full read-only walk that also collects the
/// per-player "own" inventory and names (Go `Inspect`).
pub fn inspect(data: &[u8]) -> Result<(WalkStats, ObserveState), String> {
    let mut obs = Some(ObserveState::new());
    let (stats, _, _) = walk_inner(data, &mut obs, None, &mut |_| {})?;
    Ok((stats, obs.unwrap_or_default()))
}

/// Stage 4: full `ReplayInfo` (key, map, patch, players) — the shape the
/// desktop `import_match` returns as `info`.
pub fn inspect_info(
    data: &[u8],
) -> Result<(crate::types::ReplayInfo, WalkStats, ObserveState), String> {
    let mut obs = Some(ObserveState::new());
    let (stats, map, patch) = walk_inner(data, &mut obs, None, &mut |_| {})?;
    Ok(finish_info(
        data,
        stats,
        obs.unwrap_or_default(),
        map,
        patch,
    ))
}

/// `inspect_info` plus the write read-back audit, all in one walk: the
/// assertions are checked against the freshly decoded entity state at their
/// packet counters (Go `auditChanges` was part of the same layout walk).
pub fn inspect_info_audited(
    data: &[u8],
    assertions: &[crate::rewrite::apply::Assertion],
) -> Result<(crate::types::ReplayInfo, WalkStats, ObserveState), String> {
    inspect_progress(data, Some(assertions), &mut |_| {})
}

pub(crate) fn inspect_progress(
    data: &[u8],
    audit: Option<&[crate::rewrite::apply::Assertion]>,
    progress: &mut dyn FnMut(usize),
) -> Result<(crate::types::ReplayInfo, WalkStats, ObserveState), String> {
    let mut obs = Some(ObserveState::new());
    let (stats, map, patch) = walk_inner(data, &mut obs, audit, progress)?;
    progress(data.len());
    Ok(finish_info(
        data,
        stats,
        obs.unwrap_or_default(),
        map,
        patch,
    ))
}

fn finish_info(
    data: &[u8],
    stats: WalkStats,
    obs: ObserveState,
    map: String,
    patch: i32,
) -> (crate::types::ReplayInfo, WalkStats, ObserveState) {
    let key = format!("{:x}", Sha256::digest(data));

    let players: Vec<crate::types::Player> = obs
        .players()
        .into_iter()
        .map(|p| crate::types::Player {
            id: crate::types::SteamId(p.id as u64),
            name: p.name,
            own: p.own,
            slots: p.slots,
            skins: p.skins,
        })
        .collect();

    (
        crate::types::ReplayInfo {
            key,
            map,
            patch,
            players,
        },
        stats,
        obs,
    )
}

/// Map/patch from the `CDemoFileHeader` carried in the first Header (cmd kind 1)
/// frame, avoiding a second full decompression scan of the demo.
fn read_header_map_patch(data: &[u8]) -> Result<(String, i32), String> {
    let h = <crate::wire::CDemoFileHeader as prost::Message>::decode(data)
        .map_err(|e| format!("CDemoFileHeader 解码失败：{e}"))?;
    Ok((h.map_name.unwrap_or_default(), h.patch_version.unwrap_or(0)))
}

fn walk_inner(
    data: &[u8],
    obs: &mut Option<ObserveState>,
    audit: Option<&[crate::rewrite::apply::Assertion]>,
    progress: &mut dyn FnMut(usize),
) -> Result<(WalkStats, String, i32), String> {
    // Validate fixed header + Info/Index offsets without a second full scan.
    let hdr = parse_header(data)?;
    let iter = raw_frames_iter(data)?.with_offset_validation(&hdr);
    let mut stats = WalkStats::default();

    let mut server: Option<crate::wire::CsvcMsgServerInfo> = None;
    let mut send: Vec<u8> = Vec::new();
    let mut classes: Option<crate::wire::CDemoClassInfo> = None;
    let mut baselines: HashMap<i32, Vec<u8>> = HashMap::new();
    let mut schema: Option<Schema> = None;
    let mut store = EntityStore::new();
    let mut schema_dirty = false;
    let mut baselines_dirty = false;
    let mut map = String::new();
    let mut patch = 0i32;
    let mut saw_header = false;
    let mut seen_info = false;
    let mut seen_index = false;
    let mut digest = Sha256::new();
    let mut check_index = 0usize;
    let assertions = audit.unwrap_or(&[]);

    let mut new_parser = |server: &Option<crate::wire::CsvcMsgServerInfo>,
                          send: &[u8],
                          classes: &Option<crate::wire::CDemoClassInfo>|
     -> Result<Schema, String> {
        let mut s = Schema::new();
        if let Some(si) = server {
            s.on_server_info(si);
        }
        if let Some(msg) = decode_flattened_send_tables(send)? {
            s.parse_flattened_serializer(&msg)?;
        }
        if let Some(ci) = classes {
            s.on_demo_class_info(ci);
        }
        Ok(s)
    };

    for item in iter {
        let fr = item?;
        progress(fr.pos);
        stats.frames = stats.frames.saturating_add(1);
        if stats.frames == 1 && (fr.kind != FrameKind::Header || fr.pos != HEADER_LEN) {
            return Err("无法识别文件头。".into());
        }
        stats.end_tick = fr.tick;

        if fr.kind == FrameKind::Info {
            seen_info = true;
        } else if fr.kind == FrameKind::Index {
            seen_index = true;
        }

        match fr.kind {
            FrameKind::Header => {
                if saw_header || fr.pos != HEADER_LEN {
                    return Err("无法识别文件头。".into());
                }
                let body = fr.expand()?;
                let (m, p) = read_header_map_patch(&body)?;
                map = m;
                patch = p;
                saw_header = true;
            }
            FrameKind::SendTables => {
                let body = fr.expand()?;
                if let Some(p) = get_pb(&body, 1) {
                    if send.as_slice() != p {
                        send.clear();
                        send.extend_from_slice(p);
                        if schema.is_some() {
                            schema_dirty = true;
                        }
                    }
                }
            }
            FrameKind::ClassInfo => {
                let body = fr.expand()?;
                let ci = <crate::wire::CDemoClassInfo as prost::Message>::decode(&body[..])
                    .map_err(|e| format!("CDemoClassInfo 解码失败：{e}"))?;
                classes = Some(ci);
                if schema.is_some() {
                    schema_dirty = true;
                }
            }
            FrameKind::StringTables => {
                // CDemoStringTables frames (kind 6) and FullSnapshot field 1
                // carry the authoritative `instancebaseline` table in protobuf.
                // Ordinary CDemoPacket/Signon frames only carry field 3 (their
                // packed svc_UpdateStringTable bit streams are left skipped).
                let body = fr.expand()?;
                if read_string_tables_checked(&body, &mut baselines)? {
                    baselines_dirty = true;
                }
            }
            FrameKind::FullSnapshot => {
                let body = fr.expand()?;
                if let Some(t) = get_pb(&body, 1) {
                    if read_string_tables_checked(t, &mut baselines)? {
                        baselines_dirty = true;
                    }
                }
                stats.full_snapshots += 1;
                if let Some(nested) = get_pb(&body, 2) {
                    if let Some(stream) = get_pb(nested, 3) {
                        walk_message_stream(
                            stream,
                            &mut server,
                            &mut schema,
                            &mut store,
                            &mut baselines,
                            &mut baselines_dirty,
                            &classes,
                            &send,
                            &mut stats,
                            &mut schema_dirty,
                            &mut new_parser,
                            obs,
                            true,
                            fr.tick,
                            13,
                            &mut digest,
                            assertions,
                            &mut check_index,
                        )?;
                    }
                }
            }
            FrameKind::Packet | FrameKind::Signon => {
                let body = fr.expand()?;
                if let Some(stream) = get_pb(&body, 3) {
                    walk_message_stream(
                        stream,
                        &mut server,
                        &mut schema,
                        &mut store,
                        &mut baselines,
                        &mut baselines_dirty,
                        &classes,
                        &send,
                        &mut stats,
                        &mut schema_dirty,
                        &mut new_parser,
                        obs,
                        false,
                        fr.tick,
                        i32::from(fr.cmd & 63),
                        &mut digest,
                        assertions,
                        &mut check_index,
                    )?;
                }
            }
            _ => {}
        }
    }

    if !saw_header || !seen_info || (hdr.index_pos != 0 && !seen_index) {
        return Err("回放不完整或实体长度表校验失败。".into());
    }
    if check_index != assertions.len() {
        return Err(format!(
            "回读断言未全部消费 ({}/{})",
            check_index,
            assertions.len()
        ));
    }
    stats.digest = digest.finalize().into();
    Ok((stats, map, patch))
}

#[allow(clippy::too_many_arguments)]
fn walk_message_stream(
    stream: &[u8],
    server: &mut Option<crate::wire::CsvcMsgServerInfo>,
    schema: &mut Option<Schema>,
    store: &mut EntityStore,
    baselines: &mut HashMap<i32, Vec<u8>>,
    baselines_dirty: &mut bool,
    classes: &Option<crate::wire::CDemoClassInfo>,
    send: &[u8],
    stats: &mut WalkStats,
    schema_dirty: &mut bool,
    new_parser: &mut NewParserFn<'_>,
    obs: &mut Option<ObserveState>,
    full_snapshot: bool,
    tick: i32,
    kind: i32,
    digest: &mut Sha256,
    assertions: &[crate::rewrite::apply::Assertion],
    check_index: &mut usize,
) -> Result<(), String> {
    // Loop identical to Go stream.packet's message loop: ubitvar type, varuint size, bytes.
    use crate::wire::bits::Reader;
    let mut r = Reader::new(stream);
    loop {
        if (stream.len() as i64) * 8 - r.bit_pos() < 14 {
            break;
        }
        let Ok(mt) = r.read_ubit_var() else { break };
        let Ok(size) = r.read_var_uint32() else { break };
        let after = r.bit_pos();
        if (size as i64) * 8 + after > (stream.len() as i64) * 8 {
            break;
        }
        if mt != 40 && mt != 55 {
            // Skip non-schema/entity messages without allocating a Vec buffer.
            r.skip_bytes(size as usize).map_err(|e| e.to_string())?;
            stats.packets += 1;
            continue;
        }
        if mt == 40 && server.is_some() {
            // Keep compatibility: only the first ServerInfo is used/decoded.
            r.skip_bytes(size as usize).map_err(|e| e.to_string())?;
            stats.packets += 1;
            continue;
        }
        let raw = r
            .read_bytes_owned(size as usize)
            .map_err(|e| e.to_string())?;
        stats.packets += 1;
        match mt {
            40 => {
                let si = <crate::wire::CsvcMsgServerInfo as prost::Message>::decode(raw.as_slice())
                    .map_err(|e| format!("CSVCMsg_ServerInfo 解码失败：{e}"))?;
                *server = Some(si);
                if schema.is_some() {
                    *schema_dirty = true;
                }
            }
            55 => {
                stats.entity_packets += 1;
                let m: CsvcMsgPacketEntities =
                    prost::Message::decode(raw.as_slice()).map_err(|e| e.to_string())?;
                if schema.is_none() || *schema_dirty {
                    *schema = Some(new_parser(server, send, classes)?);
                    store.baselines = baselines.clone();
                    *schema_dirty = false;
                    *baselines_dirty = false;
                } else if *baselines_dirty {
                    // Baseline string-table update: refresh entity baselines for
                    // future entity creations without rebuilding the Schema or
                    // repeating the clone on ordinary packets.
                    store.baselines = baselines.clone();
                    *baselines_dirty = false;
                }
                if let Some(sc) = schema.as_ref() {
                    let pvs = m.has_pvs_vis_bits_deprecated.unwrap_or(0) > 0;
                    let collect_obs = obs.is_some();
                    let mut collected: Vec<(i32, bool, Vec<Vec<i32>>)> = Vec::new();
                    {
                        let mut hook = |i: i32, created: bool, paths: &[Vec<i32>]| {
                            if collect_obs {
                                collected.push((i, created, paths.to_vec()));
                            }
                        };
                        let (spans, end_ent_bits): (Vec<FieldSpan>, i64) = if collect_obs {
                            on_packet_entities_with_end(sc, store, &m, pvs, Some(&mut hook))?
                        } else {
                            on_packet_entities_with_end(sc, store, &m, pvs, None)?
                        };
                        stats.spans += spans.len();
                        stats.entities_seen += m.updated_entries.unwrap_or(0).max(0) as usize;
                        check_spans(&m, &spans)?;
                        let chk = crate::verify::layout::verify_layout(
                            &m,
                            &spans,
                            sc.class_id_size,
                            tick,
                            kind,
                            end_ent_bits,
                        )?;
                        stats.headers += chk.headers;
                        if full_snapshot {
                            stats.full_packets += 1;
                        }
                        digest.update(&chk.digest_bytes);
                    }
                    if let Some(ob) = obs.as_mut() {
                        // Same entity-packet ordinal as write_walk's ws.packets.
                        ob.packets = stats.entity_packets;
                        for (idx, created, paths) in &collected {
                            if let Some(e) = store.entities.get(idx) {
                                let cname = crate::loadout::ownership::e_class_name(sc, e);
                                if cname == crate::loadout::ownership::CTL {
                                    ob.observe_slots(sc, e, *created, paths);
                                    continue;
                                }
                                if crate::loadout::observe::watched_class(cname)
                                    && crate::loadout::observe::watch(sc, e, paths, *created)
                                {
                                    let d = crate::loadout::observe::DeltaLog {
                                        e_idx: *idx,
                                        created: *created,
                                        start: 0,
                                        paths: paths.clone(),
                                        names: Vec::new(),
                                    };
                                    ob.observe(sc, store, &d, full_snapshot);
                                }
                            }
                        }
                    }
                    crate::verify::changes::audit_packet(
                        sc,
                        store,
                        stats.entity_packets,
                        assertions,
                        check_index,
                    )?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// Go `checkSpans`: read the serialized entities length table (field 13) and
/// compare with the actually consumed field spans.
pub fn check_spans(m: &CsvcMsgPacketEntities, spans: &[FieldSpan]) -> Result<(), String> {
    let src = m.serialized_entities.as_deref().unwrap_or(&[]);
    if src.is_empty() && !spans.is_empty() {
        return Err("该版本缺少实体长度表，目前仅支持带长度表的完整 CS2 回放。".into());
    }
    let mut i = 0usize;
    for sp in spans {
        if i >= src.len() {
            return Err(format!(
                "missing entry {}, {} boundaries",
                sp.id,
                spans.len()
            ));
        }
        let val = read_varint(src, &mut i).map_err(|e| e.to_string())? as i64;
        if val != sp.nbits {
            return Err(format!(
                "entity {} length mismatch: {} != {}",
                sp.id, sp.nbits, val
            ));
        }
    }
    if i != src.len() {
        return Err(format!(
            "table tail {} bytes for {} entries {} updates",
            src.len() - i,
            spans.len(),
            m.updated_entries.unwrap_or(0)
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::protobuf::append_varint;

    #[test]
    fn send_tables_out_of_bounds_returns_err() {
        // Declares 100 bytes of payload but provides only 2.
        let mut send = Vec::new();
        append_varint(&mut send, 100);
        send.extend_from_slice(&[0x0a, 0x00]);
        assert!(decode_flattened_send_tables(&send).is_err());

        // Valid varint with valid empty FlattenedSerializer payload succeeds.
        let mut ok_send = Vec::new();
        append_varint(&mut ok_send, 0);
        let msg = decode_flattened_send_tables(&ok_send).unwrap().unwrap();
        assert!(msg.serializers.is_empty());

        assert!(decode_flattened_send_tables(&[]).unwrap().is_none());
        // Invalid varint header must be an error rather than silently skipped.
        assert!(decode_flattened_send_tables(&[0x80]).is_err());
    }

    #[test]
    fn walk_rejects_malformed_class_info_and_string_tables() {
        // Build a tiny container with a valid Header frame and malformed ClassInfo frame.
        let mut data = Vec::new();
        data.extend_from_slice(b"PBDEMS2\0");
        data.extend_from_slice(&0u32.to_le_bytes());
        data.extend_from_slice(&0u32.to_le_bytes());
        let hdr = crate::wire::CDemoFileHeader {
            demo_file_stamp: "PBDEMS2".into(),
            patch_version: Some(1),
            map_name: Some("de_t".into()),
        };
        let hbytes = prost::Message::encode_to_vec(&hdr);
        for (cmd, body) in [(1u8, hbytes.as_slice()), (5u8, &[0x0f, 0xff][..])] {
            append_varint(&mut data, u64::from(cmd));
            append_varint(&mut data, 0);
            append_varint(&mut data, body.len() as u64);
            data.extend_from_slice(body);
        }
        let info_pos = data.len();
        append_varint(&mut data, 2); // Info frame cmd=2
        append_varint(&mut data, 0);
        append_varint(&mut data, 2);
        data.extend_from_slice(&[0x0a, 0x00]);
        data[8..12].copy_from_slice(&(info_pos as u32).to_le_bytes());

        let err = walk(&data).unwrap_err();
        assert!(err.contains("CDemoClassInfo"), "{err}");

        // Malformed StringTables frame returns Err via checked walker.
        let mut baselines = HashMap::new();
        assert!(read_string_tables_checked(&[0x0f, 0xff], &mut baselines).is_err());
    }
}
