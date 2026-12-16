//! macOS display capture that drops ZoomBagel windows from the frame.
//!
//! xcap uses `OptionAll`, which can still grab ordered-out / transparent GL
//! windows (settings "ghost"). We capture on-screen windows, then for every
//! window owned by this process we re-capture *below* that window and paste
//! it over the ghost region.

use anyhow::{anyhow, Context, Result};
use image::RgbaImage;
use std::os::raw::c_void;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct CgPoint {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct CgSize {
    width: f64,
    height: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct CgRect {
    origin: CgPoint,
    size: CgSize,
}

type CgDirectDisplayId = u32;
type CgWindowId = u32;
type CgWindowListOption = u32;
type CgWindowImageOption = u32;
type CgImageRef = *const c_void;
type CgDataProviderRef = *const c_void;
type CfDataRef = *const c_void;
type CfArrayRef = *const c_void;
type CfDictionaryRef = *const c_void;
type CfStringRef = *const c_void;
type CfNumberRef = *const c_void;
type CfTypeRef = *const c_void;

const K_CG_WINDOW_LIST_OPTION_ON_SCREEN_ONLY: CgWindowListOption = 1 << 0;
const K_CG_WINDOW_LIST_OPTION_ON_SCREEN_BELOW_WINDOW: CgWindowListOption = 1 << 2;
const K_CG_WINDOW_IMAGE_DEFAULT: CgWindowImageOption = 0;
const K_CG_NULL_WINDOW_ID: CgWindowId = 0;
const K_CF_NUMBER_INT_TYPE: i32 = 9;

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    static kCGWindowNumber: CfStringRef;
    static kCGWindowOwnerPID: CfStringRef;
    static kCGWindowBounds: CfStringRef;

    fn CGGetActiveDisplayList(
        max_displays: u32,
        active_displays: *mut CgDirectDisplayId,
        display_count: *mut u32,
    ) -> i32;
    fn CGDisplayBounds(display: CgDirectDisplayId) -> CgRect;
    fn CGWindowListCopyWindowInfo(
        list_option: CgWindowListOption,
        relative_to_window: CgWindowId,
    ) -> CfArrayRef;
    fn CGWindowListCreateImage(
        screen_bounds: CgRect,
        list_option: CgWindowListOption,
        window_id: CgWindowId,
        image_option: CgWindowImageOption,
    ) -> CgImageRef;
    fn CGRectMakeWithDictionaryRepresentation(dict: CfDictionaryRef, rect: *mut CgRect) -> u8;
    fn CGImageGetWidth(image: CgImageRef) -> usize;
    fn CGImageGetHeight(image: CgImageRef) -> usize;
    fn CGImageGetBytesPerRow(image: CgImageRef) -> usize;
    fn CGImageGetDataProvider(image: CgImageRef) -> CgDataProviderRef;
    fn CGDataProviderCopyData(provider: CgDataProviderRef) -> CfDataRef;
    fn CGImageRelease(image: CgImageRef);
    // macOS 10.15+ — prompt / probe Screen Recording (TCC).
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRequestScreenCaptureAccess() -> bool;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFDataGetLength(the_data: CfDataRef) -> isize;
    fn CFDataGetBytePtr(the_data: CfDataRef) -> *const u8;
    fn CFRelease(cf: CfTypeRef);
    fn CFArrayGetCount(the_array: CfArrayRef) -> isize;
    fn CFArrayGetValueAtIndex(the_array: CfArrayRef, idx: isize) -> *const c_void;
    fn CFDictionaryGetValue(the_dict: CfDictionaryRef, key: *const c_void) -> *const c_void;
    fn CFNumberGetValue(number: CfNumberRef, the_type: i32, value_ptr: *mut c_void) -> u8;
}

struct OwnWindow {
    id: CgWindowId,
    bounds: CgRect,
}

const ACCESS_HELP: &str = "Allow ZoomBagel in System Settings → Privacy & Security → Screen & System Audio Recording. Choose Quit & Reopen, then press Record again.";

pub fn screen_access_granted() -> bool {
    unsafe { CGPreflightScreenCaptureAccess() }
}

// A worker starting capture must never present a prompt after the countdown.
pub fn ensure_screen_capture_access() -> Result<()> {
    anyhow::ensure!(screen_access_granted(), ACCESS_HELP);
    Ok(())
}

#[derive(Default)]
pub struct ScreenPermission {
    requested: bool,
}

impl ScreenPermission {
    pub fn before_countdown(&mut self) -> Result<()> {
        self.check(screen_access_granted(), || {
            // The system dialog may stay open while the user visits Settings.
            std::thread::Builder::new()
                .name("screen-permission".into())
                .spawn(|| unsafe { CGRequestScreenCaptureAccess() })
                .context("Could not request screen recording access")?;
            Ok(())
        })
    }

    fn check(&mut self, granted: bool, request: impl FnOnce() -> Result<()>) -> Result<()> {
        if granted {
            anyhow::ensure!(
                !self.requested,
                "Screen recording is enabled. Quit and reopen ZoomBagel, then press Record again."
            );
            return Ok(());
        }
        if !self.requested {
            request()?;
            self.requested = true;
        }
        Err(anyhow!(ACCESS_HELP))
    }
}

#[test]
fn permission_blocks_countdown_until_reopened() {
    let mut access = ScreenPermission::default();
    let mut prompts = 0;
    for granted in [false, false, true] {
        assert!(access
            .check(granted, || {
                prompts += 1;
                Ok(())
            })
            .is_err());
    }
    assert_eq!(prompts, 1);
    let mut reopened = ScreenPermission::default();
    assert!(reopened
        .check(true, || panic!("already authorized"))
        .is_ok());
    assert!(reopened.check(false, || Ok(())).is_err());
}

/// Capture a display by active-display list index, omitting ZoomBagel windows.
pub fn capture_display(index: usize) -> Result<(RgbaImage, i32, i32)> {
    let mut displays = [0u32; 32];
    let mut count = 0u32;
    let rc = unsafe { CGGetActiveDisplayList(32, displays.as_mut_ptr(), &mut count) };
    if rc != 0 {
        return Err(anyhow!("CGGetActiveDisplayList failed ({rc})"));
    }
    let display = *displays
        .get(index)
        .ok_or_else(|| anyhow!("display {index} not found"))?;
    if display == 0 && index >= count as usize {
        return Err(anyhow!("display {index} not found"));
    }

    let bounds = unsafe { CGDisplayBounds(display) };
    let mut img = capture_rect(
        bounds,
        K_CG_WINDOW_LIST_OPTION_ON_SCREEN_ONLY,
        K_CG_NULL_WINDOW_ID,
    )
    .context("CGWindowListCreateImage")?;

    // Replace any of our own windows with whatever is behind them.
    for win in our_on_screen_windows()? {
        if !rects_intersect(bounds, win.bounds) {
            continue;
        }
        let patch_bounds = intersection(bounds, win.bounds);
        if patch_bounds.size.width < 1.0 || patch_bounds.size.height < 1.0 {
            continue;
        }
        let Ok(patch) = capture_rect(
            patch_bounds,
            K_CG_WINDOW_LIST_OPTION_ON_SCREEN_BELOW_WINDOW,
            win.id,
        ) else {
            continue;
        };
        blit_patch(&mut img, &patch, bounds, patch_bounds);
    }

    let x = bounds.origin.x as i32;
    let y = bounds.origin.y as i32;
    Ok((img, x, y))
}

fn our_on_screen_windows() -> Result<Vec<OwnWindow>> {
    unsafe {
        let our_pid = std::process::id() as i64;
        let info =
            CGWindowListCopyWindowInfo(K_CG_WINDOW_LIST_OPTION_ON_SCREEN_ONLY, K_CG_NULL_WINDOW_ID);
        if info.is_null() {
            return Err(anyhow!("CGWindowListCopyWindowInfo returned null"));
        }

        let mut out = Vec::new();
        let count = CFArrayGetCount(info);
        for i in 0..count {
            let dict = CFArrayGetValueAtIndex(info, i) as CfDictionaryRef;
            if dict.is_null() {
                continue;
            }
            let Some(pid) = cf_number_i64(CFDictionaryGetValue(
                dict,
                kCGWindowOwnerPID as *const c_void,
            )) else {
                continue;
            };
            if pid != our_pid {
                continue;
            }
            let Some(id) =
                cf_number_i64(CFDictionaryGetValue(dict, kCGWindowNumber as *const c_void))
            else {
                continue;
            };
            let bounds_dict =
                CFDictionaryGetValue(dict, kCGWindowBounds as *const c_void) as CfDictionaryRef;
            if bounds_dict.is_null() {
                continue;
            }
            let mut rect = CgRect::default();
            if CGRectMakeWithDictionaryRepresentation(bounds_dict, &mut rect) == 0 {
                continue;
            }
            out.push(OwnWindow {
                id: id as CgWindowId,
                bounds: rect,
            });
        }
        CFRelease(info);
        Ok(out)
    }
}

fn capture_rect(
    bounds: CgRect,
    list_option: CgWindowListOption,
    window_id: CgWindowId,
) -> Result<RgbaImage> {
    unsafe {
        let cg_image =
            CGWindowListCreateImage(bounds, list_option, window_id, K_CG_WINDOW_IMAGE_DEFAULT);
        if cg_image.is_null() {
            return Err(anyhow!("CGWindowListCreateImage returned null"));
        }
        let image = rgba_from_cg_image(cg_image)?;
        CGImageRelease(cg_image);
        Ok(image)
    }
}

unsafe fn rgba_from_cg_image(cg_image: CgImageRef) -> Result<RgbaImage> {
    let width = CGImageGetWidth(cg_image);
    let height = CGImageGetHeight(cg_image);
    let bytes_per_row = CGImageGetBytesPerRow(cg_image);
    let provider = CGImageGetDataProvider(cg_image);
    if provider.is_null() {
        return Err(anyhow!("CGImage data provider missing"));
    }
    let data_ref = CGDataProviderCopyData(provider);
    if data_ref.is_null() {
        return Err(anyhow!("CGDataProviderCopyData failed"));
    }

    let len = CFDataGetLength(data_ref) as usize;
    let ptr = CFDataGetBytePtr(data_ref);
    let data = std::slice::from_raw_parts(ptr, len);

    let mut buffer = Vec::with_capacity(width * height * 4);
    for row in data.chunks_exact(bytes_per_row) {
        buffer.extend_from_slice(&row[..width * 4]);
    }
    for bgra in buffer.chunks_exact_mut(4) {
        bgra.swap(0, 2);
    }

    CFRelease(data_ref as CfTypeRef);

    RgbaImage::from_raw(width as u32, height as u32, buffer)
        .ok_or_else(|| anyhow!("RgbaImage::from_raw failed"))
}

fn cf_number_i64(ptr: *const c_void) -> Option<i64> {
    if ptr.is_null() {
        return None;
    }
    unsafe {
        let mut v64: i64 = 0;
        if CFNumberGetValue(
            ptr as CfNumberRef,
            4, // kCFNumberSInt64Type
            &mut v64 as *mut i64 as *mut c_void,
        ) != 0
        {
            return Some(v64);
        }
        let mut v32: i32 = 0;
        if CFNumberGetValue(
            ptr as CfNumberRef,
            K_CF_NUMBER_INT_TYPE,
            &mut v32 as *mut i32 as *mut c_void,
        ) != 0
        {
            return Some(v32 as i64);
        }
        None
    }
}

fn rects_intersect(a: CgRect, b: CgRect) -> bool {
    let ax2 = a.origin.x + a.size.width;
    let ay2 = a.origin.y + a.size.height;
    let bx2 = b.origin.x + b.size.width;
    let by2 = b.origin.y + b.size.height;
    a.origin.x < bx2 && ax2 > b.origin.x && a.origin.y < by2 && ay2 > b.origin.y
}

fn intersection(a: CgRect, b: CgRect) -> CgRect {
    let x1 = a.origin.x.max(b.origin.x);
    let y1 = a.origin.y.max(b.origin.y);
    let x2 = (a.origin.x + a.size.width).min(b.origin.x + b.size.width);
    let y2 = (a.origin.y + a.size.height).min(b.origin.y + b.size.height);
    CgRect {
        origin: CgPoint { x: x1, y: y1 },
        size: CgSize {
            width: (x2 - x1).max(0.0),
            height: (y2 - y1).max(0.0),
        },
    }
}

/// Paste `patch` (captured at `patch_bounds`) into `full` (captured at `full_bounds`).
/// Quartz rects are bottom-left origin (points); image buffers are top-left pixels
/// and may be retina-scaled (2x), so we convert with the capture's pixel scale.
fn blit_patch(full: &mut RgbaImage, patch: &RgbaImage, full_bounds: CgRect, patch_bounds: CgRect) {
    let fw = full.width() as i64;
    let fh = full.height() as i64;
    if full_bounds.size.width < 1.0 || full_bounds.size.height < 1.0 {
        return;
    }
    let scale_x = fw as f64 / full_bounds.size.width;
    let scale_y = fh as f64 / full_bounds.size.height;

    let full_h = full_bounds.size.height;
    // Top-left of patch within the full image, in pixels.
    let dst_x = ((patch_bounds.origin.x - full_bounds.origin.x) * scale_x).round() as i64;
    let dst_y_top = ((full_bounds.origin.y + full_h
        - (patch_bounds.origin.y + patch_bounds.size.height))
        * scale_y)
        .round() as i64;

    let pw = patch.width() as i64;
    let ph = patch.height() as i64;
    // If retina scaling differs slightly between captures, sample nearest.
    let expected_w = (patch_bounds.size.width * scale_x).round().max(1.0) as i64;
    let expected_h = (patch_bounds.size.height * scale_y).round().max(1.0) as i64;

    for dy_i in 0..expected_h {
        let dy = dst_y_top + dy_i;
        if dy < 0 || dy >= fh {
            continue;
        }
        let sy = if expected_h > 1 {
            (dy_i * ph) / expected_h
        } else {
            0
        };
        for dx_i in 0..expected_w {
            let dx = dst_x + dx_i;
            if dx < 0 || dx >= fw {
                continue;
            }
            let sx = if expected_w > 1 {
                (dx_i * pw) / expected_w
            } else {
                0
            };
            if sx < 0 || sy < 0 || sx >= pw || sy >= ph {
                continue;
            }
            full.put_pixel(dx as u32, dy as u32, *patch.get_pixel(sx as u32, sy as u32));
        }
    }
}
