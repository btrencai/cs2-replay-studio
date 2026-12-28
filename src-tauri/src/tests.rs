use super::*;
use std::{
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
        assert_eq!(files::input(path).unwrap(), bytes)
    }
    archive(true);
    assert!(files::input(&zip).is_err());
    fs::write(&raw, b"not a Source 2 replay").unwrap();
    assert!(files::input(&raw).is_err());
    for path in [&raw, &bz, &zip] {
        fs::remove_file(path).unwrap()
    }
    fs::remove_dir(dir).unwrap();
}

#[test]
#[ignore = "set REPLAY_STUDIO_DEMO to a local CS2 demo file"]
fn real_replay_round_trip() {
    let source = std::env::var("REPLAY_STUDIO_DEMO").unwrap();
    let data = files::input(Path::new(&source)).unwrap();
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
