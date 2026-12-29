//! Whole-demo layout verification: re-walks the frame stream like `walk`
//! (decode via on_packet_entities for spans) and then runs `verify_layout`
//! for each entity packet.

use crate::demo::frame::{FrameIter, FrameKind};
use crate::entity::state::EntityStore;
use crate::schema::model::Schema;
use crate::verify::common::{
    absorb_frame_meta, decode_server_info, ensure_schema, next_stream_message, MT_PACKET_ENTITIES,
    MT_SERVER_INFO,
};
use crate::verify::layout::{verify_layout, LayoutCheck};
use crate::wire::bits::Reader;
use crate::wire::protobuf::get_pb;
use crate::wire::CsvcMsgPacketEntities;
use crate::{ReplayError, Stage};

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
    let mut shape = DemoShape::default();
    let mut digests: Vec<Vec<u8>> = Vec::new();

    let mut server: Option<crate::wire::CsvcMsgServerInfo> = None;
    let mut send: Vec<u8> = Vec::new();
    let mut classes: Option<crate::wire::CDemoClassInfo> = None;
    let mut baselines = std::collections::HashMap::new();
    let mut schema: Option<Schema> = None;
    let mut store = EntityStore::new();
    let mut schema_dirty = false;
    let mut baselines_dirty = false;

    for item in FrameIter::new(data)? {
        let fr = item?;
        shape.frames += 1;
        let frame_data = fr.expand()?;
        let (sd, bd) = absorb_frame_meta(
            fr.kind,
            fr.tick,
            frame_data.as_ref(),
            &mut send,
            &mut classes,
            &mut baselines,
        )?;
        schema_dirty |= sd;
        baselines_dirty |= bd;

        if fr.kind == FrameKind::FullSnapshot {
            // snapshot packet is in field 2 (its own field 3 stream)
            if let Some(nested) = get_pb(frame_data.as_ref(), 2) {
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
                    &mut schema_dirty,
                    &mut baselines_dirty,
                    &mut shape,
                    &mut digests,
                )?;
            }
        } else if matches!(fr.kind, FrameKind::Packet | FrameKind::Signon) {
            verify_stream(
                frame_data.as_ref(),
                fr.cmd & 63,
                fr.tick,
                &mut server,
                &send,
                &classes,
                &baselines,
                &mut schema,
                &mut store,
                &mut schema_dirty,
                &mut baselines_dirty,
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
    schema_dirty: &mut bool,
    baselines_dirty: &mut bool,
    shape: &mut DemoShape,
    digests: &mut Vec<Vec<u8>>,
) -> Result<(), String> {
    let Some(stream) = get_pb(body, 3) else {
        return Ok(());
    };
    let mut r = Reader::new(stream);
    while let Some((mt, raw)) = next_stream_message(&mut r, stream.len())? {
        match mt {
            MT_SERVER_INFO => {
                if decode_server_info(server, &raw)? {
                    *schema_dirty = true;
                }
            }
            MT_PACKET_ENTITIES => {
                let m: CsvcMsgPacketEntities =
                    prost::Message::decode(raw.as_slice()).map_err(|e| {
                        ReplayError::new(
                            Stage::Verify,
                            format!("PacketEntities decode failed: {e}"),
                        )
                        .with_tick(tick)
                        .to_string()
                    })?;
                let sc = ensure_schema(
                    schema,
                    store,
                    server,
                    send,
                    classes,
                    baselines,
                    schema_dirty,
                    baselines_dirty,
                )?;
                let pvs = m.has_pvs_vis_bits_deprecated.unwrap_or(0) > 0;
                let dec = crate::entity::state::on_packet_entities_traced(sc, store, &m, pvs)?;
                let spans = dec.spans;
                shape.packets += 1;
                shape.lengths += spans.len();
                shape.entities += usize::try_from(m.updated_entries.unwrap_or(0)).unwrap_or(0);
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
