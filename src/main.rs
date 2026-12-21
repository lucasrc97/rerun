#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod cdp;
#[cfg(feature = "devshot")]
mod devshot;
mod i18n;
mod library;
mod live;
#[cfg_attr(not(feature = "devshot"), allow(dead_code))]
mod mock;
mod model;
mod ops;
mod queue;
mod steam;
mod theme;
mod ui;
mod vdf;

use eframe::egui;

fn main() -> eframe::Result {
    #[allow(unused_mut)]
    let mut inner_size = theme::size::WINDOW_DEFAULT;
    #[cfg(feature = "devshot")]
    if let Some((w, h)) = std::env::var("RERUN_SIZE")
        .ok()
        .and_then(|v| v.split_once('x').map(|(w, h)| (w.parse(), h.parse())))
        .and_then(|(w, h)| Some((w.ok()?, h.ok()?)))
    {
        inner_size = [w, h];
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("rerun")
            .with_app_id("rerun")
            .with_inner_size(inner_size)
            .with_min_inner_size(theme::size::WINDOW_MIN),
        // Screenshots use the requested size, not the last saved window.
        persist_window: !cfg!(feature = "devshot"),
        ..Default::default()
    };
    eframe::run_native(
        "rerun",
        options,
        Box::new(|cc| Ok(Box::new(app::RerunApp::new(cc)))),
    )
}
