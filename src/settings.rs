use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Quality {
    Low,
    #[default]
    Medium,
    High,
}

impl Quality {
    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
        }
    }

    pub fn video_bitrate_k(self) -> u32 {
        match self {
            Self::Low => 2500,
            Self::Medium => 6000,
            Self::High => 12000,
        }
    }

    pub fn audio_bitrate_k(self) -> u32 {
        match self {
            Self::Low => 96,
            Self::Medium => 160,
            Self::High => 192,
        }
    }

    /// Target max height for downscale (0 = keep native).
    pub fn max_height(self) -> u32 {
        match self {
            Self::Low => 720,
            Self::Medium => 1080,
            Self::High => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CaptureMode {
    #[default]
    FullScreen,
    Window,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RingSettings {
    pub diameter: f32,
    pub thickness: f32,
    pub color: [u8; 3],
}

impl Default for RingSettings {
    fn default() -> Self {
        Self {
            diameter: 300.0,
            thickness: 6.0,
            color: [140, 90, 220],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub quality: Quality,
    pub capture_mode: CaptureMode,
    pub save_folder: PathBuf,
    pub ring: RingSettings,
    pub mirror_webcam: bool,
    /// Flip webcam upside-down (common on older USB cams).
    #[serde(default = "default_flip_vertical")]
    pub flip_vertical: bool,
    pub show_bubble: bool,
    pub selected_display: usize,
    pub selected_window: Option<u32>,
    /// Preferred microphone name (`None` = system default).
    #[serde(default)]
    pub selected_mic: Option<String>,
    /// Preferred webcam device index (`None` = first available).
    #[serde(default)]
    pub selected_camera: Option<u32>,
    /// Bubble position on the virtual desktop (top-left of bubble window).
    pub bubble_pos: [f32; 2],
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            quality: Quality::Medium,
            capture_mode: CaptureMode::FullScreen,
            save_folder: default_save_folder(),
            ring: RingSettings::default(),
            mirror_webcam: true,
            flip_vertical: true,
            show_bubble: true,
            selected_display: 0,
            selected_window: None,
            selected_mic: None,
            selected_camera: None,
            bubble_pos: [80.0, 80.0],
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        let path = settings_path();
        match load_from(&path) {
            Ok(s) => s,
            Err(_) => {
                let s = Self::default();
                let _ = s.save();
                s
            }
        }
    }

    pub fn save(&self) -> Result<()> {
        let path = settings_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        fs::write(&path, json).with_context(|| format!("writing {}", path.display()))?;
        Ok(())
    }

    pub fn ensure_save_folder(&self) -> Result<()> {
        fs::create_dir_all(&self.save_folder)
            .with_context(|| format!("creating {}", self.save_folder.display()))?;
        Ok(())
    }

    pub fn next_output_path(&self) -> Result<PathBuf> {
        self.ensure_save_folder()?;
        let stamp = chrono::Local::now().format("%Y-%m-%d-%H%M%S");
        Ok(self.save_folder.join(format!("zoombagel-{stamp}.mp4")))
    }

    /// Scratch directory for intermediate encode files (next to the save folder).
    pub fn recording_tmp_dir(&self) -> PathBuf {
        recording_tmp_dir(&self.save_folder)
    }

    /// Delete leftover recording scratch files/folder. Safe if missing.
    pub fn cleanup_recording_tmp(&self) {
        cleanup_recording_tmp(&self.save_folder);
    }
}

pub fn recording_tmp_dir(save_folder: &Path) -> PathBuf {
    save_folder.join(".zoombagel-tmp")
}

pub fn cleanup_recording_tmp(save_folder: &Path) {
    let dir = recording_tmp_dir(save_folder);
    if dir.is_dir() {
        let _ = fs::remove_dir_all(&dir);
    }
}

fn default_flip_vertical() -> bool {
    true
}

fn load_from(path: &Path) -> Result<Settings> {
    let data = fs::read_to_string(path)?;
    Ok(serde_json::from_str(&data)?)
}

pub fn settings_path() -> PathBuf {
    dirs_config().join("settings.json")
}

fn dirs_config() -> PathBuf {
    if let Some(base) = std::env::var_os("APPDATA") {
        return PathBuf::from(base).join("ZoomBagel");
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".config").join("zoombagel");
    }
    PathBuf::from(".").join("zoombagel-config")
}

pub fn default_save_folder() -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join("Movies").join("ZoomBagel");
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        if let Some(profile) = std::env::var_os("USERPROFILE") {
            return PathBuf::from(profile).join("Videos").join("ZoomBagel");
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join("Videos").join("ZoomBagel");
        }
    }
    PathBuf::from(".").join("ZoomBagelRecordings")
}
