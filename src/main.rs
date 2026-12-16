// Hide the black console window for release builds (debug keeps it for logs).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod bubble;
mod capture;
mod record;
mod settings;

use app::ZoomBagelApp;
use eframe::egui;
use std::sync::Arc;

fn main() -> eframe::Result<()> {
    // The OS releases the lock on exit, including after a crash.
    let _instance = match settings::instance_lock() {
        Ok(Some(lock)) => lock,
        Ok(None) => return Ok(()),
        Err(err) => {
            rfd::MessageDialog::new()
                .set_title("ZoomBagel")
                .set_description(format!("Cannot open ZoomBagel settings: {err}"))
                .show();
            return Ok(());
        }
    };
    // Without this, eframe injects the default egui “e” icon into the taskbar /
    // Dock while the process is running (installer/.ico only show when quit).
    let app_icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
        .expect("assets/icon.png must be a valid PNG");

    // macOS: transparent root GL so the bubble corners are true alpha.
    // Windows: keep the root opaque — transparent + multi-viewport caused an
    // endless DWM window cascade on some machines.
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("ZoomBagel")
        .with_inner_size([440.0, 720.0])
        .with_min_inner_size([380.0, 560.0])
        .with_icon(Arc::new(app_icon));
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
