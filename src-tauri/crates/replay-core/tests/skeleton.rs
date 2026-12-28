//! Stage 1 skeleton tests: public types, error formatting, bit reader basics.

use replay_core::wire::BitReader;
use replay_core::{ReplayError, Stage, SteamId};

#[test]
fn steam_id_parses_decimal_string() {
    let id = SteamId::parse("76561199094755545").unwrap();
    assert_eq!(id.as_u64(), 76561199094755545);
    assert_eq!(id.to_string(), "76561199094755545");
    assert!(SteamId::parse("not-a-number").is_none());
    assert!(SteamId::parse("-1").is_none());
}

#[test]
fn error_carries_stage_and_location() {
    let e = ReplayError::new(Stage::Entities, "bad entity")
        .with_tick(42)
        .with_packet(7)
        .with_entity(285)
        .with_field("m_iTeamNum");
    let text = e.detail();
    assert!(text.contains("实体"));
    assert!(text.contains("tick 42"));
    assert!(text.contains("包 7"));
    assert!(text.contains("实体 285"));
    assert!(text.contains("m_iTeamNum"));
}

#[test]
fn bit_reader_reads_lsb_first_and_reports_overrun() {
    // bits LSB-first: 1,0,1,0,1,1,0,1 | 1,1,0,0,0,0,0,0
    let data = [0b1011_0101u8, 0b0000_0011];
    let mut r = BitReader::new(&data);
    assert_eq!(r.read_bits(1), Some(1));
    assert_eq!(r.read_bits(3), Some(0b010));
    assert_eq!(r.remaining_bits(), 12);
    // after 1+3 bits: read 4 => bits 4..7 = 1,1,0,1 => 0b1011
    assert_eq!(r.read_bits(4), Some(0b1011));
    assert_eq!(r.remaining_bits(), 8);
    // read 8 => bits 8..15 = 1,1,0,0,0,0,0,0 => 3
    assert_eq!(r.read_bits(8), Some(3));
    assert_eq!(r.remaining_bits(), 0);
    assert_eq!(r.read_bits(1), None);
}

#[test]
fn selection_defaults_to_keep_and_stickers_policy_round_trip() {
    use replay_core::{Edit, Selection, Sticker, StickerPolicy};
    let s = Selection::default();
    assert_eq!(s.stickers, StickerPolicy::Keep);
    assert!(s.body <= 0);
    let e = Edit {
        team: 2,
        item: 7,
        selection: Selection {
            stickers: StickerPolicy::Replace(vec![Sticker {
                slot: 4,
                id: 4963,
                wear: 0.1,
                rotation: -36.0,
            }]),
            ..Default::default()
        },
    };
    assert_eq!(e.team, replay_core::TEAM_T);
    match &e.selection.stickers {
        StickerPolicy::Replace(v) => assert_eq!(v.len(), 1),
        _ => panic!("expected Replace"),
    }
}
