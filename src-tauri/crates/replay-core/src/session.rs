//! ReplaySession: owns the validated source bytes and a read-only summary.

use std::collections::{HashMap, HashSet};

use crate::error::{ReplayError, Result, Stage};
use crate::limits;
use crate::types::{Edit, Progress, ReplayInfo, Selection, SteamId, StickerPolicy};

/// A candidate demo that passed in-process verification. Constructible only
/// through the verified path (stage 5/6).
#[derive(Debug, Clone)]
pub struct VerifiedDemo {
    pub bytes: Vec<u8>,
}

/// A validated replay session. Holds the source bytes read-only.
pub struct ReplaySession {
    source: Vec<u8>,
    info: ReplayInfo,
    shape: crate::verify::run::DemoShape,
    /// Drop records from the inspect walk: (entity_packet_ordinal, entity_index).
    drops: HashSet<(usize, i32)>,
}

/// Reject sticker slot ids outside 0..5, duplicate slots and >5 stickers so
/// `decorate` never receives malformed sticker policies.
fn validate_stickers(p: &StickerPolicy) -> Result<()> {
    if let StickerPolicy::Replace(stickers) = p {
        if stickers.len() > 5 || stickers.iter().any(|s| s.slot >= 5) {
            return Err(ReplayError::new(
                Stage::Loadout,
                "印花槽位超出范围（最多 5 个，槽位编号 0–4）。",
            ));
        }
        let mut seen = Vec::with_capacity(stickers.len());
        for s in stickers {
            if seen.contains(&s.slot) {
                return Err(ReplayError::new(
                    Stage::Loadout,
                    "同一个印花槽位只能指定一张印花。",
                ));
            }
            seen.push(s.slot);
        }
    }
    Ok(())
}

// Scale the byte offset of each frame into this pass's portion of the job.
// A callback per percentage point keeps IPC traffic bounded on long replays.
fn pass<'a>(
    emit: &'a mut dyn FnMut(Progress),
    label: &'static str,
    total: usize,
    start: u8,
    end: u8,
) -> impl FnMut(usize) + 'a {
    let mut previous = start;
    emit(Progress {
        label,
        percent: start,
    });
    move |offset| {
        let percent = start + (offset as u64 * u64::from(end - start) / total as u64) as u8;
        if percent > previous {
            emit(Progress { label, percent });
            previous = percent;
        }
    }
}

impl ReplaySession {
    /// Open a replay from raw bytes (after `files::input` decompression).
    /// The caller hands over ownership; the session keeps the bytes.
    pub fn open(source: Vec<u8>, progress: &mut dyn FnMut(Progress)) -> Result<Self> {
        if source.len() < limits::MIN_DEMO || source.len() > limits::MAX_INPUT {
            return Err(ReplayError::new(Stage::Input, "回放长度无效"));
        }
        if &source[..8] != b"PBDEMS2\0" {
            return Err(ReplayError::new(Stage::Input, "不是 CS2 回放文件"));
        }
        let (info, stats, obs) = crate::demo::walk::inspect_progress(
            &source,
            None,
            &mut pass(progress, "识别阵营、玩家与装备", source.len(), 0, 97),
        )
        .map_err(|e| ReplayError::new(Stage::Container, e))?;
        if info.players.is_empty() {
            return Err(ReplayError::new(
                Stage::Entities,
                "没有找到可识别的真人玩家，请使用完整的 CS2 比赛回放。",
            ));
        }
        let shape = crate::verify::run::shape_from_stats(&stats);
        progress(Progress {
            label: "整理玩家装备",
            percent: 100,
        });
        Ok(Self {
            source,
            info,
            shape,
            drops: obs.drops,
        })
    }

    pub fn info(&self) -> &ReplayInfo {
        &self.info
    }

    pub fn source(&self) -> &[u8] {
        &self.source
    }

    /// Render the given edits for `player` and return a verified candidate.
    pub fn render(
        &self,
        player: SteamId,
        edits: &[Edit],
        progress: &mut dyn FnMut(Progress),
    ) -> Result<VerifiedDemo> {
        if edits.is_empty() {
            return Err(ReplayError::new(Stage::Rewrite, "请选择玩家和装备。"));
        }
        // Map (team, item) -> Selection (Go `palette`).
        let mut palette: HashMap<(i32, i32), Selection> = HashMap::new();
        for e in edits {
            validate_stickers(&e.selection.stickers)?;
            palette.insert((e.team as i32, e.item as i32), e.selection.clone());
        }

        let r = crate::demo::write_walk::write_progress(
            &self.source,
            player.as_u64() as i64,
            palette,
            &self.drops,
            &mut pass(progress, "按原主与阵营写入装备", self.source.len(), 0, 52),
        )
        .map_err(|e| ReplayError::new(Stage::Rewrite, e))?;
        if !r.changed_any {
            return Err(ReplayError::new(
                Stage::Loadout,
                "本场未找到所选阵营的自有装备。捡来的武器不会修改。",
            ));
        }
        let (info2, stats2, _o) = crate::demo::walk::inspect_progress(
            &r.out,
            Some(&r.assertions),
            &mut pass(progress, "回读装备并校验快照", r.out.len(), 52, 98),
        )
        .map_err(|e| ReplayError::new(Stage::Verify, e))?;
        if info2.map != self.info.map
            || info2.patch != self.info.patch
            || info2.players.len() != self.info.players.len()
        {
            return Err(ReplayError::new(
                Stage::Verify,
                "回放结构、实体顺序或涂装回读校验未通过。",
            ));
        }
        // The inspect walk also runs the Go `verifyLayout` pass per entity
        // packet and accumulates the same structural digest.
        if crate::verify::run::shape_from_stats(&stats2) != self.shape {
            return Err(ReplayError::new(
                Stage::Verify,
                "回放结构、实体顺序或涂装回读校验未通过。",
            ));
        }
        progress(Progress {
            label: "保存回放与配置",
            percent: 100,
        });
        Ok(VerifiedDemo { bytes: r.out })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pass_reports_only_forward_progress_from_frame_offsets() {
        let mut events = Vec::new();
        let mut record = |p: Progress| events.push(p.percent);
        {
            let mut tick = pass(&mut record, "test", 1000, 52, 98);
            for offset in [0, 1, 250, 250, 500, 501, 1000] {
                tick(offset);
            }
        }
        assert_eq!(events, [52, 63, 75, 98]);
    }

    #[test]
    fn sticker_policy_slot_validation() {
        use crate::types::Sticker;
        let st = |slot: u8| Sticker {
            slot,
            id: 1234,
            wear: 0.1,
            rotation: 0.0,
        };
        assert!(validate_stickers(&StickerPolicy::Keep).is_ok());
        assert!(validate_stickers(&StickerPolicy::Replace(vec![st(0), st(4)])).is_ok());
        assert!(validate_stickers(&StickerPolicy::Replace(vec![st(5)])).is_err());
        assert!(validate_stickers(&StickerPolicy::Replace(vec![st(1), st(1)])).is_err());
        assert!(validate_stickers(&StickerPolicy::Replace(vec![
            st(0),
            st(1),
            st(2),
            st(3),
            st(4),
            st(0),
        ]))
        .is_err());
    }
}
