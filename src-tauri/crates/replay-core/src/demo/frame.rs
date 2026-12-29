//! DEM frame-stream scanner.
//!
//! Mirrors the framing half of Go `walk` (offline.go): little-endian header,
//! varint frames, `cmd = command & 63`, compression bit `0x40`, tick is a
//! signed 32-bit varint, and info/index offsets must point at the right frames.
//!
//! Stage 2 only needs to read and re-emit frames byte-for-byte, so a
//! "round-trip" re-serialisation is provided.

use crate::limits;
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
    if inp.len() < limits::MIN_DEMO || &inp[..8] != b"PBDEMS2\0" {
        return Err("请选择 CS2 的 .dem 文件。".into());
    }
    let info_pos = u32::from_le_bytes([inp[8], inp[9], inp[10], inp[11]]) as usize;
    let index_pos = u32::from_le_bytes([inp[12], inp[13], inp[14], inp[15]]) as usize;
    let info_ok = inp
        .get(info_pos)
        .is_some_and(|b| info_pos >= HEADER_LEN && (b & 63) == 2);
    let index_ok = index_pos == 0
        || inp
            .get(index_pos)
            .is_some_and(|b| index_pos >= HEADER_LEN && (b & 63) == 15);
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
    parse_header(inp)?;
    if inp.len() > limits::MAX_INPUT {
        return Err("回放文件过大。".into());
    }
    let mut out = Vec::with_capacity(inp.len().min(limits::MAX_OUTPUT));
    out.extend_from_slice(&inp[..HEADER_LEN]);

    let mut i = HEADER_LEN;
    while i < inp.len() {
        let cmd_raw = read_varint(inp, &mut i).map_err(|e| e.to_string())?;
        if cmd_raw > 127 {
            return Err("无效的回放帧。".into());
        }
        let cmd = cmd_raw as u8;
        let tick = read_varint(inp, &mut i).map_err(|e| e.to_string())?;
        let sz_u64 = read_varint(inp, &mut i).map_err(|e| e.to_string())?;
        let sz = usize::try_from(sz_u64).map_err(|_| "无效的回放帧。".to_string())?;
        let end = i
            .checked_add(sz)
            .ok_or_else(|| "无效的回放帧。".to_string())?;
        if end > inp.len() {
            return Err("无效的回放帧。".into());
        }
        let body = inp
            .get(i..end)
            .ok_or_else(|| "无效的回放帧。".to_string())?;
        i = end;
        let kind = FrameKind::from_cmd(cmd);
        if (tick as i32) > MAX_DEMO_TICK as i32 {
            return Err("无效的回放帧。".into());
        }
        let needed =
            limits::checked_add(body.len(), 21).ok_or_else(|| "输出文件过大。".to_string())?;
        limits::checked_add(out.len(), needed)
            .filter(|&l| l <= limits::MAX_OUTPUT)
            .ok_or_else(|| "输出文件超过大小限制。".to_string())?;
        if kind == FrameKind::Info {
            let now = u32::try_from(out.len()).map_err(|_| "回放偏移超出范围。".to_string())?;
            let dst = out
                .get_mut(8..12)
                .ok_or_else(|| "无效的文件头。".to_string())?;
            dst.copy_from_slice(&now.to_le_bytes());
        } else if kind == FrameKind::Index {
            let now = u32::try_from(out.len()).map_err(|_| "回放偏移超出范围。".to_string())?;
            let dst = out
                .get_mut(12..16)
                .ok_or_else(|| "无效的文件头。".to_string())?;
            dst.copy_from_slice(&now.to_le_bytes());
        }
        out.push(cmd);
        crate::wire::protobuf::append_varint(&mut out, tick);
        crate::wire::protobuf::append_varint(&mut out, sz as u64);
        out.extend_from_slice(body);
    }
    Ok(out)
}

/// A frame header plus a borrowed slice of its raw (possibly compressed) body.
/// No decompression or body copy happens until `expand()` is called.
#[derive(Debug, Clone)]
pub struct RawFrame<'a> {
    /// Byte offset of the command varint in the input.
    pub pos: usize,
    /// Byte offset of the next frame (end of this frame's body).
    pub next_pos: usize,
    pub cmd: u8,
    pub tick: i32,
    pub kind: FrameKind,
    /// Raw body bytes, still compressed when `compressed` is true.
    pub body: &'a [u8],
    pub compressed: bool,
}

impl<'a> RawFrame<'a> {
    /// Expand the frame body on demand: zero-copy borrow for uncompressed
    /// frames, Snappy decompression (with the 96 MiB cap) for compressed ones.
    pub fn expand(&self) -> Result<std::borrow::Cow<'a, [u8]>, String> {
        if self.compressed {
            expand(self.cmd, self.body).map(std::borrow::Cow::Owned)
        } else {
            Ok(std::borrow::Cow::Borrowed(self.body))
        }
    }
}

/// Lazy iterator over raw frame headers and borrowed bodies, starting after the
/// 16-byte fixed header. Validates `cmd <= 127`, tick range and `sz` bounds before
/// advancing. On error it yields one `Err` and then terminates.
pub struct FrameIter<'a> {
    inp: &'a [u8],
    pos: usize,
    done: bool,
    offsets: Option<(usize, usize)>,
}

impl<'a> FrameIter<'a> {
    pub fn new(inp: &[u8]) -> Result<FrameIter<'_>, String> {
        if inp.len() > limits::MAX_INPUT {
            return Err("回放文件过大。".into());
        }
        Ok(FrameIter {
            inp,
            pos: HEADER_LEN.min(inp.len()),
            done: false,
            offsets: None,
        })
    }

    /// Additionally enforce that Info / Index frames sit exactly at the header's
    /// info/index offsets (and at most one of each is encountered).
    pub fn with_offset_validation(mut self, hdr: &FrameHeader) -> Self {
        self.offsets = Some((hdr.info_pos, hdr.index_pos));
        self
    }
}

impl<'a> Iterator for FrameIter<'a> {
    type Item = Result<RawFrame<'a>, String>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done || self.pos >= self.inp.len() {
            return None;
        }
        let inp = self.inp;
        let pos = self.pos;
        let mut i = self.pos;
        let res = (|| {
            let cmd_raw = read_varint(inp, &mut i).map_err(|e| e.to_string())?;
            if cmd_raw > 127 {
                return Err("无效的回放帧：命令字超出范围。".to_string());
            }
            let cmd = cmd_raw as u8;
            let tick = read_varint(inp, &mut i).map_err(|e| e.to_string())? as i32;
            if tick > MAX_DEMO_TICK as i32 {
                return Err("无效的回放帧：tick 超出范围。".to_string());
            }
            let sz_u64 = read_varint(inp, &mut i).map_err(|e| e.to_string())?;
            let sz = usize::try_from(sz_u64).map_err(|_| "无效的回放帧：长度溢出。".to_string())?;
            let end = i
                .checked_add(sz)
                .ok_or_else(|| "无效的回放帧。".to_string())?;
            let body = inp
                .get(i..end)
                .ok_or_else(|| "无效的回放帧：长度越界。".to_string())?;
            let kind = FrameKind::from_cmd(cmd);
            if let Some((info_pos, index_pos)) = self.offsets {
                if (kind == FrameKind::Info && pos != info_pos)
                    || (kind == FrameKind::Index && pos != index_pos)
                {
                    return Err("回放信息或索引偏移错误。".to_string());
                }
            }
            Ok((
                end,
                RawFrame {
                    pos,
                    next_pos: end,
                    cmd,
                    tick,
                    kind,
                    body,
                    compressed: cmd & 64 != 0,
                },
            ))
        })();
        match res {
            Ok((next_pos, raw)) => {
                self.pos = next_pos;
                Some(Ok(raw))
            }
            Err(e) => {
                self.done = true;
                Some(Err(e))
            }
        }
    }
}

/// Create a lazy raw frame iterator (borrowed bodies, no up-front decompression).
pub fn raw_frames_iter(inp: &[u8]) -> Result<FrameIter<'_>, String> {
    FrameIter::new(inp)
}

/// Streaming iterator over DEM frames with decompressed `data` bodies.
pub struct Frames<'a> {
    inner: FrameIter<'a>,
}

impl<'a> Iterator for Frames<'a> {
    type Item = Result<Frame<'a>, String>;

    fn next(&mut self) -> Option<Self::Item> {
        let item = self.inner.next()?;
        Some(item.and_then(|raw| {
            let data = raw.expand()?.into_owned();
            Ok(Frame {
                pos: raw.pos,
                cmd: raw.cmd,
                kind: raw.kind,
                tick: raw.tick,
                body: raw.body,
                data,
                compressed: raw.compressed,
            })
        }))
    }
}

/// Create a streaming iterator over frames with decompressed bodies, avoiding
/// buffering every frame's `data` in memory at once.
pub fn read_frames_iter(inp: &[u8]) -> Result<Frames<'_>, String> {
    Ok(Frames {
        inner: FrameIter::new(inp)?,
    })
}

/// Visit frames one at a time, releasing each frame's decompressed buffer after
/// the callback returns. Returns the number of frames visited.
pub fn visit_frames(
    inp: &[u8],
    mut visit: impl FnMut(Frame<'_>) -> Result<(), String>,
) -> Result<usize, String> {
    let mut count = 0usize;
    for item in read_frames_iter(inp)? {
        let frame = item?;
        visit(frame)?;
        count = limits::checked_add(count, 1).ok_or_else(|| "帧计数溢出。".to_string())?;
    }
    Ok(count)
}

/// Read all frames in order, with the body decompressed (`data`).
pub fn read_frames(inp: &[u8]) -> Result<Vec<Frame<'_>>, String> {
    let mut out = Vec::new();
    for item in read_frames_iter(inp)? {
        out.push(item?);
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
        let sz_u64 = read_varint(inp, &mut i).map_err(|e| e.to_string())?;
        let sz = usize::try_from(sz_u64).map_err(|_| "无效的回放帧。".to_string())?;
        let end = i
            .checked_add(sz)
            .ok_or_else(|| "无效的回放帧。".to_string())?;
        if end > inp.len() || cmd > 127 {
            return Err("无效的回放帧。".into());
        }
        let body = inp
            .get(i..end)
            .ok_or_else(|| "无效的回放帧。".to_string())?;
        i = end;

        let cmd8 = cmd as u8;
        let kind = FrameKind::from_cmd(cmd8);
        if tick_raw > MAX_DEMO_TICK as i32 {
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
        c.frames = c
            .frames
            .checked_add(1)
            .ok_or_else(|| "帧计数溢出。".to_string())?;

        let data = expand(cmd8, body)?;
        match kind {
            FrameKind::Header => {
                if pos != HEADER_LEN || seen_header {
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
                c.packets = c
                    .packets
                    .checked_add(msgs)
                    .ok_or_else(|| "包消息计数溢出。".to_string())?;
            }
            FrameKind::FullSnapshot => {
                if let Some(pkt) = get_pb(&data, 2) {
                    c.packets = c
                        .packets
                        .checked_add(packet::count_messages(pkt))
                        .ok_or_else(|| "包消息计数溢出。".to_string())?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::borrow::Cow;

    fn push_frame(out: &mut Vec<u8>, cmd: u8, tick: u64, body: &[u8]) {
        crate::wire::protobuf::append_varint(out, cmd as u64);
        crate::wire::protobuf::append_varint(out, tick);
        crate::wire::protobuf::append_varint(out, body.len() as u64);
        out.extend_from_slice(body);
    }

    #[test]
    fn raw_frame_iter_borrows_uncompressed_and_expands_snappy() {
        let mut inp = b"PBDEMS2\0\0\0\0\0\0\0\0\0".to_vec();
        assert_eq!(inp.len(), 16);
        push_frame(&mut inp, 7, 10, b"hello");
        let packed = snappy::compress(b"compressed body compressed body").unwrap();
        push_frame(&mut inp, 7 | 64, 11, &packed);

        let raw: Vec<RawFrame<'_>> = raw_frames_iter(&inp)
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(raw.len(), 2);
        assert_eq!(raw[0].pos, 16);
        assert_eq!(raw[0].next_pos, raw[1].pos);
        assert!(!raw[0].compressed);
        match raw[0].expand().unwrap() {
            Cow::Borrowed(b) => assert_eq!(b, b"hello"),
            Cow::Owned(_) => panic!("uncompressed frame must borrow"),
        }
        assert!(raw[1].compressed);
        assert_eq!(
            raw[1].expand().unwrap().as_ref(),
            b"compressed body compressed body"
        );
        assert_eq!(raw[1].body, packed.as_slice());
    }

    #[test]
    fn rejects_bad_cmd_tick_and_oversized_length_without_panic() {
        // cmd varint > 127 (0x80 0x01 = 128, 0xC0 0x80 ... u64 varint).
        for cmd_enc in [
            vec![0x80, 0x01],
            vec![0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x01],
        ] {
            let mut inp = b"PBDEMS2\0\0\0\0\0\0\0\0\0".to_vec();
            inp.extend_from_slice(&cmd_enc);
            inp.extend_from_slice(&[0, 0]); // tick 0, size 0
            assert!(read_frames(&inp).is_err());
            assert!(raw_frames_iter(&inp).unwrap().next().unwrap().is_err());
        }
        // Huge size varint (u64::MAX) must fail checked bounds, not wrap.
        let mut inp = b"PBDEMS2\0\0\0\0\0\0\0\0\0".to_vec();
        inp.extend_from_slice(&[
            7, 0, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x01,
        ]);
        assert!(read_frames(&inp).is_err());
        assert!(round_trip(&inp).is_err());

        // Truncated body.
        let mut inp2 = b"PBDEMS2\0\0\0\0\0\0\0\0\0".to_vec();
        push_frame(&mut inp2, 7, 0, b"abcdef");
        inp2.truncate(inp2.len() - 3);
        assert!(read_frames(&inp2).is_err());
    }
}
