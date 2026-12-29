//! Full DEM walk: drives the Schema + EntityStore over the frame stream
//! (the read-only "inspect" path). Mirrors Go offline.go `walk` with mode=inspect.
//!
//! Stage 3 checkpoint: decode every entity packet and verify the entity
//! length table (`CSVCMsg_PacketEntities.serialized_entities`) matches the
//! bit lengths actually consumed.

use std::collections::HashMap;

use sha2::{Digest, Sha256};

use super::frame::FrameKind;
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
        &HashMap<i32, Vec<u8>>,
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

/// Parse a `CDemoStringTables` into the `instancebaseline` map (empty string keys skipped).
pub fn read_string_tables(data: &[u8], baselines: &mut HashMap<i32, Vec<u8>>) {
    if let Ok(tt) = <crate::wire::CDemoStringTables as prost::Message>::decode(data) {
        for tab in &tt.tables {
            if tab.table_name.as_deref() == Some("instancebaseline") {
                for item in &tab.items {
                    let Some(s) = item.str.as_deref() else {
                        continue;
                    };
                    let Ok(id) = s.parse::<i32>() else { continue };
                    if let Some(v) = &item.data {
                        if !v.is_empty() {
                            baselines.insert(id, v.clone());
                        }
                    }
                }
            }
        }
    }
}

/// Read-only full walk. Returns stats; errors are strings (first desync location).
pub fn walk(data: &[u8]) -> Result<WalkStats, String> {
    let mut obs: Option<ObserveState> = None;
    walk_inner(data, &mut obs, None, &mut |_| {})
}

/// Inspect walk (stage 4): full read-only walk that also collects the
/// per-player "own" inventory and names (Go `Inspect`).
pub fn inspect(data: &[u8]) -> Result<(WalkStats, ObserveState), String> {
    let mut obs = Some(ObserveState::new());
    let stats = walk_inner(data, &mut obs, None, &mut |_| {})?;
    Ok((stats, obs.unwrap_or_default()))
}

/// Stage 4: full `ReplayInfo` (key, map, patch, players) — the shape the
/// desktop `import_match` returns as `info`.
pub fn inspect_info(
    data: &[u8],
) -> Result<(crate::types::ReplayInfo, WalkStats, ObserveState), String> {
    let (stats, obs) = inspect(data)?;
    finish_info(data, stats, obs)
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
    let stats = walk_inner(data, &mut obs, audit, progress)?;
    progress(data.len());
    finish_info(data, stats, obs.unwrap_or_default())
}

fn finish_info(
    data: &[u8],
    stats: WalkStats,
    obs: ObserveState,
) -> Result<(crate::types::ReplayInfo, WalkStats, ObserveState), String> {
    let key = format!("{:x}", Sha256::digest(data));
    let c = super::scan(data)?;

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

    Ok((
        crate::types::ReplayInfo {
            key,
            map: c.map,
            patch: c.patch,
            players,
        },
        stats,
        obs,
    ))
}

fn walk_inner(
    data: &[u8],
    obs: &mut Option<ObserveState>,
    audit: Option<&[crate::rewrite::apply::Assertion]>,
    progress: &mut dyn FnMut(usize),
) -> Result<WalkStats, String> {
    let frames = super::frame::read_frames(data)?;
    let mut stats = WalkStats {
        frames: frames.len(),
        ..Default::default()
    };

    let mut server: Option<crate::wire::CsvcMsgServerInfo> = None;
    let mut send: Vec<u8> = Vec::new();
    let mut classes: Option<crate::wire::CDemoClassInfo> = None;
    let mut baselines: HashMap<i32, Vec<u8>> = HashMap::new();
    let mut schema: Option<Schema> = None;
    let mut store = EntityStore::new();
    let mut want_new = false; // Go: s.net == nil initially
    let mut digest = Sha256::new();
    let mut check_index = 0usize;
    let assertions = audit.unwrap_or(&[]);

    let mut new_parser = |server: &Option<crate::wire::CsvcMsgServerInfo>,
                          send: &[u8],
                          classes: &Option<crate::wire::CDemoClassInfo>,
                          _baselines: &HashMap<i32, Vec<u8>>|
     -> Result<Schema, String> {
        let mut s = Schema::new();
        if let Some(si) = server {
            s.on_server_info(si);
        }
        if !send.is_empty() {
            let mut k = 0usize;
            if let Ok(len) = read_varint(send, &mut k) {
                let msg_bytes = &send[k..k + len as usize];
                let msg: crate::wire::CsvcMsgFlattenedSerializer =
                    prost::Message::decode(msg_bytes).map_err(|e| e.to_string())?;
                s.parse_flattened_serializer(&msg)?;
            }
        }
        if let Some(ci) = classes {
            s.on_demo_class_info(ci);
        }
        Ok(s)
    };

    for fr in &frames {
        progress(fr.pos);
        stats.end_tick = fr.tick;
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
            FrameKind::StringTables => {
                read_string_tables(&fr.data, &mut baselines);
            }
            FrameKind::FullSnapshot => {
                if let Some(t) = get_pb(&fr.data, 1) {
                    read_string_tables(t, &mut baselines);
                }
                stats.full_snapshots += 1;
            }
            _ => {}
        }

        if matches!(fr.kind, FrameKind::Packet | FrameKind::Signon) {
            // message stream in field 3
            if let Some(stream) = get_pb(&fr.data, 3) {
                walk_message_stream(
                    stream,
                    &mut server,
                    &mut schema,
                    &mut store,
                    &mut baselines,
                    &mut classes,
                    &send,
                    &mut stats,
                    &mut want_new,
                    &mut new_parser,
                    obs,
                    false,
                    fr.tick,
                    (fr.cmd & 63) as i32,
                    &mut digest,
                    assertions,
                    &mut check_index,
                )?;
            }
        } else if fr.kind == FrameKind::FullSnapshot {
            // full snapshot: field 2 is a nested packet body (with its own field 3 stream)
            if let Some(nested) = get_pb(&fr.data, 2) {
                if let Some(stream) = get_pb(nested, 3) {
                    walk_message_stream(
                        stream,
                        &mut server,
                        &mut schema,
                        &mut store,
                        &mut baselines,
                        &mut classes,
                        &send,
                        &mut stats,
                        &mut want_new,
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
    }

    if check_index != assertions.len() {
        return Err(format!(
            "回读断言未全部消费 ({}/{})",
            check_index,
            assertions.len()
        ));
    }
    stats.digest = digest.finalize().into();
    Ok(stats)
}

#[allow(clippy::too_many_arguments)]
fn walk_message_stream(
    stream: &[u8],
    server: &mut Option<crate::wire::CsvcMsgServerInfo>,
    schema: &mut Option<Schema>,
    store: &mut EntityStore,
    baselines: &mut HashMap<i32, Vec<u8>>,
    classes: &mut Option<crate::wire::CDemoClassInfo>,
    send: &[u8],
    stats: &mut WalkStats,
    want_new: &mut bool,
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
        let raw = r
            .read_bytes_owned(size as usize)
            .map_err(|e| e.to_string())?;
        stats.packets += 1;
        match mt {
            40 => {
                if server.is_none() {
                    *server =
                        <crate::wire::CsvcMsgServerInfo as prost::Message>::decode(raw.as_slice())
                            .ok();
                }
            }
            55 => {
                stats.entity_packets += 1;
                let m: CsvcMsgPacketEntities = match prost::Message::decode(raw.as_slice()) {
                    Ok(m) => m,
                    Err(e) => return Err(e.to_string()),
                };
                if *want_new || schema.is_none() {
                    *schema = Some(new_parser(server, send, classes, baselines)?);
                    store.baselines = baselines.clone();
                    *want_new = false;
                }
                if let Some(sc) = schema.as_ref() {
                    let pvs = m.has_pvs_vis_bits_deprecated.unwrap_or(0) > 0;
                    let mut collected: Vec<(i32, bool, Vec<Vec<i32>>)> = Vec::new();
                    {
                        let mut hook = |i: i32, created: bool, paths: &[Vec<i32>]| {
                            collected.push((i, created, paths.to_vec()));
                        };
                        let (spans, end_ent_bits): (Vec<FieldSpan>, i64) =
                            on_packet_entities_with_end(sc, store, &m, pvs, Some(&mut hook))?;
                        stats.spans += spans.len();
                        stats.entities_seen += m.updated_entries.unwrap_or(0) as usize;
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
