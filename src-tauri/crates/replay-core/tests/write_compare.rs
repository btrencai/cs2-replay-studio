//! Stage 5 acceptance: write_demo output equals the Go baseline export
//! (same palette, same demo).
//!
//! Ignored unless REPLAY_CORE_DEMO and REPLAY_CORE_EXPECTED are set.
//! `REPLAY_CORE_PALETTE` is a simple palette spec: `team,item,kit,seed,wear,body` entries
//! separated by `;` (missing → the default AK-47 edit: `2,7,707,417,0.008,1`).

use std::collections::HashMap;

use replay_core::demo::write_demo;
use replay_core::types::{Selection, StickerPolicy};

fn parse_palette(spec: &str) -> HashMap<(i32, i32), Selection> {
    let mut palette = HashMap::new();
    for ent in spec.split(';').filter(|x| !x.trim().is_empty()) {
        // Optional sticker suffix after `|`: `|` = Clear, `|4,4963,0.1,-36` = Replace.
        let (ent, stickers) = match ent.split_once('|') {
            Some((a, b)) => (a, Some(b)),
            None => (ent, None),
        };
        let p: Vec<&str> = ent.split(',').map(|x| x.trim()).collect();
        if p.len() < 6 {
            continue;
        }
        let stickers = match stickers {
            None => StickerPolicy::Keep,
            Some("") => StickerPolicy::Clear,
            Some(s) => {
                let mut v = Vec::new();
                for item in s.split('/') {
                    let q: Vec<&str> = item.split(',').map(|x| x.trim()).collect();
                    if q.len() == 4 {
                        v.push(replay_core::types::Sticker {
                            slot: q[0].parse().unwrap(),
                            id: q[1].parse().unwrap(),
                            wear: q[2].parse().unwrap(),
                            rotation: q[3].parse().unwrap(),
                        });
                    }
                }
                StickerPolicy::Replace(v)
            }
        };
        palette.insert(
            (p[0].parse().unwrap(), p[1].parse().unwrap()),
            Selection {
                kit: p[2].parse().unwrap(),
                seed: p[3].parse().unwrap(),
                wear: p[4].parse().unwrap(),
                body: p[5].parse().unwrap(),
                model: p.get(6).and_then(|x| x.parse().ok()).unwrap_or(0),
                resource: p.get(7).and_then(|x| x.parse().ok()).unwrap_or(0),
                subclass: p.get(8).and_then(|x| x.parse().ok()).unwrap_or(0),
                stickers,
            },
        );
    }
    palette
}

#[test]
#[ignore = "set REPLAY_CORE_DEMO and REPLAY_CORE_EXPECTED to local files"]
fn write_demo_matches_go_baseline() {
    let demo = std::env::var("REPLAY_CORE_DEMO").expect("REPLAY_CORE_DEMO");
    let expected_path = std::env::var("REPLAY_CORE_EXPECTED").expect("REPLAY_CORE_EXPECTED");
    let data = std::fs::read(&demo).expect("read demo");
    let expected = std::fs::read(&expected_path).expect("read expected");

    let spec =
        std::env::var("REPLAY_CORE_PALETTE").unwrap_or_else(|_| "2,7,707,417,0.008,1".into());
    let palette = parse_palette(&spec);

    let r = write_demo(&data, 76561199094755545, palette).expect("write_demo");
    println!(
        "changed_any={} out len={} expected len={}",
        r.changed_any,
        r.out.len(),
        expected.len()
    );
    assert_eq!(r.out.len(), expected.len(), "length mismatch");
    let same = r.out == expected;
    if !same {
        let n = r
            .out
            .iter()
            .zip(expected.iter())
            .take_while(|(a, b)| a == b)
            .count();
        println!("first diff at byte {n}");
        println!("rust: {:?}", &r.out[n..(n + 32).min(r.out.len())]);
        println!("go  : {:?}", &expected[n..(n + 32).min(expected.len())]);
    }
    assert!(same, "write_demo output differs from Go baseline");
}
