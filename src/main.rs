#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod dump;
mod game;
mod rules;
mod unity;

use std::path::Path;

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [cmd, dir] = &args[..] {
        if cmd == "dump" {
            if let Err(e) = dump::run(Path::new(dir)) {
                eprintln!("failed: {e}");
                std::process::exit(1);
            }
            return Ok(());
        }
    }
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_title("phasmo").with_inner_size([980.0, 720.0]).with_min_inner_size([300.0, 220.0]),
        ..Default::default()
    };
    eframe::run_native("phasmo", options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}
