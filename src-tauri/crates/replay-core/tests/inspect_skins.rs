//! Worn-skin acceptance: `inspect_info` exposes each player's actual skin
//! (paint kit, seed, wear, stickers) for the items they own in this match.
//!
//! Ignored unless REPLAY_CORE_DEMO is set (local sample).

use std::collections::HashMap;

use replay_core::demo::{inspect_info, write_demo};
use replay_core::types::{Selection, StickerPolicy};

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
            let own = p.own.get(team).cloned().unwrap_or_default();
            assert!(items.keys().all(|id| own.contains(id)));
        }
    }
    println!("players={} worn_skins={total}", info.players.len());
    assert!(!info.players.is_empty());
    assert!(total > 0, "expected worn skins in the example demo");

    // CWeaponM4A1's missing definition-index quirk: the CT M4A4 skin is found.
    if let Some(p) = info.players.iter().find(|p| p.name == "renca1") {
        assert!(p.own[&3].contains(&16));
        // Both M4s are equipped, but the player only held the M4A4.
        assert_eq!(p.slots[&3][&16], 16);
        assert_eq!(p.slots[&3][&17], 60);
        assert_eq!(p.slots[&2][&9], 19);
        assert!(!p.own[&3].contains(&60));
        let m4 = &p.skins[&3][&16];
        assert_eq!(m4.kit, 1266);
        assert!((m4.seed - 272.5517).abs() < 0.01);
        assert!((m4.wear - 0.12918788).abs() < 1e-6);
    }
}

#[test]
#[ignore = "set REPLAY_CORE_DEMO to a local CS2 demo file"]
fn ct_m4a4_skin_can_be_edited() {
    let path = std::env::var("REPLAY_CORE_DEMO").expect("set REPLAY_CORE_DEMO");
    let data = std::fs::read(&path).expect("read demo");
    let (info, _, _) = inspect_info(&data).expect("inspect should succeed");
    let p = info
        .players
        .iter()
        .find(|p| p.name == "renca1")
        .expect("renca1 in example");
    assert_eq!(p.skins[&3][&16].kit, 1266);

    let mut palette = HashMap::new();
    palette.insert(
        (3, 16),
        Selection {
            kit: 309,
            seed: 111,
            body: -1,
            wear: 0.05,
            model: 0,
            resource: 0,
            subclass: 0,
            stickers: StickerPolicy::Keep,
        },
    );
    let r = write_demo(&data, p.id.0 as i64, palette).expect("write");
    assert!(r.changed_any, "CT M4A4 must be editable");
    let (after, _, _) = inspect_info(&r.out).expect("inspect edited");
    let p2 = after
        .players
        .iter()
        .find(|p| p.name == "renca1")
        .expect("renca1 after");
    let m4 = &p2.skins[&3][&16];
    assert_eq!(m4.kit, 309);
    assert_eq!(m4.seed, 111.0);
    assert!((m4.wear - 0.05).abs() < 1e-6);
}
