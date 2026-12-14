use crate::capture::audio::MicCapture;
use crate::capture::camera::SharedCameraFrame;
use crate::capture::screen::{CaptureTarget, ScreenCapturer};
use crate::record::compose::compose_frame;
use crate::record::ffmpeg::{
    compute_output_size, mux_av, retimestamp_video, rgba_to_rgb24_scaled, VideoEncoder, WavWriter,
};
use crate::settings::{RingSettings, Settings};
use anyhow::{Context, Result};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Deletes `.zoombagel-tmp` when the recording worker finishes or fails.
struct TmpDirCleanup(PathBuf);

impl Drop for TmpDirCleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[derive(Debug, Clone)]
pub enum RecordState {
    Recording,
    Finalizing,
    Done(PathBuf),
    Cancelled,
    Error(String),
}

pub struct Recorder {
    stop: Arc<AtomicBool>,
    discard: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
    pub state: Arc<Mutex<RecordState>>,
    started_at: Instant,
}

pub type SharedBubblePos = Arc<Mutex<[f32; 2]>>;

pub struct RecordConfig {
    pub target: CaptureTarget,
    pub output: PathBuf,
    pub fps: u32,
    pub settings: Settings,
    pub camera_frames: SharedCameraFrame,
    /// Live bubble position — updated when the user drags during recording.
    pub bubble_pos: SharedBubblePos,
}

impl Recorder {
    pub fn start(config: RecordConfig) -> Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let discard = Arc::new(AtomicBool::new(false));
        let state = Arc::new(Mutex::new(RecordState::Recording));
        let stop_c = Arc::clone(&stop);
        let discard_c = Arc::clone(&discard);
        let state_c = Arc::clone(&state);
        let started_at = Instant::now();

        let join = thread::Builder::new()
            .name("zoombagel-record".into())
            .spawn(move || {
                let result = run_recording(config, stop_c, discard_c, Arc::clone(&state_c));
                let mut guard = state_c.lock().unwrap();
                match result {
                    Ok(Some(path)) => *guard = RecordState::Done(path),
                    Ok(None) => *guard = RecordState::Cancelled,
                    Err(err) => *guard = RecordState::Error(format!("{err:#}")),
                }
            })
            .context("spawning record thread")?;

        Ok(Self {
            stop,
            discard,
            join: Some(join),
            state,
            started_at,
        })
    }

    pub fn started_at(&self) -> Instant {
        self.started_at
    }

    pub fn request_stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Ok(mut g) = self.state.lock() {
            if matches!(*g, RecordState::Recording) {
                *g = RecordState::Finalizing;
            }
        }
    }

    /// Stop and throw away the take (no saved MP4).
    pub fn request_discard(&self) {
        self.discard.store(true, Ordering::SeqCst);
        self.stop.store(true, Ordering::SeqCst);
        if let Ok(mut g) = self.state.lock() {
            if matches!(*g, RecordState::Recording) {
                *g = RecordState::Finalizing;
            }
        }
    }

    pub fn snapshot_state(&self) -> RecordState {
        self.state
            .lock()
            .map(|g| g.clone())
            .unwrap_or(RecordState::Error("state lock poisoned".into()))
    }

    pub fn join(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

fn run_recording(
    config: RecordConfig,
    stop: Arc<AtomicBool>,
    discard: Arc<AtomicBool>,
    state: Arc<Mutex<RecordState>>,
) -> Result<Option<PathBuf>> {
    let capturer = ScreenCapturer::new(config.target, config.fps)
        .context("starting screen capturer")?;
    let (src_w, src_h) = capturer.size_hint().unwrap_or((1920, 1080));
    let (out_w, out_h) = compute_output_size(src_w, src_h, config.settings.quality);

    let temp_dir = config
        .output
        .parent()
        .map(|p| p.join(".zoombagel-tmp"))
        .unwrap_or_else(|| PathBuf::from(".zoombagel-tmp"));
    std::fs::create_dir_all(&temp_dir)?;
    // Remove the whole scratch dir when this recording ends (success, cancel, or error).
    let _tmp_cleanup = TmpDirCleanup(temp_dir.clone());
    let video_only = temp_dir.join(format!(
        "video-{}.mp4",
        chrono::Local::now().format("%Y%m%d-%H%M%S")
    ));
    let wav_path = temp_dir.join(format!(
        "audio-{}.wav",
        chrono::Local::now().format("%Y%m%d-%H%M%S")
    ));

    let mut encoder = VideoEncoder::start(
        &video_only,
        out_w,
        out_h,
        config.fps,
        config.settings.quality,
    )?;

    let mic_name = config.settings.selected_mic.as_deref();
    let mic = MicCapture::start(mic_name);
    let mut wav = match &mic {
        Ok(m) => Some(WavWriter::create(&wav_path, m.sample_rate, m.channels)?),
        Err(err) => {
            eprintln!("[zoombagel] mic unavailable, recording silent video: {err:#}");
            None
        }
    };

    let frame_interval = Duration::from_secs_f64(1.0 / config.fps as f64);
    let ring = config.settings.ring.clone();
    let mirror = config.settings.mirror_webcam;
    let flip_vertical = config.settings.flip_vertical;

    let record_started = Instant::now();
    let mut frames_written: u64 = 0;

    while !stop.load(Ordering::SeqCst) {
        // Pace against wall clock so we don't intentionally exceed target fps.
        // If capture is slower than target, we simply write fewer frames and retimestamp later.
        if frames_written > 0 {
            let due = record_started + frame_interval.saturating_mul(frames_written as u32);
            let now = Instant::now();
            if now < due {
                thread::sleep(due - now);
            }
        }

        // Drain mic continuously (real-time).
        if let (Ok(m), Some(w)) = (&mic, wav.as_mut()) {
            while let Ok(samples) = m.rx.try_recv() {
                w.write_samples_f32(&samples)?;
            }
        }

        // Read the latest drag position each frame (follows the bubble while recording).
        let bubble = config
            .bubble_pos
            .lock()
            .map(|g| *g)
            .unwrap_or([80.0, 80.0]);

        match capturer.capture_frame() {
            Ok((mut frame, origin_x, origin_y, scale)) => {
                let cam = config
                    .camera_frames
                    .lock()
                    .ok()
                    .and_then(|g| g.clone());
                if let Some(cam_frame) = cam.as_ref() {
                    compose_onto(
                        &mut frame,
                        cam_frame,
                        bubble,
                        origin_x,
                        origin_y,
                        scale,
                        &ring,
                        mirror,
                        flip_vertical,
                    );
                }
                let rgb = rgba_to_rgb24_scaled(&frame, out_w, out_h);
                encoder.write_rgb_frame(&rgb)?;
                frames_written += 1;
            }
            Err(err) => {
                eprintln!("[zoombagel] capture frame failed: {err:#}");
            }
        }
    }

    // Final mic drain
    if let (Ok(m), Some(w)) = (&mic, wav.as_mut()) {
        m.stop();
        thread::sleep(Duration::from_millis(50));
        while let Ok(samples) = m.rx.try_recv() {
            w.write_samples_f32(&samples)?;
        }
    }

    if discard.load(Ordering::SeqCst) {
        let _ = encoder.finish();
        if let Some(w) = wav.take() {
            let audio_path = w.finish()?;
            let _ = std::fs::remove_file(audio_path);
        }
        let _ = std::fs::remove_file(&video_only);
        let _ = std::fs::remove_file(&wav_path);
        return Ok(None);
    }

    let elapsed = record_started.elapsed().as_secs_f64().max(0.001);
    let claimed_fps = config.fps as f64;
    let actual_fps = frames_written as f64 / elapsed;

    if let Ok(mut g) = state.lock() {
        *g = RecordState::Finalizing;
    }

    let video_path = encoder.finish()?;
    let timed_video = temp_dir.join(format!(
        "timed-{}.mp4",
        chrono::Local::now().format("%Y%m%d-%H%M%S")
    ));
    retimestamp_video(&video_path, &timed_video, claimed_fps, actual_fps)?;
    let _ = std::fs::remove_file(&video_path);

    let final_path = config.output.clone();

    if let Some(w) = wav.take() {
        let audio_path = w.finish()?;
        mux_av(
            &timed_video,
            &audio_path,
            &final_path,
            config.settings.quality,
        )?;
        let _ = std::fs::remove_file(&audio_path);
    } else {
        std::fs::copy(&timed_video, &final_path)
            .with_context(|| format!("copying {}", timed_video.display()))?;
    }
    let _ = std::fs::remove_file(&timed_video);

    Ok(Some(final_path))
}

fn compose_onto(
    screen: &mut image::RgbaImage,
    webcam: &image::RgbaImage,
    bubble_pos: [f32; 2],
    origin_x: i32,
    origin_y: i32,
    scale: f32,
    ring: &RingSettings,
    mirror: bool,
    flip_vertical: bool,
) {
    compose_frame(
        screen,
        webcam,
        bubble_pos[0],
        bubble_pos[1],
        origin_x,
        origin_y,
        scale,
        ring,
        mirror,
        flip_vertical,
    );
}
