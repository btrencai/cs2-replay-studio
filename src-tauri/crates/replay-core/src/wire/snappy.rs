//! Snappy raw block helpers (the format used inside DEM frames via `snappy.Decode/Encode`).

use super::WireError;

/// Max decompressed size of a single Snappy frame, 96 MiB (plan §7).
pub const MAX_SNAPPY_FRAME: usize = 96 << 20;

/// Decompress a raw Snappy block, refusing headers that declare > 96 MiB.
pub fn decompress(body: &[u8]) -> Result<Vec<u8>, WireError> {
    let n = snap::raw::decompress_len(body)
        .map_err(|_| WireError::BadInput("回放帧过大或格式不受支持。"))?;
    if n > MAX_SNAPPY_FRAME {
        return Err(WireError::BadInput("回放帧过大或格式不受支持。"));
    }
    let mut dec = snap::raw::Decoder::new();
    let out = dec
        .decompress_vec(body)
        .map_err(|_| WireError::BadInput("回放帧过大或格式不受支持。"))?;
    if out.len() > MAX_SNAPPY_FRAME {
        return Err(WireError::BadInput("回放帧过大或格式不受支持。"));
    }
    Ok(out)
}

/// Compress a block with raw Snappy (used when a modified frame must be re-packed).
pub fn compress(body: &[u8]) -> Vec<u8> {
    let mut enc = snap::raw::Encoder::new();
    enc.compress_vec(body).unwrap_or_else(|_| body.to_vec())
}
