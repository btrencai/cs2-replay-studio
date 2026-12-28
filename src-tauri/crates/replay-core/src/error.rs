//! Error type for replay-core. Input-related failures are recoverable `Result`s
//! carrying the stage and, when known, a tick / packet / entity / field location.

use std::fmt;

/// Processing stage, used to build user-facing messages and diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Input,
    Container,
    Schema,
    Entities,
    Loadout,
    Rewrite,
    Verify,
}

impl Stage {
    pub fn label(self) -> &'static str {
        match self {
            Stage::Input => "读取",
            Stage::Container => "容器",
            Stage::Schema => "结构",
            Stage::Entities => "实体",
            Stage::Loadout => "装备",
            Stage::Rewrite => "写入",
            Stage::Verify => "回读",
        }
    }
}

/// A recoverable replay-core error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayError {
    pub stage: Stage,
    pub message: String,
    pub tick: Option<i32>,
    pub packet: Option<usize>,
    pub entity: Option<u32>,
    pub field: Option<String>,
}

impl ReplayError {
    pub fn new(stage: Stage, message: impl Into<String>) -> Self {
        Self {
            stage,
            message: message.into(),
            tick: None,
            packet: None,
            entity: None,
            field: None,
        }
    }

    pub fn with_tick(mut self, tick: i32) -> Self {
        self.tick = Some(tick);
        self
    }

    pub fn with_packet(mut self, packet: usize) -> Self {
        self.packet = Some(packet);
        self
    }

    pub fn with_entity(mut self, entity: u32) -> Self {
        self.entity = Some(entity);
        self
    }

    pub fn with_field(mut self, field: impl Into<String>) -> Self {
        self.field = Some(field.into());
        self
    }

    /// Full diagnostic text with whatever location is known.
    pub fn detail(&self) -> String {
        let mut s = format!("[{}] {}", self.stage.label(), self.message);
        if let Some(t) = self.tick {
            s.push_str(&format!("（tick {t}）"));
        }
        if let Some(p) = self.packet {
            s.push_str(&format!("（包 {p}）"));
        }
        if let Some(e) = self.entity {
            s.push_str(&format!("（实体 {e}）"));
        }
        if let Some(f) = &self.field {
            s.push_str(&format!("（字段 {f}）"));
        }
        s
    }
}

impl fmt::Display for ReplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.detail())
    }
}

impl std::error::Error for ReplayError {}

pub type Result<T> = std::result::Result<T, ReplayError>;
