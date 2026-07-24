//! Voice activity detection via earshot — pure Rust, no model file, no ONNX.
//! earshot scores exactly 256-sample (16 ms) frames at 16 kHz.

use earshot::Detector;

pub const FRAME_SAMPLES: usize = 256;

pub struct Vad {
    detector: Detector,
    threshold: f32,
}

impl Vad {
    pub fn new(threshold: f32) -> Self {
        Self {
            detector: Detector::default(),
            threshold,
        }
    }

    /// Score one 256-sample frame; true if it is speech.
    pub fn is_speech(&mut self, frame: &[f32]) -> bool {
        debug_assert_eq!(frame.len(), FRAME_SAMPLES);
        self.detector.predict_f32(frame) >= self.threshold
    }
}
