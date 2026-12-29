//! Bit-level reader/writer, a faithful port of the Go `reader` (reader.go) and
//! `bitsOut` (offline.go).
//!
//! Semantics that must match exactly:
//! - bits are consumed LSB-first;
//! - `bitCount` counts unread bits buffered from the current byte;
//! - when reading fails the Go code panics; here we return `Err` instead.

use super::WireError;

/// Bit reader over an immutable byte slice.
#[derive(Debug, Clone)]
pub struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
    bit_val: u64,
    bit_count: u32,
}

impl<'a> Reader<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self {
            buf,
            pos: 0,
            bit_val: 0,
            bit_count: 0,
        }
    }

    pub fn pos(&self) -> usize {
        self.pos
    }

    pub fn size(&self) -> usize {
        self.buf.len()
    }

    pub fn bit_count(&self) -> u32 {
        self.bit_count
    }

    /// Number of unread bits remaining, including bits already buffered by
    /// `peek_bits` / earlier reads that have not been consumed yet.
    pub fn rem_bits(&self) -> usize {
        self.buf
            .len()
            .saturating_sub(self.pos)
            .saturating_mul(8)
            .saturating_add(self.bit_count as usize)
    }

    /// Number of complete unread 8-bit groups available from the current bit
    /// position (equals unread whole bytes when byte-aligned). Unlike a naive
    /// `buf.len() - pos`, this accounts for whole bytes pulled into the internal
    /// buffer by `peek_bits` or unaligned reads.
    pub fn rem_bytes(&self) -> usize {
        self.rem_bits() / 8
    }

    /// `bpos(r) = r.pos*8 - int(r.bitCount)` — absolute bit position.
    pub fn bit_pos(&self) -> i64 {
        (self.pos as i64) * 8 - self.bit_count as i64
    }

    fn next_byte(&mut self) -> Result<u8, WireError> {
        if self.pos >= self.buf.len() {
            return Err(WireError::Eof);
        }
        let b = self.buf[self.pos];
        self.pos += 1;
        Ok(b)
    }

    pub fn read_bits(&mut self, n: u32) -> Result<u32, WireError> {
        if n > 32 {
            return Err(WireError::BadInput("read_bits > 32"));
        }
        while n > self.bit_count {
            let b = self.next_byte()?;
            self.bit_val |= (b as u64) << self.bit_count;
            self.bit_count += 8;
        }
        let x = self.bit_val & ((1u64 << n) - 1);
        self.bit_val >>= n;
        self.bit_count -= n;
        Ok(x as u32)
    }

    /// Peek n bits (n <= 32) without consuming them (bits beyond end read as zero).
    pub fn peek_bits(&mut self, n: u32) -> u32 {
        if n > 32 {
            return 0;
        }
        while self.bit_count < n && self.pos < self.buf.len() {
            self.bit_val |= (self.buf[self.pos] as u64) << self.bit_count;
            self.pos += 1;
            self.bit_count += 8;
        }
        (self.bit_val & ((1u64 << n) - 1)) as u32
    }

    pub fn skip_bits(&mut self, n: u32) -> Result<(), WireError> {
        if n > self.bit_count {
            // Dropping the buffered bits brings us back to the byte boundary
            // at `self.pos`, after which whole bytes can be skipped directly.
            let rem = (n - self.bit_count) as usize;
            let full_bytes = rem / 8;
            let tail_bits = (rem % 8) as u32;
            let end = self
                .pos
                .checked_add(full_bytes)
                .ok_or(WireError::BadInput("skip_bits position overflow"))?;
            if end > self.buf.len() {
                return Err(WireError::Eof);
            }
            self.bit_val = 0;
            self.bit_count = 0;
            self.pos = end;
            if tail_bits > 0 {
                self.read_bits(tail_bits)?;
            }
            Ok(())
        } else {
            self.bit_val >>= n;
            self.bit_count -= n;
            Ok(())
        }
    }

    pub fn read_byte(&mut self) -> Result<u8, WireError> {
        if self.bit_count == 0 {
            self.next_byte()
        } else {
            Ok(self.read_bits(8)? as u8)
        }
    }

    pub fn read_bytes(&mut self, n: usize) -> Result<&'a [u8], WireError> {
        if self.bit_pos() & 7 != 0 {
            return Err(WireError::BadInput("unaligned read_bytes needs owned"));
        }
        // Byte-aligned logical cursor: buffered bytes from `peek_bits` precede
        // `self.pos` in `self.buf`, starting at byte `bit_pos / 8`.
        let start = usize::try_from(self.bit_pos() / 8)
            .map_err(|_| WireError::BadInput("invalid byte position"))?;
        let end = start.checked_add(n).ok_or(WireError::Eof)?;
        let s = self.buf.get(start..end).ok_or(WireError::Eof)?;
        self.pos = end;
        self.bit_val = 0;
        self.bit_count = 0;
        Ok(s)
    }

    /// Owned variant for unaligned reads (avoids leaking).
    pub fn read_bytes_owned(&mut self, n: usize) -> Result<Vec<u8>, WireError> {
        let need_bits =
            crate::limits::checked_mul(n, 8).ok_or(WireError::BadInput("byte count overflow"))?;
        if need_bits > self.rem_bits() {
            return Err(WireError::Eof);
        }
        if self.bit_pos() & 7 == 0 {
            // Byte-aligned fast path works even with whole bytes buffered by peek.
            if self.bit_count == 0 {
                let end = self.pos.checked_add(n).ok_or(WireError::Eof)?;
                let s = self.buf.get(self.pos..end).ok_or(WireError::Eof)?;
                let out = s.to_vec();
                self.pos = end;
                return Ok(out);
            }
            let s = self.read_bytes(n)?;
            return Ok(s.to_vec());
        }
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            out.push(self.read_bits(8)? as u8);
        }
        Ok(out)
    }

    pub fn read_le_uint32(&mut self) -> Result<u32, WireError> {
        if self.bit_count == 0 {
            let b = self.read_bytes(4)?;
            Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        } else {
            self.read_bits(32)
        }
    }

    pub fn read_le_uint64(&mut self) -> Result<u64, WireError> {
        let b = self.read_bytes_owned(8)?;
        if b.len() != 8 {
            return Err(WireError::Eof);
        }
        Ok(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    /// Skip `n` bytes from the current bit position without allocating memory.
    /// Returns `Err` (without advancing the cursor) if fewer than `n * 8` bits
    /// remain, whether byte-aligned or after an unaligned / `peek_bits` read.
    pub fn skip_bytes(&mut self, n: usize) -> Result<(), WireError> {
        let need_bits = crate::limits::checked_mul(n, 8)
            .ok_or(WireError::BadInput("skip_bytes byte count overflow"))?;
        if need_bits > self.rem_bits() {
            return Err(WireError::Eof);
        }
        if self.bit_pos() & 7 == 0 {
            let start = usize::try_from(self.bit_pos() / 8)
                .map_err(|_| WireError::BadInput("invalid byte position"))?;
            let end = start.checked_add(n).ok_or(WireError::Eof)?;
            if end > self.buf.len() {
                return Err(WireError::Eof);
            }
            self.pos = end;
            self.bit_val = 0;
            self.bit_count = 0;
            return Ok(());
        }
        let mut left = need_bits as u64;
        while left > 0 {
            let chunk = left.min(32) as u32;
            self.skip_bits(chunk)?;
            left -= chunk as u64;
        }
        Ok(())
    }

    /// Unsigned 32-bit varint, max 5 groups (Go stops at s == 35).
    pub fn read_var_uint32(&mut self) -> Result<u32, WireError> {
        let mut x: u32 = 0;
        let mut s: u32 = 0;
        loop {
            let b = self.read_byte()? as u32;
            x |= (b & 0x7f) << s;
            s += 7;
            if (b & 0x80) == 0 || s == 35 {
                break;
            }
        }
        Ok(x)
    }

    /// Zig-zag signed 32-bit varint.
    pub fn read_var_int32(&mut self) -> Result<i32, WireError> {
        let ux = self.read_var_uint32()?;
        let x = (ux >> 1) as i32;
        Ok(if ux & 1 != 0 { !x } else { x })
    }

    /// Unsigned 64-bit varint; overflow beyond 10 bytes is an error.
    pub fn read_var_uint64(&mut self) -> Result<u64, WireError> {
        let mut x: u64 = 0;
        let mut s: u32 = 0;
        for i in 0..10 {
            let b = self.read_byte()?;
            if b < 0x80 {
                if i == 9 && b > 1 {
                    return Err(WireError::BadInput("varint overflows uint64"));
                }
                return Ok(x | (b as u64) << s);
            }
            x |= ((b & 0x7f) as u64) << s;
            s += 7;
        }
        Err(WireError::BadInput("varint overflows uint64"))
    }

    pub fn read_boolean(&mut self) -> Result<bool, WireError> {
        if self.bit_count == 0 {
            if self.pos >= self.buf.len() {
                return Err(WireError::Eof);
            }
            self.bit_val = self.buf[self.pos] as u64;
            self.pos += 1;
            self.bit_count = 8;
        }
        let b = self.bit_val & 1 == 1;
        self.bit_val >>= 1;
        self.bit_count -= 1;
        Ok(b)
    }

    /// UBitVar: 6 bits, with 2 high bits selecting the extension size.
    pub fn read_ubit_var(&mut self) -> Result<u32, WireError> {
        let ret = self.read_bits(6)?;
        let out = match ret & 0x30 {
            16 => (ret & 15) | (self.read_bits(4)? << 4),
            32 => (ret & 15) | (self.read_bits(8)? << 4),
            48 => (ret & 15) | (self.read_bits(28)? << 4),
            _ => ret,
        };
        Ok(out)
    }

    /// Field-path encoded UBitVar (1-2-10-17-31 bits).
    pub fn read_ubit_var_fp(&mut self) -> Result<u32, WireError> {
        if self.read_boolean()? {
            return self.read_bits(2);
        }
        if self.read_boolean()? {
            return self.read_bits(4);
        }
        if self.read_boolean()? {
            return self.read_bits(10);
        }
        if self.read_boolean()? {
            return self.read_bits(17);
        }
        self.read_bits(31)
    }

    /// Null-terminated string (byte-aligned read).
    pub fn read_string(&mut self) -> Result<String, WireError> {
        let mut out = Vec::new();
        loop {
            let b = self.read_byte()?;
            if b == 0 {
                break;
            }
            out.push(b);
        }
        Ok(String::from_utf8_lossy(&out).into_owned())
    }

    pub fn read_coord(&mut self) -> Result<f32, WireError> {
        let mut value = 0.0f32;
        let mut intval = self.read_bits(1)?;
        let mut fractval = self.read_bits(1)?;
        if intval != 0 || fractval != 0 {
            let signbit = self.read_boolean()?;
            if intval != 0 {
                intval = self.read_bits(14)? + 1;
            }
            if fractval != 0 {
                fractval = self.read_bits(5)?;
            }
            value = intval as f32 + fractval as f32 * (1.0f32 / 32.0f32);
            if signbit {
                value = -value;
            }
        }
        Ok(value)
    }

    pub fn read_angle(&mut self, n: u32) -> Result<f32, WireError> {
        if n > 32 {
            return Err(WireError::BadInput("read_angle bits > 32"));
        }
        Ok(self.read_bits(n)? as f32 * 360.0f32 / (1u64 << n) as f32)
    }

    pub fn read_normal(&mut self) -> Result<f32, WireError> {
        let is_neg = self.read_boolean()?;
        let len = self.read_bits(11)?;
        let mut ret = len as f32 * (1.0f32 / 2047.0f32);
        if is_neg {
            ret = -ret;
        }
        Ok(ret)
    }

    pub fn read_3bit_normal(&mut self) -> Result<[f32; 3], WireError> {
        let mut ret = [0f32; 3];
        if self.read_boolean()? {
            ret[0] = self.read_normal()?;
        }
        if self.read_boolean()? {
            ret[1] = self.read_normal()?;
        }
        let neg_z = self.read_boolean()?;
        let prodsum = ret[0] * ret[0] + ret[1] * ret[1];
        ret[2] = if prodsum < 1.0 {
            (1.0 - prodsum).sqrt()
        } else {
            0.0
        };
        if neg_z {
            ret[2] = -ret[2];
        }
        Ok(ret)
    }
}

/// Bit writer mirroring Go `bitsOut`.
#[derive(Debug, Default, Clone)]
pub struct Writer {
    pub out: Vec<u8>,
    pub pos: usize,
}

impl Writer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn put(&mut self, mut x: u64, mut n: u32) {
        while n > 0 {
            let j = self.pos & 7;
            if j == 0 {
                self.out.push(0);
            }
            let b = n.min(8 - j as u32);
            let mask = (1u64 << b) - 1;
            self.out[self.pos >> 3] |= ((x & mask) as u8) << j;
            n -= b;
            x >>= b;
            self.pos += b as usize;
        }
    }

    /// Copy `data[a..b]` bit range into the output. Fast path when aligned.
    pub fn span(&mut self, data: &[u8], a: usize, b: usize) -> Result<(), WireError> {
        let total_bits = data
            .len()
            .checked_mul(8)
            .ok_or(WireError::BadInput("slice bit length overflow"))?;
        if a > b || b > total_bits {
            return Err(WireError::BadInput("invalid slice"));
        }
        let mut a = a;
        if a & 7 == 0 && self.pos & 7 == 0 {
            self.out.extend_from_slice(&data[a / 8..b / 8]);
            self.pos += (b / 8 - a / 8) * 8;
            a = b & !7;
        }
        while a < b {
            let n = (8 - (a & 7)).min(b - a);
            self.put((data[a / 8] >> (a & 7)) as u64, n as u32);
            a += n;
        }
        Ok(())
    }

    /// Append an unsigned varint as whole bytes.
    pub fn uvar(&mut self, mut x: u64) {
        while x >= 128 {
            self.put(x | 128, 8);
            x >>= 7;
        }
        self.put(x, 8);
    }

    pub fn bit_len(&self) -> usize {
        self.pos
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peek_bits_does_not_hide_buffered_bytes_from_rem_or_skip() {
        let buf = [1u8, 2, 3, 4, 5, 6, 7, 8];
        let mut r = Reader::new(&buf);
        assert_eq!(r.peek_bits(16), 0x0201);
        assert_eq!(r.pos(), 2);
        assert_eq!(r.rem_bytes(), 8, "buffered whole bytes are still unread");
        assert_eq!(r.rem_bits(), 64);
        assert_eq!(r.bit_pos(), 0);

        // Borrowed read after peek returns exact bytes and keeps position exact.
        assert_eq!(r.read_bytes(3).unwrap(), &[1, 2, 3]);
        assert_eq!(r.pos(), 3);
        assert_eq!(r.bit_pos(), 24);
        assert_eq!(r.rem_bytes(), 5);

        // skip_bytes must skip remaining bytes without allocating.
        r.skip_bytes(4).unwrap();
        assert_eq!(r.bit_pos(), 56);
        assert_eq!(r.rem_bytes(), 1);
        assert_eq!(r.read_bytes_owned(1).unwrap(), vec![8]);
        assert_eq!(r.rem_bits(), 0);
        assert!(r.skip_bytes(1).is_err());
        assert!(r.read_bytes_owned(1).is_err());
    }

    #[test]
    fn read_bytes_owned_and_skip_bytes_after_unaligned_peek() {
        // 20 bytes: 0..20
        let buf: Vec<u8> = (0..20u8).collect();
        let mut r = Reader::new(&buf);
        r.read_bits(3).unwrap();
        assert_eq!(r.peek_bits(8), 32);
        assert_eq!(r.bit_pos(), 3);
        assert_eq!(r.rem_bits(), 20 * 8 - 3);
        // At bit 3, only floor((160 - 3) / 8) = 19 complete 8-bit reads fit.
        assert_eq!(r.rem_bytes(), 19);
        assert!(r.read_bytes_owned(20).is_err());
        assert!(r.skip_bytes(20).is_err());
        // Failed bounds check must not advance cursor.
        assert_eq!(r.bit_pos(), 3);

        let got = r.read_bytes_owned(5).unwrap();
        assert_eq!(got.len(), 5);
        assert_eq!(r.bit_pos(), 3 + 40);
        r.skip_bytes(10).unwrap();
        assert_eq!(r.bit_pos(), 3 + 40 + 80);
        assert_eq!(r.rem_bits(), 160 - 123);
        r.skip_bits(37).unwrap();
        assert_eq!(r.bit_pos(), 160);
        assert!(r.skip_bits(1).is_err());
    }

    #[test]
    fn skip_bytes_unaligned_matches_read_bytes_owned() {
        let buf: Vec<u8> = (0..64u8).collect();
        let mut a = Reader::new(&buf);
        let mut b = Reader::new(&buf);
        a.read_bits(5).unwrap();
        b.read_bits(5).unwrap();
        a.skip_bytes(17).unwrap();
        let expected = b.read_bytes_owned(17).unwrap();
        assert_eq!(a.bit_pos(), b.bit_pos());
        assert_eq!(a.read_byte().unwrap(), {
            // 5-bit offset means next byte is read_bits(8) from aligned offset too.
            let _ = expected;
            b.read_byte().unwrap()
        });
    }

    #[test]
    fn skip_bits_refills_from_unbuffered_bytes() {
        let buf = [0xFFu8, 0x00, 0xAA, 0x55];
        let mut r = Reader::new(&buf);
        r.skip_bits(19).unwrap();
        assert_eq!(r.bit_pos(), 19);
        assert_eq!(r.read_bits(5).unwrap(), 0x15);
        assert!(r.skip_bits(1000).is_err());
        assert_eq!(
            r.bit_pos(),
            24,
            "failed skip_bits leaves position unchanged"
        );
    }
}
