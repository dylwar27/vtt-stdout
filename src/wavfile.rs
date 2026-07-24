//! Minimal 16-bit PCM WAV reader for `--file` one-shot transcription.
//! Supports canonical RIFF/WAVE with a PCM `fmt ` chunk (mono or multi-channel,
//! any sample rate). Returns interleaved-downmixed mono f32 plus the sample rate
//! so the caller can resample to 16 kHz.

use std::fs;
use std::path::Path;

pub struct Wav {
    pub samples: Vec<f32>, // mono f32 in [-1, 1]
    pub sample_rate: u32,
}

pub fn read(path: &Path) -> Result<Wav, String> {
    let bytes = fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("not a RIFF/WAVE file".into());
    }

    let mut channels = 0u16;
    let mut sample_rate = 0u32;
    let mut bits = 0u16;
    let mut data: Option<&[u8]> = None;

    // Walk chunks starting after the 12-byte RIFF header.
    let mut pos = 12usize;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes([bytes[pos + 4], bytes[pos + 5], bytes[pos + 6], bytes[pos + 7]])
            as usize;
        let body_start = pos + 8;
        let body_end = (body_start + size).min(bytes.len());
        match id {
            b"fmt " if size >= 16 => {
                let b = &bytes[body_start..body_end];
                channels = u16::from_le_bytes([b[2], b[3]]);
                sample_rate = u32::from_le_bytes([b[4], b[5], b[6], b[7]]);
                bits = u16::from_le_bytes([b[14], b[15]]);
            }
            b"data" => data = Some(&bytes[body_start..body_end]),
            _ => {}
        }
        pos = body_start + size + (size & 1); // chunks are word-aligned
    }

    let data = data.ok_or("no data chunk")?;
    if bits != 16 {
        return Err(format!("only 16-bit PCM WAV supported (got {bits}-bit)"));
    }
    if channels == 0 {
        return Err("invalid channel count".into());
    }

    let ch = channels as usize;
    let frames = data.len() / (2 * ch);
    let mut samples = Vec::with_capacity(frames);
    for f in 0..frames {
        let mut acc = 0f32;
        for c in 0..ch {
            let i = (f * ch + c) * 2;
            let s = i16::from_le_bytes([data[i], data[i + 1]]);
            acc += s as f32 / 32768.0;
        }
        samples.push(acc / ch as f32);
    }
    Ok(Wav { samples, sample_rate })
}
