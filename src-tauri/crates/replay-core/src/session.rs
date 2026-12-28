//! ReplaySession: owns the validated source bytes and a read-only summary.
//!
//! Stage 1 skeleton. The actual container parser arrives in stage 2.

use crate::error::{ReplayError, Result, Stage};
use crate::limits;
use crate::types::{Progress, ReplayInfo};

/// A validated replay session. Holds the source bytes read-only.
pub struct ReplaySession {
    source: Vec<u8>,
    info: ReplayInfo,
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
        // Stage 2 fills in container parsing; for now this is a stub.
        let _ = &source;
        Err(ReplayError::new(Stage::Container, "容器解析在阶段 2 实现"))
    }

    pub fn info(&self) -> &ReplayInfo {
        &self.info
    }

    pub fn source(&self) -> &[u8] {
        &self.source
    }
}
