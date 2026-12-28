//! Stage 6: `auditChanges`-equivalent read-back verification.
//!
//! After `write_demo` produced the candidate bytes and its `assertions`
//! (packet, entity, name -> expected value), re-decode the candidate from
//! scratch (a fresh Schema/EntityStore) and compare each written field from
//! the parsed entity state — not from the writer's cached structures.

use std::collections::HashMap;

use crate::demo::frame::{read_frames, FrameKind};
use crate::demo::walk::read_string_tables;
use crate::entity::lookup::{num, read_prop};
use crate::entity::state::{on_packet_entities, EntityStore};
use crate::rewrite::apply::Assertion;
use crate::rewrite::delta::SpecVal;
use crate::schema::model::Schema;
use crate::wire::bits::Reader;
use crate::wire::protobuf::get_pb;
use crate::wire::CsvcMsgPacketEntities;

/// Read-back audit: re-walk the candidate; for each assertion (at the same
/// `nPackets` counter as the write pass) compare the expected value.
pub fn verify_assertions(out: &[u8], assertions: &[Assertion]) -> Result<(), String> {
    let frames = read_frames(out)?;

    let mut server: Option<crate::wire::CsvcMsgServerInfo> = None;
    let mut send: Vec<u8> = Vec::new();
    let mut classes: Option<crate::wire::CDemoClassInfo> = None;
    let mut baselines: HashMap<i32, Vec<u8>> = HashMap::new();
    let mut schema: Option<Schema> = None;
    let mut store = EntityStore::new();

    let mut packets: usize = 0;
    let mut check_index: usize = 0;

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

        let bodies: Vec<&[u8]> = if fr.kind == FrameKind::FullSnapshot {
            get_pb(&fr.data, 2).into_iter().collect()
        } else if matches!(fr.kind, FrameKind::Packet | FrameKind::Signon) {
            vec![&fr.data[..]]
        } else {
            Vec::new()
        };

        for body in bodies {
            let Some(stream) = get_pb(body, 3) else {
                continue;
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
                if mt == 40 && server.is_none() {
                    server =
                        <crate::wire::CsvcMsgServerInfo as prost::Message>::decode(raw.as_slice())
                            .ok();
                }
                if mt != 55 {
                    continue;
                }
                let m: CsvcMsgPacketEntities =
                    prost::Message::decode(raw.as_slice()).map_err(|e| e.to_string())?;
                if schema.is_none() {
                    let mut s = Schema::new();
                    if let Some(si) = server.as_ref() {
                        s.on_server_info(si);
                    }
                    if !send.is_empty() {
                        let mut k = 0usize;
                        if let Ok(len) = crate::wire::protobuf::read_varint(&send, &mut k) {
                            let msg_bytes = &send[k..k + len as usize];
                            let msg: crate::wire::CsvcMsgFlattenedSerializer =
                                prost::Message::decode(msg_bytes).map_err(|e| e.to_string())?;
                            s.parse_flattened_serializer(&msg)?;
                        }
                    }
                    if let Some(ci) = classes.as_ref() {
                        s.on_demo_class_info(ci);
                    }
                    schema = Some(s);
                    store.baselines = baselines.clone();
                }
                let sc = schema.as_ref().unwrap();
                let pvs = m.has_pvs_vis_bits_deprecated.unwrap_or(0) > 0;
                let _spans = on_packet_entities(sc, &mut store, &m, pvs, None)?;
                packets += 1;

                while check_index < assertions.len() && assertions[check_index].packet == packets {
                    let a = &assertions[check_index];
                    check_index += 1;
                    let e = store
                        .entities
                        .get(&a.ent)
                        .ok_or_else(|| format!("回读时缺少实体 {}", a.ent))?;
                    for (field, want) in &a.changes {
                        let got: i64 = match want {
                            SpecVal::F(_bits) => {
                                // asBits(e.readProp(field)) — compare the float32 bit pattern
                                match read_prop(sc, e, field) {
                                    Some(crate::entity::field_state::Slot::Value(
                                        crate::schema::decoder::Value::F32(f),
                                    )) => f.to_bits() as i64,
                                    _ => -999999,
                                }
                            }
                            SpecVal::U(_) | SpecVal::S(_) | SpecVal::B(_) | SpecVal::Q(_) => {
                                if field.ends_with(".m_Attributes")
                                    || field.ends_with(".m_Attributes")
                                {
                                    // attribute list length: nvec(e, field)
                                    crate::entity::lookup::nvec(sc, e, field) as i64
                                } else {
                                    num(sc, e, field)
                                }
                            }
                        };
                        let want_v: i64 = match want {
                            SpecVal::F(b) => *b as i64,
                            SpecVal::U(v) | SpecVal::S(v) | SpecVal::B(v) | SpecVal::Q(v) => *v,
                        };
                        if got != want_v {
                            return Err(format!(
                                "回读数值不同 {} {} ({} / {})",
                                a.ent, field, got, want_v
                            ));
                        }
                    }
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
    Ok(())
}
