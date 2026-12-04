use anyhow::{anyhow, Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

pub const METER_BARS: usize = 28;

#[derive(Debug, Clone)]
pub struct AudioDeviceInfo {
    pub name: String,
}

/// Live mic levels for the bubble HUD waveform (0..1 per bar, oldest ? newest).
pub type SharedAudioLevels = Arc<Mutex<[f32; METER_BARS]>>;

pub fn empty_audio_levels() -> SharedAudioLevels {
    Arc::new(Mutex::new([0.0; METER_BARS]))
}

/// Always-on input meter for the HUD (separate from the recording capture stream).
pub struct MicMeter {
    _stream: Stream,
    running: Arc<AtomicBool>,
    pub levels: SharedAudioLevels,
    pub device_key: Option<String>,
}

impl MicMeter {
    pub fn start(device_name: Option<&str>) -> Result<Self> {
        let host = cpal::default_host();
        let device = resolve_input_device(&host, device_name)?;
        let supported = device
            .default_input_config()
            .context("microphone default config")?;
        let sample_format = supported.sample_format();
        let config: StreamConfig = supported.into();

        let levels = empty_audio_levels();
        let running = Arc::new(AtomicBool::new(true));
        let levels_c = Arc::clone(&levels);
        let running_c = Arc::clone(&running);

        let stream = match sample_format {
            SampleFormat::F32 => device.build_input_stream(
                &config,
                move |data: &[f32], _| push_meter_levels(&levels_c, &running_c, data),
                |err| eprintln!("[zoombagel] mic meter error: {err}"),
                None,
            )?,
            SampleFormat::I16 => device.build_input_stream(
                &config,
                move |data: &[i16], _| {
                    let samples: Vec<f32> = data
                        .iter()
                        .map(|&s| s as f32 / i16::MAX as f32)
                        .collect();
                    push_meter_levels(&levels_c, &running_c, &samples);
                },
                |err| eprintln!("[zoombagel] mic meter error: {err}"),
                None,
            )?,
            SampleFormat::U16 => device.build_input_stream(
                &config,
                move |data: &[u16], _| {
                    let samples: Vec<f32> = data
                        .iter()
                        .map(|&s| (s as f32 / u16::MAX as f32) * 2.0 - 1.0)
                        .collect();
                    push_meter_levels(&levels_c, &running_c, &samples);
                },
                |err| eprintln!("[zoombagel] mic meter error: {err}"),
                None,
            )?,
            other => return Err(anyhow!("unsupported mic sample format: {other:?}")),
        };
        stream.play()?;

        Ok(Self {
            _stream: stream,
            running,
            levels,
            device_key: device_name.map(str::to_string),
        })
    }
}

impl Drop for MicMeter {
    fn drop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
    }
}

fn push_meter_levels(levels: &SharedAudioLevels, running: &AtomicBool, samples: &[f32]) {
    if !running.load(Ordering::Relaxed) || samples.is_empty() {
        return;
    }
    let mut sum = 0.0f32;
    for &s in samples {
        sum += s * s;
    }
    let rms = (sum / samples.len() as f32).sqrt();
    // Gentle boost so quiet speech still moves the bars.
    let level = (rms * 3.2).clamp(0.0, 1.0);
    if let Ok(mut bars) = levels.lock() {
        bars.rotate_left(1);
        bars[METER_BARS - 1] = level;
    }
}

fn resolve_input_device(
    host: &cpal::Host,
    device_name: Option<&str>,
) -> Result<cpal::Device> {
    match device_name {
        Some(name) => host
            .input_devices()
            .context("listing input devices")?
            .find(|d| d.name().ok().as_deref() == Some(name))
            .ok_or_else(|| anyhow!("microphone '{name}' not found")),
        None => host
            .default_input_device()
            .ok_or_else(|| anyhow!("no default microphone found")),
    }
}

pub fn list_input_devices() -> Result<Vec<AudioDeviceInfo>> {
    let host = cpal::default_host();
    let mut out = Vec::new();
    for device in host.input_devices().context("listing input devices")? {
        if let Ok(name) = device.name() {
            out.push(AudioDeviceInfo { name });
        }
    }
    Ok(out)
}

pub fn default_input_device_name() -> Option<String> {
    cpal::default_host()
        .default_input_device()?
        .name()
        .ok()
}

pub struct MicCapture {
    _stream: Stream,
    pub sample_rate: u32,
    pub channels: u16,
    pub rx: Receiver<Vec<f32>>,
    running: Arc<AtomicBool>,
}

impl MicCapture {
    /// `device_name = None` uses the system default input.
    pub fn start(device_name: Option<&str>) -> Result<Self> {
        let host = cpal::default_host();
        let device = resolve_input_device(&host, device_name)?;
        let supported = device
            .default_input_config()
            .context("microphone default config")?;

        let sample_rate = supported.sample_rate().0;
        let channels = supported.channels();
        let sample_format = supported.sample_format();
        let config: StreamConfig = supported.into();

        let (tx, rx) = mpsc::channel::<Vec<f32>>();
        let running = Arc::new(AtomicBool::new(true));

        let stream = match sample_format {
            SampleFormat::F32 => build_f32_stream(&device, &config, tx, Arc::clone(&running))?,
            SampleFormat::I16 => build_i16_stream(&device, &config, tx, Arc::clone(&running))?,
            SampleFormat::U16 => build_u16_stream(&device, &config, tx, Arc::clone(&running))?,
            other => return Err(anyhow!("unsupported mic sample format: {other:?}")),
        };

        Ok(Self {
            _stream: stream,
            sample_rate,
            channels,
            rx,
            running,
        })
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
    }
}

impl Drop for MicCapture {
    fn drop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
    }
}

fn build_f32_stream(
    device: &cpal::Device,
    config: &StreamConfig,
    tx: Sender<Vec<f32>>,
    running: Arc<AtomicBool>,
) -> Result<Stream> {
    let err_fn = |err| eprintln!("[zoombagel] mic stream error: {err}");
    let stream = device.build_input_stream(
        config,
        move |data: &[f32], _| {
            if running.load(Ordering::Relaxed) {
                let _ = tx.send(data.to_vec());
            }
        },
        err_fn,
        None,
    )?;
    stream.play()?;
    Ok(stream)
}

fn build_i16_stream(
    device: &cpal::Device,
    config: &StreamConfig,
    tx: Sender<Vec<f32>>,
    running: Arc<AtomicBool>,
) -> Result<Stream> {
    let err_fn = |err| eprintln!("[zoombagel] mic stream error: {err}");
    let stream = device.build_input_stream(
        config,
        move |data: &[i16], _| {
            if !running.load(Ordering::Relaxed) {
                return;
            }
            let samples: Vec<f32> = data
                .iter()
                .map(|&s| s as f32 / i16::MAX as f32)
                .collect();
            let _ = tx.send(samples);
        },
        err_fn,
        None,
    )?;
    stream.play()?;
    Ok(stream)
}

fn build_u16_stream(
    device: &cpal::Device,
    config: &StreamConfig,
    tx: Sender<Vec<f32>>,
    running: Arc<AtomicBool>,
) -> Result<Stream> {
    let err_fn = |err| eprintln!("[zoombagel] mic stream error: {err}");
    let stream = device.build_input_stream(
        config,
        move |data: &[u16], _| {
            if !running.load(Ordering::Relaxed) {
                return;
            }
            let samples: Vec<f32> = data
                .iter()
                .map(|&s| (s as f32 / u16::MAX as f32) * 2.0 - 1.0)
                .collect();
            let _ = tx.send(samples);
        },
        err_fn,
        None,
    )?;
    stream.play()?;
    Ok(stream)
}
