//! Hardening tests for walk / write_walk / session boundaries that run without
//! external `.dem` fixture files.

use std::collections::HashMap;

use replay_core::demo::{inspect_info, walk, write_demo};
use replay_core::wire::bits::Writer;
use replay_core::wire::protobuf::append_varint;
use replay_core::wire::CsvcMsgPacketEntities;

fn push_frame(data: &mut Vec<u8>, cmd: u8, tick: i32, body: &[u8]) -> usize {
    let pos = data.len();
    append_varint(data, u64::from(cmd));
    append_varint(data, tick as u32 as u64);
    append_varint(data, body.len() as u64);
    data.extend_from_slice(body);
    pos
}

fn write_ubit_var(w: &mut Writer, v: u32) {
    if v < 16 {
        w.put(u64::from(v), 6);
    } else if v < 16 + (1 << 4) {
        w.put(u64::from((v & 15) | 0x10), 6);
        w.put(u64::from(v >> 4), 4);
    } else {
        w.put(u64::from((v & 15) | 0x20), 6);
        w.put(u64::from(v >> 4), 8);
    }
}

fn packet_body(msgs: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut w = Writer::new();
    for (mt, raw) in msgs {
        write_ubit_var(&mut w, *mt);
        let mut sz = Vec::new();
        append_varint(&mut sz, raw.len() as u64);
        for b in sz {
            w.put(u64::from(b), 8);
        }
        w.span(raw, 0, raw.len() * 8).unwrap();
    }
    let mut field3 = vec![0x1au8];
    append_varint(&mut field3, w.out.len() as u64);
    field3.extend_from_slice(&w.out);
    field3
}

fn minimal_container(extra_frames: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut data = b"PBDEMS2\0".to_vec();
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&0u32.to_le_bytes());

    let hdr = replay_core::wire::CDemoFileHeader {
        demo_file_stamp: "PBDEMS2".into(),
        patch_version: Some(4242),
        map_name: Some("de_hardening".into()),
    };
    push_frame(&mut data, 1, 0, &prost::Message::encode_to_vec(&hdr));
    extra_frames(&mut data);
    let info_pos = push_frame(&mut data, 2, 1, &[0x0a, 0x00]);
    data[8..12].copy_from_slice(&(info_pos as u32).to_le_bytes());
    data
}

#[test]
fn public_walk_and_write_reject_short_or_invalid_headers() {
    for short in [
        &b""[..],
        &b"PBDEMS2\0"[..],
        &b"PBDEMS2\0\x00\x00\x00\x00"[..],
        &b"NOTADEMO\x00\x00\x00\x00\x00\x00\x00\x00"[..],
    ] {
        assert!(walk(short).is_err());
        assert!(inspect_info(short).is_err());
        assert!(write_demo(short, 0, HashMap::new()).is_err());
    }

    // 16-byte prefix + bad info_pos (offset 16 is out of range for 16-byte file).
    let bad = b"PBDEMS2\0\x10\x00\x00\x00\x00\x00\x00\x00";
    assert!(write_demo(bad, 0, HashMap::new()).is_err());
}

#[test]
fn header_map_and_patch_come_from_walk_without_full_scan() {
    let data = minimal_container(|_| {});
    let (info, stats, _obs) = inspect_info(&data).expect("inspect_info");
    assert_eq!(info.map, "de_hardening");
    assert_eq!(info.patch, 4242);
    assert_eq!(stats.frames, 2);
    assert_eq!(info.key.len(), 64, "sha256 hex key");
}

#[test]
fn sendtables_out_of_bounds_errors_on_entity_packet_in_walk_and_write() {
    // SendTables field 1 declares a 10_000-byte FlattenedSerializer but only
    // supplies 4 bytes of body.
    let mut bad_send_inner = Vec::new();
    append_varint(&mut bad_send_inner, 10_000);
    bad_send_inner.extend_from_slice(&[1, 2, 3, 4]);
    let mut send_frame = vec![0x0au8]; // field 1, wire type 2
    append_varint(&mut send_frame, bad_send_inner.len() as u64);
    send_frame.extend_from_slice(&bad_send_inner);

    let m = CsvcMsgPacketEntities {
        updated_entries: Some(0),
        entity_data: Some(Vec::new()),
        serialized_entities: Some(Vec::new()),
        ..Default::default()
    };
    let pkt_body = packet_body(&[(55, prost::Message::encode_to_vec(&m))]);

    let data = minimal_container(|d| {
        push_frame(d, 4, 0, &send_frame);
        push_frame(d, 7, 1, &pkt_body);
    });

    let werr = walk(&data).unwrap_err();
    assert!(
        werr.contains("SendTables") || werr.contains("Flattened"),
        "{werr}"
    );
    let werr2 = write_demo(&data, 0, HashMap::new())
        .err()
        .expect("expected SendTables error in write_demo");
    assert!(
        werr2.contains("SendTables") || werr2.contains("Flattened"),
        "{werr2}"
    );
}

#[test]
fn valid_noop_demo_roundtrips_byte_identical_and_info_index_offsets_update() {
    let data = minimal_container(|d| {
        // Uncompressed Packet frame (not rewritten when palette empty / me=0).
        push_frame(d, 7, 1, &packet_body(&[]));
    });
    let r = write_demo(&data, 0, HashMap::new()).expect("write ok");
    assert!(!r.changed_any);
    assert_eq!(
        r.out, data,
        "no-op write must copy original frames verbatim"
    );
}
