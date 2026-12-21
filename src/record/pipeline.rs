use crate::capture::audio::{MicCapture, SharedAudioLevels};
use crate::capture::camera::SharedCameraFrame;
use crate::capture::screen::{CaptureTarget, ScreenCapturer};
use crate::record::compose::compose_frame;
use crate::record::ffmpeg::{
    compute_output_size, mux_av, rgba_to_rgb24_scaled, VideoEncoder, WavWriter,
};
use crate::settings::Settings;
use anyhow::{bail, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Only files belonging to this take are eligible for cleanup.
struct Take(PathBuf);

impl Take {
    fn create(folder: &Path) -> Result<Self> {
        let root = crate::settings::recording_tmp_dir(folder);
        fs::create_dir_all(&root)?;
        let path = root.join(format!(
            "take-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        fs::create_dir(&path)?;
        Ok(Self(path))
    }

    fn cleanup(&self) {
        for name in ["video.mp4", "audio.wav", "audio.m4a", "export.mp4"] {
            let _ = fs::remove_file(self.0.join(name));
        }
        let _ = fs::remove_dir(&self.0);
        if let Some(root) = self.0.parent() {
            let _ = fs::remove_dir(root);
        }
    }
}

// Publish only a finished MP4. Hard links avoid overwrites and a second copy.
// FAT/exFAT require a create-new copy instead.
fn publish(source: &Path, output: &Path) -> Result<()> {
    if fs::hard_link(source, output).is_ok() {
        return Ok(());
    }
    let mut input = fs::File::open(source)?;
    let mut dest = fs::File::create_new(output)?;
    if let Err(err) = std::io::copy(&mut input, &mut dest).and_then(|_| dest.sync_all()) {
        drop(dest);
        let _ = fs::remove_file(output);
        return Err(err.into());
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub enum RecordState {
    Recording,
    Finalizing,
    Done(PathBuf, Option<String>),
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
    pub audio_levels: SharedAudioLevels,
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
            .name("zipbagel-record".into())
            .spawn(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(||
                    run_recording(config, stop_c, discard_c, Arc::clone(&state_c))
                )).unwrap_or_else(|_| Err(anyhow::anyhow!("Recording interrupted. Check .zipbagel-tmp in your save folder for recovery files.")));
                let mut guard = state_c.lock().unwrap();
                match result {
                    Ok(Some((path, warning))) => *guard = RecordState::Done(path, warning),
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
) -> Result<Option<(PathBuf, Option<String>)>> {
    let folder = config.output.parent().context("Missing output folder")?;
    let take = Take::create(folder).context("Creating recording workspace")?;
    match capture_take(config, &stop, &discard, state, &take) {
        Ok(result) => {
            take.cleanup();
            Ok(result)
        }
        Err(_) if discard.load(Ordering::SeqCst) => {
            take.cleanup();
            Ok(None)
        }
        Err(err) => {
            if take
                .0
                .join("video.mp4")
                .metadata()
                .is_ok_and(|m| m.len() > 0)
                || take
                    .0
                    .join("audio.wav")
                    .metadata()
                    .is_ok_and(|m| m.len() > 44)
            {
                Err(err.context(format!("Recovery files kept at {}", take.0.display())))
            } else {
                take.cleanup();
                Err(err)
            }
        }
    }
}

// Audio is the clock. Missing video slots hold the preceding image locally,
// so a slow capture cannot shift the timing of the entire recording.
fn frame_count(samples: u64, rate: u64, fps: u32) -> u64 {
    (samples * u64::from(fps)).div_ceil(rate)
}

fn capture_take(
    config: RecordConfig,
    stop: &AtomicBool,
    discard: &AtomicBool,
    state: Arc<Mutex<RecordState>>,
    take: &Take,
) -> Result<Option<(PathBuf, Option<String>)>> {
    let capturer =
        ScreenCapturer::new(config.target, config.fps).context("Starting screen capture")?;
    let initial = capturer
        .capture_frame()
        .context("Source unavailable. Refresh sources and select it again")?;
    let (src_w, src_h) = initial.0.dimensions();
    let (out_w, out_h) = compute_output_size(src_w, src_h, config.settings.quality);
    let mut first = Some(initial);
    let mut encoder = VideoEncoder::start(
        &take.0.join("video.mp4"),
        out_w,
        out_h,
        config.fps,
        config.settings.quality,
    )?;
    let mic = MicCapture::start(config.settings.selected_mic.as_deref(), config.audio_levels)
        .context("Cannot start microphone. Check permissions or select another input")?;
    let rate = u64::from(mic.sample_rate) * u64::from(mic.channels);
    let mut wav = WavWriter::create(&take.0.join("audio.wav"), mic.sample_rate, mic.channels)?;
    wav.start_aac(config.settings.quality);
    let mut samples = 0u64;
    let mut frames = 0u64;
    let mut previous = Vec::new();
    let mut last_audio = Instant::now();
    let mut failures = 0;
    let mut warning = None;
    let mut missed_camera = false;
    let interval = Duration::from_secs_f64(1.0 / config.fps as f64);
    while !stop.load(Ordering::SeqCst) {
        let tick = Instant::now();
        for chunk in mic.rx.try_iter() {
            wav.write_samples_f32(&chunk)?;
            samples += chunk.len() as u64;
            last_audio = Instant::now();
        }
        if mic.failed() || last_audio.elapsed() > Duration::from_secs(2) {
            warning = Some(
                "Microphone stopped delivering audio. Check the device and permissions.".into(),
            );
            break;
        }
        let due = frame_count(samples, rate, config.fps);
        if due.saturating_sub(frames) > 2 * u64::from(config.fps) {
            warning = Some("Video encoding fell behind. Try a lower quality setting.".into());
            break;
        }
        if frames > 0 && due <= frames {
            thread::sleep(Duration::from_millis(3));
            continue;
        }
        let frame = match first.take() {
            Some(frame) => Ok(frame),
            None => capturer.capture_frame(),
        };
        match frame {
            Ok((mut frame, x, y, scale)) => {
                failures = 0;
                if config.settings.show_bubble {
                    let pos = *config.bubble_pos.lock().unwrap();
                    let cam = config.camera_frames.lock().unwrap().clone();
                    missed_camera |= cam.is_none();
                    if let Some(cam) = cam {
                        compose_frame(
                            &mut frame,
                            &cam,
                            pos[0],
                            pos[1],
                            x,
                            y,
                            scale,
                            &config.settings.ring,
                            config.settings.mirror_webcam,
                            config.settings.flip_vertical,
                        );
                    }
                }
                while frames + 1 < due && !previous.is_empty() {
                    encoder.write_rgb_frame(&previous)?;
                    frames += 1;
                }
                previous = rgba_to_rgb24_scaled(&frame, out_w, out_h);
                encoder.write_rgb_frame(&previous)?;
                frames += 1;
            }
            Err(err) => {
                failures += 1;
                if failures >= 5 {
                    warning = Some(format!(
                        "Capture stopped. The source may have closed: {err:#}"
                    ));
                    break;
                }
                thread::sleep(Duration::from_millis(100));
                continue;
            }
        }
        thread::sleep(interval.saturating_sub(tick.elapsed()));
    }
    *state.lock().unwrap() = RecordState::Finalizing;
    for chunk in mic.stop().try_iter() {
        wav.write_samples_f32(&chunk)?;
        samples += chunk.len() as u64;
    }
    let aac = wav.finish_aac();
    let audio = wav.finish()?;
    if discard.load(Ordering::SeqCst) {
        return Ok(None);
    }
    if samples == 0 || frames == 0 {
        bail!(
            "{}",
            warning.as_deref().unwrap_or(
                "No audio or video captured. Check microphone permissions and the capture source."
            )
        );
    }
    let total = frame_count(samples, rate, config.fps);
    while frames < total {
        encoder.write_rgb_frame(&previous)?;
        frames += 1;
    }
    let video = encoder.finish()?;
    let staged = take.0.join("export.mp4");
    mux_av(
        &video,
        &audio,
        aac.as_deref(),
        &staged,
        config.settings.quality,
    )?;
    publish(&staged, &config.output)
        .with_context(|| format!("Cannot save {}", config.output.display()))?;
    if missed_camera && warning.is_none() {
        warning = Some("Webcam was unavailable for part or all of this recording.".into());
    }
    Ok(Some((config.output, warning)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn audio_clock_preserves_timing_across_stalls() {
        let rate = 48000 * 2;
        assert_eq!(frame_count(0, rate, 30), 0);
        assert_eq!(frame_count(3200, rate, 30), 1);
        assert_eq!(frame_count(rate / 2, rate, 30), 15);
        assert_eq!(frame_count(rate * 3600, rate, 30), 108000);
    }

    #[test]
    fn interrupted_wav_has_recoverable_header() {
        let dir = std::env::temp_dir().join(format!("zb-wav-{}", std::process::id()));
        let take = Take::create(&dir).unwrap();
        let audio = take.0.join("audio.wav");
        let mut wav = WavWriter::create(&audio, 48000, 1).unwrap();
        wav.write_samples_f32(&[0.0; 480]).unwrap();
        drop(wav);
        let bytes = fs::read(audio).unwrap();
        assert_eq!(&bytes[40..44], &960u32.to_le_bytes());
        assert_eq!(bytes.len(), 1004);
        take.cleanup();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    #[ignore = "requires the platform FFmpeg encoder and ffprobe"]
    fn encode_and_check_av() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("zb-encode-{}", std::process::id()));
        let take = Take::create(&dir)?;
        let quality = crate::settings::Quality::Medium;
        let mut video = VideoEncoder::start(&take.0.join("video.mp4"), 640, 360, 30, quality)?;
        let mut wav = WavWriter::create(&take.0.join("audio.wav"), 48000, 1)?;
        wav.start_aac(quality);
        let mut frames = 0;
        let mut samples = 0;
        for n in [1600, 3200, 16000, 27200, 48000] {
            let sound: Vec<_> = (samples..samples + n)
                .map(|i| (i as f32 * 0.05).sin() * 0.1)
                .collect();
            wav.write_samples_f32(&sound)?;
            samples += n;
            while frames < frame_count(samples, 48000, 30) {
                video.write_rgb_frame(&vec![frames as u8; 640 * 360 * 3])?;
                frames += 1;
            }
        }
        let staged = take.0.join("export.mp4");
        let aac = wav.finish_aac().expect("live AAC encoder");
        let video = video.finish()?;
        let audio = wav.finish()?;
        // A broken stream-copy path must not pass this check via WAV fallback.
        let missing = take.0.join("missing.wav");
        mux_av(&video, &missing, Some(&aac), &staged, quality)?;;
        check_tracks(&staged)?;

        // Corrupt the sidecar and verify that the WAV fallback still saves both tracks.
        fs::remove_file(&staged)?;
        fs::write(&aac, b"invalid audio")?;
        mux_av(&video, &audio, Some(&aac), &staged, quality)?;
        check_tracks(&staged)?;
        // An unavailable encoder (including queue overflow) skips AAC entirely.
        fs::remove_file(&staged)?;
        mux_av(&video, &audio, None, &staged, quality)?;
        check_tracks(&staged)?;
        take.cleanup();
        fs::remove_dir(dir)?;
        Ok(())
    }

    fn check_tracks(staged: &Path) -> Result<()> {
        let result = std::process::Command::new("ffprobe")
            .args([
                "-v",
                "error",
                "-show_entries",
                "stream=codec_name,duration,nb_frames",
                "-of",
                "json",
            ])
            .arg(staged)
            .output()?;
        assert!(result.status.success());
        let probe: serde_json::Value = serde_json::from_slice(&result.stdout)?;
        println!("{probe}");
        let streams = probe["streams"].as_array().unwrap();
        assert_eq!(streams.len(), 2);
        assert_eq!(streams[0]["codec_name"], "h264");
        assert_eq!(streams[0]["nb_frames"], "60");
        assert_eq!(streams[1]["codec_name"], "aac");
        for stream in streams {
            let duration = stream["duration"].as_str().unwrap().parse::<f64>()?;
            assert!((duration - 2.0).abs() < 0.04);
        }

        Ok(())
    }

    #[test]
    fn cleanup_preserves_other_takes_and_existing_output() {
        let dir = std::env::temp_dir().join(format!(
            "zb-test-{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap()
        ));
        let failed = Take::create(&dir).unwrap();
        let saved = Take::create(&dir).unwrap();
        let audio = failed.0.join("audio.wav");
        let source = saved.0.join("export.mp4");
        let output = dir.join("final.mp4");
        fs::write(&audio, b"recovery").unwrap();
        fs::write(&source, b"finished").unwrap();
        publish(&source, &output).unwrap();
        assert!(publish(&audio, &output).is_err());
        saved.cleanup();
        assert_eq!(fs::read(&output).unwrap(), b"finished");
        assert_eq!(fs::read(audio).unwrap(), b"recovery");
        failed.cleanup();
        assert!(!crate::settings::recording_tmp_dir(&dir).exists());
        fs::remove_file(output).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
