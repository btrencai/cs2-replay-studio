//! DEM frame-stream scanner.
//!
//! Mirrors the framing half of Go `walk` (offline.go): little-endian header,
//! varint frames, `cmd = command & 63`, compression bit `0x40`, tick is a
//! signed 32-bit varint, and info/index offsets must point at the right frames.
//!
//! Stage 2 only needs to read and re-emit frames byte-for-byte, so a
//! "round-trip" re-serialisation is provided.

use crate::wire::protobuf::{get_pb, read_varint};
use crate::wire::snappy;

use super::packet;

pub const MAX_DEMO_TICK: i64 = 1 << 30;
pub const HEADER_LEN: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameKind {
    Header,       // 1
    Info,         // 2
    SendTables,   // 4
    ClassInfo,    // 5
    StringTables, // 6
    Packet,       // 7
    Signon,       // 8
    FullSnapshot, // 13
    Index,        // 15
    Other(u8),
}

impl FrameKind {
    pub fn from_cmd(cmd: u8) -> Self {
        match cmd & 63 {
            1 => FrameKind::Header,
            2 => FrameKind::Info,
            4 => FrameKind::SendTables,
            5 => FrameKind::ClassInfo,
            6 => FrameKind::StringTables,
            7 => FrameKind::Packet,
            8 => FrameKind::Signon,
            13 => FrameKind::FullSnapshot,
            15 => FrameKind::Index,
            x => FrameKind::Other(x),
        }
    }
}

/// A located DEM frame. `payload` is the raw (possibly compressed) slice.
#[derive(Debug, Clone)]
pub struct Frame<'a> {
    /// byte offset of the command varint in the file
    pub pos: usize,
    pub cmd: u8,
    pub kind: FrameKind,
    /// signed 32-bit tick as the Go code reads it (`int(int32(vi(...)))`)
    pub tick: i32,
    /// the raw body, still compressed if `cmd & 64 != 0`
    pub body: &'a [u8],
    /// the body after decompression (or body as-is when not compressed)
    pub data: Vec<u8>,
    pub compressed: bool,
}

pub struct FrameHeader {
    pub info_pos: usize,
    pub index_pos: usize,
}

/// Parse the 16-byte fixed header and validate the info/index offsets the way Go does.
pub fn parse_header(inp: &[u8]) -> Result<FrameHeader, String> {
    if inp.len() < 17 || &inp[..8] != b"PBDEMS2\0" {
        return Err("请选择 CS2 的 .dem 文件。".into());
    }
    let info_pos = u32::from_le_bytes(inp[8..12].try_into().unwrap()) as usize;
    let index_pos = u32::from_le_bytes(inp[12..16].try_into().unwrap()) as usize;
    let info_ok = info_pos >= 16 && info_pos < inp.len() && (inp[info_pos] & 63) == 2;
    let index_ok =
        index_pos == 0 || (index_pos >= 16 && index_pos < inp.len() && (inp[index_pos] & 63) == 15);
    if !info_ok || !index_ok {
        return Err("文件尾索引不完整，建议重新下载完整比赛。".into());
    }
    Ok(FrameHeader {
        info_pos,
        index_pos,
    })
}

/// Decompress a frame body deciding from the compression flag.
fn expand(cmd: u8, body: &[u8]) -> Result<Vec<u8>, String> {
    if cmd & 64 != 0 {
        snappy::decompress(body).map_err(|e| format!("{e}"))
    } else {
        Ok(body.to_vec())
    }
}

/// Summary of a read-only frame scan.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Container {
    pub frames: usize,
    pub header_tick: i32,
    pub map: String,
    pub patch: i32,
    pub info_pos: usize,
    pub index_pos: usize,
    pub entities: usize,
    pub packets: usize,
}

/// Re-emit the frame stream unchanged (no rewriting). A byte-for-byte copy of
/// the input is the stage 2 acceptance property for an unmodified round trip.
pub fn round_trip(inp: &[u8]) -> Result<Vec<u8>, String> {
    let hdr = parse_header(inp)?;
    let mut out = Vec::with_capacity(inp.len());
    out.extend_from_slice(&inp[..HEADER_LEN]);

    let mut i = HEADER_LEN;
    while i < inp.len() {
        let pos = i;
        let cmd = read_varint(inp, &mut i).map_err(|e| e.to_string())? as u8;
        let tick = read_varint(inp, &mut i).map_err(|e| e.to_string())?;
        let sz = read_varint(inp, &mut i).map_err(|e| e.to_string())? as usize;
        if i + sz > inp.len() {
            return Err("无效的回放帧。".into());
        }
        let body = &inp[i..i + sz];
        i += sz;
        let kind = FrameKind::from_cmd(cmd);
        if (tick as i32) > MAX_DEMO_TICK as i32 || cmd > 127 {
            return Err("无效的回放帧。".into());
        }
        if kind == FrameKind::Info {
            let now = out.len() as u32;
            out[8..12].copy_from_slice(&now.to_le_bytes());
        } else if kind == FrameKind::Index {
            let now = out.len() as u32;
            out[12..16].copy_from_slice(&now.to_le_bytes());
        }
        let _ = pos;
        out.push(cmd);
        crate::wire::protobuf::append_varint(&mut out, tick);
        crate::wire::protobuf::append_varint(&mut out, sz as u64);
        out.extend_from_slice(body);
    }
    let _ = hdr;
    Ok(out)
}

/// Read all frames in order, with the body decompressed (`data`).
pub fn read_frames(inp: &[u8]) -> Result<Vec<Frame<'_>>, String> {
    let mut out = Vec::new();
    let mut i = HEADER_LEN;
    while i < inp.len() {
        let pos = i;
        let cmd = read_varint(inp, &mut i).map_err(|e| e.to_string())? as u8;
        let tick = read_varint(inp, &mut i).map_err(|e| e.to_string())? as i32;
        let sz = read_varint(inp, &mut i).map_err(|e| e.to_string())? as usize;
        if i + sz > inp.len() {
            return Err("无效的回放帧。".into());
        }
        let body = &inp[i..i + sz];
        i += sz;
        let compressed = cmd & 64 != 0;
        let data = expand(cmd, body)?;
        out.push(Frame {
            pos,
            cmd,
            kind: FrameKind::from_cmd(cmd),
            tick,
            body,
            data,
            compressed,
        });
    }
    Ok(out)
}

/// Read-only scan of the frame stream.
///
/// Validates: PBDEMS2 header, info/index offsets, frame varints, tick range.
/// Collects `CDemoFileHeader` map/patch. Does not decode entity payloads.
pub fn scan(inp: &[u8]) -> Result<Container, String> {
    let hdr = parse_header(inp)?;
    let mut c = Container {
        info_pos: hdr.info_pos,
        index_pos: hdr.index_pos,
        ..Default::default()
    };
    let mut seen_header = false;
    let mut seen_info = false;
    let mut seen_index = false;

    let mut i = HEADER_LEN;
    while i < inp.len() {
        let pos = i;
        let cmd = read_varint(inp, &mut i).map_err(|e| e.to_string())?;
        let tick_raw = read_varint(inp, &mut i).map_err(|e| e.to_string())? as i32;
        let sz = read_varint(inp, &mut i).map_err(|e| e.to_string())? as usize;
        if i + sz > inp.len() {
            return Err("无效的回放帧。".into());
        }
        let body = &inp[i..i + sz];
        i += sz;

        let kind = FrameKind::from_cmd(cmd as u8);
        if tick_raw > MAX_DEMO_TICK as i32 || cmd > 127 {
            return Err("无效的回放帧。".into());
        }
        if kind == FrameKind::Info {
            if hdr.info_pos != pos || seen_info {
                return Err("回放信息偏移错误。".into());
            }
            seen_info = true;
        }
        if kind == FrameKind::Index {
            if hdr.index_pos != pos || seen_index {
                return Err("回放索引偏移错误。".into());
            }
            seen_index = true;
        }
        c.frames += 1;

        let data = expand(cmd as u8, body)?;
        match kind {
            FrameKind::Header => {
                if pos != 16 || seen_header {
                    return Err("无法识别文件头。".into());
                }
                seen_header = true;
                let h: crate::wire::CDemoFileHeader =
                    prost::Message::decode(data.as_slice()).map_err(|e| e.to_string())?;
                c.map = h.map_name.unwrap_or_default();
                c.patch = h.patch_version.unwrap_or(0);
                c.header_tick = tick_raw;
            }
            FrameKind::Packet | FrameKind::Signon => {
                // Count messages in the packet stream without decoding entities yet.
                let msgs = packet::count_messages(&data);
                c.packets += msgs;
            }
            FrameKind::FullSnapshot => {
                if let Some(pkt) = get_pb(&data, 2) {
                    c.packets += packet::count_messages(pkt);
                }
            }
            _ => {}
        }
    }

    if !seen_header || !seen_info || (hdr.index_pos != 0 && !seen_index) {
        return Err("回放不完整或实体长度表校验失败。".into());
    }
    Ok(c)
}
