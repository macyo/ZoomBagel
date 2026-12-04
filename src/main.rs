// Hide the black console window for release builds (debug keeps it for logs).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod bubble;
mod capture;
mod record;
mod settings;

use app::ZoomBerryApp;
use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        // Request an alpha-capable GL config so the webcam bubble viewport can
        // actually be transparent (secondary viewports reuse this config).
        viewport: egui::ViewportBuilder::default()
            .with_title("ZoomBerry")
            .with_inner_size([440.0, 720.0])
            .with_min_inner_size([380.0, 560.0])
            .with_transparent(true),
        ..Default::default()
    };

    eframe::run_native(
        "ZoomBerry",
        options,
        Box::new(|cc| Ok(Box::new(ZoomBerryApp::new(cc)))),
    )
}
