//! Quantized float decoder, a faithful port of Go `quantizedfloat.go`.

use crate::wire::bits::Reader;
use crate::wire::WireError;

pub const QFF_ROUNDDOWN: u32 = 1 << 0;
pub const QFF_ROUNDUP: u32 = 1 << 1;
pub const QFF_ENCODE_ZERO: u32 = 1 << 2;
pub const QFF_ENCODE_INTEGERS: u32 = 1 << 3;

pub const QFLOAT_MULTIPLIERS: [f32; 5] = [0.9999, 0.99, 0.9, 0.8, 0.7];

#[derive(Debug, Clone)]
pub struct QuantizedFloatDecoder {
    pub low: f32,
    pub high: f32,
    pub high_low_mul: f32,
    pub dec_mul: f32,
    pub offset: f32,
    pub bitcount: u32,
    pub flags: u32,
    pub no_scale: bool,
}

impl QuantizedFloatDecoder {
    /// A noscale decoder (bitcount 32): used as fallback when a schema's
    /// quantized-float parameters fail validation.
    pub fn default_noscale() -> Self {
        QuantizedFloatDecoder {
            low: 0.0,
            high: 1.0,
            high_low_mul: 0.0,
            dec_mul: 0.0,
            offset: 0.0,
            bitcount: 32,
            flags: 0,
            no_scale: true,
        }
    }

    pub fn new(
        bit_count: i32,
        flags: Option<i32>,
        low_value: Option<f32>,
        high_value: Option<f32>,
    ) -> Result<Self, String> {
        if !(0..=32).contains(&bit_count) {
            return Err(format!("quantized float has invalid bit_count {bit_count}"));
        }
        let mut q = QuantizedFloatDecoder {
            low: 0.0,
            high: 1.0,
            high_low_mul: 0.0,
            dec_mul: 0.0,
            offset: 0.0,
            bitcount: 32,
            flags: 0,
            no_scale: true,
        };

        if bit_count == 0 || bit_count == 32 {
            return Ok(Self::default_noscale());
        }

        q.no_scale = false;
        q.bitcount = bit_count as u32;
        q.low = low_value.unwrap_or(0.0);
        q.high = high_value.unwrap_or(1.0);
        if !q.low.is_finite() || !q.high.is_finite() {
            return Err(format!(
                "quantized float has an invalid range [{}, {}]",
                q.low, q.high
            ));
        }
        // Match Go's `uint32(*flags)`: only the low 4 flag bits are interpreted.
        // Rejecting reserved flag bits here would make callers fall back to a
        // 32-bit noscale read and desynchronize the entity bit stream.
        q.flags = flags.unwrap_or(0) as u32;
        q.validate_flags()?;

        let mut steps: u64 = 1u64 << q.bitcount;
        let range;
        if q.flags & QFF_ROUNDDOWN != 0 {
            range = q.high - q.low;
            q.offset = range / steps as f32;
            q.high -= q.offset;
        } else if q.flags & QFF_ROUNDUP != 0 {
            range = q.high - q.low;
            q.offset = range / steps as f32;
            q.low += q.offset;
        }

        if q.flags & QFF_ENCODE_INTEGERS != 0 {
            let mut delta = q.high - q.low;
            if delta < 1.0 {
                delta = 1.0;
            }
            let delta_log2 = (delta as f64).log2().ceil();
            if !delta_log2.is_finite() || delta_log2 < 0.0 || delta_log2 > 31.0 {
                return Err(format!(
                    "quantized float has an invalid integer range [{}, {}]",
                    q.low, q.high
                ));
            }
            let range2: u64 = 1u64 << (delta_log2 as u32);
            // Smallest bit count bc such that 2^bc > range2.
            let req_bc = 64 - range2.leading_zeros();
            let bc = q.bitcount.max(req_bc);
            if bc > 32 {
                return Err(format!(
                    "quantized float integer bit count {bc} exceeds 32 bits"
                ));
            }
            if bc != q.bitcount {
                q.bitcount = bc;
                steps = 1u64 << q.bitcount;
            }
            q.offset = range2 as f32 / steps as f32;
            q.high = q.low + range2 as f32 - q.offset;
        }

        if !q.low.is_finite() || !q.high.is_finite() {
            return Err("quantized float range became non-finite after adjustment".into());
        }

        q.assign_multipliers(steps)?;

        if q.flags & QFF_ROUNDDOWN != 0 && q.quantize(q.low) == q.low {
            q.flags &= !QFF_ROUNDDOWN;
        }
        if q.flags & QFF_ROUNDUP != 0 && q.quantize(q.high) == q.high {
            q.flags &= !QFF_ROUNDUP;
        }
        if q.flags & QFF_ENCODE_ZERO != 0 && q.quantize(0.0) == 0.0 {
            q.flags &= !QFF_ENCODE_ZERO;
        }

        Ok(q)
    }

    fn validate_flags(&mut self) -> Result<(), String> {
        if self.flags == 0 {
            return Ok(());
        }
        // Discard zero flag when encoding min/max set to 0.
        if (self.low == 0.0 && self.flags & QFF_ROUNDDOWN != 0)
            || (self.high == 0.0 && self.flags & QFF_ROUNDUP != 0)
        {
            self.flags &= !QFF_ENCODE_ZERO;
        }
        if self.low == 0.0 && self.flags & QFF_ENCODE_ZERO != 0 {
            self.flags |= QFF_ROUNDDOWN;
            self.flags &= !QFF_ENCODE_ZERO;
        }
        if self.high == 0.0 && self.flags & QFF_ENCODE_ZERO != 0 {
            self.flags |= QFF_ROUNDUP;
            self.flags &= !QFF_ENCODE_ZERO;
        }
        // Range spans zero?
        if self.low > 0.0 || self.high < 0.0 {
            self.flags &= !QFF_ENCODE_ZERO;
        }
        if self.flags & QFF_ENCODE_INTEGERS != 0 {
            self.flags &= !(QFF_ROUNDUP | QFF_ROUNDDOWN | QFF_ENCODE_ZERO);
        }
        if self.flags & (QFF_ROUNDDOWN | QFF_ROUNDUP) == (QFF_ROUNDDOWN | QFF_ROUNDUP) {
            return Err("Roundup / Rounddown are mutually exclusive".into());
        }
        Ok(())
    }

    fn assign_multipliers(&mut self, steps: u64) -> Result<(), String> {
        if !(1..=32).contains(&self.bitcount) || steps < 2 {
            return Err(format!("invalid quantized bit count {}", self.bitcount));
        }
        self.high_low_mul = 0.0;
        let range = self.high - self.low;
        let high: u64 = if self.bitcount == 32 {
            0xFFFFFFFE
        } else {
            (1u64 << self.bitcount) - 1
        };
        let high_f32 = high as f32;
        let exceeds = |m: f32| m * range > high_f32 || (m * range) as f64 > high as f64;
        let mut high_mul: f32 = if (range as f64).abs() <= 0.0 {
            high_f32
        } else {
            high_f32 / range
        };
        if !high_mul.is_finite() || exceeds(high_mul) {
            for mult in QFLOAT_MULTIPLIERS.iter() {
                high_mul = high_f32 / range * mult;
                if !high_mul.is_finite() || exceeds(high_mul) {
                    continue;
                }
                break;
            }
        }
        if !high_mul.is_finite() || high_mul == 0.0 {
            return Err("Error computing high / low multiplier".into());
        }
        // Compute `(steps - 1)` in u64 BEFORE converting to f32 so steps = 2^32
        // never truncates to 0; for normal bit counts this matches Go's
        // `1.0 / float32(steps-1)` bit-for-bit.
        let dec_mul = 1.0f32 / (steps - 1) as f32;
        if !dec_mul.is_finite() || dec_mul <= 0.0 {
            return Err("Error computing high / low multiplier".into());
        }
        self.high_low_mul = high_mul;
        self.dec_mul = dec_mul;
        Ok(())
    }

    pub fn quantize(&self, val: f32) -> f32 {
        if self.no_scale {
            return val;
        }
        if val < self.low {
            return self.low;
        } else if val > self.high {
            return self.high;
        }
        // Keep Go's f32 evaluation order so rounding decisions (including the
        // rounddown/roundup flag elimination above) stay bit-identical.
        let i: u32 = if self.bitcount == 32 {
            ((val - self.low) * self.high_low_mul + 0.5).clamp(0.0, u32::MAX as f32) as u32
        } else {
            ((val - self.low) * self.high_low_mul + 0.5) as u32
        };
        self.low + (self.high - self.low) * (i as f32 * self.dec_mul)
    }

    pub fn decode(&self, r: &mut Reader) -> Result<f32, WireError> {
        if self.no_scale {
            let bits = r.read_bits(32)?;
            return Ok(if bits == 0 { 0.0 } else { f32::from_bits(bits) });
        }
        if self.flags & QFF_ROUNDDOWN != 0 && r.read_boolean()? {
            return Ok(self.low);
        }
        if self.flags & QFF_ROUNDUP != 0 && r.read_boolean()? {
            return Ok(self.high);
        }
        if self.flags & QFF_ENCODE_ZERO != 0 && r.read_boolean()? {
            return Ok(0.0);
        }
        if !(1..=32).contains(&self.bitcount) {
            return Err(WireError::BadInput("invalid quantized bitcount"));
        }
        let bits = r.read_bits(self.bitcount)?;
        Ok(self.low + (self.high - self.low) * bits as f32 * self.dec_mul)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::bits::Writer;

    #[test]
    fn rejects_invalid_bit_counts_flags_and_ranges() {
        for bc in [-100, -1, 33, 64, i32::MIN, i32::MAX] {
            assert!(
                QuantizedFloatDecoder::new(bc, None, None, None).is_err(),
                "bc={bc}"
            );
        }
        for bc in [0, 32] {
            assert!(
                QuantizedFloatDecoder::new(bc, None, None, None)
                    .unwrap()
                    .no_scale
            );
        }
        assert!(QuantizedFloatDecoder::new(8, Some(-1), None, None).is_ok()); // encode_integers clears round flags like Go
        assert!(QuantizedFloatDecoder::new(8, Some(16), None, None).is_ok()); // reserved bits ignored like Go
        assert!(QuantizedFloatDecoder::new(8, None, Some(f32::NAN), Some(1.0)).is_err());
        assert!(QuantizedFloatDecoder::new(8, None, Some(0.0), Some(f32::INFINITY)).is_err());
        assert!(QuantizedFloatDecoder::new(8, None, Some(10.0), Some(-10.0)).is_ok()); // Go allows inverted bounds
        assert!(QuantizedFloatDecoder::new(
            8,
            Some((QFF_ROUNDDOWN | QFF_ROUNDUP) as i32),
            Some(0.0),
            Some(10.0),
        )
        .is_err());
        // Tiny subnormal range blows up high/low multiplier beyond f32::MAX: Err, not inf.
        assert!(QuantizedFloatDecoder::new(30, None, Some(0.0), Some(1e-38)).is_err());
    }

    #[test]
    fn bitcount_32_via_encode_integers_has_valid_dec_mul_and_decodes() {
        // delta = 2^31 -> range2 = 2^31 -> bc expands to exactly 32.
        let q = QuantizedFloatDecoder::new(
            20,
            Some(QFF_ENCODE_INTEGERS as i32),
            Some(0.0),
            Some(2147483648.0),
        )
        .expect("bitcount 32 construction");
        assert_eq!(q.bitcount, 32);
        assert!(!q.no_scale);
        assert!(
            q.dec_mul.is_finite() && q.dec_mul > 0.0,
            "dec_mul={}",
            q.dec_mul
        );
        assert!(q.high_low_mul.is_finite() && q.high_low_mul > 0.0);

        let mut w = Writer::new();
        w.put(0, 32);
        w.put(1 << 31, 32);
        w.put(u32::MAX as u64, 32);
        let mut r = Reader::new(&w.out);
        for _ in 0..3 {
            let v = q.decode(&mut r).expect("decode 32-bit value");
            assert!(v.is_finite());
            assert!(
                v >= q.low && v <= q.high,
                "v={v} out of [{}, {}]",
                q.low,
                q.high
            );
        }
        assert_eq!(r.bit_pos(), 96);

        for probe in [q.low, (q.low + q.high) * 0.5, q.high] {
            let quantized = q.quantize(probe);
            assert!(quantized.is_finite());
            assert!(quantized >= q.low && quantized <= q.high);
        }
    }

    #[test]
    fn all_bit_counts_decode_finite_values() {
        for bc in 1..=31 {
            for flags in [0, QFF_ROUNDDOWN, QFF_ROUNDUP, QFF_ENCODE_ZERO] {
                let q = QuantizedFloatDecoder::new(bc, Some(flags as i32), Some(-5.0), Some(5.0))
                    .unwrap();
                let mut r = Reader::new(&[0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]);
                let v = q.decode(&mut r).unwrap();
                assert!(v.is_finite(), "bc={bc} flags={flags} gave {v}");
            }
        }
    }

    #[test]
    fn noscale_decoder_reads_raw_float_bits() {
        let q = QuantizedFloatDecoder::default_noscale();
        let val = 123.456f32;
        let mut w = Writer::new();
        w.put(val.to_bits() as u64, 32);
        w.put(1, 4);
        let mut r = Reader::new(&w.out);
        assert_eq!(q.decode(&mut r).unwrap(), val);
        assert_eq!(r.bit_pos(), 32);
        assert_eq!(r.read_bits(4).unwrap(), 1);
    }
}
