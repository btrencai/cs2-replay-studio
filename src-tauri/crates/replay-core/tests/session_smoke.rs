//! Stage 5: ReplaySession::open + render end-to-end (smoke, local demo).
//!
//! Ignored unless REPLAY_CORE_DEMO is set.

use replay_core::types::{Edit, Selection, SteamId, StickerPolicy};
use replay_core::ReplaySession;

#[test]
#[ignore = "set REPLAY_CORE_DEMO to a local CS2 demo file"]
fn session_open_and_render() {
    let path = std::env::var("REPLAY_CORE_DEMO").expect("REPLAY_CORE_DEMO");
    let data = std::fs::read(&path).expect("read demo");

    let mut p = |_p: replay_core::Progress| {};
    let s = ReplaySession::open(data.clone(), &mut p).expect("open");
    println!(
        "info: map={} patch={} players={}",
        s.info().map,
        s.info().patch,
        s.info().players.len()
    );
    assert!(!s.info().players.is_empty());

    let edits = [Edit {
        team: 2,
        item: 7,
        selection: Selection {
            kit: 707,
            seed: 417,
            wear: 0.008,
            body: 1,
            model: 0,
            resource: 0,
            subclass: 0,
            stickers: StickerPolicy::Keep,
        },
    }];
    let out = s
        .render(SteamId(76561199094755545), &edits, &mut p)
        .expect("render");
    println!("rendered {} bytes", out.bytes.len());
    assert!(out.bytes.len() != data.len());

    // a failed render (unknown player) must not break the usable session
    let bad = s.render(SteamId(1), &edits, &mut p);
    assert!(bad.is_err(), "unknown player must error");
    let again = s
        .render(SteamId(76561199094755545), &edits, &mut p)
        .expect("render after failure");
    assert_eq!(
        again.bytes, out.bytes,
        "failed render must not change the session"
    );
}
