//! DEM container: frame-stream reader/writer, mirroring Go offline.go `walk`.

pub mod frame;
pub mod packet;

pub use frame::{read_frames, round_trip, scan, Container, Frame, FrameHeader};
