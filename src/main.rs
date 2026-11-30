#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

mod app;
#[allow(dead_code)] // rows arrive with slices 6 to 15
mod catalog;
mod cmds;
mod domains;
mod explain;
mod i18n;
mod icon;
#[allow(dead_code)] // compiler, importer and describe arrive with slices 7 and 16
mod model;
mod parse;
mod runner;
mod settings;
mod sweep;
mod theme;
mod tray;
mod ui;

const USAGE: &str = "usage: zapret2-easy [--version | --help]";

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None => {}
        Some("--version") => {
            println!(
                "zapret2-easy {} (settings schema {})",
                env!("CARGO_PKG_VERSION"),
                model::storage::SCHEMA
            );
            std::process::exit(0);
        }
        Some("--help") => {
            println!("{USAGE}");
            std::process::exit(0);
        }
        Some(other) => {
            eprintln!("unknown option: {other}\n{USAGE}");
            std::process::exit(2);
        }
    }
    let icon = eframe::egui::IconData {
        rgba: icon::rgba(64),
        width: 64,
        height: 64,
    };
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("zapret2-easy")
            .with_icon(std::sync::Arc::new(icon))
            .with_inner_size([1120.0, 780.0])
            .with_min_inner_size([900.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "zapret2-easy",
        options,
        Box::new(|cc| Box::new(app::App::new(cc))),
    )
}
