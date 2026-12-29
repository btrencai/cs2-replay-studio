//! Write walk (Go `walk(in, "write")` + `stream.packet` rewrite path).
//!
//! Produces a new DEM where the selected player's loadout edits are applied.
//! Frames are streamed via `FrameIter`; unchanged frames (including compressed
//! bodies) are copied verbatim from the source without re-encoding.

use std::collections::{HashMap, HashSet};

use super::frame::{raw_frames_iter, FrameKind, HEADER_LEN};
use super::walk::{check_spans, decode_flattened_send_tables, read_string_tables_checked};
use crate::entity::state::{on_packet_entities_traced, EntityStore, FieldSpan};
use crate::limits;
use crate::rewrite::apply::apply_items;
use crate::rewrite::edits::WriteState;
use crate::rewrite::end_match::end_items;
use crate::schema::model::Schema;
use crate::types::Selection;
use crate::wire::bits::Reader;
use crate::wire::protobuf::{append_varint, get_pb, set_pb};
use crate::wire::snappy;

pub struct WriteWalkResult {
    pub out: Vec<u8>,
    pub changed_any: bool,
    /// Go `assertions`: one per applied change set (read-back audit input).
    pub assertions: Vec<crate::rewrite::apply::Assertion>,
}

/// Go `replaceSpans(body, blob)`: set field 7 = entity data, field 13 = sizes.
fn replace_spans(body: &[u8], blob: &[u8], spans: &[FieldSpan]) -> Result<Vec<u8>, String> {
    let mut sizes: Vec<u8> = Vec::new();
    for v in spans {
        append_varint(&mut sizes, v.nbits as u64);
    }
    let b = set_pb(body, 7, blob).map_err(|e| e.to_string())?;
    set_pb(&b, 13, &sizes).map_err(|e| e.to_string())
}

/// Write-walk state (schema/parse accumulators).
struct WalkCtx {
    ws: WriteState,
    server: Option<crate::wire::CsvcMsgServerInfo>,
    send: Vec<u8>,
    classes: Option<crate::wire::CDemoClassInfo>,
    baselines: HashMap<i32, Vec<u8>>,
    schema: Option<Schema>,
    schema_dirty: bool,
    baselines_dirty: bool,
    store: EntityStore,
    /// Go `assertions` — the read-back audit records.
    assertions: Vec<crate::rewrite::apply::Assertion>,
}

impl WalkCtx {
    /// Build a fresh schema when none exists or schema inputs changed, and
    /// refresh entity baselines when string tables updated them. Ordinary
    /// packets never trigger a rebuild once state is up to date.
    fn ensure_schema(&mut self) -> Result<(), String> {
        if self.schema.is_some() && !self.schema_dirty {
            if self.baselines_dirty {
                self.store.baselines = self.baselines.clone();
                self.baselines_dirty = false;
            }
            return Ok(());
        }
        let mut s = Schema::new();
        if let Some(si) = &self.server {
            s.on_server_info(si);
        }
        if let Some(msg) = decode_flattened_send_tables(&self.send)? {
            s.parse_flattened_serializer(&msg)?;
        }
        if let Some(ci) = &self.classes {
            s.on_demo_class_info(ci);
        }
        self.schema = Some(s);
        self.store.baselines = self.baselines.clone();
        self.schema_dirty = false;
        self.baselines_dirty = false;
        Ok(())
    }

    /// Rewrite a `CSVCMsg_PacketEntities`-style message body (field 3 stream).
    /// Returns new body bytes when something changed.
    fn packet(&mut self, body: &[u8]) -> Result<Option<Vec<u8>>, String> {
        let Some(data) = get_pb(body, 3) else {
            return Ok(None);
        };
        let mut r = Reader::new(data);
        let mut w = crate::wire::bits::Writer::new();
        let mut prev = 0usize;

        loop {
            if (data.len() as i64) * 8 - r.bit_pos() < 14 {
                break;
            }
            let mt = r.read_ubit_var().map_err(|e| e.to_string())?;
            let size_start = r.bit_pos();
            let size = r.read_var_uint32().map_err(|e| e.to_string())?;
            let j = r.bit_pos();
            if (size as i64) * 8 + j > (data.len() as i64) * 8 {
                return Err(format!("bad msg {mt} size {size}"));
            }

            if (mt != 40 && mt != 55 && mt != 375) || (mt == 40 && self.server.is_some()) {
                // Advance over unmodified messages without allocating per-message
                // Vecs (and skip duplicate ServerInfo after the first, as Go did).
                r.skip_bytes(size as usize).map_err(|e| e.to_string())?;
                continue;
            }
            let raw = r
                .read_bytes_owned(size as usize)
                .map_err(|e| e.to_string())?;
            let mut rep: Option<Vec<u8>> = None;

            match mt {
                40 => {
                    // Only the first ServerInfo reaches this branch (duplicates skipped above).
                    let si =
                        <crate::wire::CsvcMsgServerInfo as prost::Message>::decode(raw.as_slice())
                            .map_err(|e| format!("CSVCMsg_ServerInfo 解码失败：{e}"))?;
                    self.server = Some(si);
                    if self.schema.is_some() {
                        self.schema_dirty = true;
                    }
                }
                55 => {
                    self.ensure_schema()?;
                    let m: crate::wire::CsvcMsgPacketEntities =
                        prost::Message::decode(raw.as_slice()).map_err(|e| e.to_string())?;
                    let sc = self
                        .schema
                        .as_ref()
                        .ok_or_else(|| "缺少实体 Schema".to_string())?;
                    let pvs = m.has_pvs_vis_bits_deprecated.unwrap_or(0) > 0;
                    let mut dec = on_packet_entities_traced(sc, &mut self.store, &m, pvs)?;
                    check_spans(&m, &dec.spans)?;
                    // Same 1-based entity-packet ordinal as walk's stats.entity_packets
                    // and ObserveState::packets (keys stored in obs.drops).
                    self.ws.packets = self
                        .ws
                        .packets
                        .checked_add(1)
                        .ok_or_else(|| "实体包计数溢出".to_string())?;
                    let packet = self.ws.packets;
                    if let Some(new_entity_data) = apply_items(
                        &mut self.ws,
                        sc,
                        &self.store,
                        &m,
                        &mut dec.spans,
                        &dec.deltas,
                        dec.end_ent_bits as usize,
                        packet,
                        &mut self.assertions,
                    )? {
                        rep = Some(replace_spans(&raw, &new_entity_data, &dec.spans)?);
                    }
                }
                375 => {
                    if let Some(x) = end_items(&raw, self.ws.me, &self.ws.palette) {
                        rep = Some(x);
                    }
                }
                _ => {}
            }

            if let Some(rep) = rep {
                w.span(data, prev, size_start as usize)
                    .map_err(|e| e.to_string())?;
                w.uvar(rep.len() as u64);
                w.span(&rep, 0, rep.len() * 8).map_err(|e| e.to_string())?;
                prev = r.bit_pos() as usize;
            }
        }

        if prev != 0 {
            // Go: w.span(data, prev, bpos(r)) — `bpos(r)` is where the message loop stopped,
            // not the end of the buffer (the last <14 bits are trailing padding).
            w.span(data, prev, r.bit_pos() as usize)
                .map_err(|e| e.to_string())?;
            return set_pb(body, 3, &w.out).map(Some).map_err(|e| e.to_string());
        }
        Ok(None)
    }
}

/// The write walk. `me` = steam id, `palette` = (team, item) -> selection.
pub fn write_demo(
    data: &[u8],
    me: i64,
    palette: HashMap<(i32, i32), Selection>,
) -> Result<WriteWalkResult, String> {
    write_progress(data, me, palette, &HashSet::new(), &mut |_| {})
}

/// Write with pre-collected drop records (`ObserveState::drops`, keyed by
/// `(entity_packet_ordinal, entity_index)` from the inspect pass).
pub(crate) fn write_progress(
    data: &[u8],
    me: i64,
    palette: HashMap<(i32, i32), Selection>,
    drops: &HashSet<(usize, i32)>,
    progress: &mut dyn FnMut(usize),
) -> Result<WriteWalkResult, String> {
    // Parse header before slicing the 16-byte prefix (also validates magic/offsets).
    let hdr = super::frame::parse_header(data)?;
    let mut baselines: HashMap<i32, Vec<u8>> = HashMap::new();

    // Pass 1: collect instance baselines from FullSnapshot string tables
    // (Go walk's first loop); only snapshot frames are decompressed here.
    for item in raw_frames_iter(data)? {
        let fr = item?;
        if fr.kind == FrameKind::FullSnapshot {
            let body = fr.expand()?;
            if let Some(t) = get_pb(&body, 1) {
                read_string_tables_checked(t, &mut baselines)?;
            }
        }
    }

    let mut ws = WriteState::new(me, palette);
    ws.drops = drops.clone();

    let mut ctx = WalkCtx {
        ws,
        server: None,
        send: Vec::new(),
        classes: None,
        baselines,
        schema: None,
        schema_dirty: false,
        baselines_dirty: false,
        store: EntityStore::new(),
        assertions: Vec::new(),
    };

    let mut out: Vec<u8> = Vec::with_capacity(data.len().min(limits::MAX_OUTPUT));
    out.extend_from_slice(&data[..HEADER_LEN]);

    let iter = raw_frames_iter(data)?.with_offset_validation(&hdr);
    for item in iter {
        let fr = item?;
        progress(fr.pos);

        let mut rep: Option<Vec<u8>> = None;

        match fr.kind {
            FrameKind::SendTables => {
                let body = fr.expand()?;
                if let Some(p) = get_pb(&body, 1) {
                    if ctx.send.as_slice() != p {
                        ctx.send.clear();
                        ctx.send.extend_from_slice(p);
                        if ctx.schema.is_some() {
                            ctx.schema_dirty = true;
                        }
                    }
                }
            }
            FrameKind::ClassInfo => {
                let body = fr.expand()?;
                let ci = <crate::wire::CDemoClassInfo as prost::Message>::decode(&body[..])
                    .map_err(|e| format!("CDemoClassInfo 解码失败：{e}"))?;
                ctx.classes = Some(ci);
                if ctx.schema.is_some() {
                    ctx.schema_dirty = true;
                }
            }
            FrameKind::StringTables => {
                let body = fr.expand()?;
                if read_string_tables_checked(&body, &mut ctx.baselines)? {
                    ctx.baselines_dirty = true;
                }
            }
            FrameKind::Packet | FrameKind::Signon => {
                let body = fr.expand()?;
                rep = ctx.packet(&body)?;
            }
            FrameKind::FullSnapshot => {
                let body = fr.expand()?;
                if let Some(t) = get_pb(&body, 1) {
                    if read_string_tables_checked(t, &mut ctx.baselines)? {
                        ctx.baselines_dirty = true;
                    }
                }
                if let Some(nested) = get_pb(&body, 2) {
                    if let Some(new_nested) = ctx.packet(nested)? {
                        rep = Some(set_pb(&body, 2, &new_nested).map_err(|e| e.to_string())?);
                    }
                }
            }
            _ => {}
        }

        // Record the emitted frame's byte offset before appending so Info/Index
        // header fields can be updated inline without a post-pass scan.
        let start = out.len();
        if let Some(rep_body) = rep {
            // Rebuild frame: keep 0x40 set iff body was Snappy-compressed by us.
            let (cmd, body) = if fr.compressed {
                (fr.cmd | 0x40, snappy::compress(&rep_body)?)
            } else {
                (fr.cmd & !0x40, rep_body)
            };
            append_varint(&mut out, u64::from(cmd));
            append_varint(&mut out, fr.tick as u32 as u64);
            append_varint(&mut out, body.len() as u64);
            out.extend_from_slice(&body);
        } else {
            // Copy the original frame bytes verbatim (still compressed if it was).
            let raw = data
                .get(fr.pos..fr.next_pos)
                .ok_or_else(|| "回放帧切片越界。".to_string())?;
            out.extend_from_slice(raw);
        }

        if out.len() > limits::MAX_OUTPUT {
            return Err("回放输出超出大小上限。".into());
        }
        if fr.kind == FrameKind::Info {
            let off = u32::try_from(start).map_err(|_| "Info 偏移超出 32 位范围。".to_string())?;
            out.get_mut(8..12)
                .ok_or_else(|| "回放头部长度不足。".to_string())?
                .copy_from_slice(&off.to_le_bytes());
        } else if fr.kind == FrameKind::Index {
            let off = u32::try_from(start).map_err(|_| "Index 偏移超出 32 位范围。".to_string())?;
            out.get_mut(12..16)
                .ok_or_else(|| "回放头部长度不足。".to_string())?
                .copy_from_slice(&off.to_le_bytes());
        }
    }

    Ok(WriteWalkResult {
        out,
        changed_any: ctx.ws.changed_any,
        assertions: ctx.assertions,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_progress_short_header_and_bad_offsets_return_err() {
        // Too short for 16-byte header.
        assert!(write_demo(b"PBDEMS2", 0, HashMap::new()).is_err());
        assert!(write_progress(b"short", 0, HashMap::new(), &HashSet::new(), &mut |_| {}).is_err());

        // Valid magic + 16-byte header but bogus info_pos pointing outside buffer.
        let mut bad = b"PBDEMS2\0".to_vec();
        bad.extend_from_slice(&9999u32.to_le_bytes());
        bad.extend_from_slice(&0u32.to_le_bytes());
        bad.push(1);
        assert!(write_demo(&bad, 0, HashMap::new()).is_err());
    }

    fn push_frame(data: &mut Vec<u8>, cmd: u8, tick: i32, body: &[u8]) -> usize {
        let pos = data.len();
        append_varint(data, u64::from(cmd));
        append_varint(data, tick as u32 as u64);
        append_varint(data, body.len() as u64);
        data.extend_from_slice(body);
        pos
    }

    fn write_ubit_var_for_test(w: &mut crate::wire::bits::Writer, v: u32) {
        if v < 16 {
            w.put(u64::from(v), 6);
        } else if v < (16 + (1 << 4)) {
            w.put(u64::from((v & 15) | 0x10), 6);
            w.put(u64::from(v >> 4), 4);
        } else {
            w.put(u64::from((v & 15) | 0x20), 6);
            w.put(u64::from(v >> 4), 8);
        }
    }

    fn push_uvar_to_writer(w: &mut crate::wire::bits::Writer, mut x: u64) {
        loop {
            if x >= 0x80 {
                w.put(u64::from((x as u8) | 0x80), 8);
                x >>= 7;
            } else {
                w.put(x, 8);
                break;
            }
        }
    }

    fn packet_body_with_msgs(msgs: &[(u32, Vec<u8>)]) -> Vec<u8> {
        let mut w = crate::wire::bits::Writer::new();
        for (mt, raw) in msgs {
            write_ubit_var_for_test(&mut w, *mt);
            push_uvar_to_writer(&mut w, raw.len() as u64);
            w.span(raw, 0, raw.len() * 8).unwrap();
        }
        // w.out length is exact bytes for whole-byte messages aligned at byte 0;
        // ubitvar+varuint are byte-aligned in total length because span rewinds
        // whole bytes via bit positions.
        let mut field3 = vec![0x1au8]; // field 3, wire type 2
        append_varint(&mut field3, w.out.len() as u64);
        field3.extend_from_slice(&w.out);
        field3
    }

    #[test]
    fn inline_info_index_offsets_and_compression_flag() {
        let me: i64 = 76561198000000000;
        let mut eom = crate::wire::CcsUsrMsgEndOfMatchAllPlayersData {
            allplayerdata: Vec::new(),
            scene: None,
        };
        eom.allplayerdata.push(
            crate::wire::ccs_usr_msg_end_of_match_all_players_data::PlayerData {
                slot: None,
                xuid: Some(me as u64),
                name: None,
                teamnumber: Some(2),
                nomination: None,
                items: vec![crate::wire::CEconItemPreviewDataBlock {
                    defindex: Some(7),
                    ..Default::default()
                }],
                playercolor: None,
                isbot: None,
            },
        );
        let raw_eom = prost::Message::encode_to_vec(&eom);
        let field3 = packet_body_with_msgs(&[(375, raw_eom)]);

        let mut palette = HashMap::new();
        palette.insert(
            (2, 7),
            Selection {
                kit: 909123,
                seed: 17,
                wear: 0.25,
                ..Default::default()
            },
        );

        for compressed in [false, true] {
            let mut data = b"PBDEMS2\0".to_vec();
            data.extend_from_slice(&0u32.to_le_bytes());
            data.extend_from_slice(&0u32.to_le_bytes());

            let pkt_body = if compressed {
                snappy::compress(&field3).unwrap()
            } else {
                field3.clone()
            };
            let cmd = if compressed { 7 | 64 } else { 7 };
            push_frame(&mut data, cmd, 10, &pkt_body);
            let old_ip = push_frame(&mut data, 2, 11, &[0x0a, 0x00]);
            let old_xp = push_frame(&mut data, 15, 12, &[0x0a, 0x00]);
            data[8..12].copy_from_slice(&(old_ip as u32).to_le_bytes());
            data[12..16].copy_from_slice(&(old_xp as u32).to_le_bytes());

            let res = write_demo(&data, me, palette.clone()).expect("write ok");

            let mut actual_info = None;
            let mut actual_index = None;
            let mut saw_pkt_compressed = None;
            for item in raw_frames_iter(&res.out).unwrap() {
                let fr = item.unwrap();
                match fr.kind {
                    FrameKind::Packet => {
                        saw_pkt_compressed = Some(fr.compressed);
                        if fr.compressed {
                            assert_eq!(fr.cmd & 0x40, 0x40);
                        } else {
                            assert_eq!(fr.cmd & 0x40, 0);
                        }
                        let body = fr.expand().unwrap();
                        let stream = get_pb(&body, 3).expect("stream field 3");
                        assert!(!stream.is_empty());
                    }
                    FrameKind::Info => actual_info = Some(fr.pos),
                    FrameKind::Index => actual_index = Some(fr.pos),
                    _ => {}
                }
            }
            let h = super::super::frame::parse_header(&res.out).expect("header valid");
            assert_eq!(Some(h.info_pos), actual_info);
            assert_eq!(Some(h.index_pos), actual_index);
            assert_eq!(saw_pkt_compressed, Some(compressed));
            assert!(res.out.len() <= limits::MAX_OUTPUT);
        }
    }

    #[test]
    fn entity_packet_counter_matches_inspect_and_populates_ws_packets() {
        let m = crate::wire::CsvcMsgPacketEntities {
            updated_entries: Some(0),
            entity_data: Some(Vec::new()),
            serialized_entities: Some(Vec::new()),
            ..Default::default()
        };
        let raw_m = prost::Message::encode_to_vec(&m);
        let body = packet_body_with_msgs(&[(55, raw_m), (55, prost::Message::encode_to_vec(&m))]);

        // Direct write ctx counter (was stuck at 0 before fix).
        let mut ctx = WalkCtx {
            ws: WriteState::new(0, HashMap::new()),
            server: None,
            send: Vec::new(),
            classes: None,
            baselines: HashMap::new(),
            schema: None,
            schema_dirty: false,
            baselines_dirty: false,
            store: EntityStore::new(),
            assertions: Vec::new(),
        };
        ctx.packet(&body).expect("packet ok");
        assert_eq!(ctx.ws.packets, 2, "ws.packets must advance on mt=55");

        // Compare against read-only walk on a minimal container with these two packets.
        let mut data = b"PBDEMS2\0".to_vec();
        data.extend_from_slice(&0u32.to_le_bytes());
        data.extend_from_slice(&0u32.to_le_bytes());
        let hdr = crate::wire::CDemoFileHeader {
            demo_file_stamp: "PBDEMS2".into(),
            patch_version: Some(1),
            map_name: Some("de_test".into()),
        };
        push_frame(&mut data, 1, 0, &prost::Message::encode_to_vec(&hdr));
        let pkt_pos = push_frame(&mut data, 7, 1, &body);
        push_frame(&mut data, 2, 1, &[0x0a, 0x00]);
        let ip = data.len();
        // Fix header info_pos to the Info frame we just pushed:
        let info_frame_pos = pkt_pos + 3 + body.len();
        data[8..12].copy_from_slice(&(info_frame_pos as u32).to_le_bytes());
        let _ = (ip, info_frame_pos);

        let (info, stats, obs) = crate::demo::walk::inspect_info(&data).expect("inspect ok");
        assert_eq!(info.map, "de_test");
        assert_eq!(info.patch, 1);
        assert_eq!(stats.entity_packets, ctx.ws.packets);
        assert_eq!(obs.packets, stats.entity_packets);
        // Unchanged candidate has identical shape on re-inspect.
        let res = write_progress(&data, 0, HashMap::new(), &HashSet::new(), &mut |_| {})
            .expect("write ok");
        assert_eq!(res.out, data, "no-op write must copy frames byte-for-byte");
    }
}
