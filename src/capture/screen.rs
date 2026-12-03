use anyhow::{anyhow, Context, Result};
use image::RgbaImage;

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
            name: m.name().to_string(),
            width: m.width(),
            height: m.height(),
            x: m.x(),
            y: m.y(),
        });
    }
    Ok(out)
}

pub fn list_windows() -> Result<Vec<WindowInfo>> {
    let windows = xcap::Window::all().context("listing windows")?;
    let mut out = Vec::new();
    for w in windows {
        let title = w.title().to_string();
        if title.trim().is_empty() {
            continue;
        }
        let app_name = w.app_name().to_string();
        if title.contains("Zoomzoop") || app_name.to_lowercase().contains("zoomzoop") {
            continue;
        }
        let width = w.width();
        let height = w.height();
        if width < 64 || height < 64 {
            continue;
        }
        out.push(WindowInfo {
            id: w.id(),
            title,
            app_name,
            width,
            height,
            x: w.x(),
            y: w.y(),
        });
    }
    Ok(out)
}

pub enum CaptureTarget {
    Monitor(usize),
    Window(u32),
}

pub struct ScreenCapturer {
    target: CaptureTarget,
}

impl ScreenCapturer {
    pub fn new(target: CaptureTarget) -> Self {
        Self { target }
    }

    pub fn capture_frame(&self) -> Result<(RgbaImage, i32, i32)> {
        match self.target {
            CaptureTarget::Monitor(index) => {
                let monitors = xcap::Monitor::all().context("listing monitors")?;
                let m = monitors
                    .get(index)
                    .ok_or_else(|| anyhow!("display {index} not found"))?;
                let x = m.x();
                let y = m.y();
                let img = m.capture_image().context("capturing monitor")?;
                Ok((img, x, y))
            }
            CaptureTarget::Window(id) => {
                let windows = xcap::Window::all().context("listing windows")?;
                let w = windows
                    .into_iter()
                    .find(|w| w.id() == id)
                    .ok_or_else(|| anyhow!("window {id} not found"))?;
                let x = w.x();
                let y = w.y();
                let img = w.capture_image().context("capturing window")?;
                Ok((img, x, y))
            }
        }
    }

    pub fn size_hint(&self) -> Result<(u32, u32)> {
        match self.target {
            CaptureTarget::Monitor(index) => {
                let monitors = xcap::Monitor::all()?;
                let m = monitors
                    .get(index)
                    .ok_or_else(|| anyhow!("display {index} not found"))?;
                Ok((m.width(), m.height()))
            }
            CaptureTarget::Window(id) => {
                let windows = xcap::Window::all()?;
                let w = windows
                    .into_iter()
                    .find(|w| w.id() == id)
                    .ok_or_else(|| anyhow!("window {id} not found"))?;
                Ok((w.width(), w.height()))
            }
        }
    }
}
