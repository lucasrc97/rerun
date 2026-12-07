//! Achievements tab: filter, sort, staged lock/unlock, and the shared pending-changes bar.

use eframe::egui::{self, Align, Frame, Layout, Margin, RichText, Stroke, Ui};
use egui_phosphor::regular as icon;

use super::widgets::{self, icon_text, pal, small_muted};
use crate::app::{AchFilter, AchSort, Dialog, JobKind, RerunApp, ToastKind};
use crate::i18n;
use crate::model::{Achievement, Date, StatValue};
use crate::ops;
use crate::theme::{radius, size, space};

const RARITY_W: f32 = 170.0;
const TOOLBAR_ONE_ROW_W: f32 = 900.0;

impl RerunApp {
    fn effective_unlocked(&self, a: &Achievement) -> bool {
        self.pending_ach.get(&a.id).copied().unwrap_or(a.unlocked)
    }

    /// Stages a new state; staging the original state removes the change.
    pub(crate) fn stage_achievement(&mut self, id: &str, original: bool, unlocked: bool) {
        if unlocked == original {
            self.pending_ach.remove(id);
        } else {
            self.pending_ach.insert(id.to_owned(), unlocked);
        }
    }

    pub(crate) fn stage_all_achievements(&mut self, unlocked: bool) {
        let items: Vec<(String, bool)> = self
            .current_game()
            .map(|g| {
                g.achievements
                    .iter()
                    .filter(|a| !a.protected)
                    .map(|a| (a.id.clone(), a.unlocked))
                    .collect()
            })
            .unwrap_or_default();
        for (id, original) in items {
            self.stage_achievement(&id, original, unlocked);
        }
    }

    pub(crate) fn achievements_tab(&mut self, ui: &mut Ui) {
        let s = self.s();
        let p = pal(ui);
        let Some(game) = self.current_game() else {
            return;
        };
        if game.achievements.is_empty() {
            widgets::empty_state(
                ui,
                icon::TROPHY,
                p.on_surface_muted,
                s.tab_achievements,
                s.no_achievements,
                None,
            );
            return;
        }
        let total = game.achievements.len();
        let unlocked_now = game
            .achievements
            .iter()
            .filter(|a| self.effective_unlocked(a))
            .count();

        let wide = ui.available_width() >= TOOLBAR_ONE_ROW_W;
        ui.horizontal(|ui| {
            self.ach_filters(ui, total, unlocked_now);
            if wide {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.ach_actions(ui, total, unlocked_now);
                });
            }
        });
        if !wide {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.ach_actions(ui, total, unlocked_now);
                });
            });
        }
        ui.add_space(space::XS);

        let q = self.ach_search.to_lowercase();
        let mut list: Vec<Achievement> = self
            .current_game()
            .map(|g| g.achievements.clone())
            .unwrap_or_default()
            .into_iter()
            .filter(|a| {
                let state = self.effective_unlocked(a);
                (q.is_empty()
                    || a.name.to_lowercase().contains(&q)
                    || a.description.to_lowercase().contains(&q)
                    || a.id.to_lowercase().contains(&q))
                    && match self.ach_filter {
                        AchFilter::All => true,
                        AchFilter::Unlocked => state,
                        AchFilter::Locked => !state,
                    }
            })
            .collect();
        match self.ach_sort {
            AchSort::Name => list.sort_by_key(|a| a.name.to_lowercase()),
            AchSort::Rarity => list.sort_by(|a, b| {
                // Rarest first; unknown rarity last.
                let ka = a.global_percent.unwrap_or(f32::INFINITY);
                let kb = b.global_percent.unwrap_or(f32::INFINITY);
                ka.total_cmp(&kb)
            }),
            AchSort::State => {
                list.sort_by_key(|a| (!self.effective_unlocked(a), a.name.to_lowercase()))
            }
        }

        let bar_h = if self.pending_count() > 0 {
            size::PENDING_BAR_H
        } else {
            0.0
        };
        egui::ScrollArea::vertical()
            .max_height(ui.available_height() - bar_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if list.is_empty() {
                    ui.add_space(space::MD);
                    ui.label(small_muted(ui, s.no_achievements_match));
                }
                for a in &list {
                    self.achievement_row(ui, a);
                }
            });
        self.pending_bar(ui);
    }

    fn ach_filters(&mut self, ui: &mut Ui, total: usize, unlocked_now: usize) {
        let s = self.s();
        widgets::segmented(
            ui,
            &mut self.ach_filter,
            &[
                (AchFilter::All, format!("{}  {total}", s.ach_all)),
                (
                    AchFilter::Unlocked,
                    format!(
                        "{}  {unlocked_now}",
                        icon_text(icon::LOCK_OPEN, s.ach_unlocked)
                    ),
                ),
                (
                    AchFilter::Locked,
                    format!(
                        "{}  {}",
                        icon_text(icon::LOCK, s.ach_locked),
                        total - unlocked_now
                    ),
                ),
            ],
        );
        egui::ComboBox::from_id_salt("ach_sort")
            .selected_text(format!(
                "{}: {}",
                s.sort_by,
                match self.ach_sort {
                    AchSort::Name => s.sort_name,
                    AchSort::Rarity => s.sort_rarity,
                    AchSort::State => s.sort_state,
                }
            ))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.ach_sort, AchSort::Name, s.sort_name);
                ui.selectable_value(&mut self.ach_sort, AchSort::Rarity, s.sort_rarity);
                ui.selectable_value(&mut self.ach_sort, AchSort::State, s.sort_state);
            });
    }

    /// Lock all, unlock all and search, laid out right to left.
    fn ach_actions(&mut self, ui: &mut Ui, _total: usize, _unlocked_now: usize) {
        let s = self.s();
        // Protected achievements never change, so they don't count for the bulk actions.
        let (can_lock, can_unlock) = self
            .current_game()
            .map(|g| {
                let free = g.achievements.iter().filter(|a| !a.protected);
                let unlocked = free.clone().filter(|a| a.unlocked).count();
                (unlocked > 0, unlocked < free.count())
            })
            .unwrap_or((false, false));
        if widgets::tool_button_danger(
            ui,
            icon::LOCK,
            s.lock_all,
            can_lock,
            if can_lock {
                s.confirm_lock_all_title
            } else {
                s.only_protected_left
            },
        )
        .clicked()
        {
            self.dialog = Some(Dialog::LockAll);
        }
        if widgets::tool_button(
            ui,
            icon::LOCK_OPEN,
            s.unlock_all,
            can_unlock,
            if can_unlock {
                ""
            } else {
                s.only_protected_left
            },
        )
        .clicked()
        {
            self.stage_all_achievements(true);
        }
        let w = ui.available_width().min(size::SEARCH_MAX_W);
        widgets::search_field(
            ui,
            &mut self.ach_search,
            s.search_achievements,
            w,
            false,
            s.clear_search,
        );
    }

    fn achievement_row(&mut self, ui: &mut Ui, a: &Achievement) {
        let s = self.s();
        let lang = self.lang();
        let p = pal(ui);
        let dark = ui.visuals().dark_mode;
        let state = self.effective_unlocked(a);
        let pending = self.pending_ach.contains_key(&a.id);
        let mut new_state = state;

        Frame::new()
            .fill(p.surface_raised)
            .stroke(Stroke::new(1.0, if pending { p.primary } else { p.border }))
            .corner_radius(radius::MD)
            .inner_margin(Margin::same(space::SM as i8 + 2))
            .outer_margin(Margin {
                bottom: space::XS as i8 + 2,
                ..Margin::ZERO
            })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (glyph, color) = if state {
                        (icon::TROPHY, p.success)
                    } else {
                        (icon::LOCK_SIMPLE, p.on_surface_muted)
                    };
                    let (rect, _) = ui.allocate_exact_size(
                        egui::Vec2::splat(size::ICON_ROW),
                        egui::Sense::hover(),
                    );
                    ui.painter()
                        .rect_filled(rect, radius::MD, crate::theme::tint(color, dark));
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        glyph,
                        egui::FontId::proportional(20.0),
                        color,
                    );

                    // Leave room for the rarity block and the switch so long text truncates.
                    let side_w = size::TOGGLE[0] + RARITY_W + space::SM * 3.0;
                    let text_w = (ui.available_width() - side_w).max(size::FIELD_TEXT_MIN_W);
                    ui.vertical(|ui| {
                        ui.set_max_width(text_w);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.horizontal(|ui| {
                            ui.add(widgets::label_widget(RichText::new(&a.name).strong()));
                            if a.hidden {
                                widgets::badge(ui, icon::EYE_SLASH, s.hidden, p.on_surface_muted);
                            }
                            if a.protected {
                                widgets::badge(ui, icon::SHIELD, s.protected, p.on_surface_muted)
                                    .on_hover_text(s.protected_hint);
                            }
                            if pending {
                                let (g, t) = if state {
                                    (icon::LOCK_OPEN, s.will_unlock)
                                } else {
                                    (icon::LOCK, s.will_lock)
                                };
                                widgets::badge(ui, g, t, p.primary);
                            }
                        });
                        ui.add(widgets::label_widget(widgets::muted(ui, &a.description)))
                            .on_hover_text(&a.description);
                        ui.label(small_muted(ui, &a.id));
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let mut label = format!(
                            "{}: {}",
                            a.name,
                            if state { s.ach_unlocked } else { s.ach_locked }
                        );
                        if a.protected {
                            // Screen readers hear why the switch is disabled.
                            label = format!("{label}, {}", s.protected);
                        }
                        // Server-only achievements cannot be changed (SAM's rule).
                        ui.add_enabled_ui(!a.protected, |ui| {
                            widgets::toggle(ui, &mut new_state, &label)
                                .on_disabled_hover_text(s.protected_hint);
                        });
                        ui.add_space(space::SM);
                        let block = egui::vec2(RARITY_W, size::ICON_ROW);
                        ui.allocate_ui_with_layout(block, Layout::top_down(Align::Min), |ui| {
                            ui.spacing_mut().item_spacing.y = space::XS;
                            if let Some(pct) = a.global_percent {
                                let rarity =
                                    i18n::fmt(s.rarity, &[("p", &i18n::format_percent(pct, lang))]);
                                ui.label(small_muted(ui, rarity));
                                widgets::progress(ui, pct / 100.0, p.primary, RARITY_W);
                            }
                            if let (true, Some(date)) = (a.unlocked && !pending, a.unlocked_at) {
                                ui.label(small_muted(
                                    ui,
                                    i18n::fmt(s.unlocked_on, &[("date", &date.format_date(lang))]),
                                ));
                            }
                        });
                    });
                });
            });

        if new_state != state {
            self.stage_achievement(&a.id, a.unlocked, new_state);
        }
    }

    /// Bottom bar with the count of staged changes, shared by achievements and stats.
    pub(crate) fn pending_bar(&mut self, ui: &mut Ui) {
        let n = self.pending_count();
        if n == 0 {
            return;
        }
        let s = self.s();
        let p = pal(ui);
        ui.add_space(space::XS);
        Frame::new()
            .fill(p.surface_raised)
            .stroke(Stroke::new(1.0, p.primary))
            .corner_radius(radius::MD)
            .inner_margin(Margin::same(space::SM as i8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new(icon::INFO).color(p.primary));
                    ui.label(RichText::new(s.pending_changes.fmt(n, &[])).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        // One change at a time; the button waits for the running one.
                        let busy = self.job.is_some();
                        let steam_up = self.steam_up();
                        let apply = widgets::primary_button(
                            ui,
                            &icon_text(icon::CHECK, s.apply_changes),
                            !busy && steam_up,
                        )
                        .on_disabled_hover_text(if busy {
                            s.job_busy
                        } else {
                            s.steam_needed
                        });
                        if apply.clicked() {
                            self.dialog = Some(Dialog::Apply);
                        }
                        if ui
                            .button(icon_text(icon::ARROW_COUNTER_CLOCKWISE, s.discard))
                            .clicked()
                        {
                            self.pending_ach.clear();
                            self.pending_stats.clear();
                            let t = s.changes_discarded;
                            self.toast(ToastKind::Info, t);
                        }
                    });
                });
            });
    }

    /// Sends staged changes to Steam; they stay staged until Steam confirms. In the demo,
    /// writes them into the mock data.
    pub(crate) fn apply_pending(&mut self, ctx: &egui::Context) {
        if !self.is_demo() {
            let ach: Vec<(String, bool)> = self
                .pending_ach
                .iter()
                .map(|(k, v)| (k.clone(), *v))
                .collect();
            let stats: Vec<(String, StatValue)> = self
                .pending_stats
                .iter()
                .map(|(k, v)| (k.clone(), *v))
                .collect();
            self.start_job(ctx, JobKind::Apply, false, move |t| {
                ops::apply(t, &ach, &stats)
            });
            return;
        }
        let ach = std::mem::take(&mut self.pending_ach);
        let stats = std::mem::take(&mut self.pending_stats);
        if let Some(game) = self.current_game_mut() {
            for a in game.achievements.iter_mut() {
                if let Some(&state) = ach.get(&a.id) {
                    a.unlocked = state;
                    a.unlocked_at = state.then_some(Date::new(2026, 12, 7, 12, 0));
                }
            }
            for st in game.stats.iter_mut() {
                if let Some(&v) = stats.get(&st.id) {
                    st.value = v;
                }
            }
        }
        let t = self.s().changes_applied;
        self.toast(ToastKind::Success, t);
    }

    pub(crate) fn stage_reset_stats(&mut self) {
        let items: Vec<(String, StatValue)> = self
            .current_game()
            .map(|g| {
                g.stats
                    .iter()
                    .filter(|st| {
                        (!st.increment_only || self.settings.allow_stat_decrease) && !st.protected
                    })
                    .map(|st| (st.id.clone(), st.value))
                    .collect()
            })
            .unwrap_or_default();
        for (id, value) in items {
            let zero = match value {
                StatValue::Int(_) => StatValue::Int(0),
                StatValue::Float(_) => StatValue::Float(0.0),
            };
            if zero == value {
                self.pending_stats.remove(&id);
            } else {
                self.pending_stats.insert(id, zero);
            }
        }
    }
}
