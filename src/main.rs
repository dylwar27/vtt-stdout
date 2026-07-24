//! vtt-stdout — live on-prem Whisper transcription streamed to stdout.
//! Single static binary: whisper.cpp (Metal) + cpal mic + earshot VAD, with the
//! model embedded. No Python, no ffmpeg, no runtime downloads.

mod capture;
mod emit;
mod engine;
mod model;
mod resample;
mod stream;
mod vad;
mod wavfile;

use std::io;
use std::process::ExitCode;

use emit::Emitter;
use engine::Engine;
use resample::Resampler;
use stream::StreamConfig;
use vad::Vad;

const VERSION: &str = env!("CARGO_PKG_VERSION");

struct Args {
    json: bool,
    partials_to_stdout: bool,
    device: Option<usize>,
    pause_ms: u32,
    window_sec: f32,
    threshold: f32,
    file: Option<String>,
}

impl Default for Args {
    fn default() -> Self {
        Self {
            json: false,
            partials_to_stdout: false,
            device: None,
            pause_ms: 400,
            window_sec: 5.0,
            threshold: 0.5,
            file: None,
        }
    }
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(Some(a)) => a,
        Ok(None) => return ExitCode::SUCCESS, // --help / --version / --list-devices
        Err(msg) => {
            eprintln!("vtt-stdout: {msg}\nTry --help.");
            return ExitCode::from(2);
        }
    };

    match run(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("vtt-stdout: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Args) -> io::Result<()> {
    // Route whisper.cpp/ggml logs into the `log` crate; with no logger they are
    // silent, keeping our stderr shimmer clean.
    whisper_rs::install_logging_hooks();

    let model_path = model::ensure_model()?;
    let engine = Engine::new(&model_path).map_err(io::Error::other)?;

    // One-shot: transcribe a WAV file and exit (also handy for testing).
    if let Some(path) = args.file.as_deref() {
        return run_file(path, &engine, args.json);
    }

    let cap = capture::start(args.device).map_err(io::Error::other)?;
    eprintln!("[vtt-stdout] listening on: {}", cap.device_name);

    let resampler = Resampler::new(cap.sample_rate);
    let vad = Vad::new(args.threshold);
    let mut emitter = Emitter::new(args.json, args.partials_to_stdout);
    let cfg = StreamConfig::from(args.window_sec, args.pause_ms);

    stream::run(cap, resampler, vad, &engine, &mut emitter, &cfg)
}

fn run_file(path: &str, engine: &Engine, json: bool) -> io::Result<()> {
    let wav = wavfile::read(std::path::Path::new(path)).map_err(io::Error::other)?;
    let mut resampler = Resampler::new(wav.sample_rate);
    let mut sixk = Vec::new();
    resampler.process(&wav.samples, &mut sixk);
    let text = engine.decode(&sixk);
    let mut emitter = Emitter::new(json, false);
    emitter.commit(&text)
}

fn parse_args() -> Result<Option<Args>, String> {
    let mut args = Args::default();
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print_help();
                return Ok(None);
            }
            "--version" => {
                println!("vtt-stdout {VERSION}");
                return Ok(None);
            }
            "--list-devices" => {
                for (i, name) in capture::list_devices().iter().enumerate() {
                    println!("{i}: {name}");
                }
                return Ok(None);
            }
            "--json" => args.json = true,
            "--partials-to-stdout" => args.partials_to_stdout = true,
            "--file" => args.file = Some(it.next().ok_or("--file needs a path")?),
            "--device" => args.device = Some(parse_next(&mut it, "--device")?),
            "--pause" => args.pause_ms = parse_next(&mut it, "--pause")?,
            "--window" => args.window_sec = parse_next(&mut it, "--window")?,
            "--threshold" => args.threshold = parse_next(&mut it, "--threshold")?,
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(Some(args))
}

fn parse_next<T: std::str::FromStr>(
    it: &mut impl Iterator<Item = String>,
    flag: &str,
) -> Result<T, String> {
    let raw = it.next().ok_or_else(|| format!("{flag} needs a value"))?;
    raw.parse::<T>().map_err(|_| format!("invalid value for {flag}: {raw}"))
}

fn print_help() {
    println!(
        "vtt-stdout {VERSION} — live speech-to-text to stdout\n\
\n\
USAGE:\n\
    vtt-stdout [OPTIONS]\n\
    vtt-stdout >> session.txt        capture to a file\n\
    vtt-stdout | your-program        feed another program\n\
    vtt-stdout --json | jq -r .text  structured events\n\
\n\
OPTIONS:\n\
    --json                  emit JSONL {{ts,kind,text}} to stdout\n\
    --partials-to-stdout    also push revising partials to stdout\n\
    --file <PATH.wav>       transcribe a 16-bit PCM WAV and exit (no mic)\n\
    --device <N>            mic index (see --list-devices; default: system)\n\
    --pause <MS>            silence that commits an utterance (default: 400)\n\
    --window <SEC>          trailing audio decoded per partial (default: 5)\n\
    --threshold <F>         VAD speech threshold 0..1 (default: 0.5)\n\
    --list-devices          list input devices and exit\n\
    --version               print version and exit\n\
    -h, --help              print this help\n\
\n\
stdout carries committed lines (clean for files/pipes); the live revising\n\
text is drawn on stderr and vanishes when you redirect stdout."
    );
}
