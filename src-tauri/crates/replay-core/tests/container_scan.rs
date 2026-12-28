//! Stage 2 acceptance: read-only container scan on a local demo.
//!
//! Run with: `REPLAY_CORE_DEMO=<path-to.dem> cargo test -p replay-core --test container_scan -- --ignored --nocapture`
//! Without the env var the test is ignored (so CI stays hermetic).
//!
//! The expected map/patch come from the Go baseline `source2.exe` on the same file.
//! Run  `python scripts/migration/demo_info.py <demo>`  to get them.

use replay_core::demo::{round_trip, scan};

#[test]
#[ignore = "set REPLAY_CORE_DEMO to a local CS2 demo file"]
fn container_scan_on_local_demo() {
    let path = std::env::var("REPLAY_CORE_DEMO").expect("set REPLAY_CORE_DEMO");
    let data = std::fs::read(&path).expect("read demo");
    let c = scan(&data).expect("scan should succeed");
    println!(
        "frames={} map={} patch={} entities={} packets={} info_pos={} index_pos={}",
        c.frames, c.map, c.patch, c.entities, c.packets, c.info_pos, c.index_pos
    );
    assert!(!c.map.is_empty());
    assert!(c.frames > 0);

    let out = round_trip(&data).expect("round trip");
    assert_eq!(out.len(), data.len(), "round trip length");
    assert!(out == data, "round trip must be byte identical");
}
