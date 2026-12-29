// DR1XXCode — native Rust desktop coding assistant.
//
// A lightweight egui rewrite of the olliEcode desktop UI with a softer dark
// Slate theme, a built-in opencode free-model picker and two independent WARP
// cards:
//   * WARP Direct     — classic saved-profile tunnel
//   * WARP Direct V2  — fresh IP, probe-session verification, used-IP ledger
//
// Source code: https://github.com/noname7771488nn-gif/DR1XXCode (open-source under the MIT license).

#![cfg_attr(windows, windows_subsystem = "windows")]

mod api;
mod app;
mod context;
mod engine;
mod sound;
mod updater;
mod vpn;
mod warp;
mod warp_ops;
mod winfix;
mod worker;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_decorations(false)
            .with_inner_size([1280.0, 680.0])
            .with_min_inner_size([1020.0, 620.0])
            .with_position([0.0, 0.0])
            .with_title("DR1XXCode"),
        ..Default::default()
    };
    eframe::run_native(
        "DR1XXCode",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
