//! The Whisper model is embedded into the binary at compile time, so the
//! shipped executable is fully self-contained — no download, no external file.
//! whisper.cpp loads from a path, so on first run we materialise the embedded
//! bytes into a per-user cache and reuse that file thereafter.

use std::fs;
use std::io::Write;
use std::path::PathBuf;

/// Quantized base.en (q5_1, ~57 MB): English, low latency, good accuracy.
const MODEL_BYTES: &[u8] = include_bytes!("../assets/ggml-base.en-q5_1.bin");
const MODEL_FILE: &str = "ggml-base.en-q5_1.bin";

/// Return a filesystem path to the model, writing the embedded copy to the
/// user cache on first run. Idempotent: reuses an existing file of the right
/// size.
pub fn ensure_model() -> std::io::Result<PathBuf> {
    let dir = cache_dir();
    fs::create_dir_all(&dir)?;
    let path = dir.join(MODEL_FILE);

    let fresh = fs::metadata(&path)
        .map(|m| m.len() == MODEL_BYTES.len() as u64)
        .unwrap_or(false);
    if !fresh {
        // Write atomically via a temp file so a killed first run can't leave a
        // truncated model that later loads as corrupt.
        let tmp = dir.join(format!("{MODEL_FILE}.tmp"));
        let mut f = fs::File::create(&tmp)?;
        f.write_all(MODEL_BYTES)?;
        f.sync_all()?;
        fs::rename(&tmp, &path)?;
    }
    Ok(path)
}

fn cache_dir() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    home.join("Library/Caches/vtt-stdout")
}
