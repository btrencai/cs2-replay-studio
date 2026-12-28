//! Write walk (Go `walk(in, "write")` + `stream.packet` rewrite path).
//!
//! Produces a new DEM where the selected player's loadout edits are applied.

use std::collections::HashMap;

use super::frame::{read_frames, FrameKind};
use super::walk::{check_spans, read_string_tables};
use crate::entity::state::{on_packet_entities_traced, EntityStore, FieldSpan};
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
    store: EntityStore,
    full_snapshot: bool,
    /// Go `nPackets` — increments per entity packet (checkSpans).
    packets: usize,
    /// Go `assertions` — the read-back audit records.
    assertions: Vec<crate::rewrite::apply::Assertion>,
}

impl WalkCtx {
    fn ensure_schema(&mut self) -> Result<(), String> {
        if self.schema.is_some() {
            return Ok(());
        }
        let mut s = Schema::new();
        if let Some(si) = &self.server {
            s.on_server_info(si);
        }
        if !self.send.is_empty() {
            let mut k = 0usize;
            if let Ok(len) = crate::wire::protobuf::read_varint(&self.send, &mut k) {
                let msg_bytes = &self.send[k..k + len as usize];
                let msg: crate::wire::CsvcMsgFlattenedSerializer =
                    prost::Message::decode(msg_bytes).map_err(|e| e.to_string())?;
                s.parse_flattened_serializer(&msg)?;
            }
        }
        if let Some(ci) = &self.classes {
            s.on_demo_class_info(ci);
        }
        self.schema = Some(s);
        self.store.baselines = self.baselines.clone();
        Ok(())
    }

    /// Rewrite a `CSVCMsg_PacketEntities`-style message body (field 3 stream).
    /// Returns new body bytes when something changed.
    fn packet(&mut self, body: &[u8]) -> Result<Option<Vec<u8>>, String> {
        let Some(data) = get_pb(body, 3) else {
            return Ok(None);
        };
        let data = data.to_vec();
        let mut r = Reader::new(&data);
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

            if mt != 40 && mt != 55 && mt != 375 {
                r.read_bytes_owned(size as usize)
                    .map_err(|e| e.to_string())?;
                continue;
            }
            let raw = r
                .read_bytes_owned(size as usize)
                .map_err(|e| e.to_string())?;
            let mut rep: Option<Vec<u8>> = None;

            match mt {
                40 => {
                    if self.server.is_none() {
                        self.server = <crate::wire::CsvcMsgServerInfo as prost::Message>::decode(
                            raw.as_slice(),
                        )
                        .ok();
                    }
                }
                55 => {
                    self.ensure_schema()?;
                    let m: crate::wire::CsvcMsgPacketEntities =
                        prost::Message::decode(raw.as_slice()).map_err(|e| e.to_string())?;
                    let sc = self.schema.as_ref().unwrap();
                    let pvs = m.has_pvs_vis_bits_deprecated.unwrap_or(0) > 0;
                    let mut dec = on_packet_entities_traced(sc, &mut self.store, &m, pvs)?;
                    check_spans(&m, &dec.spans)?;
                    self.packets += 1;
                    let packet = self.packets;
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
                w.span(&data, prev, size_start as usize)
                    .map_err(|e| e.to_string())?;
                w.uvar(rep.len() as u64);
                w.span(&rep, 0, rep.len() * 8).map_err(|e| e.to_string())?;
                prev = r.bit_pos() as usize;
            } else {
                // consume: we already advanced r via read_bytes_owned.
            }
        }

        if prev != 0 {
            // Go: w.span(data, prev, bpos(r)) — `bpos(r)` is where the message loop stopped,
            // not the end of the buffer (the last <14 bits are trailing padding).
            w.span(&data, prev, r.bit_pos() as usize)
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
    write_progress(data, me, palette, &mut |_| {})
}

pub(crate) fn write_progress(
    data: &[u8],
    me: i64,
    palette: HashMap<(i32, i32), Selection>,
    progress: &mut dyn FnMut(usize),
) -> Result<WriteWalkResult, String> {
    let frames = read_frames(data)?;

    // Pass 1: collect instance baselines (kind 13 string tables), Go walk's first loop.
    let mut baselines: HashMap<i32, Vec<u8>> = HashMap::new();
    for fr in &frames {
        if fr.kind == FrameKind::FullSnapshot {
            if let Some(t) = get_pb(&fr.data, 1) {
                read_string_tables(t, &mut baselines);
            }
        }
    }

    let mut ctx = WalkCtx {
        ws: WriteState::new(me, palette),
        server: None,
        send: Vec::new(),
        classes: None,
        baselines,
        schema: None,
        store: EntityStore::new(),
        full_snapshot: false,
        packets: 0,
        assertions: Vec::new(),
    };

    let mut out: Vec<u8> = Vec::with_capacity(data.len());
    out.extend_from_slice(&data[..16]);

    for (i, fr) in frames.iter().enumerate() {
        progress(fr.pos);
        let next_pos = frames.get(i + 1).map(|f| f.pos).unwrap_or(data.len());
        ctx.full_snapshot = fr.kind == FrameKind::FullSnapshot;

        match fr.kind {
            FrameKind::SendTables => {
                if let Some(p) = get_pb(&fr.data, 1) {
                    ctx.send = p.to_vec();
                }
            }
            FrameKind::ClassInfo => {
                ctx.classes =
                    <crate::wire::CDemoClassInfo as prost::Message>::decode(fr.data.as_slice())
                        .ok();
            }
            FrameKind::StringTables => {
                read_string_tables(&fr.data, &mut ctx.baselines);
            }
            _ => {}
        }

        let mut rep: Option<Vec<u8>> = None;

        if matches!(fr.kind, FrameKind::Packet | FrameKind::Signon) {
            rep = ctx.packet(&fr.data)?;
        } else if fr.kind == FrameKind::FullSnapshot {
            if let Some(t) = get_pb(&fr.data, 1) {
                read_string_tables(t, &mut ctx.baselines);
            }
            if let Some(nested) = get_pb(&fr.data, 2) {
                let nested = nested.to_vec();
                if let Some(new_nested) = ctx.packet(&nested)? {
                    rep = Some(set_pb(&fr.data, 2, &new_nested).map_err(|e| e.to_string())?);
                }
            }
        }

        if let Some(rep_body) = rep {
            // rebuild this frame with same cmd/tick, new size + body
            let body = if fr.compressed {
                snappy::compress(&rep_body)
            } else {
                rep_body
            };
            append_varint(&mut out, fr.cmd as u64);
            append_varint(&mut out, fr.tick as u32 as u64);
            append_varint(&mut out, body.len() as u64);
            out.extend_from_slice(&body);
        } else {
            // copy the original frame bytes verbatim
            out.extend_from_slice(&data[fr.pos..next_pos]);
        }
    }

    // Fix info/index offsets: find first frame of kind Info / Index in out.
    // The Go code sets them when emitting those frames: offset = len(out) at that point.
    // Recompute from the emitted stream: use the original offsets (positions unchanged
    // only if no earlier frame changed size!). Safer: scan out for the first Info/Index.
    let hdr = super::frame::parse_header(data)?;
    let _ = hdr;
    let mut i = 16usize;
    while i < out.len() {
        let start = i;
        let mut k = i;
        let cmd = crate::wire::protobuf::read_varint(&out, &mut k).map_err(|e| e.to_string())?;
        let _tick = crate::wire::protobuf::read_varint(&out, &mut k).map_err(|e| e.to_string())?;
        let sz =
            crate::wire::protobuf::read_varint(&out, &mut k).map_err(|e| e.to_string())? as usize;
        let kind = cmd & 63;
        if kind == 2 {
            out[8..12].copy_from_slice(&(start as u32).to_le_bytes());
        } else if kind == 15 {
            out[12..16].copy_from_slice(&(start as u32).to_le_bytes());
        }
        i = k + sz;
    }

    Ok(WriteWalkResult {
        out,
        changed_any: ctx.ws.changed_any,
        assertions: ctx.assertions,
    })
}
