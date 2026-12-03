use crate::capture::camera::SharedCameraFrame;
use crate::record::compose::render_bubble_preview;
use crate::settings::RingSettings;
use egui::{Context, Id, Pos2, Vec2, ViewportBuilder, ViewportCommand, ViewportId};

pub const BUBBLE_TITLE: &str = "Zoomzoop Camera";
pub const MAIN_TITLE: &str = "Zoomzoop";

fn bubble_viewport_id() -> ViewportId {
    ViewportId::from_hash_of("zoomzoop_webcam_bubble")
}

pub fn show_bubble_viewport(
    ctx: &Context,
    camera_frames: &SharedCameraFrame,
    ring: &RingSettings,
    mirror: bool,
    flip_vertical: bool,
    bubble_pos: &mut [f32; 2],
    visible: bool,
) {
    let id = bubble_viewport_id();
    if !visible {
        ctx.send_viewport_cmd_to(id, ViewportCommand::Visible(false));
        return;
    }

    let diameter = ring.diameter.max(40.0);
    let size = Vec2::splat(diameter);

    let builder = ViewportBuilder::default()
        .with_title(BUBBLE_TITLE)
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_resizable(false)
        .with_taskbar(false)
        .with_inner_size(size)
        .with_position(Pos2::new(bubble_pos[0], bubble_pos[1]));

    ctx.show_viewport_immediate(id, builder, |ctx, _class| {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(egui::Color32::TRANSPARENT))
            .show(ctx, |ui| {
                let cam = camera_frames.lock().ok().and_then(|g| g.clone());
                let color = render_bubble_preview(cam.as_ref(), ring, mirror, flip_vertical);
                let texture = ctx.load_texture(
                    "zoomzoop_bubble_preview",
                    color,
                    egui::TextureOptions::LINEAR,
                );

                let response = ui.image((texture.id(), size));
                let response = ui.interact(
                    response.rect,
                    Id::new("zoomzoop_bubble_drag"),
                    egui::Sense::click_and_drag(),
                );

                if response.dragged() {
                    let delta = response.drag_delta();
                    bubble_pos[0] += delta.x;
                    bubble_pos[1] += delta.y;
                    ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(
                        bubble_pos[0],
                        bubble_pos[1],
                    )));
                }

                ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
            });

        #[cfg(windows)]
        {
            // Circle-clip the HWND and exclude it from screen capture APIs so we don't
            // double-record the live bubble + the software-composited overlay.
            apply_circular_window_region(BUBBLE_TITLE);
            exclude_window_from_capture(BUBBLE_TITLE);
            exclude_window_from_capture(MAIN_TITLE);
        }

        ctx.request_repaint();
    });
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

/// Punch the bubble window into a circular shape (hides square corners).
#[cfg(windows)]
fn apply_circular_window_region(title: &str) {
    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetClientRect(hwnd: isize, rect: *mut Rect) -> i32;
        fn SetWindowRgn(hwnd: isize, hrgn: isize, redraw: i32) -> i32;
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn CreateEllipticRgn(x1: i32, y1: i32, x2: i32, y2: i32) -> isize;
    }

    let hwnd = find_window_by_title(title);
    if hwnd == 0 {
        return;
    }

    unsafe {
        let mut rect = Rect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetClientRect(hwnd, &mut rect) == 0 {
            return;
        }
        let w = rect.right - rect.left;
        let h = rect.bottom - rect.top;
        if w <= 0 || h <= 0 {
            return;
        }

        let rgn = CreateEllipticRgn(0, 0, w, h);
        if rgn == 0 {
            return;
        }
        // On success Windows owns the region; do not delete it.
        let _ = SetWindowRgn(hwnd, rgn, 1);
    }
}

/// Keep the window visible to you, but invisible to screen capture (Win10 2004+).
#[cfg(windows)]
fn exclude_window_from_capture(title: &str) {
    #[link(name = "user32")]
    extern "system" {
        fn SetWindowDisplayAffinity(hwnd: isize, affinity: u32) -> i32;
    }

    // WDA_EXCLUDEFROMCAPTURE — visible on desktop, omitted from captures.
    const WDA_EXCLUDEFROMCAPTURE: u32 = 0x0000_0011;

    let hwnd = find_window_by_title(title);
    if hwnd == 0 {
        return;
    }
    unsafe {
        let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
    }
}
