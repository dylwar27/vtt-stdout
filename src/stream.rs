//! The reactive "fast and loose" streaming loop: capture → resample → VAD →
//! decode → emit. Re-decode a trailing window every `decode_interval` for live
//! partials; commit on a VAD pause edge (or when an utterance runs too long).

use std::io;

use crate::capture::Capture;
use crate::emit::Emitter;
use crate::engine::Engine;
use crate::resample::{Resampler, TARGET_RATE};
use crate::vad::{Vad, FRAME_SAMPLES};

pub struct StreamConfig {
    pub window_samples: usize,
    pub pause_samples: usize,
    pub decode_interval_samples: usize,
    pub max_samples: usize,
}

impl StreamConfig {
    pub fn from(window_sec: f32, pause_ms: u32) -> Self {
        let r = TARGET_RATE as f32;
        Self {
            window_samples: (window_sec * r) as usize,
            pause_samples: (pause_ms as f32 * r / 1000.0) as usize,
            decode_interval_samples: (0.4 * r) as usize, // ~400 ms
            max_samples: (20.0 * r) as usize,            // force-commit ceiling
        }
    }
}

/// Accumulates one utterance's speech audio and tracks trailing silence.
struct Utterance {
    audio: Vec<f32>,
    silence: usize,
    started: bool,
}

impl Utterance {
    fn new() -> Self {
        Self { audio: Vec::new(), silence: 0, started: false }
    }

    fn add(&mut self, frame: &[f32], voiced: bool) {
        // Buffer only once speech has begun, but then keep every frame (incl.
        // short gaps) so words aren't clipped.
        if voiced || self.started {
            self.audio.extend_from_slice(frame);
            self.started = true;
        }
        self.silence = if voiced { 0 } else { self.silence + frame.len() };
    }

    fn trailing(&self, n: usize) -> &[f32] {
        &self.audio[self.audio.len().saturating_sub(n)..]
    }

    fn should_commit(&self, cfg: &StreamConfig) -> bool {
        self.started && (self.silence >= cfg.pause_samples || self.audio.len() >= cfg.max_samples)
    }

    fn reset(&mut self) {
        self.audio.clear();
        self.silence = 0;
        self.started = false;
    }
}

/// Run until the mic channel closes or stdout is closed downstream.
pub fn run(
    cap: Capture,
    mut resampler: Resampler,
    mut vad: Vad,
    engine: &Engine,
    emitter: &mut Emitter,
    cfg: &StreamConfig,
) -> io::Result<()> {
    let mut frame: Vec<f32> = Vec::with_capacity(FRAME_SAMPLES);
    let mut sixk: Vec<f32> = Vec::new();
    let mut utt = Utterance::new();
    let mut since_decode = 0usize;

    while let Ok(chunk) = cap.rx.recv() {
        sixk.clear();
        resampler.process(&chunk, &mut sixk);

        for &sample in &sixk {
            frame.push(sample);
            if frame.len() < FRAME_SAMPLES {
                continue;
            }
            let voiced = vad.is_speech(&frame);
            utt.add(&frame, voiced);
            frame.clear();

            if !utt.started {
                continue;
            }
            since_decode += FRAME_SAMPLES;

            // Live partial while actively speaking.
            if utt.silence == 0 && since_decode >= cfg.decode_interval_samples {
                since_decode = 0;
                let text = engine.decode(utt.trailing(cfg.window_samples));
                emitter.partial(&text);
            }

            // Commit on pause or overflow.
            if utt.should_commit(cfg) {
                let text = engine.decode(&utt.audio);
                emitter.commit(&text)?;
                utt.reset();
                since_decode = 0;
            }
        }
    }
    Ok(())
}
