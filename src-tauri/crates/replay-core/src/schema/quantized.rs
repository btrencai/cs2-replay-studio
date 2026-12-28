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

        if bit_count == 0 || bit_count >= 32 {
            q.no_scale = true;
            q.bitcount = 32;
            return Ok(q);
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
            if delta_log2.is_nan() || delta_log2 > 31.0 {
                return Err(format!(
                    "quantized float has an invalid integer range [{}, {}]",
                    q.low, q.high
                ));
            }
            let range2 = 1u64 << (delta_log2 as u64);
            let mut bc = q.bitcount;
            while 1u64 << bc <= range2 {
                bc += 1;
            }
            if bc > q.bitcount {
                q.bitcount = bc;
                steps = 1u64 << q.bitcount;
            }
            q.offset = range2 as f32 / steps as f32;
            q.high = q.low + range2 as f32 - q.offset;
        }

        q.assign_multipliers(steps as u32)?;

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

    fn assign_multipliers(&mut self, steps: u32) -> Result<(), String> {
        self.high_low_mul = 0.0;
        let range = self.high - self.low;
        let high: u32 = if self.bitcount == 32 {
            0xFFFFFFFE
        } else {
            (1u32 << self.bitcount) - 1
        };
        let mut high_mul: f32 = if range.abs() <= 0.0 {
            high as f32
        } else {
            high as f32 / range
        };
        if high_mul * range > high as f32 || (high_mul * range) as f64 > high as f64 {
            for mult in QFLOAT_MULTIPLIERS.iter() {
                high_mul = high as f32 / range * mult;
                if high_mul * range > high as f32 || (high_mul * range) as f64 > high as f64 {
                    continue;
                }
                break;
            }
        }
        self.high_low_mul = high_mul;
        self.dec_mul = 1.0 / (steps as f32 - 1.0);
        if self.high_low_mul == 0.0 {
            return Err("Error computing high / low multiplier".into());
        }
        Ok(())
    }

    pub fn quantize(&self, val: f32) -> f32 {
        if val < self.low {
            return self.low;
        } else if val > self.high {
            return self.high;
        }
        let i = ((val - self.low) * self.high_low_mul + 0.5) as i32 as u32 as f32;
        self.low + (self.high - self.low) * (i * self.dec_mul)
    }

    pub fn decode(&self, r: &mut Reader) -> Result<f32, WireError> {
        if self.flags & QFF_ROUNDDOWN != 0 && r.read_boolean()? {
            return Ok(self.low);
        }
        if self.flags & QFF_ROUNDUP != 0 && r.read_boolean()? {
            return Ok(self.high);
        }
        if self.flags & QFF_ENCODE_ZERO != 0 && r.read_boolean()? {
            return Ok(0.0);
        }
        let bits = r.read_bits(self.bitcount)?;
        Ok(self.low + (self.high - self.low) * bits as f32 * self.dec_mul)
    }
}
