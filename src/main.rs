// Hide the black console window for release builds (debug keeps it for logs).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod bubble;
mod capture;
#[cfg(target_os = "macos")]
mod installer;
mod record;
mod settings;

use app::ZipBagelApp;
use eframe::egui;

fn main() -> eframe::Result<()> {
    #[cfg(target_os = "macos")]
    if installer::handle_launch() {
        return Ok(());
    }
    // The OS releases the lock on exit, including after a crash.
    let _instance = match settings::instance_lock() {
        Ok(Some(lock)) => lock,
        Ok(None) => return Ok(()),
        Err(err) => {
            rfd::MessageDialog::new()
                .set_title("ZipBagel")
                .set_description(format!("Cannot open ZipBagel settings: {err}"))
                .show();
            return Ok(());
        }
    };
    let app_icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
        .expect("assets/icon.png must be a valid PNG");
    let options = eframe::NativeOptions {
        // Request an alpha-capable GL config so the webcam bubble viewport can
        // actually be transparent (secondary viewports reuse this config).
        viewport: egui::ViewportBuilder::default()
            .with_title("ZipBagel")
            .with_inner_size([440.0, 720.0])
            .with_min_inner_size([380.0, 560.0])
            .with_transparent(true)
            .with_icon(app_icon),
        ..Default::default()
    };

    eframe::run_native(
        "ZipBagel",
        options,
        Box::new(|cc| Ok(Box::new(ZipBagelApp::new(cc)))),
    )
}
