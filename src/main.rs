// Hide the black console window for release builds (debug keeps it for logs).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod bubble;
mod capture;
mod record;
mod settings;

use app::ZoomBagelApp;
use eframe::egui;

fn main() -> eframe::Result<()> {
    // macOS: transparent root GL so the bubble corners are true alpha.
    // Windows: keep the root opaque - transparent + multi-viewport caused an
    // endless DWM window cascade on some machines.
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("ZoomBagel")
        .with_inner_size([440.0, 720.0])
        .with_min_inner_size([380.0, 560.0]);
    if cfg!(target_os = "macos") {
        viewport = viewport.with_transparent(true);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "ZoomBagel",
        options,
        Box::new(|cc| Ok(Box::new(ZoomBagelApp::new(cc)))),
    )
}
