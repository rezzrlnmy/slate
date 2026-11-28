#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod engine;
mod platform;
mod ui;

use std::path::PathBuf;

use app::SlateApp;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    for arg in &args {
        if arg == "--version" || arg == "-V" {
            println!("slate {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        if arg == "--help" || arg == "-h" {
            println!(
                "Slate {} — Ultra-lightweight native Rust multitasking text editor\n\n\
                 USAGE:\n  slate [OPTIONS] [FILES_OR_DIR...]\n\n\
                 OPTIONS:\n  -h, --help       Print help\n  -V, --version    Print version",
                env!("CARGO_PKG_VERSION")
            );
            return Ok(());
        }
    }

    let startup_paths: Vec<PathBuf> = args
        .into_iter()
        .filter(|a| !a.starts_with('-'))
        .map(PathBuf::from)
        .collect();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([640.0, 400.0])
            .with_drag_and_drop(true)
            .with_title("Slate"),
        ..Default::default()
    };

    eframe::run_native(
        "Slate",
        options,
        Box::new(|cc| Ok(Box::new(SlateApp::new(cc, startup_paths)))),
    )
}
