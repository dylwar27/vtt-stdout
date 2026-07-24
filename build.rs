//! Build script: fetch the embedded Whisper model on first build.
//!
//! The 57 MB ggml model is not committed to the repo. `src/model.rs` embeds it
//! via `include_bytes!`, so it must exist at compile time — this script
//! downloads it once (needs `curl` and internet) and caches it in `assets/`.
//! Subsequent builds see the file and skip the download.

use std::path::Path;
use std::process::Command;

const MODEL_URL: &str =
    "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en-q5_1.bin";
const MODEL_PATH: &str = "assets/ggml-base.en-q5_1.bin";
const MIN_BYTES: u64 = 50_000_000; // sanity floor (~57 MB expected)

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={MODEL_PATH}");

    let present = std::fs::metadata(MODEL_PATH)
        .map(|m| m.len() > MIN_BYTES)
        .unwrap_or(false);
    if present {
        return;
    }

    std::fs::create_dir_all("assets").expect("failed to create assets/ directory");
    println!("cargo:warning=Downloading Whisper model (~57 MB) to {MODEL_PATH} …");

    let tmp = format!("{MODEL_PATH}.download");
    let status = Command::new("curl")
        .args(["-fSL", "--retry", "3", "-o", &tmp, MODEL_URL])
        .status()
        .expect("failed to run curl — is it installed and on PATH?");
    assert!(status.success(), "model download failed (curl exited non-zero)");

    // Rename into place only on success so an interrupted build can't leave a
    // truncated model that later compiles into a corrupt binary.
    std::fs::rename(&tmp, MODEL_PATH).expect("failed to move downloaded model into place");
    assert!(
        Path::new(MODEL_PATH).metadata().map(|m| m.len() > MIN_BYTES).unwrap_or(false),
        "downloaded model is smaller than expected"
    );
}
