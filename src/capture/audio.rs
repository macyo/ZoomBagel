use anyhow::{anyhow, Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

pub const METER_BARS: usize = 28;

#[derive(Debug, Clone)]
pub struct AudioDeviceInfo {
    pub name: String,
}

/// Live mic levels for the bubble HUD waveform (0..1 per bar, oldest to newest).
pub type SharedAudioLevels = Arc<Mutex<[f32; METER_BARS]>>;

pub fn empty_audio_levels() -> SharedAudioLevels {
    Arc::new(Mutex::new([0.0; METER_BARS]))
}

/// Idle preview meter. The recording stream takes over while recording.
pub struct MicMeter {
    _stream: Stream,
    pub received: Arc<AtomicBool>,
    pub levels: SharedAudioLevels,
    pub failed: Arc<AtomicBool>,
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
        let failed = Arc::new(AtomicBool::new(false));
        let failure = failed.clone();
        let on_error = move |_| failure.store(true, Ordering::Relaxed);
        let levels_c = Arc::clone(&levels);
        let received = Arc::new(AtomicBool::new(false));
        let fresh = received.clone();
        let update = move |samples: &[f32]| preview_input(&levels_c, &fresh, samples);

        let stream = match sample_format {
            SampleFormat::F32 => device.build_input_stream(
                &config,
                move |data: &[f32], _| update(data),
                on_error,
                None,
            )?,
            SampleFormat::I16 => device.build_input_stream(
                &config,
                move |data: &[i16], _| {
                    let samples: Vec<f32> =
                        data.iter().map(|&s| s as f32 / i16::MAX as f32).collect();
                    update(&samples);
                },
                on_error,
                None,
            )?,
            SampleFormat::U16 => device.build_input_stream(
                &config,
                move |data: &[u16], _| {
                    let samples: Vec<f32> = data
                        .iter()
                        .map(|&s| (s as f32 / u16::MAX as f32) * 2.0 - 1.0)
                        .collect();
                    update(&samples);
                },
                on_error,
                None,
            )?,
            other => return Err(anyhow!("unsupported mic sample format: {other:?}")),
        };
        stream.play()?;

        Ok(Self {
            _stream: stream,
            received,
            levels,
            failed,
            device_key: device_name.map(str::to_string),
        })
    }
}

fn push_meter_levels(levels: &SharedAudioLevels, samples: &[f32]) {
    if samples.is_empty() {
        return;
    }
    let mut sum = 0.0f32;
    for &s in samples {
        sum += s * s;
    }
    let rms = (sum / samples.len() as f32).sqrt();
    // Gentle boost so quiet speech still moves the bars.
    let level = (rms * 3.2).clamp(0.0, 1.0);
    if let Ok(mut bars) = levels.try_lock() {
        bars.rotate_left(1);
        bars[METER_BARS - 1] = level;
    }
}

fn resolve_input_device(host: &cpal::Host, device_name: Option<&str>) -> Result<cpal::Device> {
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
    cpal::default_host().default_input_device()?.name().ok()
}

pub struct MicCapture {
    _stream: Stream,
    pub sample_rate: u32,
    pub channels: u16,
    pub rx: Receiver<Vec<f32>>,
    failed: Arc<AtomicBool>,
}

impl MicCapture {
    pub fn start(device_name: Option<&str>, levels: SharedAudioLevels) -> Result<Self> {
        let device = resolve_input_device(&cpal::default_host(), device_name)?;
        let supported = device
            .default_input_config()
            .context("microphone default config")?;
        let sample_format = supported.sample_format();
        let config: StreamConfig = supported.into();
        // Bound memory even when video encoding stalls. Dropped audio ends the take.
        let (tx, rx) = mpsc::sync_channel(256);
        let failed = Arc::new(AtomicBool::new(false));
        let stream = match sample_format {
            SampleFormat::F32 => input_stream::<f32>,
            SampleFormat::I16 => input_stream::<i16>,
            SampleFormat::U16 => input_stream::<u16>,
            other => return Err(anyhow!("unsupported mic sample format: {other:?}")),
        }(&device, &config, tx, failed.clone(), levels)?;
        stream.play()?;
        Ok(Self {
            _stream: stream,
            sample_rate: config.sample_rate.0,
            channels: config.channels,
            rx,
            failed,
        })
    }

    pub fn failed(&self) -> bool {
        self.failed.load(Ordering::Relaxed)
    }

    pub fn stop(self) -> Receiver<Vec<f32>> {
        drop(self._stream);
        self.rx
    }
}

fn input_stream<T: cpal::SizedSample>(
    device: &cpal::Device,
    config: &StreamConfig,
    tx: mpsc::SyncSender<Vec<f32>>,
    failed: Arc<AtomicBool>,
    levels: SharedAudioLevels,
) -> Result<Stream>
where
    f32: cpal::FromSample<T>,
{
    use cpal::Sample;
    let error = failed.clone();
    Ok(device.build_input_stream(
        config,
        move |data: &[T], _| {
            if data.is_empty() {
                return;
            }
            let samples: Vec<f32> = data.iter().copied().map(f32::from_sample).collect();
            push_meter_levels(&levels, &samples);
            if tx.try_send(samples).is_err() {
                failed.store(true, Ordering::Relaxed);
            }
        },
        move |_| error.store(true, Ordering::Relaxed),
        None,
    )?)
}

// CoreAudio can deliver zeroes when permission is denied. Silence alone
// cannot distinguish that from a quiet room.
#[cfg(target_os = "macos")]
pub fn mic_authorized() -> bool {
    use objc::{class, msg_send, sel, sel_impl};
    #[link(name = "AVFoundation", kind = "framework")]
    extern "C" {
        static AVMediaTypeAudio: *mut objc::runtime::Object;
    }
    // SAFETY: AVMediaTypeAudio is an NSString constant. AVAuthorizationStatus
    // is an NSInteger, with Authorized = 3.
    let status: isize = unsafe {
        msg_send![class!(AVCaptureDevice), authorizationStatusForMediaType: AVMediaTypeAudio]
    };
    status == 3
}

fn preview_input(levels: &SharedAudioLevels, received: &AtomicBool, samples: &[f32]) {
    if !samples.is_empty() {
        received.store(true, Ordering::Relaxed);
        push_meter_levels(levels, samples);
    }
}

#[test]
fn quiet_input_is_valid_but_empty_callbacks_are_not() {
    let levels = empty_audio_levels();
    let received = AtomicBool::new(false);
    preview_input(&levels, &received, &[]);
    assert!(!received.load(Ordering::Relaxed));
    preview_input(&levels, &received, &[0.0; 64]);
    assert!(received.load(Ordering::Relaxed));
}
