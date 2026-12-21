use crate::bubble::{
    apply_opaque_settings_window_chrome, exclude_app_windows_from_capture,
    set_settings_window_session_hidden, show_bubble_viewport, surface_own_windows_for_exclusion,
    BubbleHudState,
};
use crate::capture::audio::{
    default_input_device_name, empty_audio_levels, list_input_devices, AudioDeviceInfo, MicMeter,
    SharedAudioLevels,
};
use crate::capture::camera::{list_cameras, CameraDeviceInfo, CameraHandle, SharedCameraFrame};
use crate::capture::screen::{list_displays, list_windows, CaptureTarget, DisplayInfo, WindowInfo};
use crate::record::ffmpeg::{ffmpeg_path, missing_ffmpeg_message};
use crate::record::pipeline::{RecordConfig, RecordState, Recorder, SharedBubblePos};
use crate::settings::{CaptureMode, Quality, Settings};
use eframe::egui::{self, Color32, RichText};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const COUNTDOWN_SECS: u64 = 5;

pub struct ZipBagelApp {
    settings: Settings,
    /// Last persisted snapshot — used to auto-save when anything changes.
    settings_saved: Settings,
    displays: Vec<DisplayInfo>,
    windows: Vec<WindowInfo>,
    cameras: Vec<CameraDeviceInfo>,
    mics: Vec<AudioDeviceInfo>,
    camera: Option<CameraHandle>,
    camera_frames: SharedCameraFrame,
    bubble_pos_live: SharedBubblePos,
    bubble_dragging: bool,
    mic_meter: Option<MicMeter>,
    audio_levels: SharedAudioLevels,
    recorder: Option<Recorder>,
    #[cfg(target_os = "macos")]
    screen_permission: crate::capture::macos_capture::ScreenPermission,
    mic_deadline: Option<Instant>,
    countdown_ends_at: Option<Instant>,
    pending_restart: bool,
    retry_camera: Instant,
    retry_meter: Instant,
    /// Settings window hidden during countdown/recording so it can't ghost into captures.
    settings_window_hidden: bool,
    status: String,
    last_output: Option<String>,
    ffmpeg_ok: bool,
    error: Option<String>,
}

impl ZipBagelApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let settings = Settings::load();
        let _ = settings.ensure_save_folder();

        let camera_frames: SharedCameraFrame = Arc::new(std::sync::Mutex::new(None));
        let cameras = list_cameras().unwrap_or_default();
        let displays = list_displays().unwrap_or_default();
        let windows = list_windows().unwrap_or_default();
        let mics = list_input_devices().unwrap_or_default();
        let ffmpeg_ok = ffmpeg_path().is_some();

        let mut status = String::from("Ready");
        let recovery = crate::settings::recording_tmp_dir(&settings.save_folder);
        let mut error = recovery
            .read_dir()
            .ok()
            .and_then(|mut entries| entries.next())
            .map(|_| {
                format!(
                    "Previous recording files may be recoverable in {}",
                    recovery.display()
                )
            });
        if !ffmpeg_ok {
            error = Some(missing_ffmpeg_message().into());
            status = "Incomplete installation".into();
        }

        let bubble_pos_live = Arc::new(Mutex::new(settings.bubble_pos));
        let mic_meter = MicMeter::start(settings.selected_mic.as_deref()).ok();
        let audio_levels = mic_meter
            .as_ref()
            .map(|m| Arc::clone(&m.levels))
            .unwrap_or_else(empty_audio_levels);

        Self {
            settings_saved: settings.clone(),
            settings,
            displays,
            windows,
            cameras,
            mics,
            camera: None,
            camera_frames,
            bubble_pos_live,
            bubble_dragging: false,
            mic_meter,
            audio_levels,
            recorder: None,
            #[cfg(target_os = "macos")]
            screen_permission: Default::default(),
            mic_deadline: None,
            countdown_ends_at: None,
            pending_restart: false,
            retry_camera: Instant::now(),
            retry_meter: Instant::now(),
            settings_window_hidden: false,
            status,
            last_output: None,
            ffmpeg_ok,
            error,
        }
    }

    fn autosave_settings_if_changed(&mut self) {
        // Skip while dragging the bubble  position updates every frame.
        if self.bubble_dragging {
            return;
        }
        if self.settings == self.settings_saved {
            return;
        }
        match self.settings.save() {
            Ok(()) => {
                self.settings_saved = self.settings.clone();
            }
            Err(err) => {
                self.error = Some(format!("Could not auto-save settings: {err:#}"));
            }
        }
    }

    fn refresh_sources(&mut self) {
        self.displays = list_displays().unwrap_or_default();
        self.windows = list_windows().unwrap_or_default();
        if !self
            .windows
            .iter()
            .any(|w| Some(w.id) == self.settings.selected_window)
        {
            self.settings.selected_window = None;
        }
        self.retry_meter = Instant::now();
        self.retry_camera = Instant::now();
        self.cameras = list_cameras().unwrap_or_default();
        self.mics = list_input_devices().unwrap_or_default();
    }

    fn ensure_mic_meter(&mut self) {
        if self.recorder.is_some() {
            return;
        }
        let wanted = self.settings.selected_mic.clone();
        let needs_restart = match &self.mic_meter {
            Some(m) => {
                m.device_key != wanted || m.failed.load(std::sync::atomic::Ordering::Relaxed)
            }
            None => true,
        };
        if !needs_restart {
            return;
        }
        self.mic_meter = None;
        if Instant::now() < self.retry_meter {
            return;
        }
        self.retry_meter = Instant::now() + Duration::from_secs(3);
        match MicMeter::start(wanted.as_deref()) {
            Ok(meter) => {
                self.audio_levels = Arc::clone(&meter.levels);
                self.mic_meter = Some(meter);
            }
            Err(err) => {
                eprintln!("[zipbagel] mic meter unavailable: {err:#}");
                self.audio_levels = empty_audio_levels();
            }
        }
    }

    fn wanted_camera_index(&self) -> u32 {
        self.settings
            .selected_camera
            .or_else(|| self.cameras.first().map(|c| c.index))
            .unwrap_or(0)
    }

    fn ensure_camera(&mut self) {
        if !self.settings.show_bubble {
            if let Some(cam) = self.camera.take() {
                cam.stop();
                *self.camera_frames.lock().unwrap() = None;
            }
            self.retry_camera = Instant::now();
            return;
        }
        let wanted = self.wanted_camera_index();
        if self.camera.as_ref().is_some_and(CameraHandle::finished) {
            self.camera = None;
            *self.camera_frames.lock().unwrap() = None;
            self.retry_camera = Instant::now() + Duration::from_secs(3);
        }
        if self.camera.is_none() && Instant::now() < self.retry_camera {
            return;
        }
        let needs_restart = match &self.camera {
            Some(cam) => cam.index != wanted,
            None => true,
        };
        if !needs_restart {
            return;
        }
        if let Some(old) = self.camera.take() {
            old.stop();
        }
        if let Ok(mut guard) = self.camera_frames.lock() {
            *guard = None;
        }
        match CameraHandle::start(wanted, Some(Arc::clone(&self.camera_frames))) {
            Ok(handle) => {
                self.camera = Some(handle);
                if self.status.starts_with("Camera unavailable") {
                    self.status = "Ready".into();
                }
            }
            Err(err) => {
                eprintln!("[zipbagel] camera start failed: {err:#}");
                self.camera = None;
                self.retry_camera = Instant::now() + Duration::from_secs(3);
            }
        }
    }

    fn camera_label(&self) -> String {
        let wanted = self.wanted_camera_index();
        self.cameras
            .iter()
            .find(|c| c.index == wanted)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| format!("Camera {wanted}"))
    }

    fn is_recording(&self) -> bool {
        matches!(
            self.recorder.as_ref().map(|r| r.snapshot_state()),
            Some(RecordState::Recording | RecordState::Finalizing)
        )
    }

    fn is_preparing(&self) -> bool {
        self.mic_deadline.is_some() || self.countdown_ends_at.is_some()
    }

    fn countdown_secs_remaining(&self) -> Option<u32> {
        let ends_at = self.countdown_ends_at?;
        let remaining = ends_at.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            None
        } else {
            Some(remaining.as_secs_f32().ceil() as u32)
        }
    }

    fn begin_countdown(&mut self) {
        if !self.ffmpeg_ok {
            self.error = Some(missing_ffmpeg_message().into());
            return;
        }
        if self.is_recording() || self.is_preparing() {
            return;
        }
        #[cfg(target_os = "macos")]
        if let Err(err) = self.screen_permission.before_countdown() {
            self.status = "Screen recording permission required".into();
            self.error = Some(format!("{err:#}"));
            return;
        }
        if self.settings.capture_mode == CaptureMode::Window {
            self.refresh_sources();
            if self.settings.selected_window.is_none() {
                self.error = Some("Pick an open window to record.".into());
                return;
            }
        }
        self.error = None;
        #[cfg(target_os = "macos")]
        {
            // A restart has just released the recorder's stream. Reopen the
            // preview now instead of waiting for the usual retry interval.
            self.retry_meter = Instant::now();
            self.ensure_mic_meter();
            if let Some(meter) = &self.mic_meter {
                meter
                    .received
                    .store(false, std::sync::atomic::Ordering::Relaxed);
            }
            self.status = "Checking microphone…".into();
            self.mic_deadline = Some(Instant::now() + Duration::from_secs(3));
        }
        #[cfg(not(target_os = "macos"))]
        self.start_timer();
    }

    fn start_timer(&mut self) {
        self.status = format!("Starting in {COUNTDOWN_SECS}...");
        self.countdown_ends_at = Some(Instant::now() + Duration::from_secs(COUNTDOWN_SECS));
    }

    fn start_recording_now(&mut self) {
        if !self.ffmpeg_ok {
            self.error = Some(missing_ffmpeg_message().into());
            return;
        }
        if self.is_recording() {
            return;
        }

        let output = match self.settings.next_output_path() {
            Ok(p) => p,
            Err(err) => {
                self.error = Some(format!("Save folder error: {err:#}"));
                return;
            }
        };

        let target = match self.settings.capture_mode {
            CaptureMode::FullScreen => CaptureTarget::Monitor(self.settings.selected_display),
            CaptureMode::Window => {
                let Some(id) = self.settings.selected_window else {
                    self.error = Some("Pick a window to record.".into());
                    return;
                };
                CaptureTarget::Window(id)
            }
        };

        if let Ok(mut pos) = self.bubble_pos_live.lock() {
            *pos = self.settings.bubble_pos;
        }

        // Main-thread only: let ScreenCaptureKit see our windows so it can
        // exclude them. The record thread must not touch NSWindow.
        if cfg!(target_os = "macos") && self.settings.show_bubble {
            surface_own_windows_for_exclusion();
            self.settings_window_hidden = true;
            std::thread::sleep(Duration::from_millis(50));
        }

        // Use the recording stream itself for the meter during a take.
        self.mic_meter = None;
        self.audio_levels = empty_audio_levels();
        let config = RecordConfig {
            audio_levels: Arc::clone(&self.audio_levels),
            target,
            output: output.clone(),
            fps: 30,
            settings: self.settings.clone(),
            camera_frames: Arc::clone(&self.camera_frames),
            bubble_pos: Arc::clone(&self.bubble_pos_live),
        };

        match Recorder::start(config) {
            Ok(rec) => {
                self.recorder = Some(rec);
                self.status = format!("Recording - {}", output.display());
                self.error = None;
                self.last_output = None;
                let _ = self.settings.save();
            }
            Err(err) => {
                self.status = "Recording failed".into();
                self.error = Some(format!("Failed to start recording: {err:#}"));
            }
        }
    }

    fn stop_recording(&mut self) {
        if self
            .recorder
            .as_ref()
            .is_some_and(|r| !matches!(r.snapshot_state(), RecordState::Recording))
        {
            return;
        }
        self.pending_restart = false;
        if let Some(rec) = &self.recorder {
            rec.request_stop();
            self.status = "Saving...".into();
        }
    }

    fn restart_recording(&mut self) {
        if self
            .recorder
            .as_ref()
            .is_some_and(|r| !matches!(r.snapshot_state(), RecordState::Recording))
        {
            return;
        }
        if let Some(rec) = &self.recorder {
            self.pending_restart = true;
            rec.request_discard();
            self.status = "Restarting".into();
            return;
        }
        self.pending_restart = false;
        self.begin_countdown();
    }

    fn poll_recorder(&mut self) {
        let Some(rec) = &self.recorder else {
            return;
        };
        match rec.snapshot_state() {
            RecordState::Done(path, warning) => {
                self.error = warning;
                self.status = format!("Saved {}", path.display());
                self.last_output = Some(path.display().to_string());
                self.recorder = None;
                self.pending_restart = false;
            }
            RecordState::Cancelled => {
                self.recorder = None;
                if self.pending_restart {
                    self.pending_restart = false;
                    self.begin_countdown();
                } else {
                    self.status = "Recording discarded".into();
                }
            }
            RecordState::Error(err) => {
                self.error = Some(err.clone());
                self.status = "Recording failed".into();
                self.recorder = None;
                self.pending_restart = false;
            }
            RecordState::Finalizing => {
                if !self.pending_restart {
                    self.status = "Saving...".into();
                }
            }
            RecordState::Recording => {}
        }
    }

    fn cancel_countdown(&mut self) {
        self.mic_deadline = None;
        self.countdown_ends_at = None;
        self.pending_restart = false;
        self.status = "Ready".into();
    }

    fn cancel_countdown_ui(&mut self, _ctx: &egui::Context) {
        self.cancel_countdown();
    }

    fn poll_countdown(&mut self, ctx: &egui::Context) {
        #[cfg(target_os = "macos")]
        if let Some(deadline) = self.mic_deadline {
            use std::sync::atomic::Ordering::Relaxed;
            let fresh = self.mic_meter.as_ref().and_then(|m| {
                (m.device_key == self.settings.selected_mic && !m.failed.load(Relaxed))
                    .then(|| m.received.load(Relaxed))
            });
            match mic_check(
                crate::capture::audio::mic_authorized(),
                fresh,
                Instant::now() >= deadline,
            ) {
                Ok(false) => return,
                Ok(true) => self.start_timer(),
                Err(message) => {
                    self.status = "Recording did not start".into();
                    self.error = Some(message.into());
                    self.mic_meter = None;
                }
            }
            self.mic_deadline = None;
            return;
        }
        let Some(ends_at) = self.countdown_ends_at else {
            return;
        };

        let remaining = ends_at.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            self.countdown_ends_at = None;
            self.status = "Ready".into();
            self.start_recording_now();
            return;
        }

        let secs = remaining.as_secs_f32().ceil() as u32;
        self.status = format!("Starting in {secs}...");
        ctx.request_repaint();
    }

    fn mic_label(&self) -> String {
        match &self.settings.selected_mic {
            Some(name) => name.clone(),
            None => default_input_device_name()
                .map(|n| format!("System default ({n})"))
                .unwrap_or_else(|| "System default".into()),
        }
    }
}

impl eframe::App for ZipBagelApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if cfg!(target_os = "macos") {
            // Shared across viewports on Mac so the bubble corners stay clear.
            egui::Rgba::TRANSPARENT.to_array()
        } else {
            // Opaque root on Windows — avoids DWM transparent-window cascades.
            [0.10, 0.10, 0.11, 1.0]
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_recorder();
        self.poll_countdown(ctx);
        self.ensure_mic_meter();
        self.ensure_camera();

        let session_active = self.is_recording() || self.countdown_ends_at.is_some();
        // Keep ZipBagel UI windows out of captures (legacy CG + DXGI paths).
        if session_active {
            exclude_app_windows_from_capture();
            // macOS can re-show the root between frames. Keep it hidden only
            // when the bubble provides the recording controls.
            #[cfg(target_os = "macos")]
            if self.settings.show_bubble {
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                set_settings_window_session_hidden(true);
                self.settings_window_hidden = true;
            }
        } else if self.settings_window_hidden {
            self.settings_window_hidden = false;
            set_settings_window_session_hidden(false);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            apply_opaque_settings_window_chrome();
        } else {
            apply_opaque_settings_window_chrome();
        }

        // Keep the HUD/waveform alive; slow down a bit while dragging the bubble.
        let repaint_ms = if self.bubble_dragging { 50 } else { 33 };
        ctx.request_repaint_after(Duration::from_secs(1));
        if self.settings.show_bubble
            || self.camera.is_some()
            || self.is_recording()
            || self.is_preparing()
        {
            ctx.request_repaint_after(Duration::from_millis(repaint_ms));
        }

        let finishing = self
            .recorder
            .as_ref()
            .filter(|r| matches!(r.snapshot_state(), RecordState::Finalizing))
            .map(|_| {
                if self.pending_restart {
                    "Restarting..."
                } else {
                    "Saving..."
                }
            });
        let hud = BubbleHudState {
            finishing,
            recording: self.is_recording(),
            counting_down: self.is_preparing(),
            countdown_secs: self.countdown_secs_remaining(),
            elapsed: self
                .recorder
                .as_ref()
                .map(|r| r.started_at().elapsed())
                .unwrap_or_default(),
        };

        let bubble_visible = self.settings.show_bubble;
        let actions = show_bubble_viewport(
            ctx,
            &self.camera_frames,
            &self.settings.ring,
            self.settings.mirror_webcam,
            self.settings.flip_vertical,
            &mut self.settings.bubble_pos,
            bubble_visible,
            &mut self.bubble_dragging,
            hud,
            &self.audio_levels,
        );
        if actions.record {
            self.begin_countdown();
        }
        if actions.stop || actions.restart {
            ctx.request_repaint();
        }
        if actions.stop {
            if self.is_preparing() {
                self.cancel_countdown_ui(ctx);
            } else {
                self.stop_recording();
            }
        }
        if actions.restart {
            self.restart_recording();
        }

        // Avoid lock chatter with the record thread unless the bubble is moving
        // or a take is in progress.
        if self.is_recording() || self.bubble_dragging {
            if let Ok(mut pos) = self.bubble_pos_live.lock() {
                *pos = self.settings.bubble_pos;
            }
        }

        // Re-check after bubble/HUD actions  countdown may have just started.
        let session_active = self.is_recording() || self.countdown_ends_at.is_some();
        // macOS: skip painting settings while hidden so the transparent GL root
        // doesn't reappear as a capture ghost.
        // Windows: keep painting normally (root stays visible + excluded).
        if session_active && self.settings.show_bubble && cfg!(target_os = "macos") {
            if !self.settings_window_hidden {
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                set_settings_window_session_hidden(true);
                self.settings_window_hidden = true;
            }
            exclude_app_windows_from_capture();
            self.autosave_settings_if_changed();
            return;
        }
        if session_active {
            exclude_app_windows_from_capture();
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(8.0);
            ui.heading(
                RichText::new("ZipBagel")
                    .size(32.0)
                    .color(Color32::from_rgb(140, 90, 220)),
            );
            ui.label(
                RichText::new("Screen + circular webcam recorder")
                    .color(Color32::from_rgb(140, 140, 140)),
            );
            ui.add_space(12.0);

            if let Some(err) = &self.error {
                ui.colored_label(Color32::from_rgb(220, 80, 80), err);
                ui.add_space(8.0);
            }

            ui.horizontal(|ui| {
                let busy = self.is_recording() || self.is_preparing();
                if !busy {
                    if ui
                        .add_sized(
                            [120.0, 36.0],
                            egui::Button::new(RichText::new("Record").strong()),
                        )
                        .clicked()
                    {
                        self.begin_countdown();
                    }
                } else if self.is_preparing() {
                    if ui
                        .add_sized(
                            [120.0, 36.0],
                            egui::Button::new(RichText::new("Cancel").strong()),
                        )
                        .clicked()
                    {
                        self.cancel_countdown_ui(ctx);
                    }
                } else if finishing.is_some() {
                    ui.spinner();
                } else {
                    if ui
                        .add_sized(
                            [120.0, 36.0],
                            egui::Button::new(RichText::new("Stop").strong())
                                .fill(Color32::from_rgb(180, 50, 50)),
                        )
                        .clicked()
                    {
                        self.stop_recording();
                        ctx.request_repaint();
                    }
                    if ui
                        .add_sized([120.0, 36.0], egui::Button::new("Restart"))
                        .clicked()
                    {
                        self.restart_recording();
                        ctx.request_repaint();
                    }
                }

                ui.label(&self.status);
            });

            if let Some(path) = &self.last_output {
                ui.label(RichText::new(format!("Last file: {path}")).small());
            }

            ui.add_space(16.0);
            ui.separator();
            ui.add_space(8.0);

            egui::ScrollArea::vertical().show(ui, |ui| {
                if self.is_recording() || self.is_preparing() {
                    ui.disable();
                }
                ui.heading("Capture");
                ui.horizontal(|ui| {
                    ui.selectable_value(
                        &mut self.settings.capture_mode,
                        CaptureMode::FullScreen,
                        "Full screen",
                    );
                    ui.selectable_value(
                        &mut self.settings.capture_mode,
                        CaptureMode::Window,
                        "Window",
                    );
                    if ui.button("Refresh sources").clicked() {
                        self.refresh_sources();
                    }
                });

                match self.settings.capture_mode {
                    CaptureMode::FullScreen => {
                        if self.displays.is_empty() {
                            ui.label("No displays found.");
                        } else {
                            egui::ComboBox::from_label("Display")
                                .selected_text(
                                    self.displays
                                        .get(self.settings.selected_display)
                                        .map(|d| d.name.as_str())
                                        .unwrap_or("Display"),
                                )
                                .show_ui(ui, |ui| {
                                    for d in &self.displays {
                                        ui.selectable_value(
                                            &mut self.settings.selected_display,
                                            d.index,
                                            format!("{} ({}\u{00d7}{})", d.name, d.width, d.height),
                                        );
                                    }
                                });
                        }
                    }
                    CaptureMode::Window => {
                        if self.windows.is_empty() {
                            ui.label("No windows found. Click Refresh sources.");
                        } else {
                            let selected_label = self
                                .windows
                                .iter()
                                .find(|w| Some(w.id) == self.settings.selected_window)
                                .map(|w| truncate(&w.title, 48))
                                .unwrap_or_else(|| "Select a window".into());
                            egui::ComboBox::from_label("Window")
                                .selected_text(selected_label)
                                .show_ui(ui, |ui| {
                                    for w in &self.windows {
                                        let label =
                                            format!("{}  {}", truncate(&w.title, 40), w.app_name);
                                        ui.selectable_value(
                                            &mut self.settings.selected_window,
                                            Some(w.id),
                                            label,
                                        );
                                    }
                                });
                        }
                    }
                }

                ui.add_space(12.0);
                ui.heading("Audio");
                let mic_label = self.mic_label();
                egui::ComboBox::from_label("Microphone")
                    .selected_text(mic_label)
                    .show_ui(ui, |ui| {
                        let is_default = self.settings.selected_mic.is_none();
                        if ui.selectable_label(is_default, "System default").clicked() {
                            self.settings.selected_mic = None;
                        }
                        for mic in &self.mics {
                            let selected =
                                self.settings.selected_mic.as_deref() == Some(mic.name.as_str());
                            if ui.selectable_label(selected, &mic.name).clicked() {
                                self.settings.selected_mic = Some(mic.name.clone());
                            }
                        }
                    });
                if self.mic_meter.is_none() && self.recorder.is_none() {
                    ui.colored_label(
                        Color32::from_rgb(220, 140, 60),
                        "Mic meter unavailable. Check microphone permission.",
                    );
                }

                ui.add_space(12.0);
                ui.heading("Output");
                egui::ComboBox::from_label("Quality")
                    .selected_text(self.settings.quality.label())
                    .show_ui(ui, |ui| {
                        for q in [Quality::Low, Quality::Medium, Quality::High] {
                            ui.selectable_value(&mut self.settings.quality, q, q.label());
                        }
                    });

                ui.horizontal(|ui| {
                    ui.label("Save folder:");
                    ui.monospace(self.settings.save_folder.display().to_string());
                    if ui.button("Browse").clicked() {
                        if let Some(folder) = rfd::FileDialog::new()
                            .set_directory(&self.settings.save_folder)
                            .pick_folder()
                        {
                            self.settings.save_folder = folder;
                            let _ = self.settings.ensure_save_folder();
                        }
                    }
                });

                ui.add_space(12.0);
                ui.heading("Webcam bubble");
                let cam_label = self.camera_label();
                let cam_choices: Vec<(u32, String)> = self
                    .cameras
                    .iter()
                    .map(|c| (c.index, c.name.clone()))
                    .collect();
                let current_cam = self.wanted_camera_index();
                egui::ComboBox::from_label("Camera")
                    .selected_text(cam_label)
                    .show_ui(ui, |ui| {
                        if cam_choices.is_empty() {
                            ui.label("No cameras found");
                        }
                        for (index, name) in &cam_choices {
                            let selected = current_cam == *index;
                            if ui.selectable_label(selected, name).clicked() {
                                self.settings.selected_camera = Some(*index);
                            }
                        }
                    });
                ui.checkbox(
                    &mut self.settings.show_bubble,
                    "Show webcam and include it in recordings",
                );
                if self.settings.show_bubble && self.camera.is_none() {
                    ui.colored_label(
                        Color32::from_rgb(220, 140, 60),
                        "Camera unavailable. Retrying automatically.",
                    );
                }
                ui.checkbox(&mut self.settings.mirror_webcam, "Mirror webcam");
                ui.checkbox(&mut self.settings.flip_vertical, "Flip vertical");

                ui.add(
                    egui::Slider::new(&mut self.settings.ring.diameter, 80.0..=360.0).text("Size"),
                );
                ui.add(
                    egui::Slider::new(&mut self.settings.ring.thickness, 2.0..=24.0)
                        .text("Ring thickness"),
                );

                ui.horizontal(|ui| {
                    ui.label("Ring color");
                    let mut color = egui::Color32::from_rgb(
                        self.settings.ring.color[0],
                        self.settings.ring.color[1],
                        self.settings.ring.color[2],
                    );
                    if ui.color_edit_button_srgba(&mut color).changed() {
                        self.settings.ring.color = [color.r(), color.g(), color.b()];
                    }
                });

                ui.add_space(8.0);
                ui.label(
                    RichText::new("Settings save automatically")
                        .small()
                        .color(Color32::from_rgb(140, 140, 140)),
                );
            });
        });

        self.autosave_settings_if_changed();
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.countdown_ends_at = None;
        self.mic_meter = None;
        if let Some(rec) = self.recorder.take() {
            rec.request_stop();
            rec.join();
        }
        if let Some(cam) = self.camera.take() {
            cam.stop();
        }

        let _ = self.settings.save();
    }
}

fn truncate(s: &str, max: usize) -> String {
    let mut t: String = s.chars().take(max).collect();
    if s.chars().count() > max {
        t.push('…');
    }
    t
}

#[cfg(any(target_os = "macos", test))]
fn mic_check(authorized: bool, fresh: Option<bool>, expired: bool) -> Result<bool, &'static str> {
    match (authorized, fresh, expired) {
        (false, _, _) => Err(
            "Allow ZipBagel in System Settings → Privacy & Security → Microphone, then try again.",
        ),
        (_, None, _) => {
            Err("Microphone unavailable. Refresh sources and select a connected microphone.")
        }
        (_, Some(true), _) => Ok(true),
        (_, Some(false), true) => Err(
            "No microphone samples received. Reconnect your microphone or select another input.",
        ),
        _ => Ok(false),
    }
}

#[test]
fn microphone_gate_requires_permission_and_fresh_samples() {
    assert!(mic_check(false, Some(true), false).is_err());
    assert!(mic_check(true, None, false).is_err());
    assert_eq!(mic_check(true, Some(false), false), Ok(false));
    assert!(mic_check(true, Some(false), true).is_err());
    assert_eq!(mic_check(true, Some(true), false), Ok(true));
}
