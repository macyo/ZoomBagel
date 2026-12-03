// Hide the black console window for release builds (debug keeps it for logs).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod bubble;
mod capture;
mod record;
mod settings;

use app::ZoomzoopApp;
use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Zoomzoop")
            .with_inner_size([440.0, 720.0])
            .with_min_inner_size([380.0, 560.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Zoomzoop",
        options,
        Box::new(|cc| Ok(Box::new(ZoomzoopApp::new(cc)))),
    )
}
