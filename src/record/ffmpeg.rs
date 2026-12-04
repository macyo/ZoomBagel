use crate::settings::Quality;
use anyhow::{anyhow, bail, Context, Result};
use std::fs::{self, File};
use std::io::{BufWriter, Write};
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

pub struct VideoEncoder {
    child: Child,
    stdin: BufWriter<ChildStdin>,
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
        if which_ffmpeg().is_none() {
            bail!("FFmpeg not found on PATH. Install it (winget install Gyan.FFmpeg) and restart the terminal.");
        }

        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent)?;
        }

        let codec = pick_video_codec();
        let bitrate = format!("{}k", quality.video_bitrate_k());

        let mut cmd = Command::new("ffmpeg");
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
        ]);

        match codec.as_str() {
            "libx264" => {
                cmd.args([
                    "-c:v",
                    "libx264",
                    "-preset",
                    "veryfast",
                    "-b:v",
                    &bitrate,
                    "-pix_fmt",
                    "yuv420p",
                ]);
            }
            other => {
                cmd.args(["-c:v", other, "-b:v", &bitrate, "-pix_fmt", "yuv420p"]);
            }
        }

        cmd.arg(output)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        hide_ffmpeg_console(&mut cmd);

        let mut child = cmd.spawn().context("spawning ffmpeg video encoder")?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| anyhow!("ffmpeg stdin missing"))?;

        Ok(Self {
            child,
            stdin: BufWriter::with_capacity(width as usize * height as usize * 3, stdin),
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
        self.stdin.write_all(rgb)?;
        Ok(())
    }

    pub fn finish(mut self) -> Result<PathBuf> {
        self.stdin.flush()?;
        drop(self.stdin);
        let status = self.child.wait().context("waiting for ffmpeg video")?;
        if !status.success() {
            bail!("ffmpeg video encode failed with status {status}");
        }
        Ok(self.path)
    }
}

pub struct WavWriter {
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
            file,
            path: path.to_path_buf(),
            sample_rate,
            channels,
            data_bytes: 0,
        })
    }

    pub fn write_samples_f32(&mut self, samples: &[f32]) -> Result<()> {
        for &s in samples {
            let clipped = s.clamp(-1.0, 1.0);
            let i = (clipped * i16::MAX as f32) as i16;
            self.file.write_all(&i.to_le_bytes())?;
            self.data_bytes += 2;
        }
        Ok(())
    }

    pub fn finish(mut self) -> Result<PathBuf> {
        self.file.flush()?;
        drop(self.file);
        // Rewrite header with final sizes
        let mut file = File::options()
            .write(true)
            .open(&self.path)
            .context("reopening wav for header")?;
        write_wav_header(&mut file, self.sample_rate, self.channels, self.data_bytes)?;
        Ok(self.path)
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

/// Stretch/squash video timestamps so playback duration matches wall-clock capture time.
///
/// We tell FFmpeg a target fps while recording, but capture may be slower. That makes the
/// MP4 play fast-forward. Scaling timestamps by `claimed_fps / actual_fps` fixes it.
pub fn retimestamp_video(
    input: &Path,
    output: &Path,
    claimed_fps: f64,
    actual_fps: f64,
) -> Result<()> {
    if actual_fps < 0.5 {
        bail!("actual fps too low ({actual_fps:.2}); recording may have failed");
    }

    // Already close enough � no correction needed.
    if (actual_fps - claimed_fps).abs() < 0.35 {
        fs::copy(input, output)
            .with_context(|| format!("copying {}", input.display()))?;
        return Ok(());
    }

    let scale = claimed_fps / actual_fps;
    eprintln!(
        "[zoomberry] retiming video: claimed {claimed_fps:.2} fps, actual {actual_fps:.2} fps (scale {scale:.3})"
    );

    let mut cmd = Command::new("ffmpeg");
    cmd.args([
        "-y",
        "-itsscale",
        &format!("{scale:.6}"),
        "-i",
        input.to_str().unwrap_or_default(),
        "-c",
        "copy",
        output.to_str().unwrap_or_default(),
    ])
    .stdout(Stdio::null())
    .stderr(Stdio::null());
    hide_ffmpeg_console(&mut cmd);
    let status = cmd.status().context("retimestamping video")?;
    if !status.success() {
        // Fallback: re-encode with setpts if bitstream copy + itsscale failed.
        let filter = format!("setpts={scale}*PTS");
        let mut cmd = Command::new("ffmpeg");
        cmd.args([
            "-y",
            "-i",
            input.to_str().unwrap_or_default(),
            "-vf",
            &filter,
            "-an",
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-pix_fmt",
            "yuv420p",
            output.to_str().unwrap_or_default(),
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null());
        hide_ffmpeg_console(&mut cmd);
        let status = cmd
            .status()
            .context("retimestamping video (re-encode fallback)")?;
        if !status.success() {
            bail!("ffmpeg retimestamp failed with status {status}");
        }
    }
    Ok(())
}

pub fn mux_av(video: &Path, audio: &Path, output: &Path, quality: Quality) -> Result<()> {
    let audio_br = format!("{}k", quality.audio_bitrate_k());
    let mut cmd = Command::new("ffmpeg");
    cmd.args([
        "-y",
        "-i",
        video.to_str().unwrap_or_default(),
        "-i",
        audio.to_str().unwrap_or_default(),
        "-c:v",
        "copy",
        "-c:a",
        "aac",
        "-b:a",
        &audio_br,
        // Keep full audio; video should already match wall-clock after retimestamp.
        "-shortest",
        output.to_str().unwrap_or_default(),
    ])
    .stdout(Stdio::null())
    .stderr(Stdio::null());
    hide_ffmpeg_console(&mut cmd);
    let status = cmd.status().context("muxing audio+video")?;
    if !status.success() {
        bail!("ffmpeg mux failed with status {status}");
    }
    Ok(())
}

pub fn which_ffmpeg() -> Option<PathBuf> {
    let path_os = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_os) {
        let candidate = dir.join(if cfg!(windows) {
            "ffmpeg.exe"
        } else {
            "ffmpeg"
        });
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn pick_video_codec() -> String {
    // Prefer hardware when ffmpeg reports it; fall back to libx264.
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-hide_banner", "-encoders"]);
    hide_ffmpeg_console(&mut cmd);
    let Ok(output) = cmd.output() else {
        return "libx264".into();
    };
    let text = String::from_utf8_lossy(&output.stdout);
    for codec in ["h264_nvenc", "h264_qsv", "h264_amf", "h264_videotoolbox"] {
        if text.contains(codec) {
            return codec.to_string();
        }
    }
    "libx264".into()
}

/// Scale RGBA image to target size (keeps aspect by letterboxing if needed � here we stretch to exact WxH after computing target).
pub fn rgba_to_rgb24_scaled(
    rgba: &image::RgbaImage,
    target_w: u32,
    target_h: u32,
) -> Vec<u8> {
    use image::imageops::FilterType;
    let resized = if rgba.width() != target_w || rgba.height() != target_h {
        image::imageops::resize(rgba, target_w, target_h, FilterType::Triangle)
    } else {
        rgba.clone()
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
        return (src_w & !1, src_h & !1);
    }
    let scale = max_h as f32 / src_h as f32;
    let w = ((src_w as f32 * scale) as u32) & !1;
    let h = max_h & !1;
    (w.max(2), h.max(2))
}
