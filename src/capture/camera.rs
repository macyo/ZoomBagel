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

pub struct CameraHandle {
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
    pub frame: SharedCameraFrame,
}

impl CameraHandle {
    pub fn start(device_index: u32) -> Result<Self> {
        let frame: SharedCameraFrame = Arc::new(Mutex::new(None));
        let stop = Arc::new(AtomicBool::new(false));
        let frame_clone = Arc::clone(&frame);
        let stop_clone = Arc::clone(&stop);

        let join = thread::Builder::new()
            .name("zoomzoop-camera".into())
            .spawn(move || {
                if let Err(err) = camera_loop(device_index, frame_clone, stop_clone) {
                    eprintln!("[zoomzoop] camera error: {err:#}");
                }
            })
            .context("spawning camera thread")?;

        Ok(Self {
            stop,
            join: Some(join),
            frame,
        })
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

fn camera_loop(
    device_index: u32,
    frame: SharedCameraFrame,
    stop: Arc<AtomicBool>,
) -> Result<()> {
    let index = CameraIndex::Index(device_index);
    let requested =
        RequestedFormat::new::<RgbFormat>(RequestedFormatType::AbsoluteHighestFrameRate);
    let mut camera = Camera::new(index, requested).context("opening camera")?;
    camera.open_stream().context("starting camera stream")?;

    while !stop.load(Ordering::SeqCst) {
        match camera.frame() {
            Ok(buffer) => match buffer.decode_image::<RgbFormat>() {
                Ok(rgb) => {
                    let rgba = rgb_to_rgba(&rgb);
                    if let Ok(mut guard) = frame.lock() {
                        *guard = Some(rgba);
                    }
                }
                Err(err) => eprintln!("[zoomzoop] decode frame: {err}"),
            },
            Err(err) => {
                eprintln!("[zoomzoop] camera frame: {err}");
                thread::sleep(Duration::from_millis(50));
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

pub fn list_cameras() -> Result<Vec<String>> {
    use nokhwa::query;
    use nokhwa::utils::ApiBackend;
    let cams = query(ApiBackend::Auto).context("querying cameras")?;
    if cams.is_empty() {
        return Err(anyhow!("no cameras found"));
    }
    Ok(cams
        .into_iter()
        .map(|c| format!("{} ({})", c.human_name(), c.index()))
        .collect())
}
