//! Stage 6: layout-only verification passes on the original and on a written
//! output; and the shapes match.

use replay_core::verify::run::verify_demo;

#[test]
#[ignore = "set REPLAY_CORE_DEMO to a local CS2 demo file"]
fn verify_demo_layout() {
    let path = std::env::var("REPLAY_CORE_DEMO").expect("REPLAY_CORE_DEMO");
    let data = std::fs::read(&path).expect("read demo");
    let v = verify_demo(&data).expect("verify_demo(original)");
    println!(
        "frames={} packets={} lengths={} headers={} entities={} full={} end_tick={}",
        v.shape.frames,
        v.shape.packets,
        v.shape.lengths,
        v.shape.headers,
        v.shape.entities,
        v.shape.full,
        v.shape.end_tick
    );
    assert!(v.shape.packets > 0);
}

#[test]
#[ignore = "set REPLAY_CORE_DEMO and REPLAY_CORE_EXPECTED (a written output) to local files"]
fn verify_written_shape_matches_original() {
    let path = std::env::var("REPLAY_CORE_DEMO").expect("REPLAY_CORE_DEMO");
    let written = std::env::var("REPLAY_CORE_EXPECTED").expect("REPLAY_CORE_EXPECTED");
    let orig = std::fs::read(&path).unwrap();
    let w = std::fs::read(&written).unwrap();
    let a = verify_demo(&orig).expect("verify original");
    let b = verify_demo(&w).expect("verify written");
    println!("orig  shape: {:?}", a.shape);
    println!("write shape: {:?}", b.shape);
    assert_eq!(a.shape, b.shape, "shapes must match after write");
}
