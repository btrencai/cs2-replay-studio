//! Worn-skin acceptance: `inspect_info` exposes each player's actual skin
//! (paint kit, seed, wear, stickers) for the items they own in this match.
//!
//! Ignored unless REPLAY_CORE_DEMO is set (local sample).

use replay_core::demo::inspect_info;

#[test]
#[ignore = "set REPLAY_CORE_DEMO to a local CS2 demo file"]
fn inspect_worn_skins_from_local_demo() {
    let path = std::env::var("REPLAY_CORE_DEMO").expect("set REPLAY_CORE_DEMO");
    let data = std::fs::read(&path).expect("read demo");
    let (info, _, _) = inspect_info(&data).expect("inspect should succeed");

    let mut total = 0usize;
    for p in &info.players {
        for (team, items) in &p.skins {
            println!("skins {} team={} -> {:?}", p.name, team, items);
            total += items.len();
        }
    }
    println!("players={} worn_skins={total}", info.players.len());
    assert!(!info.players.is_empty());
    assert!(total > 0, "expected worn skins in the example demo");
}
