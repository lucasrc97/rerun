//! Development-only screenshots for design review (`--features devshot`).
//!
//! Env vars: RERUN_SHOT=<out.png>, RERUN_THEME=light|dark, RERUN_LANG=en|pt,
//! RERUN_TAB=files|achievements|stats, RERUN_PREVIEW=loading|nosteam|error|empty,
//! RERUN_GAME=<index>, RERUN_DIALOG=delete|apply|settings|restart, RERUN_SELECT=1,
//! RERUN_RESTART_HINT=1, RERUN_SIZE=<w>x<h>.
//! RERUN_REAL=<app id>: use the real Steam library instead of the fictional one, select
//! that game, and wait for its live read before the screenshot.

use eframe::egui;

use crate::app::{Dialog, Preview, RerunApp, Tab, ThemeChoice};
use crate::i18n::Lang;

const SETTLE_FRAMES: u64 = 8;

pub struct DevShot {
    out: std::path::PathBuf,
    requested: bool,
    /// First frame on which the app was ready to be captured.
    ready_since: Option<u64>,
    pub real_app: Option<u32>,
}

impl DevShot {
    pub fn from_env(app: &mut RerunApp, ctx: &egui::Context) -> Option<Self> {
        let out = std::env::var_os("RERUN_SHOT")?.into();
        let var = |k: &str| std::env::var(k).unwrap_or_default();
        app.settings.theme = match var("RERUN_THEME").as_str() {
            "dark" => ThemeChoice::Dark,
            _ => ThemeChoice::Light,
        };
        ctx.set_theme(app.settings.theme.preference());
        app.settings.lang = Some(if var("RERUN_LANG") == "pt" {
            Lang::PtBr
        } else {
            Lang::En
        });
        app.tab = match var("RERUN_TAB").as_str() {
            "achievements" => Tab::Achievements,
            "stats" => Tab::Stats,
            _ => Tab::Files,
        };
        app.preview = match var("RERUN_PREVIEW").as_str() {
            "loading" => Preview::Loading,
            "nosteam" => Preview::NoSteam,
            "error" => Preview::Error,
            "empty" => Preview::Empty,
            _ => Preview::Normal,
        };
        if let Ok(i) = var("RERUN_GAME").parse::<usize>() {
            app.select_game(i);
        }
        if var("RERUN_SELECT") == "1" {
            if let Some(g) = app.current_game() {
                let picks: Vec<String> = g.files.iter().take(2).map(|f| f.path.clone()).collect();
                app.file_selection.extend(picks);
            }
            let ids: Vec<(String, bool)> = app
                .current_game()
                .map(|g| {
                    g.achievements
                        .iter()
                        .take(3)
                        .map(|a| (a.id.clone(), a.unlocked))
                        .collect()
                })
                .unwrap_or_default();
            for (id, orig) in ids {
                app.stage_achievement(&id, orig, !orig);
            }
        }
        if var("RERUN_RESTART_HINT") == "1" {
            app.restart_hint = app.current_game().map(|g| g.app_id);
        }
        app.dialog = match var("RERUN_DIALOG").as_str() {
            "delete" => Some(Dialog::Delete),
            "apply" => Some(Dialog::Apply),
            "settings" => Some(Dialog::Settings),
            "restart" => Some(Dialog::Restart),
            _ => None,
        };
        Some(Self {
            out,
            requested: false,
            ready_since: None,
            real_app: var("RERUN_REAL").parse().ok(),
        })
    }

    pub fn tick(&mut self, ctx: &egui::Context, ready: bool) {
        if ctx.cumulative_frame_nr() == 1
            && let Some((w, h)) = std::env::var("RERUN_SIZE")
                .ok()
                .and_then(|v| {
                    v.split_once('x')
                        .map(|(w, h)| (w.parse().ok(), h.parse().ok()))
                })
                .and_then(|(w, h)| Some((w?, h?)))
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(w, h)));
        }
        let frame = ctx.cumulative_frame_nr();
        if ready && self.ready_since.is_none() {
            self.ready_since = Some(frame);
        }
        let settled = self
            .ready_since
            .is_some_and(|since| frame >= since + SETTLE_FRAMES);
        if !self.requested && settled {
            self.requested = true;
            let out = self.out.clone();
            let ctx2 = ctx.clone();
            let cb = egui::ScreenshotCallback::new(move |img| {
                let [w, h] = img.resolution();
                let bytes: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
                if let Some(buf) = image::RgbaImage::from_raw(w as u32, h as u32, bytes) {
                    let _ = buf.save(&out);
                }
                ctx2.send_viewport_cmd(egui::ViewportCommand::Close);
                ctx2.request_repaint();
            });
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(cb));
        }
        ctx.request_repaint();
    }
}
