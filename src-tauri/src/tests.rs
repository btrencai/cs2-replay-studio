use super::*;
use std::{
    fs,
    io::Write,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

fn sample() -> plan::Plan {
    serde_json::from_value(json!({"version":3,"teams":{
      "2":{"knife":507,"picks":{
        "7":{"id":7,"kit":707,"wear":0.008,"seed":417,"keep":false,"stickers":[{"slot":4,"id":4963,"wear":0.1,"rotation":-36}]},
        "5030":{"id":5030,"kit":10037,"wear":0.061,"seed":222,"keep":false,"stickers":null},
        "507":{"id":507,"kit":416,"wear":0.008,"seed":352,"keep":false,"stickers":null}
      }},
      "3":{"knife":515,"picks":{
        "7":{"id":7,"kit":302,"wear":0.02,"seed":111,"keep":false,"stickers":[]},
        "515":{"id":515,"kit":619,"wear":0.008,"seed":78,"keep":false,"stickers":null}
      }}
    }})).unwrap()
}

#[test]
fn every_knife_type_exports_to_knife_slot() {
    let knives: [(u16, u16); 20] = [
        (500, 416),
        (503, 38),
        (505, 416),
        (506, 416),
        (507, 416),
        (508, 416),
        (509, 416),
        (512, 416),
        (514, 416),
        (515, 619),
        (516, 619),
        (517, 416),
        (518, 416),
        (519, 416),
        (520, 416),
        (521, 416),
        (522, 416),
        (523, 416),
        (525, 416),
        (526, 38),
    ];
    let player: codec::Player =
        serde_json::from_value(json!({"id":"1","name":"p","own":{"2":[515,7],"3":[59,61]}}))
            .unwrap();
    for (knife_id, kit) in knives {
        let v = json!({"version":3,"teams":{
          "2":{"knife":knife_id,"picks":{
            format!("{knife_id}"):{"id":knife_id,"kit":kit,"wear":0.05,"seed":1,"keep":false,"stickers":null},
            "515":{"id":515,"kit":619,"wear":0.05,"seed":1,"keep":false,"stickers":null}
          }},
          "3":{"knife":knife_id,"picks":{
            format!("{knife_id}"):{"id":knife_id,"kit":kit,"wear":0.05,"seed":1,"keep":false,"stickers":null}
          }}
        }});
        let plan: plan::Plan = serde_json::from_value(v).unwrap();
        let edits = plan.prepare(&player).unwrap();
        for side in [2u8, 3] {
            let kn: Vec<_> = edits
                .iter()
                .filter(|e| e.team == side && e.item == 42)
                .collect();
            assert_eq!(kn.len(), 1, "knife {knife_id} side {side} edit count");
            assert_eq!(kn[0].selection.model, knife_id as i32);
        }
    }
}

#[test]
fn karambit_with_sticker_array_does_not_fail() {
    let player: codec::Player =
        serde_json::from_value(json!({"id":"1","name":"p","own":{"2":[507,7],"3":[42]}})).unwrap();
    for stickers in [
        json!([]),
        json!([{"slot":0,"id":999999,"wear":0.5,"rotation":0}]),
    ] {
        let plan: plan::Plan = serde_json::from_value(json!({"version":3,"teams":{
          "2":{"knife":507,"picks":{
            "507":{"id":507,"kit":416,"wear":0.05,"seed":123,"keep":false,"stickers":stickers}
          }},
          "3":{"knife":515,"picks":{}}
        }}))
        .unwrap();
        let edits = plan.prepare(&player).unwrap();
        let k = edits
            .iter()
            .find(|e| e.team == 2 && e.item == 42)
            .expect("karambit edit");
        assert_eq!(k.selection.model, 507);
        assert_eq!(k.selection.kit, 416);
        assert_eq!(k.selection.stickers, replay_core::StickerPolicy::Keep);
    }
}

#[test]
fn menu_only_weapon_is_excluded_from_export() {
    let player: codec::Player = serde_json::from_value(json!({
        "id": "1", "name": "p", "own": {"2": [59]}, "slots": {"2": {"15": 7}}
    }))
    .unwrap();
    let edits = sample().prepare(&player).unwrap();
    assert_eq!(edits.len(), 1);
    assert_eq!(edits[0].item, 42);
}

#[test]
fn plan_uses_actual_side_and_original_inventory() {
    let player: codec::Player =
        serde_json::from_value(json!({"id":"1","name":"p","own":{"2":[7,59,5030],"3":[42]}}))
            .unwrap();
    let edits = sample().prepare(&player).unwrap();
    assert_eq!(edits.len(), 4);
    let gun = edits.iter().find(|v| v.item == 7).unwrap();
    assert_eq!(gun.team, 2);
    assert_eq!(gun.selection.kit, 707);
    match &gun.selection.stickers {
        replay_core::StickerPolicy::Replace(v) => {
            assert_eq!(v[0].slot, 4);
            assert_eq!(v[0].id, 4963);
        }
        _ => panic!("expected Replace"),
    }
    let knife = edits.iter().find(|v| v.team == 2 && v.item == 42).unwrap();
    assert_eq!(knife.selection.model, 507);
    assert_eq!(knife.selection.resource, 1494623824775979189u64);
    assert!(edits
        .iter()
        .any(|v| v.team == 3 && v.selection.model == 515));
    assert!(edits
        .iter()
        .any(|v| v.selection.model == 5030 && v.item == 5030));
    // a null sticker list is Keep
    assert_eq!(knife.selection.stickers, replay_core::StickerPolicy::Keep);
}

#[test]
fn reject_malformed_loadouts() {
    let player: codec::Player =
        serde_json::from_value(json!({"id":"1","name":"p","own":{"2":[7]}})).unwrap();
    let mut plan = serde_json::to_value(sample()).unwrap();
    let rejected = |x: &Value| {
        serde_json::from_value::<plan::Plan>(x.clone())
            .unwrap()
            .prepare(&player)
            .is_err()
    };
    plan["teams"]["2"]["picks"]["7"]["wear"] = json!(0.99);
    assert!(rejected(&plan));
    plan["teams"]["2"]["picks"]["7"]["wear"] = json!(0.1);
    plan["teams"]["2"]["picks"]["7"]["stickers"][0]["id"] = json!(900000);
    assert!(rejected(&plan));
    plan["teams"]["2"]["picks"]["7"]["keep"] = json!(true);
    assert!(rejected(&plan));
}

#[test]
fn raw_bzip_and_zip_use_the_same_data() {
    use bzip2::{write::BzEncoder, Compression};
    use zip::{write::SimpleFileOptions, ZipWriter};
    let dir = std::env::temp_dir().join(format!(
        "replay-studio-test-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let bytes = b"PBDEMS2\0placeholder";
    let raw = dir.join("fixture.dem");
    let bz = dir.join("fixture.dem.bz2");
    let zip = dir.join("fixture.zip");
    fs::write(&raw, bytes).unwrap();
    let mut enc = BzEncoder::new(Vec::new(), Compression::default());
    enc.write_all(bytes).unwrap();
    let compressed = enc.finish().unwrap();
    fs::write(&bz, &compressed).unwrap();
    let archive = |two: bool| {
        let mut writer = ZipWriter::new(fs::File::create(&zip).unwrap());
        writer
            .start_file("folder/one.dem.bz2", SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&compressed).unwrap();
        if two {
            writer
                .start_file("two.dem", SimpleFileOptions::default())
                .unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap();
    };
    archive(false);
    for path in [&raw, &bz, &zip] {
        assert_eq!(files::input(path, |_| {}).unwrap(), bytes)
    }
    archive(true);
    assert!(files::input(&zip, |_| {}).is_err());
    fs::write(&raw, b"not a Source 2 replay").unwrap();
    assert!(files::input(&raw, |_| {}).is_err());
    for path in [&raw, &bz, &zip] {
        fs::remove_file(path).unwrap()
    }
    fs::remove_dir(dir).unwrap();
}

#[test]
fn gear_protocol_paths_require_safe_decoded_tokens() {
    assert_eq!(gear_key_from_uri_path("/s4963").as_deref(), Some("s4963"));
    assert_eq!(
        gear_key_from_uri_path("/weapon_%61k47").as_deref(),
        Some("weapon_ak47")
    );
    assert_eq!(percent_decode("a%2Fb%25c").as_deref(), Some("a/b%c"));
    assert!(percent_decode("%FF%FE").is_none());
    assert!(percent_decode("%00").is_none());

    let long = format!("/{}", "a".repeat(129));
    for bad in [
        "/../s4963",
        "/%2e%2e%2fsecret",
        "/a%2Fb",
        "/a/b",
        "/C%3A%5Cevil",
        "/C:evil",
        "/a\\b",
        "//s4963",
        "/",
        "",
        "/%zz",
        "/%",
        "/%E0%A4",
        "/bad%00key",
        "/bad key",
        "/%7f",
    ] {
        assert!(gear_key_from_uri_path(bad).is_none(), "{bad}");
    }
    assert!(gear_key_from_uri_path(&long).is_none());
}

#[test]
fn zip_rejects_forged_oversize_member_and_slip_names() {
    use zip::{write::SimpleFileOptions, ZipWriter};
    let unique = format!(
        "{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let dir = std::env::temp_dir().join(format!("replay-studio-zip-{unique}"));
    fs::create_dir(&dir).unwrap();

    // 1) Forge the central-directory uncompressed size to 2 GiB (> 768 MiB LIMIT).
    let zip_path = dir.join("bomb.zip");
    let mut writer = ZipWriter::new(fs::File::create(&zip_path).unwrap());
    writer
        .start_file("one.dem", SimpleFileOptions::default())
        .unwrap();
    writer.write_all(b"PBDEMS2\0placeholder").unwrap();
    writer.finish().unwrap();

    let mut bytes = fs::read(&zip_path).unwrap();
    let cd = bytes
        .windows(4)
        .position(|w| w == b"PK\x01\x02")
        .expect("central directory header");
    // Central header: compression method 8 (deflate) stays as written; uncompressed
    // size field lives at cd + 24. Also patch local header size at offset 22.
    bytes[cd + 24..cd + 28].copy_from_slice(&0x8000_0000u32.to_le_bytes());
    bytes[22..26].copy_from_slice(&0x8000_0000u32.to_le_bytes());
    fs::write(&zip_path, &bytes).unwrap();
    assert!(files::input(&zip_path, |_| {}).is_err());

    // 2) Traversal member name is filtered out; nothing is ever written to disk.
    let evil_name = format!("evil-{unique}.dem");
    let slip_path = dir.join("slip.zip");
    let mut writer = ZipWriter::new(fs::File::create(&slip_path).unwrap());
    writer
        .start_file(format!("../{evil_name}"), SimpleFileOptions::default())
        .unwrap();
    writer.write_all(b"PBDEMS2\0placeholder").unwrap();
    writer.finish().unwrap();
    assert!(files::input(&slip_path, |_| {}).is_err());
    assert!(!dir.parent().unwrap().join(&evil_name).exists());

    fs::remove_dir_all(&dir).unwrap();
}

#[test]
#[ignore = "set REPLAY_STUDIO_DEMO to a local CS2 demo file"]
fn real_replay_round_trip() {
    let source = std::env::var("REPLAY_STUDIO_DEMO").unwrap();
    let data = files::input(Path::new(&source), |_| {}).unwrap();
    let session = Session::open(data, "round-trip.dem".into(), |_| {}).unwrap();
    let actor = session
        .info
        .players
        .iter()
        .find(|p| sample().prepare(p).is_ok())
        .unwrap()
        .clone();
    let plan = sample().prepare(&actor).unwrap();
    let out = session.render(&actor.id, plan, |_| {}).unwrap();
    let another = Session::open(out, "modified.dem".into(), |_| {}).unwrap();
    assert_eq!(session.info.players.len(), another.info.players.len());
    assert_eq!(session.info.patch, another.info.patch);
    assert_eq!(session.info.map, another.info.map);
}

#[test]
#[ignore = "set REPLAY_STUDIO_DEMO to a replay with a stickered AK-47"]
fn single_finish_clears_stickers_and_reports_progress() {
    let path = std::env::var("REPLAY_STUDIO_DEMO").unwrap();
    let mut reads = vec![];
    let input = files::input(Path::new(&path), |n| reads.push(n)).unwrap();
    assert_eq!(reads.last(), Some(&100));
    assert!(reads.windows(2).all(|p| p[0] <= p[1]));
    let mut importing = vec![];
    let session = Session::open(input, "sample.dem".into(), |p| importing.push(p.percent)).unwrap();
    let player = session
        .info
        .players
        .iter()
        .find(|p| {
            p.skins
                .get(&2)
                .and_then(|items| items.get(&7))
                .is_some_and(|w| w.kit != 707 && !w.stickers.is_empty())
        })
        .expect("sample needs a stickered T AK");
    let plan: plan::Plan = serde_json::from_value(json!({"version":3,"teams":{
        "2":{"knife":515,"picks":{"7":{"id":7,"kit":707,"wear":0.008,"seed":417,"keep":false,"stickers":[]}}},
        "3":{"knife":515,"picks":{}}
    }})).unwrap();
    let edits = plan.prepare(player).unwrap();
    assert_eq!(edits.len(), 1);
    let mut exporting = vec![];
    let bytes = session
        .render(&player.id, edits, |p| exporting.push(p.percent))
        .unwrap();
    for steps in [&importing, &exporting] {
        assert_eq!(steps.first(), Some(&0));
        assert_eq!(steps.last(), Some(&100));
        assert!(steps.windows(2).all(|p| p[0] < p[1]));
        assert!(steps.len() >= 40, "insufficient progress events: {steps:?}");
    }
    println!(
        "Progress events: import {} / export {}",
        importing.len(),
        exporting.len()
    );
    let after = Session::open(bytes, "result.dem".into(), |_| {}).unwrap();
    for before in &session.info.players {
        let current = after
            .info
            .players
            .iter()
            .find(|p| p.id == before.id)
            .unwrap();
        assert_eq!(before.own, current.own);
        assert_eq!(before.slots, current.slots);
        let mut expected = serde_json::to_value(&before.skins).unwrap();
        if before.id == player.id {
            let ak = &current.skins[&2][&7];
            assert_eq!(ak.kit, 707);
            assert!(ak.stickers.is_empty());
            expected["2"]["7"] = json!(ak);
        }
        assert_eq!(expected, json!(current.skins));
    }
}

#[test]
fn sticker_catalog_command_returns_valid_embedded_catalog() {
    let raw = sticker_catalog();
    let rows: Vec<serde_json::Value> = serde_json::from_str(&raw).unwrap();
    assert!(rows.len() > 10_000, "unexpected sticker catalog length");
    assert_eq!(rows[0].as_array().map(|r| r.len()), Some(4));
}

/// Reading settings/plans uses a bounded reader that stops at the exact byte
/// limit, so oversized JSON is rejected before it can be parsed.
#[test]
fn bounded_json_reads_enforce_exact_limits() {
    let dir = std::env::temp_dir().join(format!(
        "replay-studio-limits-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("data.json");
    // 2 MiB plan limit: exact size passes, one byte over fails.
    let exact = 2 << 20;
    fs::write(&file, vec![b' '; exact]).unwrap();
    let raw = files::read_limited(&file, 2 << 20, "单个方案不能超过 2 MiB。").unwrap();
    assert_eq!(raw.len(), exact);
    fs::write(&file, vec![b' '; exact + 1]).unwrap();
    let err = files::read_limited(&file, 2 << 20, "单个方案不能超过 2 MiB。").unwrap_err();
    assert!(err.contains("2 MiB"), "{err}");
    // 16 MiB settings limit: exact size is readable, one byte over is rejected
    // with the profile-specific message.
    let big = (16 << 20) + 1;
    fs::write(&file, vec![b' '; big]).unwrap();
    let err = files::read_limited(&file, 16 << 20, "配置库异常，请检查 profiles/studio.json")
        .unwrap_err();
    assert!(err.contains("profiles/studio.json"), "{err}");
    fs::write(&file, vec![b' '; 16 << 20]).unwrap();
    assert_eq!(
        files::read_limited(&file, 16 << 20, "配置库异常，请检查 profiles/studio.json")
            .unwrap()
            .len(),
        16 << 20
    );
    // Missing files keep reporting the OS error rather than a size message.
    let missing = dir.join("missing.json");
    assert!(files::read_limited(&missing, 2 << 20, "单个方案不能超过 2 MiB。").is_err());
    fs::remove_dir_all(&dir).unwrap();
}
