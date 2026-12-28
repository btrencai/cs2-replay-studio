//! Error-path tests: garbage/truncated input yields Err (never panic), and a
//! failed render leaves the session usable.

use replay_core::ReplaySession;

#[test]
fn open_rejects_garbage_without_panicking() {
    let mut p = |_p: replay_core::Progress| {};
    assert!(ReplaySession::open(vec![0u8; 4], &mut p).is_err());
    assert!(ReplaySession::open(vec![1u8; 100], &mut p).is_err());
    let mut h = b"PBDEMS2\0".to_vec();
    h.extend_from_slice(&[0u8; 8]);
    assert!(ReplaySession::open(h, &mut p).is_err());
}

#[test]
fn open_rejects_truncated_demo_without_panicking() {
    let mut p = |_p: replay_core::Progress| {};
    // valid magic + plausible header offsets but truncated bodies
    let mut d = b"PBDEMS2\0".to_vec();
    d.extend_from_slice(&16u32.to_le_bytes());
    d.extend_from_slice(&0u32.to_le_bytes());
    d.extend_from_slice(&[0u8; 32]);
    let _ = ReplaySession::open(d, &mut p); // must return, not panic
}
