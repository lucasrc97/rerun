//! Top bar (Steam status, debug mode, language, theme) and bottom status bar.

use eframe::egui::{self, Align, Layout, RichText, Ui};
use egui_phosphor::regular as icon;

use super::widgets::{self, icon_text, pal, small_muted};
use crate::app::{Dialog, Preview, RerunApp, ThemeChoice};
use crate::i18n::{self, Lang};
use crate::steam::SteamState;

impl RerunApp {
    pub(crate) fn top_bar(&mut self, ui: &mut Ui) {
        let s = self.s();
        let p = pal(ui);
        ui.horizontal_centered(|ui| {
            ui.label(
                RichText::new(icon::GAME_CONTROLLER)
                    .size(crate::theme::font::ICON_BRAND)
                    .color(p.primary),
            );
            ui.label(widgets::headline_md("rerun"));
            ui.add_space(crate::theme::space::MD);

            let state = self.steam_state();
            let (glyph, text, color) = match state {
                SteamState::DebugReady => (icon::PLUGS_CONNECTED, s.steam_debug_ready, p.success),
                SteamState::RunningNoDebug => (icon::WARNING, s.steam_no_debug, p.warning),
                SteamState::NotRunning => (icon::X_CIRCLE, s.steam_not_running, p.error),
                SteamState::NotFound => (icon::X_CIRCLE, s.steam_not_found, p.error),
                SteamState::Restarting => (icon::ARROWS_CLOCKWISE, s.steam_restarting, p.warning),
                SteamState::Checking => (icon::CIRCLE_NOTCH, s.steam_checking, p.on_surface_muted),
            };
            widgets::status_pill(ui, glyph, text, color).on_hover_text(s.steam_debug_tooltip);

            if matches!(state, SteamState::RunningNoDebug | SteamState::NotRunning)
                && ui
                    .button(icon_text(icon::BUG, s.debug_restart_now))
                    .on_hover_text(s.debug_restart_now_hint)
                    .clicked()
            {
                self.request_debug_mode();
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::icon_button(ui, icon::GEAR, s.settings).clicked() {
                    self.dialog = Some(Dialog::Settings);
                }

                let (theme_icon, theme_label) = match self.settings.theme {
                    ThemeChoice::System => (icon::MONITOR, s.theme_system),
                    ThemeChoice::Light => (icon::SUN, s.theme_light),
                    ThemeChoice::Dark => (icon::MOON, s.theme_dark),
                };
                let theme_tip = format!("{}: {theme_label}", s.theme);
                if widgets::icon_button(ui, theme_icon, &theme_tip).clicked() {
                    self.settings.theme = match self.settings.theme {
                        ThemeChoice::System => ThemeChoice::Light,
                        ThemeChoice::Light => ThemeChoice::Dark,
                        ThemeChoice::Dark => ThemeChoice::System,
                    };
                    ui.ctx().set_theme(self.settings.theme.preference());
                }

                let lang = self.lang();
                egui::ComboBox::from_id_salt("lang")
                    .selected_text(icon_text(icon::TRANSLATE, lang.short()))
                    .width(80.0)
                    .show_ui(ui, |ui| {
                        for l in Lang::ALL {
                            if ui.selectable_label(lang == l, l.native_name()).clicked() {
                                self.settings.lang = Some(l);
                            }
                        }
                    })
                    .response
                    .on_hover_text(s.language);

                self.debug_menu(ui);
            });
        });
    }

    fn debug_menu(&mut self, ui: &mut Ui) {
        let s = self.s();
        let marker = self.steam.marker_enabled();
        let has_dir = self.steam.dir().is_some();
        ui.menu_button(icon_text(icon::BUG, s.debug_menu), |ui| {
            ui.set_min_width(320.0);
            if ui
                .button(icon_text(icon::ARROWS_CLOCKWISE, s.debug_restart_now))
                .on_hover_text(s.debug_restart_now_hint)
                .clicked()
            {
                self.request_debug_mode();
                ui.close();
            }
            ui.separator();
            ui.label(small_muted(
                ui,
                if marker {
                    s.debug_permanent_on
                } else {
                    s.debug_permanent_off
                },
            ));
            let (label, enable) = if marker {
                (icon_text(icon::X_CIRCLE, s.debug_disable_permanent), false)
            } else {
                (
                    icon_text(icon::CHECK_CIRCLE, s.debug_enable_permanent),
                    true,
                )
            };
            if ui
                .add_enabled(has_dir, egui::Button::new(label))
                .on_hover_text(s.debug_enable_permanent_hint)
                .clicked()
            {
                self.set_marker(enable);
                ui.close();
            }
            ui.separator();
            ui.checkbox(
                &mut self.settings.auto_debug_on_start,
                s.debug_auto_on_start,
            );
        });
    }

    pub(crate) fn status_bar(&mut self, ui: &mut Ui) {
        let s = self.s();
        let lang = self.lang();
        let p = pal(ui);
        ui.horizontal_centered(|ui| {
            if let Some(game) = self.current_game() {
                ui.label(small_muted(
                    ui,
                    format!("{} {}", s.app_id_hint, game.app_id),
                ));
                ui.separator();
                let used = i18n::format_bytes(game.cloud_used(), lang);
                let text = match game.cloud_quota {
                    Some(q) => format!("{used} / {}", i18n::format_bytes(q, lang)),
                    None => used,
                };
                ui.label(small_muted(ui, icon_text(icon::CLOUD, &text)));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.is_demo() {
                    ui.label(
                        RichText::new(icon_text(icon::INFO, s.demo_badge))
                            .small()
                            .color(p.warning),
                    );
                } else if let Some(job) = &self.job {
                    let text = i18n::fmt(s.job_running, &[("action", self.job_label(job.kind))]);
                    ui.label(small_muted(ui, text));
                    ui.add(egui::Spinner::new());
                } else if let Some(dir) = crate::ops::backups_root()
                    && ui
                        .add(
                            egui::Button::new(small_muted(
                                ui,
                                icon_text(icon::FOLDER_OPEN, s.open_backups),
                            ))
                            // Hover and focus get a frame, so the link shows it is one.
                            .frame(true)
                            .frame_when_inactive(false),
                        )
                        .on_hover_text(dir.display().to_string())
                        .clicked()
                {
                    let _ = std::fs::create_dir_all(&dir);
                    widgets::open_external(&dir.display().to_string());
                }
                if self.preview != Preview::Normal {
                    ui.separator();
                    ui.label(small_muted(
                        ui,
                        format!("{}: {}", s.settings_preview, preview_label(self.preview, s)),
                    ));
                }
            });
        });
    }
}

pub(crate) fn preview_label(p: Preview, s: &i18n::Strings) -> &'static str {
    match p {
        Preview::Normal => s.preview_normal,
        Preview::Loading => s.preview_loading,
        Preview::NoSteam => s.preview_no_steam,
        Preview::Error => s.preview_error,
        Preview::Empty => s.preview_empty,
    }
}
