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

    /// Number of unread whole bytes (mirrors Go `remBytes`).
    pub fn rem_bytes(&self) -> usize {
        self.buf.len() - self.pos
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
        while self.bit_count < n && self.pos < self.buf.len() {
            self.bit_val |= (self.buf[self.pos] as u64) << self.bit_count;
            self.pos += 1;
            self.bit_count += 8;
        }
        (self.bit_val & ((1u64 << n) - 1)) as u32
    }

    pub fn skip_bits(&mut self, n: u32) -> Result<(), WireError> {
        if n > self.bit_count {
            return Err(WireError::BadInput("skip_bits: insufficient bits"));
        }
        self.bit_val >>= n;
        self.bit_count -= n;
        Ok(())
    }

    pub fn read_byte(&mut self) -> Result<u8, WireError> {
        if self.bit_count == 0 {
            self.next_byte()
        } else {
            Ok(self.read_bits(8)? as u8)
        }
    }

    pub fn read_bytes(&mut self, n: usize) -> Result<&'a [u8], WireError> {
        if n > self.rem_bytes() {
            return Err(WireError::Eof);
        }
        if self.bit_count != 0 {
            return Err(WireError::BadInput("unaligned read_bytes needs owned"));
        }
        let s = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }

    /// Owned variant for unaligned reads (avoids leaking).
    pub fn read_bytes_owned(&mut self, n: usize) -> Result<Vec<u8>, WireError> {
        if n > self.rem_bytes() {
            return Err(WireError::Eof);
        }
        if self.bit_count == 0 {
            let s = self.buf[self.pos..self.pos + n].to_vec();
            self.pos += n;
            return Ok(s);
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
        Ok(u64::from_le_bytes(b.try_into().unwrap()))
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
        if a > b || b > data.len() * 8 {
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
