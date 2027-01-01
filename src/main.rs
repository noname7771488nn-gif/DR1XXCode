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
mod desktop;
mod engine;
mod paste;
mod provider;
mod sound;
mod updater;
mod vpn;
mod warp;
mod warp_ops;
mod winfix;
mod worker;

use eframe::egui;

fn main() -> eframe::Result<()> {
    // Headless stdio MCP server for desktop control: the engine spawns
    // `DR1XXCode.exe --desktop-mcp` and talks JSON-RPC over stdin/stdout.
    // Must be handled before any GUI / eframe initialization.
    if std::env::args().skip(1).any(|a| a == "--desktop-mcp") {
        desktop::run_mcp_server();
        return Ok(());
    }
    // Test hook: lets a second, isolated instance run side by side (own
    // window title, own data dir) without touching the user's running app.
    let title = std::env::var("DR1XXCODE_WINDOW_TITLE").unwrap_or_else(|_| "DR1XXCode".to_string());
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/DR1XXCode.png"))
        .expect("bundled DR1XXCode icon");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_decorations(false)
            .with_inner_size([1280.0, 680.0])
            .with_min_inner_size([1020.0, 620.0])
            .with_position([0.0, 0.0])
            .with_icon(icon)
            .with_title(title.clone()),
        ..Default::default()
    };
    eframe::run_native(
        &title,
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
