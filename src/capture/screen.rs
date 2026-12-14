use anyhow::{anyhow, Context, Result};
use image::RgbaImage;
#[cfg(target_os = "macos")]
use std::sync::mpsc::{self, Receiver};
#[cfg(target_os = "macos")]
use std::sync::{Arc, Mutex};
#[cfg(target_os = "macos")]
use std::thread::{self, JoinHandle};
#[cfg(target_os = "macos")]
use std::time::Duration;

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct DisplayInfo {
    pub index: usize,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct WindowInfo {
    pub id: u32,
    pub title: String,
    pub app_name: String,
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
}

pub fn list_displays() -> Result<Vec<DisplayInfo>> {
    let monitors = xcap::Monitor::all().context("listing monitors")?;
    let mut out = Vec::with_capacity(monitors.len());
    for (index, m) in monitors.into_iter().enumerate() {
        out.push(DisplayInfo {
            index,
            name: m.name().context("reading monitor name")?,
            width: m.width().context("reading monitor width")?,
            height: m.height().context("reading monitor height")?,
            x: m.x().context("reading monitor x")?,
            y: m.y().context("reading monitor y")?,
        });
    }
    Ok(out)
}

pub fn list_windows() -> Result<Vec<WindowInfo>> {
    let windows = xcap::Window::all().context("listing windows")?;
    let mut out = Vec::new();
    for w in windows {
        let title = w.title().context("reading window title")?;
        if title.trim().is_empty() {
            continue;
        }
        let app_name = w.app_name().context("reading window app name")?;
        if title.contains("ZoomBagel") || app_name.to_lowercase().contains("zoombagel") {
            continue;
        }
        let width = w.width().context("reading window width")?;
        let height = w.height().context("reading window height")?;
        if width < 64 || height < 64 {
            continue;
        }
        out.push(WindowInfo {
            id: w.id().context("reading window id")?,
            title,
            app_name,
            width,
            height,
            x: w.x().context("reading window x")?,
            y: w.y().context("reading window y")?,
        });
    }
    Ok(out)
}

pub enum CaptureTarget {
    Monitor(usize),
    Window(u32),
}

/// macOS full-screen capture via ScreenCaptureKit, excluding this process's
/// windows (transparent bubble/settings ghost that CGWindowListCreateImage
/// cannot reliably drop).
#[cfg(target_os = "macos")]
struct MacDisplayStream {
    _recorder: xcap::VideoRecorder,
    latest: Arc<Mutex<Option<RgbaImage>>>,
    /// Monitor top-left in logical points (matches egui bubble coordinates).
    origin: (i32, i32),
    /// Logical monitor size in points — used with frame pixels to derive scale.
    logical_size: (u32, u32),
    _drain: JoinHandle<()>,
    stop_tx: Option<mpsc::Sender<()>>,
}

#[cfg(target_os = "macos")]
impl MacDisplayStream {
    fn start(index: usize, fps: u32) -> Result<Self> {
        // Caller must surface ZoomBagel windows on the *main* thread before this
        // so ScreenCaptureKit's excludes_own_windows can see them. Do not touch
        // NSWindow from this record-thread path (AppKit will trap).
        crate::capture::macos_capture::ensure_screen_capture_access()?;

        let monitors = xcap::Monitor::all().context("listing monitors")?;
        let m = monitors
            .get(index)
            .ok_or_else(|| anyhow!("display {index} not found"))?
            .clone();
        let x = m.x().context("reading monitor x")?;
        let y = m.y().context("reading monitor y")?;
        let logical_w = m.width().context("reading monitor width")?;
        let logical_h = m.height().context("reading monitor height")?;

        let options = xcap::VideoRecorderOptions::default()
            .fps(fps.clamp(1, 60))
            .captures_cursor(true)
            .excludes_own_windows(true);

        let (recorder, rx) = m
            .video_recorder_with_options(options)
            .map_err(|e| {
                anyhow!(
                    "ScreenCaptureKit recorder: {e}\n\n\
                     If you already enabled Screen Recording, remove ZoomBagel from \
                     System Settings → Privacy & Security → Screen & System Audio Recording, \
                     enable it again, then retry (rebuilds often need a fresh grant)."
                )
            })?;
        recorder.start().map_err(|e| {
            anyhow!(
                "starting ScreenCaptureKit: {e}\n\n\
                 Toggle Screen Recording for ZoomBagel off/on in System Settings, then retry."
            )
        })?;

        let latest = Arc::new(Mutex::new(None));
        let latest_c = Arc::clone(&latest);
        let (stop_tx, stop_rx) = mpsc::channel();
        let drain = thread::Builder::new()
            .name("zoombagel-sck-drain".into())
            .spawn(move || drain_frames(rx, stop_rx, latest_c))
            .context("spawning ScreenCaptureKit drain")?;

        // Wait briefly for the first frame so encoding doesn't start empty.
        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        while std::time::Instant::now() < deadline {
            if latest
                .lock()
                .ok()
                .and_then(|g| g.as_ref().map(|_| ()))
                .is_some()
            {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }

        Ok(Self {
            _recorder: recorder,
            latest,
            origin: (x, y),
            logical_size: (logical_w, logical_h),
            _drain: drain,
            stop_tx: Some(stop_tx),
        })
    }

    /// Returns `(frame, origin_x, origin_y, scale)` where origin is logical points
    /// and scale is captured-pixels / logical-points (Retina ≈ 2.0).
    fn capture_frame(&self) -> Result<(RgbaImage, i32, i32, f32)> {
        let img = self
            .latest
            .lock()
            .map_err(|_| anyhow!("capture lock poisoned"))?
            .clone()
            .ok_or_else(|| anyhow!("no ScreenCaptureKit frame yet"))?;
        let scale = if self.logical_size.0 > 0 {
            img.width() as f32 / self.logical_size.0 as f32
        } else {
            1.0
        };
        Ok((img, self.origin.0, self.origin.1, scale))
    }
}

#[cfg(target_os = "macos")]
impl Drop for MacDisplayStream {
    fn drop(&mut self) {
        if let Some(tx) = self.stop_tx.take() {
            let _ = tx.send(());
        }
        let _ = self._recorder.stop();
        // Drain thread exits when the recorder channel disconnects.
    }
}

#[cfg(target_os = "macos")]
fn drain_frames(
    rx: Receiver<xcap::Frame>,
    stop_rx: Receiver<()>,
    latest: Arc<Mutex<Option<RgbaImage>>>,
) {
    loop {
        if stop_rx.try_recv().is_ok() {
            break;
        }
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(frame) => {
                if let Some(img) = RgbaImage::from_raw(frame.width, frame.height, frame.raw) {
                    if let Ok(mut guard) = latest.lock() {
                        *guard = Some(img);
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
}

pub struct ScreenCapturer {
    target: CaptureTarget,
    fps: u32,
    #[cfg(target_os = "macos")]
    mac_stream: Option<MacDisplayStream>,
}

impl ScreenCapturer {
    pub fn new(target: CaptureTarget, fps: u32) -> Result<Self> {
        #[cfg(target_os = "macos")]
        {
            let mac_stream = match target {
                CaptureTarget::Monitor(index) => Some(MacDisplayStream::start(index, fps)?),
                CaptureTarget::Window(_) => None,
            };
            Ok(Self {
                target,
                fps,
                mac_stream,
            })
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = fps;
            Ok(Self { target, fps })
        }
    }

    /// Capture one frame.
    ///
    /// Returns `(image, origin_x, origin_y, scale)` where origin is the capture
    /// region's top-left in **logical points** (same space as the bubble window)
    /// and `scale` is buffer-pixels / logical-points (1.0 on many Windows setups,
    /// ~2.0 on Retina Macs).
    pub fn capture_frame(&self) -> Result<(RgbaImage, i32, i32, f32)> {
        match self.target {
            CaptureTarget::Monitor(index) => {
                #[cfg(target_os = "macos")]
                {
                    let _ = index;
                    self.mac_stream
                        .as_ref()
                        .ok_or_else(|| anyhow!("ScreenCaptureKit stream missing"))?
                        .capture_frame()
                }
                #[cfg(not(target_os = "macos"))]
                {
                    let _ = self.fps;
                    let monitors = xcap::Monitor::all().context("listing monitors")?;
                    let m = monitors
                        .get(index)
                        .ok_or_else(|| anyhow!("display {index} not found"))?;
                    let x = m.x().context("reading monitor x")?;
                    let y = m.y().context("reading monitor y")?;
                    let logical_w = m.width().context("reading monitor width")?;
                    let img = m.capture_image().context("capturing monitor")?;
                    let scale = if logical_w > 0 {
                        img.width() as f32 / logical_w as f32
                    } else {
                        m.scale_factor().unwrap_or(1.0)
                    };
                    Ok((img, x, y, scale))
                }
            }
            CaptureTarget::Window(id) => {
                let windows = xcap::Window::all().context("listing windows")?;
                let w = windows
                    .into_iter()
                    .find(|w| w.id().ok() == Some(id))
                    .ok_or_else(|| anyhow!("window {id} not found"))?;
                let x = w.x().context("reading window x")?;
                let y = w.y().context("reading window y")?;
                let logical_w = w.width().context("reading window width")?;
                let img = w.capture_image().context("capturing window")?;
                let scale = if logical_w > 0 {
                    img.width() as f32 / logical_w as f32
                } else {
                    1.0
                };
                Ok((img, x, y, scale))
            }
        }
    }

    pub fn size_hint(&self) -> Result<(u32, u32)> {
        match self.target {
            CaptureTarget::Monitor(index) => {
                #[cfg(target_os = "macos")]
                if let Some(stream) = self.mac_stream.as_ref() {
                    // Prefer a real captured frame size (physical pixels).
                    if let Ok(guard) = stream.latest.lock() {
                        if let Some(img) = guard.as_ref() {
                            return Ok((img.width(), img.height()));
                        }
                    }
                }
                let monitors = xcap::Monitor::all()?;
                let m = monitors
                    .get(index)
                    .ok_or_else(|| anyhow!("display {index} not found"))?;
                let w = m.width().context("reading monitor width")?;
                let h = m.height().context("reading monitor height")?;
                // xcap width/height are logical points; capture buffers are pixels.
                let scale = m.scale_factor().unwrap_or(1.0).max(0.01);
                Ok((
                    ((w as f32) * scale).round() as u32,
                    ((h as f32) * scale).round() as u32,
                ))
            }
            CaptureTarget::Window(id) => {
                let windows = xcap::Window::all()?;
                let w = windows
                    .into_iter()
                    .find(|w| w.id().ok() == Some(id))
                    .ok_or_else(|| anyhow!("window {id} not found"))?;
                let lw = w.width().context("reading window width")?;
                let lh = w.height().context("reading window height")?;
                // Best-effort: match the monitor scale under the window.
                let scale = xcap::Monitor::from_point(w.x().unwrap_or(0), w.y().unwrap_or(0))
                    .ok()
                    .and_then(|m| m.scale_factor().ok())
                    .unwrap_or(1.0)
                    .max(0.01);
                Ok((
                    ((lw as f32) * scale).round() as u32,
                    ((lh as f32) * scale).round() as u32,
                ))
            }
        }
    }
}
