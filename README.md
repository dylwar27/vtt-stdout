# vtt-stdout

Live, on-device speech-to-text that streams to **standard out** — so it composes
like any Unix tool. A single self-contained binary: no Python, no dependencies,
no runtime downloads. The Whisper model is baked into the executable.

```bash
vtt-stdout >> session.txt        # capture a session to a file
vtt-stdout | your-program        # feed a program's stdin
vtt-stdout --json | jq -r .text  # structured events
vtt-stdout --file recording.wav  # transcribe an existing WAV
```

Everything runs locally on the Apple-Silicon GPU (Metal) via
[whisper.cpp](https://github.com/ggml-org/whisper.cpp). Your audio never leaves
the machine.

## Requirements

- **Apple Silicon Mac** (M1/M2/M3/M4). Intel Macs are not supported.

## Install

### Option A — download the prebuilt binary

Grab `vtt-stdout` from the [Releases](../../releases) page, then:

```bash
xattr -dr com.apple.quarantine ./vtt-stdout   # clear the download flag
./vtt-stdout
```

Or use the release `.zip`, which includes a double-click installer that clears
quarantine and puts `vtt-stdout` on your `PATH`.

### Option B — build from source

Needs the Rust toolchain, `cmake` (to build whisper.cpp), and `curl` + internet
for the one-time model download.

```bash
git clone https://github.com/dylwar27/vtt-stdout
cd vtt-stdout
cargo build --release
# binary at target/release/vtt-stdout
```

`build.rs` downloads the ~57 MB `ggml-base.en-q5_1` model into `assets/` on the
first build (it is gitignored, not committed), and `include_bytes!` embeds it
into the binary.

## How the output works

`vtt-stdout` re-decodes a short trailing window continuously ("reactive, fast and
loose"), so the model's guess **revises itself** as you speak. To keep pipes and
files clean, the two streams are split:

| Stream     | Content                              | Use                        |
|------------|--------------------------------------|----------------------------|
| **stdout** | committed lines, `\n`-terminated     | your file / consumer stdin |
| **stderr** | the live partial, redrawn with `\r`  | the shimmer you watch      |

Redirect stdout and the shimmer disappears on its own (it's on stderr). A line
commits on a short pause (~400 ms) or when an utterance runs long.

## Options

| Flag                    | Default | Meaning                                      |
|-------------------------|---------|----------------------------------------------|
| `--json`                | off     | JSONL `{ts, kind, text}` to stdout           |
| `--partials-to-stdout`  | off     | also push revising partials to stdout        |
| `--file <PATH.wav>`     | —       | transcribe a 16-bit PCM WAV and exit         |
| `--device <N>`          | system  | mic index (see `--list-devices`)             |
| `--pause <MS>`          | `400`   | silence that commits an utterance            |
| `--window <SEC>`        | `5`     | trailing audio decoded per partial           |
| `--threshold <F>`       | `0.5`   | VAD speech threshold (0–1)                    |
| `--list-devices`        | —       | list input devices and exit                  |

The first run asks for microphone permission (macOS) and unpacks the embedded
model to `~/Library/Caches/vtt-stdout/` once.

## Consuming from another program

The daemon just writes lines — any program reads them with no coupling. Rust:

```rust
use std::io::{BufRead, BufReader};

fn main() {
    let stdin = std::io::stdin();
    for line in BufReader::new(stdin.lock()).lines() {
        let text = line.unwrap();
        // drive your sketch with `text`
        println!("got: {text}");
    }
}
```

Run as `vtt-stdout | cargo run`. For structured events use `--json`.

## Architecture

```
cpal (CoreAudio) ─▶ resample ─▶ earshot VAD ─▶ whisper.cpp (Metal) ─▶ emit
   mic capture       → 16 kHz     speech gate      inference          stdout+stderr
```

Small, single-responsibility modules under `src/`:
`capture` (mic), `resample` (→16 kHz), `vad` (earshot), `engine` (whisper-rs),
`stream` (the reactive loop), `emit` (the stdout/stderr contract),
`model` (embed + cache), `wavfile` (`--file`).

## Built with

- [whisper-rs](https://github.com/tazz4843/whisper-rs) — whisper.cpp bindings (Metal)
- [cpal](https://github.com/RustAudio/cpal) — cross-platform audio capture
- [earshot](https://github.com/pykeio/earshot) — pure-Rust voice activity detection

## License

MIT — see [LICENSE](LICENSE). Bundles the OpenAI Whisper `base.en` model
(MIT) in ggml quantized form.
