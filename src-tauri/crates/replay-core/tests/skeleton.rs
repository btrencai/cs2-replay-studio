//! Stage 1 skeleton tests: public types, error formatting.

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
