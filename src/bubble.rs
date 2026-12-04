use crate::capture::audio::{SharedAudioLevels, METER_BARS};
use crate::capture::camera::SharedCameraFrame;
#[cfg(target_os = "macos")]
use crate::capture::screen::DisplayInfo;
use crate::record::compose::render_bubble_preview;
use crate::settings::RingSettings;
use egui::{
    Color32, Context, Id, Pos2, RichText, Sense, TextureHandle, Vec2, ViewportBuilder,
    ViewportCommand, ViewportId,
};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::Duration;

pub const BUBBLE_TITLE: &str = "ZoomBagel Camera";
pub const MAIN_TITLE: &str = "ZoomBagel";
pub const COUNTDOWN_TITLE: &str = "ZoomBagel Countdown";
pub const HUD_HEIGHT: f32 = 52.0;
/// Windows layered-window color key - painted in "empty" bubble pixels so they
/// disappear. Avoid using this exact RGB for ring/button colors.
#[cfg(windows)]
const WIN_COLOR_KEY: [u8; 3] = [255, 0, 255];

#[derive(Debug, Clone, Copy, Default)]
pub struct BubbleHudState {
    pub recording: bool,
    pub counting_down: bool,
    /// Seconds left in countdown (shown on the bubble on Windows; Mac uses overlay).
    pub countdown_secs: u32,
    pub elapsed: Duration,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct BubbleHudActions {
    pub record: bool,
    pub stop: bool,
    pub restart: bool,
}

fn bubble_viewport_id() -> ViewportId {
    ViewportId::from_hash_of("zoombagel_webcam_bubble")
}

#[cfg(target_os = "macos")]
fn countdown_viewport_id() -> ViewportId {
    ViewportId::from_hash_of("zoombagel_countdown")
}

struct BubblePaintCache {
    texture: Option<TextureHandle>,
    diameter_px: u32,
}

fn bubble_paint_cache() -> &'static Mutex<BubblePaintCache> {
    static CACHE: Mutex<BubblePaintCache> = Mutex::new(BubblePaintCache {
        texture: None,
        diameter_px: 0,
    });
    &CACHE
}

pub fn show_bubble_viewport(
    ctx: &Context,
    camera_frames: &SharedCameraFrame,
    ring: &RingSettings,
    mirror: bool,
    flip_vertical: bool,
    bubble_pos: &mut [f32; 2],
    visible: bool,
    dragging: &mut bool,
    hud: BubbleHudState,
    audio_levels: &SharedAudioLevels,
) -> BubbleHudActions {
    let id = bubble_viewport_id();
    let mut actions = BubbleHudActions::default();
    if !visible {
        ctx.send_viewport_cmd_to(id, ViewportCommand::Visible(false));
        *dragging = false;
        return actions;
    }

    let diameter = ring.diameter.max(40.0);
    let window_size = Vec2::new(diameter, diameter + HUD_HEIGHT);
    let size_key = (
        (window_size.x * 10.0).round() as u32,
        (window_size.y * 10.0).round() as u32,
    );

    // ViewportBuilder options are re-applied every frame; only set size/pos when
    // they actually change, otherwise macOS stutters hard while dragging.
    static LAST_SIZE: AtomicU32 = AtomicU32::new(0);
    static INIT_DONE: AtomicBool = AtomicBool::new(false);
    let size_packed = size_key.0.saturating_mul(10_000).saturating_add(size_key.1);
    let size_changed = LAST_SIZE.swap(size_packed, Ordering::Relaxed) != size_packed;
    let first = !INIT_DONE.swap(true, Ordering::Relaxed);

    // macOS: transparent GL. Windows: color-key magenta (see WIN_COLOR_KEY) so the
    // HUD strip / circle corners vanish without a second transparent viewport.
    let mut builder = ViewportBuilder::default()
        .with_title(BUBBLE_TITLE)
        .with_decorations(false)
        .with_transparent(cfg!(target_os = "macos"))
        .with_always_on_top()
        .with_resizable(false)
        .with_taskbar(false);
    if first || size_changed {
        builder = builder.with_inner_size(window_size);
    }
    if !*dragging && (first || size_changed) {
        builder = builder.with_position(Pos2::new(bubble_pos[0], bubble_pos[1]));
    }

    let levels_snapshot = if *dragging {
        [0.0; METER_BARS]
    } else {
        audio_levels
            .lock()
            .map(|g| *g)
            .unwrap_or([0.0; METER_BARS])
    };

    ctx.show_viewport_immediate(id, builder, |ctx, _class| {
        #[cfg(windows)]
        let panel_fill =
            Color32::from_rgb(WIN_COLOR_KEY[0], WIN_COLOR_KEY[1], WIN_COLOR_KEY[2]);
        #[cfg(not(windows))]
        let panel_fill = Color32::TRANSPARENT;
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(panel_fill))
            .show(ctx, |ui| {
                let image_size = Vec2::splat(diameter);
                let diameter_px = diameter.round() as u32;

                let response = if *dragging {
                    let (rect, response) =
                        ui.allocate_exact_size(image_size, Sense::click_and_drag());
                    draw_drag_placeholder(ui, rect, ring);
                    response
                } else {
                    let cam = camera_frames.lock().ok().and_then(|g| g.clone());
                    let color =
                        render_bubble_preview(cam.as_ref(), ring, mirror, flip_vertical);
                    if let Ok(mut cache) = bubble_paint_cache().lock() {
                        let same_size = cache.diameter_px == diameter_px && cache.texture.is_some();
                        if same_size {
                            if let Some(tex) = cache.texture.as_mut() {
                                tex.set(color, egui::TextureOptions::LINEAR);
                            }
                        } else {
                            cache.diameter_px = diameter_px;
                            cache.texture = Some(ctx.load_texture(
                                "zoombagel_bubble_preview",
                                color,
                                egui::TextureOptions::LINEAR,
                            ));
                        }
                    }

                    let tex_id = bubble_paint_cache()
                        .lock()
                        .ok()
                        .and_then(|c| c.texture.as_ref().map(|t| t.id()));

                    if let Some(tex_id) = tex_id {
                        ui.image((tex_id, image_size))
                    } else {
                        ui.allocate_response(image_size, Sense::click_and_drag())
                    }
                };
                let response = ui.interact(
                    response.rect,
                    Id::new("zoombagel_bubble_drag"),
                    Sense::click_and_drag(),
                );

                // Countdown lives inside the webcam circle (both platforms).
                if hud.counting_down && !*dragging {
                    paint_countdown_in_circle(ui, response.rect, hud.countdown_secs.max(1));
                }

                if response.drag_started() {
                    *dragging = true;
                    // Hand the move off to the OS - per-frame OuterPosition is what stutters.
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }

                if *dragging {
                    // Follow the native window position (no manual OuterPosition spam).
                    if let Some(outer) = ctx.input(|i| i.viewport().outer_rect) {
                        bubble_pos[0] = outer.min.x;
                        bubble_pos[1] = outer.min.y;
                    }
                    // After StartDrag the OS owns the mouse, so egui may stop reporting
                    // `dragged()`. End when the primary button is released instead.
                    let primary_down = ctx.input(|i| i.pointer.primary_down());
                    if !primary_down && !response.drag_started() {
                        *dragging = false;
                    }
                }

                // Skip HUD chrome while dragging - less layout work mid-move.
                if !*dragging {
                    ui.allocate_ui(Vec2::new(diameter, HUD_HEIGHT), |ui| {
                        ui.add_space(6.0);
                        ui.spacing_mut().item_spacing.x = 8.0;
                        const PILL: [f32; 2] = [112.0, 34.0];
                        const OSC_W: f32 = 26.0;
                        const ICON: [f32; 2] = [34.0, 34.0];
                        const GAP: f32 = 8.0;

                        if hud.recording {
                            let cluster_w = PILL[0] + GAP + OSC_W + GAP + ICON[0];
                            let pad = ((ui.available_width() - cluster_w) * 0.5).max(0.0);
                            ui.horizontal(|ui| {
                                ui.add_space(pad);
                                let secs = hud.elapsed.as_secs();
                                let stop_label =
                                    format!("Stop  {:02}:{:02}", secs / 60, secs % 60);
                                if rounded_pill_button(
                                    ui,
                                    &stop_label,
                                    Color32::from_rgb(170, 45, 45),
                                    Color32::from_rgb(255, 230, 230),
                                    PILL,
                                )
                                .clicked()
                                {
                                    actions.stop = true;
                                }

                                draw_audio_oscillator(ui, &levels_snapshot);

                                if rounded_icon_button(ui, "?", ICON)
                                    .on_hover_text("Restart")
                                    .clicked()
                                {
                                    actions.restart = true;
                                }
                            });
                        } else {
                            let pad = ((ui.available_width() - PILL[0]) * 0.5).max(0.0);
                            ui.horizontal(|ui| {
                                ui.add_space(pad);
                                if hud.counting_down {
                                    if rounded_pill_button(
                                        ui,
                                        "Cancel",
                                        Color32::from_rgb(230, 120, 40),
                                        Color32::WHITE,
                                        PILL,
                                    )
                                    .clicked()
                                    {
                                        actions.stop = true;
                                    }
                                } else if rounded_pill_button(
                                    ui,
                                    "Record",
                                    Color32::from_rgb(40, 160, 100),
                                    Color32::WHITE,
                                    PILL,
                                )
                                .clicked()
                                {
                                    actions.record = true;
                                }
                            });
                        }
                    });
                } else {
                    // Keep window height stable while dragging (empty HUD slot).
                    ui.allocate_exact_size(Vec2::new(diameter, HUD_HEIGHT), Sense::hover());
                }
            });

        if !*dragging && (first || size_changed) {
            maybe_apply_native_bubble_chrome(window_size);
        }
        // Re-assert color key every frame - winit can clear WS_EX_LAYERED on resize.
        #[cfg(windows)]
        apply_bubble_color_key(BUBBLE_TITLE);
    });

    actions
}

/// Circular ring stand-in while the OS is moving the window (corners stay clear).
fn draw_drag_placeholder(ui: &egui::Ui, rect: egui::Rect, ring: &RingSettings) {
    let painter = ui.painter_at(rect);
    let center = rect.center();
    let outer_r = (rect.width().min(rect.height()) * 0.5) - 0.5;
    let thickness = ring.thickness.clamp(3.0, outer_r * 0.3);
    // Match Windows color-key fill outside the circle while dragging.
    #[cfg(windows)]
    painter.rect_filled(
        rect,
        0.0,
        Color32::from_rgb(WIN_COLOR_KEY[0], WIN_COLOR_KEY[1], WIN_COLOR_KEY[2]),
    );
    let fill = Color32::from_rgba_unmultiplied(52, 52, 56, 200);
    let stroke = Color32::from_rgb(170, 170, 175);

    painter.circle_filled(center, outer_r, fill);
    painter.circle_stroke(
        center,
        (outer_r - thickness * 0.5).max(1.0),
        egui::Stroke::new(thickness, stroke),
    );
}

fn rounded_pill_button(
    ui: &mut egui::Ui,
    label: &str,
    fill: Color32,
    text: Color32,
    size: [f32; 2],
) -> egui::Response {
    ui.add_sized(
        size,
        egui::Button::new(RichText::new(label).strong().color(text))
            .fill(fill)
            .corner_radius(size[1] * 0.5)
            .stroke(egui::Stroke::NONE),
    )
}

fn rounded_icon_button(ui: &mut egui::Ui, icon: &str, size: [f32; 2]) -> egui::Response {
    ui.add_sized(
        size,
        egui::Button::new(RichText::new(icon).size(18.0).color(Color32::WHITE))
            .fill(Color32::from_rgba_unmultiplied(40, 40, 46, 220))
            .corner_radius(size[1] * 0.5)
            .stroke(egui::Stroke::NONE),
    )
}

fn paint_countdown_in_circle(ui: &egui::Ui, rect: egui::Rect, secs: u32) {
    let painter = ui.painter_at(rect);
    let center = rect.center();
    let r = rect.width().min(rect.height()) * 0.5;
    // Soft dim so the digit reads over any background.
    painter.circle_filled(center, r, Color32::from_rgba_unmultiplied(0, 0, 0, 140));
    let font = egui::FontId::proportional((r * 0.9).clamp(48.0, 120.0));
    let text = secs.to_string();
    // Soft shadow then bright digit.
    painter.text(
        center + Vec2::new(2.0, 2.0),
        egui::Align2::CENTER_CENTER,
        &text,
        font.clone(),
        Color32::from_black_alpha(160),
    );
    painter.text(
        center,
        egui::Align2::CENTER_CENTER,
        &text,
        font,
        Color32::WHITE,
    );
}

/// Tiny 4-bar oscillator - ZoomBagel green so it stays visible on light desks.
fn draw_audio_oscillator(ui: &mut egui::Ui, levels: &[f32; METER_BARS]) {
    const BARS: usize = 4;
    let size = Vec2::new(26.0, 32.0);
    let (rect, _response) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter();

    // Fold recent meter samples into 4 bars.
    let chunk = METER_BARS / BARS;
    let mut bars = [0.0f32; BARS];
    for (i, bar) in bars.iter_mut().enumerate() {
        let start = i * chunk;
        let slice = &levels[start..start + chunk];
        *bar = slice.iter().copied().fold(0.0f32, f32::max);
    }

    let gap = 3.0;
    let bar_w = 3.5;
    let min_h = 6.0;
    let max_h = rect.height() - 2.0;
    let total_w = BARS as f32 * bar_w + (BARS as f32 - 1.0) * gap;
    let origin_x = rect.center().x - total_w * 0.5;
    // Brand green - readable on white walls / bright monitors.
    let bar_color = Color32::from_rgb(40, 180, 110);
    for (i, &level) in bars.iter().enumerate() {
        // Stronger vertical travel so quiet?loud clearly reads as bars rising.
        let boosted = (level.clamp(0.0, 1.0).powf(0.65)).clamp(0.0, 1.0);
        let h = min_h + boosted * (max_h - min_h);
        let x = origin_x + i as f32 * (bar_w + gap);
        let y = rect.center().y - h * 0.5;
        painter.rect_filled(
            egui::Rect::from_min_size(Pos2::new(x, y), Vec2::new(bar_w, h)),
            1.0,
            bar_color,
        );
    }
}

/// Full-display countdown overlay (macOS). Windows expands the main window instead.
#[cfg(target_os = "macos")]
pub fn show_countdown_viewport(
    ctx: &Context,
    display: Option<&DisplayInfo>,
    remaining: u32,
    visible: bool,
) {
    let id = countdown_viewport_id();
    if !visible {
        ctx.send_viewport_cmd_to(id, ViewportCommand::Visible(false));
        return;
    }

    let (pos, size) = match display {
        Some(d) => (
            Pos2::new(d.x as f32, d.y as f32),
            Vec2::new(d.width as f32, d.height as f32),
        ),
        None => (Pos2::ZERO, Vec2::new(1280.0, 800.0)),
    };

    // Only push geometry when the target display changes (avoids winit churn).
    static LAST_GEOM: AtomicU32 = AtomicU32::new(0);
    let geom_key = ((size.x as u32) ^ (size.y as u32).rotate_left(8))
        .wrapping_add((pos.x as i32 as u32).wrapping_mul(31));
    let geom_changed = LAST_GEOM.swap(geom_key, Ordering::Relaxed) != geom_key;

    let mut builder = ViewportBuilder::default()
        .with_title(COUNTDOWN_TITLE)
        .with_decorations(false)
        .with_always_on_top()
        .with_mouse_passthrough(true)
        .with_resizable(false)
        .with_taskbar(false);
    // Transparent only on macOS. Windows stays opaque.
    if cfg!(target_os = "macos") {
        builder = builder.with_transparent(true);
    }
    if geom_changed {
        builder = builder.with_inner_size(size).with_position(pos);
    }

    let dim = if cfg!(windows) {
        Color32::from_rgb(12, 12, 14)
    } else {
        Color32::from_rgba_unmultiplied(0, 0, 0, 120)
    };

    ctx.show_viewport_immediate(id, builder, |ctx, _class| {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(dim))
            .show(ctx, |ui| {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        RichText::new(remaining.max(1).to_string())
                            .size(180.0)
                            .strong()
                            .color(Color32::WHITE),
                    );
                });
            });

        #[cfg(any(windows, target_os = "macos"))]
        exclude_window_from_capture(COUNTDOWN_TITLE);
        ctx.request_repaint();
    });
}

fn maybe_apply_native_bubble_chrome(window_size: Vec2) {
    static APPLIED: AtomicBool = AtomicBool::new(false);
    static LAST_W: AtomicU32 = AtomicU32::new(0);
    static LAST_H: AtomicU32 = AtomicU32::new(0);

    let w = window_size.x.round() as u32;
    let h = window_size.y.round() as u32;
    let size_changed = LAST_W.swap(w, Ordering::Relaxed) != w || LAST_H.swap(h, Ordering::Relaxed) != h;
    if !APPLIED.load(Ordering::Relaxed) || size_changed {
        #[cfg(windows)]
        {
            let _ = (w, h);
            apply_bubble_color_key(BUBBLE_TITLE);
            exclude_window_from_capture(BUBBLE_TITLE);
            exclude_window_from_capture(MAIN_TITLE);
        }
        #[cfg(target_os = "macos")]
        {
            apply_bubble_window_chrome(BUBBLE_TITLE);
            exclude_window_from_capture(BUBBLE_TITLE);
            exclude_window_from_capture(MAIN_TITLE);
        }
        APPLIED.store(true, Ordering::Relaxed);
    }
}

/// Re-apply capture exclusion for ZoomBagel UI windows (call while recording).
pub fn exclude_app_windows_from_capture() {
    #[cfg(any(windows, target_os = "macos"))]
    {
        exclude_window_from_capture(MAIN_TITLE);
        exclude_window_from_capture(BUBBLE_TITLE);
        exclude_window_from_capture(COUNTDOWN_TITLE);
    }
}

/// Briefly surface ZoomBagel windows so ScreenCaptureKit can list them for
/// `excludes_own_windows` (ordered-out windows are skipped by that filter).
#[cfg(target_os = "macos")]
pub fn surface_own_windows_for_exclusion() {
    use objc::runtime::Object;
    use objc::{msg_send, sel, sel_impl};

    unsafe {
        for title in [MAIN_TITLE, BUBBLE_TITLE, COUNTDOWN_TITLE] {
            let Some(window) = find_ns_window_by_title(title) else {
                continue;
            };
            const NS_WINDOW_SHARING_NONE: usize = 0;
            let _: () = msg_send![window, setSharingType: NS_WINDOW_SHARING_NONE];
            // Keep settings invisible to the user but on-screen for SCK's list.
            if title == MAIN_TITLE {
                let _: () = msg_send![window, setAlphaValue: 0.0f64];
            }
            let _: () = msg_send![window, orderFront: std::ptr::null_mut::<Object>()];
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub fn surface_own_windows_for_exclusion() {}

/// Force the settings window fully off the desktop during a recording session.
/// egui `Visible(false)` alone is not enough on macOS with `OptionAll` capture.
pub fn set_settings_window_session_hidden(hidden: bool) {
    #[cfg(target_os = "macos")]
    {
        use objc::runtime::Object;
        use objc::{msg_send, sel, sel_impl};
        use std::sync::Mutex;

        #[repr(C)]
        #[derive(Clone, Copy)]
        struct CgPoint {
            x: f64,
            y: f64,
        }

        #[repr(C)]
        #[derive(Clone, Copy)]
        struct CgRect {
            origin: CgPoint,
            size: CgPoint, // width/height packed; only origin is read
        }

        static SAVED_ORIGIN: Mutex<Option<(f64, f64)>> = Mutex::new(None);

        unsafe {
            let Some(window) = find_ns_window_by_title(MAIN_TITLE) else {
                return;
            };
            // Always mark as non-shareable for legacy CG capture paths.
            const NS_WINDOW_SHARING_NONE: usize = 0;
            let _: () = msg_send![window, setSharingType: NS_WINDOW_SHARING_NONE];

            if hidden {
                let frame: CgRect = msg_send![window, frame];
                if let Ok(mut guard) = SAVED_ORIGIN.lock() {
                    // Don't treat an already-parked position as the restore target.
                    let parked = frame.origin.x < -10_000.0 || frame.origin.y < -10_000.0;
                    if guard.is_none() && !parked {
                        *guard = Some((frame.origin.x, frame.origin.y));
                    }
                }
                let _: () = msg_send![window, setAlphaValue: 0.0f64];
                let _: () = msg_send![window, orderOut: std::ptr::null_mut::<Object>()];
                // Park far off-screen in case something orders it back.
                let off = CgPoint {
                    x: -20_000.0,
                    y: -20_000.0,
                };
                let _: () = msg_send![window, setFrameOrigin: off];
            } else {
                let origin = SAVED_ORIGIN.lock().ok().and_then(|mut g| g.take());
                if let Some((x, y)) = origin {
                    let pos = CgPoint { x, y };
                    let _: () = msg_send![window, setFrameOrigin: pos];
                }
                let _: () = msg_send![window, setAlphaValue: 1.0f64];
                let _: () = msg_send![window, orderFront: std::ptr::null_mut::<Object>()];
                let _: () = msg_send![window, makeKeyAndOrderFront: std::ptr::null_mut::<Object>()];
            }
        }
    }
    #[cfg(windows)]
    {
        // Do NOT call ShowWindow here - fighting egui/winit visibility creates
        // duplicate HWNDs and can cascade into an endless window chain on DWM.
        let _ = hidden;
        exclude_window_from_capture(MAIN_TITLE);
    }
}

#[cfg(windows)]
fn find_window_by_title(title: &str) -> isize {
    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(lp_class: *const u16, lp_window: *const u16) -> isize;
    }

    let title_wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe { FindWindowW(std::ptr::null(), title_wide.as_ptr()) }
}

/// Make magenta "empty" pixels invisible via WS_EX_LAYERED + color key.
#[cfg(windows)]
fn apply_bubble_color_key(title: &str) {
    #[link(name = "user32")]
    extern "system" {
        fn GetWindowLongW(hwnd: isize, index: i32) -> i32;
        fn SetWindowLongW(hwnd: isize, index: i32, value: i32) -> i32;
        fn SetWindowRgn(hwnd: isize, hrgn: isize, redraw: i32) -> i32;
        fn SetLayeredWindowAttributes(
            hwnd: isize,
            color_ref: u32,
            alpha: u8,
            flags: u32,
        ) -> i32;
    }

    const GWL_EXSTYLE: i32 = -20;
    const WS_EX_LAYERED: i32 = 0x0008_0000;
    const LWA_COLORKEY: u32 = 0x0000_0001;

    let hwnd = find_window_by_title(title);
    if hwnd == 0 {
        return;
    }
    let key = WIN_COLOR_KEY;
    let color_ref =
        key[0] as u32 | ((key[1] as u32) << 8) | ((key[2] as u32) << 16);
    unsafe {
        // Drop any old circular region so the HUD strip is part of the window again.
        let _ = SetWindowRgn(hwnd, 0, 1);
        let style = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let _ = SetWindowLongW(hwnd, GWL_EXSTYLE, style | WS_EX_LAYERED);
        let _ = SetLayeredWindowAttributes(hwnd, color_ref, 0, LWA_COLORKEY);
    }
}

/// Keep the window visible to you, but invisible to screen capture (Win10 2004+).
#[cfg(windows)]
fn exclude_window_from_capture(title: &str) {
    #[link(name = "user32")]
    extern "system" {
        fn SetWindowDisplayAffinity(hwnd: isize, affinity: u32) -> i32;
    }

    // WDA_EXCLUDEFROMCAPTURE - visible on desktop, omitted from captures.
    const WDA_EXCLUDEFROMCAPTURE: u32 = 0x0000_0011;

    let hwnd = find_window_by_title(title);
    if hwnd == 0 {
        return;
    }
    unsafe {
        let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
    }
}

/// Transparent chrome for the bubble window; corners stay clear via GL alpha.
#[cfg(target_os = "macos")]
fn apply_bubble_window_chrome(title: &str) {
    use objc::runtime::{Object, NO};
    use objc::{class, msg_send, sel, sel_impl};

    unsafe {
        let Some(window) = find_ns_window_by_title(title) else {
            return;
        };

        let _: () = msg_send![window, setOpaque: NO];
        let clear: *mut Object = msg_send![class!(NSColor), clearColor];
        let _: () = msg_send![window, setBackgroundColor: clear];
        let _: () = msg_send![window, setHasShadow: NO];
        // SharingNone - still re-asserted while recording; reduces CG ghosts.
        const NS_WINDOW_SHARING_NONE: usize = 0;
        let _: () = msg_send![window, setSharingType: NS_WINDOW_SHARING_NONE];
    }
}

/// Settings must be opaque. The root viewport requests a transparent GL config
/// so the bubble can be circular, but a transparent settings window composites
/// as a washed "ghost" rectangle in `CGWindowListCreateImage` captures.
#[cfg(target_os = "macos")]
pub fn apply_opaque_settings_window_chrome() {
    use objc::runtime::{Object, YES, NO};
    use objc::{class, msg_send, sel, sel_impl};

    unsafe {
        let Some(window) = find_ns_window_by_title(MAIN_TITLE) else {
            return;
        };
        let _: () = msg_send![window, setOpaque: YES];
        let _: () = msg_send![window, setHasShadow: NO];
        // Match the dark egui panel so unpainted edges don't show desktop through.
        let bg: *mut Object = msg_send![
            class!(NSColor),
            colorWithCalibratedRed: 0.10f64
            green: 0.10f64
            blue: 0.11f64
            alpha: 1.0f64
        ];
        let _: () = msg_send![window, setBackgroundColor: bg];
        let _ = YES;
        let _ = NO;
    }
}

#[cfg(not(target_os = "macos"))]
pub fn apply_opaque_settings_window_chrome() {}

/// Keep the window visible to you, but omit it from screen capture.
#[cfg(target_os = "macos")]
fn exclude_window_from_capture(title: &str) {
    use objc::{msg_send, sel, sel_impl};

    // NSWindowSharingNone - visible on desktop, omitted from captures.
    const NS_WINDOW_SHARING_NONE: usize = 0;

    unsafe {
        let Some(window) = find_ns_window_by_title(title) else {
            return;
        };
        let _: () = msg_send![window, setSharingType: NS_WINDOW_SHARING_NONE];
    }
}

#[cfg(target_os = "macos")]
fn find_ns_window_by_title(title: &str) -> Option<*mut objc::runtime::Object> {
    use objc::runtime::Object;
    use objc::{class, msg_send, sel, sel_impl};

    unsafe {
        let app: *mut Object = msg_send![class!(NSApplication), sharedApplication];
        if app.is_null() {
            return None;
        }
        let windows: *mut Object = msg_send![app, windows];
        if windows.is_null() {
            return None;
        }
        let count: usize = msg_send![windows, count];
        for i in 0..count {
            let window: *mut Object = msg_send![windows, objectAtIndex: i];
            if window.is_null() {
                continue;
            }
            let ns_title: *mut Object = msg_send![window, title];
            if ns_title.is_null() {
                continue;
            }
            let utf8: *const std::os::raw::c_char = msg_send![ns_title, UTF8String];
            if utf8.is_null() {
                continue;
            }
            let current = std::ffi::CStr::from_ptr(utf8).to_string_lossy();
            if current == title {
                return Some(window);
            }
        }
        None
    }
}
