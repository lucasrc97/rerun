#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
#[cfg(feature = "devshot")]
mod devshot;
mod i18n;
mod mock;
mod model;
mod steam;
mod theme;
mod ui;

use eframe::egui;

fn main() -> eframe::Result {
    #[allow(unused_mut)]
    let mut inner_size = theme::size::WINDOW_DEFAULT;
    #[cfg(feature = "devshot")]
    if let Some((w, h)) = std::env::var("HANGAR_SIZE")
        .ok()
        .and_then(|v| v.split_once('x').map(|(w, h)| (w.parse(), h.parse())))
        .and_then(|(w, h)| Some((w.ok()?, h.ok()?)))
    {
        inner_size = [w, h];
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Hangar")
            .with_app_id("hangar")
            .with_inner_size(inner_size)
            .with_min_inner_size(theme::size::WINDOW_MIN),
        // Screenshots use the requested size, not the last saved window.
        persist_window: !cfg!(feature = "devshot"),
        ..Default::default()
    };
    eframe::run_native(
        "Hangar",
        options,
        Box::new(|cc| Ok(Box::new(app::HangarApp::new(cc)))),
    )
}
