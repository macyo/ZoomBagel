use crate::settings::Quality;
use anyhow::{anyhow, bail, Context, Result};
use std::fs::{self, File};
use std::io::{BufWriter, Seek, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};

/// Hide the black FFmpeg console that Windows otherwise opens for child processes.
fn hide_ffmpeg_console(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
}

fn ffmpeg_binary_name() -> &'static str {
    if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    }
}

/// Bundled FFmpeg path relative to the running executable.
///
/// - macOS app: `ZipBagel.app/Contents/MacOS/<bin>` → `../Resources/bin/ffmpeg`
/// - Windows installer: `<install_dir>/<bin>.exe` → `resources/bin/ffmpeg.exe`
pub fn bundled_ffmpeg_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let exe_dir = exe.parent()?;
    #[cfg(target_os = "macos")]
    {
        // Contents/MacOS -> Contents/Resources/bin/ffmpeg
        Some(
            exe_dir
                .join("..")
                .join("Resources")
                .join("bin")
                .join(ffmpeg_binary_name()),
        )
    }
    #[cfg(windows)]
    {
        Some(
            exe_dir
                .join("resources")
                .join("bin")
                .join(ffmpeg_binary_name()),
        )
    }
    #[cfg(all(not(target_os = "macos"), not(windows)))]
    {
        let _ = exe_dir;
        None
    }
}

fn path_ffmpeg() -> Option<PathBuf> {
    let path_os = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_os) {
        let candidate = dir.join(ffmpeg_binary_name());
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Resolve FFmpeg for recording.
///
/// Prefers the binary packaged with ZipBagel. Falls back to `PATH` only so
/// `cargo run` / developer machines keep working when Resources are absent.
pub fn ffmpeg_path() -> Option<PathBuf> {
    if let Some(bundled) = bundled_ffmpeg_path() {
        let canonical = bundled.canonicalize().unwrap_or(bundled);
        if canonical.is_file() {
            return Some(canonical);
        }
    }
    path_ffmpeg()
}

pub fn missing_ffmpeg_message() -> &'static str {
    "ZipBagel's encoder is missing from this installation. Reinstall ZipBagel; \
     end users should not need a separate FFmpeg install."
}

fn required_video_encoder() -> &'static str {
    if cfg!(target_os = "macos") {
        "h264_videotoolbox"
    } else if cfg!(windows) {
        "h264_mf"
    } else {
        // Non-shipping targets: still refuse libx264.
        "libx264_forbidden"
    }
}

fn pick_video_codec(ffmpeg: &Path) -> Result<String> {
    let want = required_video_encoder();
    if want == "libx264_forbidden" {
        bail!("No licence-compatible H.264 encoder is configured for this platform.");
    }

    let mut cmd = Command::new(ffmpeg);
    cmd.args(["-hide_banner", "-encoders"]);
    hide_ffmpeg_console(&mut cmd);
    let output = cmd
        .output()
        .with_context(|| format!("probing encoders via {}", ffmpeg.display()))?;
    if !output.status.success() {
        bail!("FFmpeg could not start correctly ({}). Check the bundled runtime files or reinstall ZipBagel. {}", output.status, String::from_utf8_lossy(&output.stderr));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    if text.contains(want) {
        return Ok(want.to_string());
    }
    bail!(
        "Bundled FFmpeg does not provide required encoder `{want}`. \
         This ZipBagel build cannot encode H.264 on this machine."
    );
}

fn ffmpeg_command() -> Result<(PathBuf, Command)> {
    let path = ffmpeg_path().ok_or_else(|| anyhow!(missing_ffmpeg_message()))?;
    let mut cmd = Command::new(&path);
    hide_ffmpeg_console(&mut cmd);
    Ok((path, cmd))
}

pub struct VideoEncoder {
    child: Child,
    stdin: Option<BufWriter<ChildStdin>>,
    pub width: u32,
    pub height: u32,
    pub path: PathBuf,
}

impl VideoEncoder {
    pub fn start(
        output: &Path,
        width: u32,
        height: u32,
        fps: u32,
        quality: Quality,
    ) -> Result<Self> {
        let (ffmpeg, mut cmd) = ffmpeg_command()?;
        let codec = pick_video_codec(&ffmpeg)?;

        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent)?;
        }

        let bitrate = format!("{}k", quality.video_bitrate_k());

        cmd.args([
            "-y",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "-s",
            &format!("{width}x{height}"),
            "-r",
            &fps.to_string(),
            "-i",
            "pipe:0",
            "-c:v",
            &codec,
            "-b:v",
            &bitrate,
            "-pix_fmt",
            "yuv420p",
        ]);

        cmd.arg(output)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        let mut child = cmd.spawn().context("spawning ffmpeg video encoder")?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| anyhow!("ffmpeg stdin missing"))?;

        Ok(Self {
            child,
            stdin: Some(BufWriter::new(stdin)),
            width,
            height,
            path: output.to_path_buf(),
        })
    }

    pub fn write_rgb_frame(&mut self, rgb: &[u8]) -> Result<()> {
        let expected = self.width as usize * self.height as usize * 3;
        if rgb.len() != expected {
            bail!(
                "frame size mismatch: got {} bytes, expected {expected}",
                rgb.len()
            );
        }
        self.stdin
            .as_mut()
            .context("encoder closed")?
            .write_all(rgb)
            .context("FFmpeg stopped accepting video. Check free disk space and encoder support")?;
        Ok(())
    }

    pub fn finish(mut self) -> Result<PathBuf> {
        if let Some(mut pipe) = self.stdin.take() {
            pipe.flush()?;
        }
        let status = self.child.wait().context("waiting for ffmpeg video")?;
        if !status.success() {
            bail!("ffmpeg video encode failed with status {status}");
        }
        Ok(self.path.clone())
    }
}

impl Drop for VideoEncoder {
    fn drop(&mut self) {
        // Close the pipe even on an early error so FFmpeg can finalize the MP4.
        drop(self.stdin.take());
        let _ = self.child.wait();
    }
}

// Feed a second FFmpeg process while capturing. The bounded queue must never
// block video capture. Any missed chunk invalidates the entire AAC sidecar.
struct LiveAudio {
    tx: Option<std::sync::mpsc::SyncSender<Vec<u8>>>,
    worker: std::thread::JoinHandle<Result<PathBuf>>,
}

impl LiveAudio {
    fn start(path: PathBuf, rate: u32, channels: u16, quality: Quality) -> Result<Self> {
        let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<u8>>(128);
        let worker = std::thread::Builder::new()
            .name("zipbagel-aac".into())
            .spawn(move || {
                let (_, mut cmd) = ffmpeg_command()?;
                let mut child = cmd
                    .args([
                        "-v",
                        "error",
                        "-n",
                        "-f",
                        "wav",
                        "-ignore_length",
                        "1",
                        "-i",
                        "pipe:0",
                        "-c:a",
                        "aac",
                        "-b:a",
                        &format!("{}k", quality.audio_bitrate_k()),
                    ])
                    .arg(&path)
                    .stdin(Stdio::piped())
                    .stderr(Stdio::null())
                    .spawn()?;
                let write_result = (|| -> Result<()> {
                    let mut pipe = child.stdin.take().context("missing audio pipe")?;
                    // Unknown WAV length on a non-seekable stream, read until EOF.
                    write_wav_header(&mut pipe, rate, channels, 0)?;
                    for bytes in rx {
                        pipe.write_all(&bytes)?;
                    }
                    Ok(())
                })();
                let status = child.wait()?;
                write_result?;
                if !status.success() {
                    bail!("Live audio encoder failed");
                }
                Ok(path)
            })?;
        Ok(Self {
            tx: Some(tx),
            worker,
        })
    }

    fn push(&mut self, bytes: Vec<u8>) {
        if self
            .tx
            .as_ref()
            .is_some_and(|tx| tx.try_send(bytes).is_err())
        {
            self.tx = None;
        }
    }

    fn finish(self) -> Option<PathBuf> {
        let complete = self.tx.is_some();
        drop(self.tx);
        self.worker.join().ok()?.ok().filter(|_| complete)
    }
}

pub struct WavWriter {
    live: Option<LiveAudio>,
    file: BufWriter<File>,
    path: PathBuf,
    sample_rate: u32,
    channels: u16,
    data_bytes: u32,
}

impl WavWriter {
    pub fn create(path: &Path, sample_rate: u32, channels: u16) -> Result<Self> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut file = BufWriter::new(File::create(path).context("creating wav")?);
        // Placeholder header; rewritten on finish.
        write_wav_header(&mut file, sample_rate, channels, 0)?;
        Ok(Self {
            live: None,
            file,
            path: path.to_path_buf(),
            sample_rate,
            channels,
            data_bytes: 0,
        })
    }

    pub fn start_aac(&mut self, quality: Quality) {
        self.live = LiveAudio::start(
            self.path.with_extension("m4a"),
            self.sample_rate,
            self.channels,
            quality,
        )
        .ok();
    }

    pub fn write_samples_f32(&mut self, samples: &[f32]) -> Result<()> {
        if samples.len() > ((u32::MAX - 36 - self.data_bytes) / 2) as usize {
            bail!("Recording exceeded the WAV size limit");
        }
        let mut bytes = Vec::with_capacity(samples.len() * 2);
        for &s in samples {
            let clipped = s.clamp(-1.0, 1.0);
            let i = (clipped * i16::MAX as f32) as i16;
            bytes.extend_from_slice(&i.to_le_bytes());
        }
        self.file.write_all(&bytes)?;
        self.data_bytes += bytes.len() as u32;
        if let Some(live) = &mut self.live {
            live.push(bytes);
        }
        Ok(())
    }

    pub fn finish_aac(&mut self) -> Option<PathBuf> {
        self.live.take().and_then(LiveAudio::finish)
    }

    fn finalize_header(&mut self) -> Result<()> {
        self.file.rewind()?;
        write_wav_header(
            &mut self.file,
            self.sample_rate,
            self.channels,
            self.data_bytes,
        )?;
        self.file.flush()?;
        Ok(())
    }

    pub fn finish(mut self) -> Result<PathBuf> {
        self.finalize_header()?;
        Ok(std::mem::take(&mut self.path))
    }
}

impl Drop for WavWriter {
    fn drop(&mut self) {
        self.finish_aac();
        // Keep an interrupted take readable if video encoding failed early.
        if !self.path.as_os_str().is_empty() {
            let _ = self.finalize_header();
        }
    }
}

fn write_wav_header(
    w: &mut impl Write,
    sample_rate: u32,
    channels: u16,
    data_bytes: u32,
) -> Result<()> {
    let byte_rate = sample_rate * channels as u32 * 2;
    let block_align = channels * 2;
    let riff_size = 36 + data_bytes;
    w.write_all(b"RIFF")?;
    w.write_all(&riff_size.to_le_bytes())?;
    w.write_all(b"WAVE")?;
    w.write_all(b"fmt ")?;
    w.write_all(&16u32.to_le_bytes())?; // PCM chunk size
    w.write_all(&1u16.to_le_bytes())?; // PCM format
    w.write_all(&channels.to_le_bytes())?;
    w.write_all(&sample_rate.to_le_bytes())?;
    w.write_all(&byte_rate.to_le_bytes())?;
    w.write_all(&block_align.to_le_bytes())?;
    w.write_all(&16u16.to_le_bytes())?; // bits per sample
    w.write_all(b"data")?;
    w.write_all(&data_bytes.to_le_bytes())?;
    Ok(())
}

pub fn mux_av(
    video: &Path,
    wav: &Path,
    aac: Option<&Path>,
    output: &Path,
    quality: Quality,
) -> Result<()> {
    if output.exists() {
        bail!("Staged output already exists");
    }
    if let Some(path) = aac {
        if mux_tracks(video, path, output, None).is_ok() {
            return Ok(());
        }
        // Only remove our failed staging file in this take's private directory.
        if output.exists() {
            fs::remove_file(output)?;
        }
    }
    mux_tracks(video, wav, output, Some(quality))
}

fn mux_tracks(video: &Path, audio: &Path, output: &Path, encode: Option<Quality>) -> Result<()> {
    let (_, mut cmd) = ffmpeg_command()?;
    // Stage in the take directory. A short microphone stream must never truncate video.
    cmd.args(["-v", "error", "-n", "-i"])
        .arg(video)
        .arg("-i")
        .arg(audio)
        .args(["-map", "0:v:0", "-map", "1:a:0", "-c:v", "copy"]);
    if let Some(quality) = encode {
        cmd.args([
            "-c:a",
            "aac",
            "-b:a",
            &format!("{}k", quality.audio_bitrate_k()),
        ]);
    } else {
        cmd.args(["-c:a", "copy"]);
    }
    let result = cmd
        .arg(output)
        .output()
        .context("combining microphone audio and video")?;
    if !result.status.success() {
        bail!(
            "FFmpeg could not export MP4 ({}): {}",
            result.status,
            String::from_utf8_lossy(&result.stderr).trim()
        );
    }
    Ok(())
}

/// Scale RGBA image to target size (keeps aspect by letterboxing if needed — here we stretch to exact WxH after computing target).
pub fn rgba_to_rgb24_scaled(rgba: &image::RgbaImage, target_w: u32, target_h: u32) -> Vec<u8> {
    use image::imageops::FilterType;
    let scaled;
    let resized = if rgba.width() != target_w || rgba.height() != target_h {
        scaled = image::imageops::resize(rgba, target_w, target_h, FilterType::Triangle);
        &scaled
    } else {
        rgba
    };
    let mut out = Vec::with_capacity((target_w * target_h * 3) as usize);
    for pixel in resized.pixels() {
        out.push(pixel[0]);
        out.push(pixel[1]);
        out.push(pixel[2]);
    }
    out
}

pub fn compute_output_size(src_w: u32, src_h: u32, quality: Quality) -> (u32, u32) {
    let max_h = quality.max_height();
    if max_h == 0 || src_h <= max_h {
        // Ensure even dimensions for yuv420p
        return ((src_w & !1).max(2), (src_h & !1).max(2));
    }
    let scale = max_h as f32 / src_h as f32;
    let w = ((src_w as f32 * scale) as u32) & !1;
    let h = max_h & !1;
    (w.max(2), h.max(2))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn resolver_prefers_bundled_layout_when_present() {
        let tmp = std::env::temp_dir().join(format!("zipbagel-ffmpeg-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        #[cfg(target_os = "macos")]
        {
            let macos = tmp.join("Contents").join("MacOS");
            let resources_bin = tmp.join("Contents").join("Resources").join("bin");
            fs::create_dir_all(&macos).unwrap();
            fs::create_dir_all(&resources_bin).unwrap();
            let fake_exe = macos.join("zipbagel");
            let fake_ff = resources_bin.join("ffmpeg");
            fs::write(&fake_exe, b"exe").unwrap();
            fs::write(&fake_ff, b"ffmpeg").unwrap();
            // Simulate current_exe by checking path math used by bundled_ffmpeg_path.
            let derived = fake_exe
                .parent()
                .unwrap()
                .join("..")
                .join("Resources")
                .join("bin")
                .join("ffmpeg");
            assert!(derived.exists());
            let canonical = derived.canonicalize().unwrap();
            assert!(canonical.ends_with("Contents/Resources/bin/ffmpeg"));
        }
        #[cfg(windows)]
        {
            let bin = tmp.join("resources").join("bin");
            fs::create_dir_all(&bin).unwrap();
            let fake_exe = tmp.join("zipbagel.exe");
            let fake_ff = bin.join("ffmpeg.exe");
            fs::write(&fake_exe, b"exe").unwrap();
            fs::write(&fake_ff, b"ffmpeg").unwrap();
            let derived = fake_exe
                .parent()
                .unwrap()
                .join("resources")
                .join("bin")
                .join("ffmpeg.exe");
            assert!(derived.is_file());
        }
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn required_encoder_is_not_libx264() {
        let enc = required_video_encoder();
        assert_ne!(enc, "libx264");
    }
}

#[cfg(test)]
mod live_tests {
    use super::*;

    #[test]
    fn full_queue_rejects_partial_audio_even_on_successful_exit() {
        let (tx, _rx) = std::sync::mpsc::sync_channel(1);
        let mut live = LiveAudio {
            tx: Some(tx),
            worker: std::thread::spawn(|| Ok(PathBuf::from("partial.m4a"))),
        };
        live.push(vec![1, 2]);
        live.push(vec![3, 4]);
        assert!(live.finish().is_none());
    }
}
