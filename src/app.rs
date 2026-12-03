use crate::bubble::show_bubble_viewport;
use crate::capture::camera::{list_cameras, CameraHandle, SharedCameraFrame};
use crate::capture::screen::{list_displays, list_windows, CaptureTarget, DisplayInfo, WindowInfo};
use crate::record::ffmpeg::which_ffmpeg;
use crate::record::pipeline::{RecordConfig, RecordState, Recorder, SharedBubblePos};
use crate::settings::{CaptureMode, Quality, Settings};
use eframe::egui::{self, Color32, RichText};
use std::sync::{Arc, Mutex};

pub struct ZoomzoopApp {
    settings: Settings,
    displays: Vec<DisplayInfo>,
    windows: Vec<WindowInfo>,
    cameras: Vec<String>,
    camera: Option<CameraHandle>,
    camera_frames: SharedCameraFrame,
    bubble_pos_live: SharedBubblePos,
    recorder: Option<Recorder>,
    status: String,
    last_output: Option<String>,
    ffmpeg_ok: bool,
    error: Option<String>,
}

impl ZoomzoopApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let settings = Settings::load();
        let _ = settings.ensure_save_folder();

        let camera_frames: SharedCameraFrame = Arc::new(std::sync::Mutex::new(None));
        let camera = match CameraHandle::start(0) {
            Ok(handle) => {
                // Share the same frame buffer with UI
                // CameraHandle owns its own frame; replace with shared by reading latest each frame instead.
                Some(handle)
            }
            Err(err) => {
                eprintln!("[zoomzoop] camera start failed: {err:#}");
                None
            }
        };

        // Use camera's shared frame if available
        let camera_frames = camera
            .as_ref()
            .map(|c| Arc::clone(&c.frame))
            .unwrap_or(camera_frames);

        let displays = list_displays().unwrap_or_default();
        let windows = list_windows().unwrap_or_default();
        let cameras = list_cameras().unwrap_or_default();
        let ffmpeg_ok = which_ffmpeg().is_some();

        let mut status = String::from("Ready");
        let mut error = None;
        if !ffmpeg_ok {
            error = Some(
                "FFmpeg not found on PATH. Install with: winget install Gyan.FFmpeg — then restart the terminal."
                    .into(),
            );
            status = "Missing FFmpeg".into();
        } else if camera.is_none() {
            status = "Camera unavailable — you can still record screen-only".into();
        }

        let bubble_pos_live = Arc::new(Mutex::new(settings.bubble_pos));

        Self {
            settings,
            displays,
            windows,
            cameras,
            camera,
            camera_frames,
            bubble_pos_live,
            recorder: None,
            status,
            last_output: None,
            ffmpeg_ok,
            error,
        }
    }

    fn refresh_sources(&mut self) {
        self.displays = list_displays().unwrap_or_default();
        self.windows = list_windows().unwrap_or_default();
        self.cameras = list_cameras().unwrap_or_default();
    }

    fn is_recording(&self) -> bool {
        matches!(
            self.recorder.as_ref().map(|r| r.snapshot_state()),
            Some(RecordState::Recording | RecordState::Finalizing)
        )
    }

    fn start_recording(&mut self) {
        if !self.ffmpeg_ok {
            self.error = Some("Cannot record without FFmpeg on PATH.".into());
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

        // Seed live position from current UI, then share it with the recorder thread.
        if let Ok(mut pos) = self.bubble_pos_live.lock() {
            *pos = self.settings.bubble_pos;
        }

        let config = RecordConfig {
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
                self.status = format!("Recording → {}", output.display());
                self.error = None;
                self.last_output = None;
                let _ = self.settings.save();
            }
            Err(err) => {
                self.error = Some(format!("Failed to start recording: {err:#}"));
            }
        }
    }

    fn stop_recording(&mut self) {
        if let Some(rec) = &self.recorder {
            rec.request_stop();
            self.status = "Finalizing…".into();
        }
    }

    fn poll_recorder(&mut self) {
        let Some(rec) = &self.recorder else {
            return;
        };
        match rec.snapshot_state() {
            RecordState::Done(path) => {
                self.status = format!("Saved {}", path.display());
                self.last_output = Some(path.display().to_string());
                self.recorder = None;
            }
            RecordState::Error(err) => {
                self.error = Some(err.clone());
                self.status = "Recording failed".into();
                self.recorder = None;
            }
            RecordState::Finalizing => {
                self.status = "Finalizing…".into();
            }
            RecordState::Recording => {}
        }
    }
}

impl eframe::App for ZoomzoopApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_recorder();

        // Keep camera frames flowing into shared buffer (already does via CameraHandle)
        if self.camera.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }

        show_bubble_viewport(
            ctx,
            &self.camera_frames,
            &self.settings.ring,
            self.settings.mirror_webcam,
            self.settings.flip_vertical,
            &mut self.settings.bubble_pos,
            self.settings.show_bubble,
        );

        // Keep the recording thread's bubble position in sync with drags.
        if let Ok(mut pos) = self.bubble_pos_live.lock() {
            *pos = self.settings.bubble_pos;
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(8.0);
            ui.heading(RichText::new("Zoomzoop").size(32.0).color(Color32::from_rgb(40, 160, 100)));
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
                let recording = self.is_recording();
                if !recording {
                    if ui
                        .add_sized(
                            [120.0, 36.0],
                            egui::Button::new(RichText::new("Record").strong()),
                        )
                        .clicked()
                    {
                        self.start_recording();
                    }
                } else if ui
                    .add_sized(
                        [120.0, 36.0],
                        egui::Button::new(RichText::new("Stop").strong())
                            .fill(Color32::from_rgb(180, 50, 50)),
                    )
                    .clicked()
                {
                    self.stop_recording();
                }

                ui.label(&self.status);
            });

            if let Some(path) = &self.last_output {
                ui.label(RichText::new(format!("Last file: {path}")).small());
            }

            ui.add_space(16.0);
            ui.separator();
            ui.add_space(8.0);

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
                                        format!("{} ({}×{})", d.name, d.width, d.height),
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
                                    let label = format!("{} — {}", truncate(&w.title, 40), w.app_name);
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
                if ui.button("Browse…").clicked() {
                    if let Some(folder) = rfd::FileDialog::new()
                        .set_directory(&self.settings.save_folder)
                        .pick_folder()
                    {
                        self.settings.save_folder = folder;
                        let _ = self.settings.ensure_save_folder();
                        let _ = self.settings.save();
                    }
                }
            });

            ui.add_space(12.0);
            ui.heading("Webcam bubble");
            ui.checkbox(&mut self.settings.show_bubble, "Show bubble");
            ui.checkbox(&mut self.settings.mirror_webcam, "Mirror webcam");
            ui.checkbox(&mut self.settings.flip_vertical, "Flip vertical");

            ui.add(
                egui::Slider::new(&mut self.settings.ring.diameter, 80.0..=360.0).text("Size"),
            );
            ui.add(
                egui::Slider::new(&mut self.settings.ring.thickness, 2.0..=24.0).text("Ring thickness"),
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

            if !self.cameras.is_empty() {
                ui.label(format!("Cameras: {}", self.cameras.join(", ")));
            }

            ui.add_space(16.0);
            if ui.button("Save settings").clicked() {
                if let Err(err) = self.settings.save() {
                    self.error = Some(format!("Could not save settings: {err:#}"));
                } else {
                    self.status = "Settings saved".into();
                }
            }
        });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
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
