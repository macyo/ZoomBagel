use anyhow::{anyhow, Context, Result};
use image::{Rgba, RgbaImage};
use nokhwa::pixel_format::RgbFormat;
use nokhwa::utils::{CameraIndex, RequestedFormat, RequestedFormatType};
use nokhwa::Camera;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

pub type SharedCameraFrame = Arc<Mutex<Option<RgbaImage>>>;

#[derive(Debug, Clone)]
pub struct CameraDeviceInfo {
    pub index: u32,
    pub name: String,
}

pub struct CameraHandle {
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
    #[allow(dead_code)]
    pub frame: SharedCameraFrame,
    pub index: u32,
}

impl CameraHandle {
    /// Open `device_index`. If `frame` is provided, frames are written there
    /// (so switching cameras keeps the same shared buffer for UI + recording).
    pub fn start(device_index: u32, frame: Option<SharedCameraFrame>) -> Result<Self> {
        let frame = frame.unwrap_or_else(|| Arc::new(Mutex::new(None)));
        let stop = Arc::new(AtomicBool::new(false));
        let frame_clone = Arc::clone(&frame);
        let stop_clone = Arc::clone(&stop);

        let join = thread::Builder::new()
            .name("zoombagel-camera".into())
            .spawn(move || {
                if let Err(err) = camera_loop(device_index, frame_clone, stop_clone) {
                    eprintln!("[zoombagel] camera error: {err:#}");
                }
            })
            .context("spawning camera thread")?;

        Ok(Self {
            stop,
            join: Some(join),
            frame,
            index: device_index,
        })
    }

    pub fn finished(&self) -> bool {
        self.join.as_ref().is_none_or(JoinHandle::is_finished)
    }

    pub fn stop(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

impl Drop for CameraHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

fn camera_loop(device_index: u32, frame: SharedCameraFrame, stop: Arc<AtomicBool>) -> Result<()> {
    let index = CameraIndex::Index(device_index);
    let requested =
        RequestedFormat::new::<RgbFormat>(RequestedFormatType::AbsoluteHighestFrameRate);
    let mut camera = Camera::new(index, requested).context("opening camera")?;
    camera.open_stream().context("starting camera stream")?;

    let mut failures = 0;
    while !stop.load(Ordering::SeqCst) {
        let result = camera
            .frame()
            .and_then(|buffer| buffer.decode_image::<RgbFormat>());
        match result {
            Ok(rgb) => {
                failures = 0;
                let rgba = rgb_to_rgba(&rgb);
                if let Ok(mut guard) = frame.lock() {
                    *guard = Some(rgba);
                }
            }
            Err(err) => {
                failures += 1;
                if failures >= 5 {
                    if let Ok(mut guard) = frame.lock() {
                        *guard = None;
                    }
                    return Err(err).context("reading webcam");
                }
                thread::sleep(Duration::from_millis(100));
            }
        }
    }

    let _ = camera.stop_stream();
    Ok(())
}

fn rgb_to_rgba(rgb: &image::ImageBuffer<image::Rgb<u8>, Vec<u8>>) -> RgbaImage {
    let (w, h) = rgb.dimensions();
    let mut out = RgbaImage::new(w, h);
    for (x, y, pixel) in rgb.enumerate_pixels() {
        out.put_pixel(x, y, Rgba([pixel[0], pixel[1], pixel[2], 255]));
    }
    out
}

pub fn list_cameras() -> Result<Vec<CameraDeviceInfo>> {
    use nokhwa::query;
    use nokhwa::utils::ApiBackend;
    let cams = query(ApiBackend::Auto).context("querying cameras")?;
    if cams.is_empty() {
        return Err(anyhow!("no cameras found"));
    }
    let mut out = Vec::with_capacity(cams.len());
    for c in cams {
        let index = match c.index() {
            CameraIndex::Index(i) => *i,
            CameraIndex::String(s) => {
                // Fall back to parsing numeric string indexes when present.
                s.parse::<u32>().unwrap_or(out.len() as u32)
            }
        };
        out.push(CameraDeviceInfo {
            index,
            name: c.human_name(),
        });
    }
    Ok(out)
}
