//! Linear resampler from the mic's native rate to 16 kHz mono, with phase
//! carried across chunks. Linear interpolation is sufficient for ASR/VAD and
//! keeps the binary dependency-free. If input is already 16 kHz it is a no-op
//! pass-through (step == 1.0).

pub const TARGET_RATE: u32 = 16_000;

pub struct Resampler {
    step: f64, // input samples advanced per output sample
    pos: f64,  // fractional read position within `buf`
    buf: Vec<f32>,
}

impl Resampler {
    pub fn new(input_rate: u32) -> Self {
        Self {
            step: input_rate as f64 / TARGET_RATE as f64,
            pos: 0.0,
            buf: Vec::new(),
        }
    }

    /// Number of samples pending in the internal buffer (test/introspection).
    #[cfg(test)]
    pub fn pending(&self) -> usize {
        self.buf.len()
    }

    /// Append input samples and push resampled 16 kHz samples into `out`.
    pub fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        self.buf.extend_from_slice(input);
        while (self.pos as usize) + 1 < self.buf.len() {
            let i = self.pos as usize;
            let frac = (self.pos - i as f64) as f32;
            out.push(self.buf[i] * (1.0 - frac) + self.buf[i + 1] * frac);
            self.pos += self.step;
        }
        // When downsampling (step > 1) the read position can advance past the
        // buffer end after the final output sample; clamp so we never drain more
        // than we hold. Any overshoot stays in `pos` and lands correctly in the
        // next appended chunk (the stream is continuous).
        let consumed = (self.pos as usize).min(self.buf.len());
        if consumed > 0 {
            self.buf.drain(0..consumed);
            self.pos -= consumed as f64;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Feed a 48 kHz stream in many small, irregular chunks (the mic pattern)
    /// and confirm: no panic, buffer never grows unbounded, and total output is
    /// close to input_len / 3.
    #[test]
    fn chunked_48k_downsample_no_panic() {
        let mut r = Resampler::new(48_000);
        let total_in = 48_000 * 3; // 3 seconds
        let mut out = Vec::new();
        let mut produced = 0usize;
        let mut i = 0usize;
        // Irregular chunk sizes including odd ones that straddle the ratio.
        for (n, &len) in [160usize, 231, 512, 1, 777, 64].iter().cycle().enumerate() {
            if i >= total_in {
                break;
            }
            let take = len.min(total_in - i);
            let chunk = vec![0.25f32; take];
            out.clear();
            r.process(&chunk, &mut out);
            produced += out.len();
            i += take;
            assert!(r.pending() < 2000, "buffer grew unbounded at step {n}");
        }
        let expected = total_in / 3;
        let diff = (produced as i64 - expected as i64).unsigned_abs() as usize;
        assert!(diff < 50, "produced {produced}, expected ~{expected}");
    }

    #[test]
    fn passthrough_16k_is_identity_length() {
        let mut r = Resampler::new(16_000);
        let mut out = Vec::new();
        r.process(&vec![0.1f32; 1600], &mut out);
        assert!((out.len() as i64 - 1600).abs() <= 1);
    }
}
