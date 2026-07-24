//! Whisper inference via whisper-rs (whisper.cpp statically linked, Metal GPU).
//!
//! This is the only module that knows about the model/engine. `decode` takes a
//! 16 kHz mono f32 window and returns plain text — the same contract the rest
//! of the pipeline depends on.

use std::path::Path;

use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

/// Windows shorter than this are too small to transcribe usefully.
const MIN_SAMPLES: usize = 3_200; // 0.2 s @ 16 kHz

pub struct Engine {
    ctx: WhisperContext,
    threads: i32,
}

impl Engine {
    pub fn new(model_path: &Path) -> Result<Self, String> {
        let ctx = WhisperContext::new_with_params(model_path, WhisperContextParameters::default())
            .map_err(|e| format!("failed to load model: {e}"))?;
        let threads = std::thread::available_parallelism()
            .map(|n| n.get() as i32)
            .unwrap_or(4);
        Ok(Self { ctx, threads })
    }

    /// Transcribe a 16 kHz mono window. Returns trimmed text (may be empty).
    pub fn decode(&self, audio: &[f32]) -> String {
        if audio.len() < MIN_SAMPLES {
            return String::new();
        }
        let mut state = match self.ctx.create_state() {
            Ok(s) => s,
            Err(_) => return String::new(),
        };

        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_n_threads(self.threads);
        params.set_language(Some("en"));
        params.set_no_context(true); // each window is independent (reactive mode)
        params.set_suppress_blank(true);
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);

        if state.full(params, audio).is_err() {
            return String::new();
        }

        let mut out = String::new();
        for segment in state.as_iter() {
            if let Ok(text) = segment.to_str() {
                out.push_str(text);
            }
        }
        out.trim().to_string()
    }
}
