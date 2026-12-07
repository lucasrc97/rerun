//! Library sidebar: search, filter and the game list.

use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, Sense, Stroke, Ui};
use egui_phosphor::regular as icon;

use super::widgets::{self, icon_text, pal, small_muted};
use crate::app::{GameFilter, LibraryLoad, RerunApp};
use crate::theme::{radius, size, space};

impl RerunApp {
    pub(crate) fn sidebar(&mut self, ui: &mut Ui) {
        let s = self.s();
        ui.label(widgets::headline_md(s.library));
        ui.add_space(space::XS);
        let width = ui.available_width();
        widgets::search_field(
            ui,
            &mut self.game_search,
            s.search_games,
            width,
            self.focus_search,
            s.clear_search,
        );
        ui.add_space(space::XS);
        widgets::segmented(
            ui,
            &mut self.game_filter,
            &[
                (GameFilter::All, s.filter_all.to_owned()),
                (GameFilter::Cloud, icon_text(icon::CLOUD, s.filter_cloud)),
                (
                    GameFilter::Achievements,
                    icon_text(icon::TROPHY, s.filter_achievements),
                ),
            ],
        );
        ui.add_space(space::SM);

        let query = self.game_search.to_lowercase();
        let visible: Vec<usize> = self
            .games
            .iter()
            .enumerate()
            .filter(|(_, g)| {
                (query.is_empty()
                    || g.name.to_lowercase().contains(&query)
                    || g.app_id.to_string().contains(&query))
                    && match self.game_filter {
                        GameFilter::All => true,
                        GameFilter::Cloud => !g.files.is_empty(),
                        GameFilter::Achievements => !g.achievements.is_empty(),
                    }
            })
            .map(|(i, _)| i)
            .collect();

        egui::Panel::bottom("library_footer")
            .frame(egui::Frame::new().inner_margin(Margin::symmetric(0, space::SM as i8)))
            .show_separator_line(true)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let edit = egui::TextEdit::singleline(&mut self.app_id_input)
                        .hint_text(s.app_id_hint)
                        .desired_width((ui.available_width() - 150.0).max(60.0))
                        .char_limit(10);
                    let r = ui.add(edit);
                    self.app_id_input.retain(|c| c.is_ascii_digit());
                    // One lookup at a time, and only once the library is there to add to.
                    let busy = self.app_id_load.is_some();
                    let ready = matches!(self.library_load, LibraryLoad::Done);
                    let valid =
                        !busy && ready && self.app_id_input.parse::<u32>().is_ok_and(|id| id > 0);
                    let go = ui
                        .add_enabled(
                            valid,
                            egui::Button::new(icon_text(icon::PLUS, s.add_app_id)),
                        )
                        .on_disabled_hover_text(if ready {
                            s.app_id_hint
                        } else {
                            s.loading_library
                        })
                        .clicked()
                        || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                    if go && valid {
                        if let Ok(id) = self.app_id_input.parse::<u32>() {
                            let ctx = ui.ctx().clone();
                            self.open_app_id(&ctx, id);
                        }
                        self.app_id_input.clear();
                    }
                });
                if matches!(self.library_load, LibraryLoad::Loading(_))
                    || self.app_id_load.is_some()
                {
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new());
                        ui.label(small_muted(ui, s.loading));
                    });
                } else {
                    ui.label(small_muted(ui, s.games_count.fmt(self.games.len(), &[])));
                }
            });

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if visible.is_empty() && matches!(self.library_load, LibraryLoad::Done) {
                    ui.add_space(space::MD);
                    ui.label(small_muted(ui, s.no_games_match));
                }
                for i in visible.iter().copied() {
                    if self.game_row(ui, i).clicked() {
                        self.select_game(i);
                    }
                }
            });
    }

    fn game_row(&self, ui: &mut Ui, index: usize) -> egui::Response {
        let s = self.s();
        let p = pal(ui);
        let game = &self.games[index];
        let selected = self.selected == Some(index);
        let dark = ui.visuals().dark_mode;

        let frame = Frame::new()
            .fill(if selected {
                crate::theme::tint(p.primary, dark)
            } else {
                Color32::TRANSPARENT
            })
            .stroke(if selected {
                Stroke::new(1.0, p.primary)
            } else {
                Stroke::NONE
            })
            .corner_radius(CornerRadius::same(radius::MD))
            .inner_margin(Margin::same(space::SM as i8 - 2));

        let inner = frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                widgets::avatar(ui, game, size::AVATAR_SM);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.add(widgets::label_widget(RichText::new(&game.name).strong()));
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = space::SM;
                        if !game.files.is_empty() {
                            ui.label(small_muted(
                                ui,
                                icon_text(icon::CLOUD, &s.files_short.fmt(game.files.len(), &[])),
                            ));
                        }
                        if !game.achievements.is_empty() {
                            ui.label(small_muted(
                                ui,
                                icon_text(
                                    icon::TROPHY,
                                    &format!(
                                        "{}/{}",
                                        game.unlocked_count(),
                                        game.achievements.len()
                                    ),
                                ),
                            ));
                        }
                    });
                });
            });
        });
        let response = ui.interact(
            inner.response.rect,
            ui.scope_id().with(("game", index)),
            Sense::click(),
        );
        if response.hovered() && !selected {
            ui.painter().rect_stroke(
                inner.response.rect,
                CornerRadius::same(radius::MD),
                Stroke::new(1.0, p.border),
                egui::StrokeKind::Inside,
            );
        }
        widgets::focus_ring(ui, &response);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, selected, &game.name)
        });
        response
    }
}
