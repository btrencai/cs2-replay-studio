//! Stage 3 validation: parse the real demo's FlattenedSerializer schema.
//!
//! Ignored unless REPLAY_CORE_DEMO is set (local sample).
//! Walks decompressed frames: kind 4 (SendTables) -> CSVCMsg_FlattenedSerializer -> Schema,
//! and kind 5 (ClassInfo) -> CDemoClassInfo -> classes.

use replay_core::demo::frame::FrameKind;
use replay_core::demo::read_frames;
use replay_core::schema::Schema;
use replay_core::wire::protobuf::{get_pb, read_varint};

#[test]
#[ignore = "set REPLAY_CORE_DEMO to a local CS2 demo file"]
fn parse_schema_from_local_demo() {
    let path = std::env::var("REPLAY_CORE_DEMO").expect("set REPLAY_CORE_DEMO");
    let data = std::fs::read(&path).expect("read demo");
    let frames = read_frames(&data).expect("read frames");

    let mut schema = Schema::new();
    let mut send_tables_frames = 0usize;
    let mut parsed_ok = 0usize;
    for fr in &frames {
        if fr.kind == FrameKind::SendTables {
            send_tables_frames += 1;
            if let Some(payload) = get_pb(&fr.data, 1) {
                let mut k = 0usize;
                if let Ok(len) = read_varint(payload, &mut k) {
                    if let Ok(len) = usize::try_from(len) {
                        if let Some(end) = k.checked_add(len) {
                            if let Some(msg_bytes) = payload.get(k..end) {
                                let msg: replay_core::wire::CsvcMsgFlattenedSerializer =
                                    prost::Message::decode(msg_bytes).unwrap_or_default();
                                match schema.parse_flattened_serializer(&msg) {
                                    Ok(()) => parsed_ok += 1,
                                    Err(e) => println!("parse error: {e}"),
                                }
                            }
                        }
                    }
                }
            }
        }
        if fr.kind == FrameKind::ClassInfo {
            if let Ok(ci) =
                <replay_core::wire::CDemoClassInfo as prost::Message>::decode(fr.data.as_slice())
            {
                schema.on_demo_class_info(&ci);
            }
        }
    }
    println!(
        "send_tables_frames={send_tables_frames} parsed_ok={parsed_ok} serializers={} fields={} classes={}",
        schema.serializers.len(),
        schema.fields.len(),
        schema.classes.len()
    );
    assert!(parsed_ok > 0, "expected at least one parsed schema");
    assert!(!schema.classes.is_empty(), "expected class info");
}
