//! Whole-demo layout verification: re-walks the frame stream like `walk`
//! (decode via on_packet_entities for spans) and then runs `verify_layout`
//! for each entity packet.

use crate::demo::frame::{read_frames, FrameKind};
use crate::demo::walk::read_string_tables;
use crate::entity::state::EntityStore;
use crate::schema::model::Schema;
use crate::verify::layout::{verify_layout, LayoutCheck};
use crate::wire::bits::Reader;
use crate::wire::protobuf::get_pb;
use crate::wire::CsvcMsgPacketEntities;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct DemoShape {
    pub end_tick: i32,
    pub frames: usize,
    pub full: usize,
    pub entities: usize,
    pub packets: usize,
    pub lengths: usize,
    pub headers: usize,
    pub digest: [u8; 32],
}

pub struct VerifyResult {
    pub shape: DemoShape,
    pub digests: Vec<Vec<u8>>,
}

/// Build the same `DemoShape` that `verify_demo` produces from the stats of a
/// single fused inspect walk (which runs verify_layout per entity packet).
pub fn shape_from_stats(s: &crate::demo::walk::WalkStats) -> DemoShape {
    DemoShape {
        end_tick: s.end_tick,
        frames: s.frames,
        full: s.full_packets,
        entities: s.entities_seen,
        packets: s.entity_packets,
        lengths: s.spans,
        headers: s.headers,
        digest: s.digest,
    }
}

/// Re-walk the demo, verifying each entity packet's layout-only traversal.
pub fn verify_demo(data: &[u8]) -> Result<VerifyResult, String> {
    let frames = read_frames(data)?;
    let mut shape = DemoShape {
        frames: frames.len(),
        ..Default::default()
    };
    let mut digests: Vec<Vec<u8>> = Vec::new();

    let mut server: Option<crate::wire::CsvcMsgServerInfo> = None;
    let mut send: Vec<u8> = Vec::new();
    let mut classes: Option<crate::wire::CDemoClassInfo> = None;
    let mut baselines = std::collections::HashMap::new();
    let mut schema: Option<Schema> = None;
    let mut store = EntityStore::new();

    for fr in &frames {
        match fr.kind {
            FrameKind::SendTables => {
                if let Some(p) = get_pb(&fr.data, 1) {
                    send = p.to_vec();
                }
            }
            FrameKind::ClassInfo => {
                classes =
                    <crate::wire::CDemoClassInfo as prost::Message>::decode(fr.data.as_slice())
                        .ok();
            }
            FrameKind::StringTables => read_string_tables(&fr.data, &mut baselines),
            FrameKind::FullSnapshot => {
                if let Some(t) = get_pb(&fr.data, 1) {
                    read_string_tables(t, &mut baselines);
                }
            }
            _ => {}
        }

        if fr.kind == FrameKind::FullSnapshot {
            // snapshot packet is in field 2 (its own field 3 stream)
            if let Some(nested) = get_pb(&fr.data, 2) {
                verify_stream(
                    nested,
                    13,
                    fr.tick,
                    &mut server,
                    &send,
                    &classes,
                    &baselines,
                    &mut schema,
                    &mut store,
                    &mut shape,
                    &mut digests,
                )?;
            }
        } else if matches!(fr.kind, FrameKind::Packet | FrameKind::Signon) {
            verify_stream(
                &fr.data,
                fr.cmd & 63,
                fr.tick,
                &mut server,
                &send,
                &classes,
                &baselines,
                &mut schema,
                &mut store,
                &mut shape,
                &mut digests,
            )?;
        }

        shape.end_tick = fr.tick;
    }

    shape.digest = crate::verify::layout::header_digest(&digests);
    Ok(VerifyResult { shape, digests })
}

#[allow(clippy::too_many_arguments)]
fn verify_stream(
    body: &[u8],
    kind: u8,
    tick: i32,
    server: &mut Option<crate::wire::CsvcMsgServerInfo>,
    send: &[u8],
    classes: &Option<crate::wire::CDemoClassInfo>,
    baselines: &std::collections::HashMap<i32, Vec<u8>>,
    schema: &mut Option<Schema>,
    store: &mut EntityStore,
    shape: &mut DemoShape,
    digests: &mut Vec<Vec<u8>>,
) -> Result<(), String> {
    let Some(stream) = get_pb(body, 3) else {
        return Ok(());
    };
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
        let raw = r
            .read_bytes_owned(size as usize)
            .map_err(|e| e.to_string())?;
        match mt {
            40 => {
                if server.is_none() {
                    *server =
                        <crate::wire::CsvcMsgServerInfo as prost::Message>::decode(raw.as_slice())
                            .ok();
                }
            }
            55 => {
                let m: CsvcMsgPacketEntities =
                    prost::Message::decode(raw.as_slice()).map_err(|e| e.to_string())?;
                if schema.is_none() {
                    let mut s = Schema::new();
                    if let Some(si) = server.as_ref() {
                        s.on_server_info(si);
                    }
                    if !send.is_empty() {
                        let mut k = 0usize;
                        if let Ok(len) = crate::wire::protobuf::read_varint(send, &mut k) {
                            let msg_bytes = &send[k..k + len as usize];
                            let msg: crate::wire::CsvcMsgFlattenedSerializer =
                                prost::Message::decode(msg_bytes).map_err(|e| e.to_string())?;
                            s.parse_flattened_serializer(&msg)?;
                        }
                    }
                    if let Some(ci) = classes {
                        s.on_demo_class_info(ci);
                    }
                    *schema = Some(s);
                    store.baselines = baselines.clone();
                }
                let sc = schema.as_ref().unwrap();
                let pvs = m.has_pvs_vis_bits_deprecated.unwrap_or(0) > 0;
                let dec = crate::entity::state::on_packet_entities_traced(sc, store, &m, pvs)?;
                let spans = dec.spans;
                shape.packets += 1;
                shape.lengths += spans.len();
                shape.entities += m.updated_entries.unwrap_or(0) as usize;
                if kind == 13 {
                    shape.full += 1;
                }
                let end_bits = dec.end_ent_bits;
                let chk: LayoutCheck =
                    verify_layout(&m, &spans, sc.class_id_size, tick, kind as i32, end_bits)?;
                shape.headers += chk.headers;
                digests.push(chk.digest_bytes);
            }
            _ => {}
        }
    }
    Ok(())
}
