//! Stage 3 acceptance: run the read-only full walk (schema + entity state)
//! and verify the entity length table matches the consumed bit lengths.
//!
//! Ignored unless REPLAY_CORE_DEMO is set (local sample).

use replay_core::demo::walk;

#[test]
#[ignore = "set REPLAY_CORE_DEMO to a local CS2 demo file"]
fn full_walk_on_local_demo() {
    let path = std::env::var("REPLAY_CORE_DEMO").expect("set REPLAY_CORE_DEMO");
    let data = std::fs::read(&path).expect("read demo");
    let st = walk(&data).expect("walk should succeed");
    println!(
        "frames={} packets={} entity_packets={} full_snapshots={} spans={}",
        st.frames, st.packets, st.entity_packets, st.full_snapshots, st.spans
    );
    assert!(st.entity_packets > 0);
    assert!(st.spans > 0);
}
