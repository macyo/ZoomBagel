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
    // Window IDs are only meaningful for this session.
    #[serde(skip)]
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
        Ok(self.save_folder.join(format!("zipbagel-{stamp}.mp4")))
    }
}

// Never wipe a shared scratch folder. Failed takes can be recovered after restart.
pub fn recording_tmp_dir(save_folder: &Path) -> PathBuf {
    save_folder.join(".zipbagel-tmp")
}

pub fn instance_lock() -> Result<Option<fs::File>> {
    let dir = dirs_config();
    fs::create_dir_all(&dir)?;
    acquire_lock(&dir.join("instance.lock"))
}

fn acquire_lock(path: &Path) -> Result<Option<fs::File>> {
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(err)) => Err(err.into()),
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
        return PathBuf::from(base).join("ZipBagel");
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".config").join("zipbagel");
    }
    PathBuf::from(".").join("zipbagel-config")
}

pub fn default_save_folder() -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join("Movies").join("ZipBagel");
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        if let Some(profile) = std::env::var_os("USERPROFILE") {
            return PathBuf::from(profile).join("Videos").join("ZipBagel");
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join("Videos").join("ZipBagel");
        }
    }
    PathBuf::from(".").join("ZipBagelRecordings")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zipbagel_uses_fresh_recording_and_settings_paths() {
        let folder = std::env::temp_dir();
        let settings = Settings {
            save_folder: folder.clone(),
            ..Default::default()
        };
        let path = settings.next_output_path().unwrap();
        assert!(path
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("zipbagel-"));
        assert_eq!(path.extension().unwrap(), "mp4");
        assert_eq!(recording_tmp_dir(&folder), folder.join(".zipbagel-tmp"));
        for dir in [dirs_config(), default_save_folder()] {
            let leaf = dir.file_name().unwrap().to_string_lossy().to_lowercase();
            assert!(leaf.starts_with("zipbagel"));
        }
    }

    #[test]
    fn window_id_is_session_only() {
        let settings = Settings {
            selected_window: Some(123),
            ..Default::default()
        };
        let mut json = serde_json::to_value(settings).unwrap();
        assert!(json.get("selected_window").is_none());
        json["selected_window"] = 456.into();
        assert_eq!(
            serde_json::from_value::<Settings>(json)
                .unwrap()
                .selected_window,
            None
        );
    }

    #[test]
    fn instance_lock_releases_on_close() {
        let path = std::env::temp_dir().join(format!("zb-lock-{}", std::process::id()));
        let lock = acquire_lock(&path).unwrap().unwrap();
        assert!(acquire_lock(&path).unwrap().is_none());
        drop(lock);
        assert!(acquire_lock(&path).unwrap().is_some());
        fs::remove_file(path).unwrap();
    }
}
