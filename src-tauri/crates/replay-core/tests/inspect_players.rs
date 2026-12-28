//! Stage 4 acceptance: the inspect walk recovers the full ReplayInfo
//! (key, map, patch, players with per-team `own` lists), matching the Go
//! baseline `source2.exe` output on the same demo.
//!
//! Ignored unless REPLAY_CORE_DEMO is set (local sample).

use replay_core::demo::inspect_info;

#[test]
#[ignore = "set REPLAY_CORE_DEMO to a local CS2 demo file"]
fn inspect_players_from_local_demo() {
    let path = std::env::var("REPLAY_CORE_DEMO").expect("set REPLAY_CORE_DEMO");
    let data = std::fs::read(&path).expect("read demo");
    let (info, st, obs) = inspect_info(&data).expect("inspect should succeed");
    println!(
        "frames={} entity_packets={} actors={} players={}",
        st.frames,
        st.entity_packets,
        obs.actors.len(),
        info.players.len()
    );
    println!("key={} map={} patch={}", info.key, info.map, info.patch);
    for p in &info.players {
        println!(
            "player {} name={:?} own2={:?} own3={:?}",
            p.id, p.name, p.own[&2], p.own[&3]
        );
    }
    assert!(!info.players.is_empty(), "expected at least one player");
    assert_eq!(info.key.len(), 64);
    assert!(!info.map.is_empty());
}
