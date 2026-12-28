//! Stage 6: bidirectional read-back — the Rust reader reads a Go-baseline
//! export; the Go baseline reads a Rust-written export (checked separately
//! via scripts/migration/demo_info.py).
//!
//! Ignored unless REPLAY_CORE_DEMO and REPLAY_CORE_GO_EXPORT are set.

use replay_core::demo::inspect_info;

#[test]
#[ignore = "set REPLAY_CORE_DEMO and REPLAY_CORE_GO_EXPORT to local files"]
fn rust_reads_go_export() {
    let path = std::env::var("REPLAY_CORE_GO_EXPORT").expect("REPLAY_CORE_GO_EXPORT");
    let data = std::fs::read(&path).expect("read go export");
    let (info, st, _obs) = inspect_info(&data).expect("inspect_info on the Go export");
    println!(
        "rust reads go export: map={} patch={} players={} frames={} packets={}",
        info.map,
        info.patch,
        info.players.len(),
        st.frames,
        st.entity_packets
    );
    assert_eq!(info.map, "de_mirage");
    assert_eq!(info.patch, 14201);
    assert!(!info.players.is_empty());
}
