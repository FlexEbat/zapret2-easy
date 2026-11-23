#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod cmds;
mod domains;
mod explain;
mod i18n;
mod icon;
mod parse;
mod runner;
mod settings;
mod sweep;
mod theme;
mod tray;

fn main() -> eframe::Result<()> {
    let icon = eframe::egui::IconData { rgba: icon::rgba(64), width: 64, height: 64 };
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("zapret2-easy")
            .with_icon(std::sync::Arc::new(icon))
            .with_inner_size([1120.0, 780.0])
            .with_min_inner_size([900.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native("zapret2-easy", options, Box::new(|cc| Box::new(app::App::new(cc))))
}
