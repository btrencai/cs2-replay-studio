//! Snappy raw block helpers (the format used inside DEM frames via `snappy.Decode/Encode`).

use super::WireError;

/// Max decompressed size of a single Snappy frame, 96 MiB (plan §7).
pub const MAX_SNAPPY_FRAME: usize = crate::limits::MAX_SNAPPY_FRAME;

const FRAME_LIMIT_MSG: &str = "回放帧过大或格式不受支持。";

/// Decompress a raw Snappy block, refusing headers that declare > 96 MiB.
pub fn decompress(body: &[u8]) -> Result<Vec<u8>, WireError> {
    let n = snap::raw::decompress_len(body).map_err(|_| WireError::BadInput(FRAME_LIMIT_MSG))?;
    if n > MAX_SNAPPY_FRAME {
        return Err(WireError::BadInput(FRAME_LIMIT_MSG));
    }
    let mut dec = snap::raw::Decoder::new();
    let out = dec
        .decompress_vec(body)
        .map_err(|_| WireError::BadInput(FRAME_LIMIT_MSG))?;
    if out.len() > MAX_SNAPPY_FRAME || out.len() != n {
        return Err(WireError::BadInput(FRAME_LIMIT_MSG));
    }
    Ok(out)
}

/// Compress a block with raw Snappy (used when a modified frame must be re-packed).
///
/// Returns `Err` on failure or when `body` exceeds the single-frame limit so
/// callers never emit a frame marked compressed but containing raw bytes.
pub fn compress(body: &[u8]) -> Result<Vec<u8>, String> {
    if body.len() > MAX_SNAPPY_FRAME {
        return Err(FRAME_LIMIT_MSG.to_string());
    }
    let mut enc = snap::raw::Encoder::new();
    enc.compress_vec(body)
        .map_err(|e| format!("Snappy 压缩失败：{e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compress_decompress_round_trip_and_bad_input() {
        let data = b"abc abc abc abc".repeat(100);
        let packed = compress(&data).expect("snappy compress");
        assert_eq!(decompress(&packed).unwrap(), data);
        assert!(compress(&[]).is_ok());
        assert!(decompress(&[0xFF, 0xFF, 0xFF]).is_err());
    }
}
