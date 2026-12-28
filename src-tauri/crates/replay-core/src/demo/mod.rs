//! DEM container: frame-stream reader/writer, mirroring Go offline.go `walk`.

pub mod frame;
pub mod packet;
pub mod walk;
pub mod write_walk;

pub use frame::{read_frames, round_trip, scan, Container, Frame, FrameHeader};
pub use walk::{inspect, inspect_info, inspect_info_audited, walk, WalkStats};
pub use write_walk::{write_demo, WriteWalkResult};
