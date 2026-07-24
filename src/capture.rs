//! Microphone capture via cpal (CoreAudio) — pure Rust, no ffmpeg. The audio
//! callback downmixes to mono f32 and sends chunks over a channel; the caller
//! resamples to 16 kHz. The mic's native rate is reported so the resampler can
//! be configured.

use std::sync::mpsc::{self, Receiver, Sender};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig};

pub struct Capture {
    pub rx: Receiver<Vec<f32>>,
    pub sample_rate: u32,
    pub device_name: String,
    _stream: Stream, // kept alive for the duration of capture
}

/// List input device names with their selectable indices.
pub fn list_devices() -> Vec<String> {
    let host = cpal::default_host();
    match host.input_devices() {
        Ok(devs) => devs.map(|d| d.to_string()).collect(),
        Err(_) => Vec::new(),
    }
}

/// Start capturing. `device_index` selects into the input-device list; `None`
/// uses the system default input.
pub fn start(device_index: Option<usize>) -> Result<Capture, String> {
    let host = cpal::default_host();
    let device = select_device(&host, device_index)?;
    let device_name = device.to_string(); // cpal 0.18: name via Display

    let supported = device
        .default_input_config()
        .map_err(|e| format!("no default input config: {e}"))?;
    let sample_format = supported.sample_format();
    let config: StreamConfig = supported.into();
    let channels = config.channels as usize;
    let sample_rate = config.sample_rate; // cpal 0.18: SampleRate == u32

    let (tx, rx) = mpsc::channel::<Vec<f32>>();
    let stream = match sample_format {
        SampleFormat::F32 => build::<f32>(&device, &config, channels, tx),
        SampleFormat::I16 => build::<i16>(&device, &config, channels, tx),
        SampleFormat::U16 => build::<u16>(&device, &config, channels, tx),
        other => return Err(format!("unsupported sample format: {other:?}")),
    }
    .map_err(|e| format!("failed to build input stream: {e}"))?;

    stream.play().map_err(|e| format!("failed to start mic: {e}"))?;

    Ok(Capture {
        rx,
        sample_rate,
        device_name,
        _stream: stream,
    })
}

fn select_device(host: &cpal::Host, index: Option<usize>) -> Result<Device, String> {
    match index {
        None => host
            .default_input_device()
            .ok_or_else(|| "no default input device found".to_string()),
        Some(i) => host
            .input_devices()
            .map_err(|e| format!("cannot enumerate input devices: {e}"))?
            .nth(i)
            .ok_or_else(|| format!("no input device at index {i}")),
    }
}

fn build<T>(
    device: &Device,
    config: &StreamConfig,
    channels: usize,
    tx: Sender<Vec<f32>>,
) -> Result<Stream, cpal::Error>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let err_fn = |e: cpal::Error| eprintln!("[vtt-stdout] audio stream error: {e}");
    device.build_input_stream(
        *config, // cpal 0.18 takes StreamConfig by value (it is Copy)
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            let mut mono = Vec::with_capacity(data.len() / channels.max(1));
            for frame in data.chunks(channels) {
                let sum: f32 = frame.iter().map(|&s| f32::from_sample(s)).sum();
                mono.push(sum / channels as f32);
            }
            let _ = tx.send(mono);
        },
        err_fn,
        None,
    )
}
