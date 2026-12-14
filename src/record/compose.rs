use crate::settings::RingSettings;
use image::{Rgba, RgbaImage};

/// Composite a circular webcam (with ring) onto a screen frame.
///
/// `bubble_screen_x/y` are the top-left of the bubble window in virtual-desktop
/// **logical points** (egui/winit). `capture_origin_x/y` is the capture region's
/// top-left in the same logical space. `scale` is pixels-per-point for the
/// captured buffer (Retina often 2.0) so the bubble lands on the correct pixels.
pub fn compose_frame(
    screen: &mut RgbaImage,
    webcam: &RgbaImage,
    bubble_screen_x: f32,
    bubble_screen_y: f32,
    capture_origin_x: i32,
    capture_origin_y: i32,
    scale: f32,
    ring: &RingSettings,
    mirror: bool,
    flip_vertical: bool,
) {
    let scale = if scale.is_finite() && scale > 0.01 {
        scale
    } else {
        1.0
    };
    // Diameter / position are logical points; the screen buffer is physical pixels.
    let diameter = ring.diameter.max(40.0) * scale;
    let thickness = ring.thickness.clamp(1.0, ring.diameter.max(40.0) / 4.0) * scale;
    let outer_r = diameter / 2.0;
    let inner_r = (outer_r - thickness).max(1.0);

    let dest_x = (bubble_screen_x - capture_origin_x as f32) * scale;
    let dest_y = (bubble_screen_y - capture_origin_y as f32) * scale;
    let cx = dest_x + outer_r;
    let cy = dest_y + outer_r;

    let (sw, sh) = screen.dimensions();
    let (cw, ch) = webcam.dimensions();
    if cw == 0 || ch == 0 {
        return;
    }

    // Map circle interior onto the webcam frame (cover / center-crop).
    let side = cw.min(ch) as f32;
    let src_x0 = (cw as f32 - side) / 2.0;
    let src_y0 = (ch as f32 - side) / 2.0;

    let x0 = (cx - outer_r).floor() as i32;
    let y0 = (cy - outer_r).floor() as i32;
    let x1 = (cx + outer_r).ceil() as i32;
    let y1 = (cy + outer_r).ceil() as i32;

    let ring_color = Rgba([ring.color[0], ring.color[1], ring.color[2], 255]);

    for py in y0..y1 {
        for px in x0..x1 {
            if px < 0 || py < 0 || px as u32 >= sw || py as u32 >= sh {
                continue;
            }
            let dx = px as f32 + 0.5 - cx;
            let dy = py as f32 + 0.5 - cy;
            let dist = (dx * dx + dy * dy).sqrt();

            if dist > outer_r {
                continue;
            }

            if dist >= inner_r {
                screen.put_pixel(px as u32, py as u32, ring_color);
                continue;
            }

            // Inside face circle
            let nx = (dx / inner_r + 1.0) * 0.5;
            let ny = (dy / inner_r + 1.0) * 0.5;
            let mut u = nx.clamp(0.0, 1.0);
            let mut v = ny.clamp(0.0, 1.0);
            if mirror {
                u = 1.0 - u;
            }
            if flip_vertical {
                v = 1.0 - v;
            }
            let sx = (src_x0 + u * side).floor() as u32;
            let sy = (src_y0 + v * side).floor() as u32;
            let sx = sx.min(cw - 1);
            let sy = sy.min(ch - 1);
            let pixel = *webcam.get_pixel(sx, sy);
            screen.put_pixel(px as u32, py as u32, pixel);
        }
    }
}

/// Draw a circular preview into an egui ColorImage (RGBA).
pub fn render_bubble_preview(
    webcam: Option<&RgbaImage>,
    ring: &RingSettings,
    mirror: bool,
    flip_vertical: bool,
) -> egui::ColorImage {
    let size = ring.diameter.ceil().max(40.0) as usize;
    let thickness = ring.thickness.clamp(1.0, ring.diameter / 4.0);
    let outer_r = size as f32 / 2.0;
    let inner_r = (outer_r - thickness).max(1.0);
    let cx = outer_r;
    let cy = outer_r;

    // Outside the circle: transparent on macOS; magenta color-key on Windows so
    // layered-window keying can punch out square corners without a black box.
    let outside = if cfg!(windows) {
        egui::Color32::from_rgb(255, 0, 255)
    } else {
        egui::Color32::TRANSPARENT
    };
    let mut pixels = vec![outside; size * size];

    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist > outer_r {
                continue;
            }
            let idx = y * size + x;
            if dist >= inner_r {
                pixels[idx] = egui::Color32::from_rgb(ring.color[0], ring.color[1], ring.color[2]);
                continue;
            }
            if let Some(cam) = webcam {
                let (cw, ch) = cam.dimensions();
                if cw == 0 || ch == 0 {
                    pixels[idx] = egui::Color32::from_gray(40);
                    continue;
                }
                let side = cw.min(ch) as f32;
                let src_x0 = (cw as f32 - side) / 2.0;
                let src_y0 = (ch as f32 - side) / 2.0;
                let nx = (dx / inner_r + 1.0) * 0.5;
                let ny = (dy / inner_r + 1.0) * 0.5;
                let mut u = nx.clamp(0.0, 1.0);
                let mut v = ny.clamp(0.0, 1.0);
                if mirror {
                    u = 1.0 - u;
                }
                if flip_vertical {
                    v = 1.0 - v;
                }
                let sx = (src_x0 + u * side).floor() as u32;
                let sy = (src_y0 + v * side).floor() as u32;
                let p = cam.get_pixel(sx.min(cw - 1), sy.min(ch - 1));
                pixels[idx] = egui::Color32::from_rgba_unmultiplied(p[0], p[1], p[2], 255);
            } else {
                pixels[idx] = egui::Color32::from_gray(30);
            }
        }
    }

    egui::ColorImage {
        size: [size, size],
        pixels,
    }
}
