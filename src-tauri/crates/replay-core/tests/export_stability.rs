//! Stage 6: export stability — A, B, A produce the first and third identical,
//! and B is unaffected by A; the input bytes are never changed.
//!
//! Ignored unless REPLAY_CORE_DEMO is set.

use std::collections::HashMap;

use replay_core::demo::write_demo;
use replay_core::types::{Selection, StickerPolicy};

fn ak(kit: i32) -> HashMap<(i32, i32), Selection> {
    let mut p = HashMap::new();
    p.insert(
        (2, 7),
        Selection {
            kit,
            seed: 417,
            wear: 0.008,
            body: 1,
            model: 0,
            resource: 0,
            subclass: 0,
            stickers: StickerPolicy::Keep,
        },
    );
    p
}

#[test]
#[ignore = "set REPLAY_CORE_DEMO to a local CS2 demo file"]
fn export_aba_is_stable() {
    let path = std::env::var("REPLAY_CORE_DEMO").expect("REPLAY_CORE_DEMO");
    let data = std::fs::read(&path).expect("read demo");
    let me = 76561199094755545i64;
    let orig = data.clone();

    let a1 = write_demo(&data, me, ak(707)).unwrap().out;
    let b = write_demo(&data, me, ak(302)).unwrap().out;
    let a2 = write_demo(&data, me, ak(707)).unwrap().out;

    assert_eq!(a1, a2, "A/B/A: first and third A must be identical");
    assert_ne!(a1, b, "B must differ from A");
    assert!(data == orig, "input bytes must stay untouched");
    println!("A/B/A stable: A={} B={}", a1.len(), b.len());
}
