//! Stage 6: `auditChanges`-equivalent read-back verification.
//!
//! After `write_demo` produced the candidate bytes and its `assertions`
//! (packet, entity, name -> expected value), re-decode the candidate from
//! scratch (a fresh Schema/EntityStore) and compare each written field from
//! the parsed entity state — not from the writer's cached structures.

use std::collections::HashMap;

use crate::demo::frame::{FrameIter, FrameKind};
use crate::entity::lookup::{num, read_prop};
use crate::entity::state::{on_packet_entities, EntityStore};
use crate::rewrite::apply::Assertion;
use crate::rewrite::delta::SpecVal;
use crate::schema::model::Schema;
use crate::verify::common::{
    absorb_frame_meta, decode_server_info, ensure_schema, next_stream_message, MT_PACKET_ENTITIES,
    MT_SERVER_INFO,
};
use crate::wire::bits::Reader;
use crate::wire::protobuf::get_pb;
use crate::wire::CsvcMsgPacketEntities;
use crate::{ReplayError, Stage};

/// Check the assertions due at the current packet count against a freshly
/// decoded entity store (the body of `auditChanges`).
pub fn audit_packet(
    schema: &Schema,
    store: &EntityStore,
    packets: usize,
    assertions: &[Assertion],
    check_index: &mut usize,
) -> Result<(), String> {
    while *check_index < assertions.len() && assertions[*check_index].packet == packets {
        let a = &assertions[*check_index];
        *check_index += 1;
        let e = store
            .entities
            .get(&a.ent)
            .ok_or_else(|| format!("回读时缺少实体 {}", a.ent))?;
        for (field, want) in &a.changes {
            let got: i64 = match want {
                SpecVal::F(_bits) => {
                    // asBits(e.readProp(field)) — compare the float32 bit pattern
                    match read_prop(schema, e, field) {
                        Some(crate::entity::field_state::Slot::Value(
                            crate::schema::decoder::Value::F32(f),
                        )) => f.to_bits() as i64,
                        _ => -999999,
                    }
                }
                SpecVal::U(_) | SpecVal::S(_) | SpecVal::B(_) | SpecVal::Q(_) => {
                    if field.ends_with(".m_Attributes") {
                        // attribute list length: nvec(e, field)
                        crate::entity::lookup::nvec(schema, e, field) as i64
                    } else {
                        num(schema, e, field)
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
    Ok(())
}

/// Read-back audit: re-walk the candidate; for each assertion (at the same
/// `nPackets` counter as the write pass) compare the expected value.
pub fn verify_assertions(out: &[u8], assertions: &[Assertion]) -> Result<(), String> {
    let mut server: Option<crate::wire::CsvcMsgServerInfo> = None;
    let mut send: Vec<u8> = Vec::new();
    let mut classes: Option<crate::wire::CDemoClassInfo> = None;
    let mut baselines: HashMap<i32, Vec<u8>> = HashMap::new();
    let mut schema: Option<Schema> = None;
    let mut store = EntityStore::new();
    let mut schema_dirty = false;
    let mut baselines_dirty = false;

    let mut packets: usize = 0;
    let mut check_index: usize = 0;

    for item in FrameIter::new(out)? {
        let fr = item?;
        let data = fr.expand()?;
        let (sd, bd) = absorb_frame_meta(
            fr.kind,
            fr.tick,
            data.as_ref(),
            &mut send,
            &mut classes,
            &mut baselines,
        )?;
        schema_dirty |= sd;
        baselines_dirty |= bd;

        let body = if fr.kind == FrameKind::FullSnapshot {
            get_pb(data.as_ref(), 2)
        } else if matches!(fr.kind, FrameKind::Packet | FrameKind::Signon) {
            Some(data.as_ref())
        } else {
            None
        };
        let Some(body) = body else {
            continue;
        };
        let Some(stream) = get_pb(body, 3) else {
            continue;
        };
        let mut r = Reader::new(stream);
        while let Some((mt, raw)) = next_stream_message(&mut r, stream.len())? {
            if mt == MT_SERVER_INFO {
                schema_dirty |= decode_server_info(&mut server, &raw)?;
            }
            if mt != MT_PACKET_ENTITIES {
                continue;
            }
            let m: CsvcMsgPacketEntities = prost::Message::decode(raw.as_slice()).map_err(|e| {
                ReplayError::new(Stage::Verify, format!("PacketEntities decode failed: {e}"))
                    .to_string()
            })?;
            let sc = ensure_schema(
                &mut schema,
                &mut store,
                &server,
                &send,
                &classes,
                &baselines,
                &mut schema_dirty,
                &mut baselines_dirty,
            )?;
            let pvs = m.has_pvs_vis_bits_deprecated.unwrap_or(0) > 0;
            let _spans = on_packet_entities(sc, &mut store, &m, pvs, None)?;
            packets += 1;
            audit_packet(sc, &store, packets, assertions, &mut check_index)?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entity::field_state::FieldState;
    use crate::entity::state::Entity;
    use crate::schema::decoder::Value;
    use crate::schema::field_type::FieldType;
    use crate::schema::model::{Field, FieldModel, ServerClass};
    use crate::wire::protobuf::append_varint;

    fn add_field(schema: &mut Schema, name: &str) -> usize {
        let fid = schema.fields.len();
        schema.fields.push(Field {
            var_name: name.into(),
            name: name.into(),
            var_type: "uint32".into(),
            send_node: String::new(),
            serializer_name: String::new(),
            encoder: String::new(),
            encode_flags: None,
            bit_count: None,
            low_value: None,
            high_value: None,
            field_type: FieldType {
                base_type: "uint32".into(),
                generic_type: None,
                pointer: false,
                count: 0,
            },
            serializer: None,
            model: FieldModel::VariableTable,
            poly_types: Vec::new(),
            poly_serializer_id: -1,
            decoder: None,
            base_decoder: None,
            child_decoder: None,
        });
        fid
    }

    #[test]
    fn audit_packet_m_attributes_uses_nested_length() {
        let attr_name = "m_EconGloves.m_NetworkedDynamicAttributes.m_Attributes";
        let mut schema = Schema::new();
        let sid = schema.new_serializer("Ser".into());
        let attr_fid = add_field(&mut schema, attr_name);
        schema.add_field(sid, attr_fid);
        let team_fid = add_field(&mut schema, "m_iTeamNum");
        schema.fields[team_fid].model = FieldModel::Simple;
        schema.add_field(sid, team_fid);
        schema.classes.insert(
            0,
            ServerClass {
                class_id: 0,
                name: "CCSPlayerPawn".into(),
                serializer: Some(sid),
                poly_count: 0,
            },
        );

        let mut state = FieldState::new();
        state.ensure_collection(&[0], 3);
        state.set(&[1], Value::U64(2));
        let mut entities = HashMap::new();
        entities.insert(
            5,
            Entity {
                index: 5,
                serial: 1,
                class_id: 0,
                active: true,
                state,
                poly_serializers: Vec::new(),
                budget_slots: 0,
            },
        );
        let store = EntityStore {
            entities,
            path_cache: Vec::new(),
            baselines: HashMap::new(),
        };

        let mut a = Assertion {
            packet: 1,
            ent: 5,
            changes: Default::default(),
        };
        a.changes.insert(attr_name.to_string(), SpecVal::U(3));
        a.changes.insert("m_iTeamNum".to_string(), SpecVal::U(2));
        let mut idx = 0;
        audit_packet(&schema, &store, 1, std::slice::from_ref(&a), &mut idx)
            .expect("matching attribute length and field value pass");
        assert_eq!(idx, 1);

        a.changes.insert(attr_name.to_string(), SpecVal::U(4));
        let mut idx2 = 0;
        assert!(audit_packet(&schema, &store, 1, &[a], &mut idx2).is_err());
    }

    #[test]
    fn ensure_schema_propagates_sendtables_slice_errors() {
        let mut schema = None;
        let mut store = EntityStore::new();
        // Varint length 10 followed by only 2 bytes -> must Err, schema stays None.
        let mut send = Vec::new();
        append_varint(&mut send, 10);
        send.extend_from_slice(&[1, 2]);
        let (mut sd, mut bd) = (false, false);
        assert!(ensure_schema(
            &mut schema,
            &mut store,
            &None,
            &send,
            &None,
            &HashMap::new(),
            &mut sd,
            &mut bd,
        )
        .is_err());
        assert!(schema.is_none());
    }
}
