// Hide the black console window for release builds (debug keeps it for logs).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod bubble;
mod capture;
mod record;
mod settings;

use app::PloomApp;
use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Ploom")
            .with_inner_size([440.0, 720.0])
            .with_min_inner_size([380.0, 560.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Ploom",
        options,
        Box::new(|cc| Ok(Box::new(PloomApp::new(cc)))),
    )
}
