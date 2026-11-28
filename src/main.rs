// En Windows, no abrir una consola junto a la ventana (sólo en release).
#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

mod app;
mod domain;
mod i18n;
mod storage;
mod ui;

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("StockMain")
            .with_inner_size([1100.0, 700.0])
            .with_min_inner_size([760.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native(
        "StockMain",
        options,
        Box::new(|_cc| Ok(Box::new(app::StockMainApp::new()))),
    )
}
