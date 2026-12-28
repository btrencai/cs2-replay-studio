//! ReplaySession: owns the validated source bytes and a read-only summary.

use std::collections::HashMap;

use crate::error::{ReplayError, Result, Stage};
use crate::limits;
use crate::types::{Edit, Progress, ReplayInfo, Selection, SteamId};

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
        progress(Progress {
            label: "读取",
            percent: 0,
        });

        let (info, _stats, _obs) = crate::demo::inspect_info(&source)
            .map_err(|e| ReplayError::new(Stage::Container, e))?;
        if info.players.is_empty() {
            return Err(ReplayError::new(
                Stage::Entities,
                "没有找到可识别的真人玩家，请使用完整的 CS2 比赛回放。",
            ));
        }
        let v = crate::verify::run::verify_demo(&source)
            .map_err(|e| ReplayError::new(Stage::Verify, e))?;
        progress(Progress {
            label: "识别",
            percent: 100,
        });
        Ok(Self {
            source,
            info,
            shape: v.shape,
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
            palette.insert((e.team as i32, e.item as i32), e.selection.clone());
        }

        progress(Progress {
            label: "写入",
            percent: 0,
        });
        let r = crate::demo::write_demo(&self.source, player.as_u64() as i64, palette)
            .map_err(|e| ReplayError::new(Stage::Rewrite, e))?;
        if !r.changed_any {
            return Err(ReplayError::new(
                Stage::Loadout,
                "本场未找到所选阵营的自有装备。捡来的武器不会修改。",
            ));
        }
        progress(Progress {
            label: "回读",
            percent: 0,
        });
        // Verify: the candidate must re-open and report the same map/patch/players.
        let (info2, _s, _o) =
            crate::demo::inspect_info(&r.out).map_err(|e| ReplayError::new(Stage::Verify, e))?;
        if info2.map != self.info.map
            || info2.patch != self.info.patch
            || info2.players.len() != self.info.players.len()
        {
            return Err(ReplayError::new(
                Stage::Verify,
                "回放结构、实体顺序或涂装回读校验未通过。",
            ));
        }
        // Independent layout verification (Go `verifyLayout` + shape compare).
        let v = crate::verify::run::verify_demo(&r.out)
            .map_err(|e| ReplayError::new(Stage::Verify, e))?;
        if v.shape != self.shape {
            return Err(ReplayError::new(
                Stage::Verify,
                "回放结构、实体顺序或涂装回读校验未通过。",
            ));
        }
        // Read-back audit: re-decode the candidate and compare every written value.
        crate::verify::changes::verify_assertions(&r.out, &r.assertions)
            .map_err(|e| ReplayError::new(Stage::Verify, e))?;
        progress(Progress {
            label: "保存",
            percent: 100,
        });
        Ok(VerifiedDemo { bytes: r.out })
    }
}
