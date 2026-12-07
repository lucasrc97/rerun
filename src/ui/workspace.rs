//! Workspace: game header, tabs, and the empty, loading and error states.

use eframe::egui::{self, Align, Layout, RichText, Ui};
use egui_phosphor::regular as icon;

use super::widgets::{self, icon_text, pal, small_muted};
use crate::app::{HangarApp, Preview, Tab};
use crate::i18n;
use crate::steam::SteamState;
use crate::theme::{size, space};

impl HangarApp {
    pub(crate) fn workspace(&mut self, ui: &mut Ui) {
        let s = self.s();
        let p = pal(ui);

        // Phase 1 shows this screen only in the design preview, so the mock data stays
        // reviewable without Steam; the backend phase will drive it from the real state.
        if matches!(
            self.steam_state(),
            SteamState::NotRunning | SteamState::NotFound
        ) && self.preview == Preview::NoSteam
        {
            if widgets::empty_state(
                ui,
                icon::PLUGS,
                p.error,
                s.steam_required_title,
                s.steam_required_body,
                Some(&icon_text(icon::BUG, s.start_steam_debug)),
            ) {
                self.request_debug_mode();
            }
            return;
        }
        if self.preview == Preview::Loading {
            widgets::loading_state(ui, s.loading);
            return;
        }
        if self.preview == Preview::Error {
            if widgets::empty_state(
                ui,
                icon::WARNING_CIRCLE,
                p.error,
                s.error_title,
                s.error_body,
                Some(&icon_text(icon::ARROWS_CLOCKWISE, s.retry)),
            ) {
                self.preview = Preview::Normal;
            }
            return;
        }
        if self.current_game().is_none() {
            widgets::empty_state(
                ui,
                icon::GAME_CONTROLLER,
                p.on_surface_muted,
                s.select_game_title,
                s.select_game_body,
                None,
            );
            return;
        }

        self.game_header(ui);
        ui.add_space(space::SM);
        self.tabs(ui);
        ui.add_space(space::SM);

        match self.tab {
            Tab::Files => self.files_tab(ui),
            Tab::Achievements => self.achievements_tab(ui),
            Tab::Stats => self.stats_tab(ui),
        }
    }

    fn game_header(&mut self, ui: &mut Ui) {
        let s = self.s();
        let lang = self.lang();
        let p = pal(ui);
        let Some(game) = self.current_game() else {
            return;
        };
        let mut open_store = false;

        let compact = ui.available_width() < size::COMPACT_W;
        let block_w = if compact { 180.0 } else { 200.0 };
        // (glyph, title, value, fraction, color) in reading order.
        let mut blocks: Vec<(&str, &str, String, f32, egui::Color32)> = Vec::new();
        if game.cloud_quota > 0 {
            let used = game.cloud_used();
            let frac = used as f32 / game.cloud_quota as f32;
            let color = if frac > 0.9 { p.warning } else { p.primary };
            let value = format!(
                "{} / {}",
                i18n::format_bytes(used, lang),
                i18n::format_bytes(game.cloud_quota, lang)
            );
            blocks.push((icon::CLOUD, s.cloud_usage, value, frac, color));
        }
        if !game.achievements.is_empty() {
            let total = game.achievements.len();
            let done = game.unlocked_count();
            let value = format!("{done} / {total}");
            blocks.push((
                icon::TROPHY,
                s.achievements_progress,
                value,
                done as f32 / total as f32,
                p.success,
            ));
        }

        widgets::card(ui, |ui| {
            ui.horizontal(|ui| {
                widgets::avatar(ui, game, size::AVATAR_LG);
                ui.add_space(space::XS);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = space::XS;
                    ui.add(widgets::label_widget(RichText::new(&game.name).heading()));
                    ui.horizontal_wrapped(|ui| {
                        ui.label(small_muted(
                            ui,
                            icon_text(icon::HASH, &game.app_id.to_string()),
                        ));
                        ui.label(small_muted(
                            ui,
                            icon_text(
                                icon::CLOCK,
                                &i18n::fmt(
                                    s.playtime_hours,
                                    &[("n", &game.playtime_hours.to_string())],
                                ),
                            ),
                        ));
                        if ui
                            .add(
                                egui::Button::new(small_muted(
                                    ui,
                                    icon_text(icon::ARROW_SQUARE_OUT, s.open_store_page),
                                ))
                                .frame(false),
                            )
                            .clicked()
                        {
                            open_store = true;
                        }
                    });
                    if compact && !blocks.is_empty() {
                        ui.add_space(space::XS);
                        ui.horizontal(|ui| {
                            for (g, t, v, f, c) in &blocks {
                                stat_block(ui, g, t, v, *f, *c, block_w);
                                ui.add_space(space::MD);
                            }
                        });
                    }
                });

                if !compact {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        for (g, t, v, f, c) in blocks.iter().rev() {
                            stat_block(ui, g, t, v, *f, *c, block_w);
                            ui.add_space(space::MD);
                        }
                    });
                }
            });
        });

        if open_store {
            self.demo_toast(s.open_store_page);
        }
    }

    fn tabs(&mut self, ui: &mut Ui) {
        let s = self.s();
        let Some(game) = self.current_game() else {
            return;
        };
        let counts = (game.files.len(), game.achievements.len(), game.stats.len());
        let p = pal(ui);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space::MD;
            for (tab, glyph, label, count) in [
                (Tab::Files, icon::CLOUD, s.tab_files, counts.0),
                (
                    Tab::Achievements,
                    icon::TROPHY,
                    s.tab_achievements,
                    counts.1,
                ),
                (Tab::Stats, icon::CHART_BAR, s.tab_stats, counts.2),
            ] {
                if widgets::tab(ui, self.tab == tab, glyph, label, Some(count)).clicked() {
                    self.tab = tab;
                }
            }
        });
        let r = ui.min_rect();
        ui.painter().hline(
            r.x_range(),
            ui.cursor().top() - space::SM / 2.0,
            egui::Stroke::new(1.0, p.border),
        );
    }
}

fn stat_block(
    ui: &mut Ui,
    glyph: &str,
    title: &str,
    value: &str,
    frac: f32,
    color: egui::Color32,
    width: f32,
) {
    ui.allocate_ui(egui::vec2(width, 52.0), |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = space::XS;
            ui.label(small_muted(ui, icon_text(glyph, title)));
            ui.label(RichText::new(value).strong());
            widgets::progress(ui, frac, color, width);
        });
    });
}
