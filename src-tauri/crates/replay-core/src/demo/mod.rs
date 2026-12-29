//! DEM container: frame-stream reader/writer, mirroring Go offline.go `walk`.

pub mod frame;
pub mod packet;
pub mod walk;
pub mod write_walk;

pub use frame::{
    raw_frames_iter, read_frames, read_frames_iter, round_trip, scan, visit_frames, Container,
    Frame, FrameHeader, FrameIter, Frames, RawFrame,
};
pub use walk::{inspect, inspect_info, inspect_info_audited, walk, WalkStats};
pub use write_walk::{write_demo, WriteWalkResult};
