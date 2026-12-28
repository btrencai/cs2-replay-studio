//! Stage 6: auditChanges-equivalent read-back on the written candidate.
//!
//! Ignored unless REPLAY_CORE_DEMO is set.

use std::collections::HashMap;

use replay_core::demo::write_demo;
use replay_core::types::{Selection, Sticker, StickerPolicy};
use replay_core::verify::changes::verify_assertions;

#[allow(clippy::too_many_arguments)]
fn sel(
    kit: i32,
    seed: i32,
    wear: f32,
    body: i32,
    model: i32,
    resource: u64,
    subclass: u32,
    stickers: StickerPolicy,
) -> Selection {
    Selection {
        kit,
        seed,
        wear,
        body,
        model,
        resource,
        subclass,
        stickers,
    }
}

#[test]
#[ignore = "set REPLAY_CORE_DEMO to a local CS2 demo file"]
fn audit_changes_on_written_demo() {
    let path = std::env::var("REPLAY_CORE_DEMO").expect("REPLAY_CORE_DEMO");
    let data = std::fs::read(&path).expect("read demo");
    let me = 76561199094755545i64;

    // 1) plain AK edit
    let mut p1: HashMap<(i32, i32), Selection> = HashMap::new();
    p1.insert(
        (2, 7),
        sel(707, 417, 0.008, 1, 0, 0, 0, StickerPolicy::Keep),
    );
    let r1 = write_demo(&data, me, p1).expect("write");
    assert!(r1.changed_any);
    println!("assertions(ak) = {}", r1.assertions.len());
    verify_assertions(&r1.out, &r1.assertions).expect("audit ak");
    println!("audit ak OK");

    // 2) sticker replace
    let mut p2: HashMap<(i32, i32), Selection> = HashMap::new();
    p2.insert(
        (2, 7),
        sel(
            707,
            417,
            0.008,
            1,
            0,
            0,
            0,
            StickerPolicy::Replace(vec![Sticker {
                slot: 4,
                id: 4963,
                wear: 0.1,
                rotation: -36.0,
            }]),
        ),
    );
    let r2 = write_demo(&data, me, p2).expect("write sticker");
    println!("assertions(sticker) = {}", r2.assertions.len());
    verify_assertions(&r2.out, &r2.assertions).expect("audit sticker");
    println!("audit sticker OK");

    // 3) combo gloves + knife
    let mut p3: HashMap<(i32, i32), Selection> = HashMap::new();
    p3.insert(
        (2, 5030),
        sel(10037, 222, 0.061, -1, 5030, 0, 0, StickerPolicy::Keep),
    );
    p3.insert(
        (2, 42),
        sel(
            619,
            78,
            0.008,
            -1,
            515,
            13478092056631755737,
            4104966097,
            StickerPolicy::Keep,
        ),
    );
    p3.insert(
        (2, 7),
        sel(707, 417, 0.008, 1, 0, 0, 0, StickerPolicy::Keep),
    );
    let r3 = write_demo(&data, me, p3).expect("write combo");
    println!("assertions(combo) = {}", r3.assertions.len());
    verify_assertions(&r3.out, &r3.assertions).expect("audit combo");
    println!("audit combo OK");
}
