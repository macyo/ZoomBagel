use anyhow::{anyhow, Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

pub struct MicCapture {
    _stream: Stream,
    pub sample_rate: u32,
    pub channels: u16,
    pub rx: Receiver<Vec<f32>>,
    running: Arc<AtomicBool>,
}

impl MicCapture {
    pub fn start() -> Result<Self> {
        let host = cpal::default_host();
        let device = host
            .default_input_device()
            .ok_or_else(|| anyhow!("no default microphone found"))?;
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
            SampleFormat::F32 => {
                build_f32_stream(&device, &config, tx, Arc::clone(&running))?
            }
            SampleFormat::I16 => {
                build_i16_stream(&device, &config, tx, Arc::clone(&running))?
            }
            SampleFormat::U16 => {
                build_u16_stream(&device, &config, tx, Arc::clone(&running))?
            }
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
    let err_fn = |err| eprintln!("[zoomzoop] mic stream error: {err}");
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
    let err_fn = |err| eprintln!("[zoomzoop] mic stream error: {err}");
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
    let err_fn = |err| eprintln!("[zoomzoop] mic stream error: {err}");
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
