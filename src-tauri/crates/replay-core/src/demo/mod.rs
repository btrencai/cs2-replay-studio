//! DEM container: frame-stream reader/writer, mirroring Go offline.go `walk`.

pub mod frame;
pub mod packet;
pub mod walk;

pub use frame::{read_frames, round_trip, scan, Container, Frame, FrameHeader};
pub use walk::{inspect, inspect_info, walk, WalkStats};
