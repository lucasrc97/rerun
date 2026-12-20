//! Statistics tab: editable values with increment-only rules.

use eframe::egui::{self, Align, Layout, RichText, Ui};
use egui_extras::{Column, TableBuilder};
use egui_phosphor::regular as icon;

use super::widgets::{self, pal, small_muted};
use crate::app::{Dialog, RerunApp};
use crate::i18n;
use crate::model::{Stat, StatValue};
use crate::theme::{size, space};

const ROW_H: f32 = 34.0;

/// Clamps an edit so increment-only stats never go below the stored value, unless
/// `allow_decrease` (a testing setting) lifts the rule.
pub(crate) fn constrain(stat: &Stat, edited: StatValue, allow_decrease: bool) -> StatValue {
    if !stat.increment_only || allow_decrease {
        return edited;
    }
    match (stat.value, edited) {
        (StatValue::Int(orig), StatValue::Int(new)) => StatValue::Int(new.max(orig)),
        (StatValue::Float(orig), StatValue::Float(new)) => StatValue::Float(new.max(orig)),
        _ => stat.value,
    }
}

impl RerunApp {
    pub(crate) fn stats_tab(&mut self, ui: &mut Ui) {
        let s = self.s();
        let p = pal(ui);
        let lang = self.lang();
        let stats: Vec<Stat> = self
            .current_game()
            .map(|g| g.stats.clone())
            .unwrap_or_default()
            .into_iter()
            .map(|mut st| {
                st.value = self.base_stat(&st);
                st
            })
            .collect();
        if stats.is_empty() {
            widgets::empty_state(
                ui,
                icon::CHART_BAR,
                p.on_surface_muted,
                s.tab_stats,
                s.no_stats,
                None,
            );
            return;
        }

        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let can_reset = stats.iter().any(|st| {
                    (!st.increment_only || self.settings.allow_stat_decrease) && !st.protected
                });
                let hint = if can_reset {
                    s.confirm_reset_body
                } else {
                    s.nothing_to_reset
                };
                if widgets::tool_button_danger(
                    ui,
                    icon::ARROW_COUNTER_CLOCKWISE,
                    s.reset_stats,
                    can_reset,
                    hint,
                )
                .clicked()
                {
                    self.dialog = Some(Dialog::ResetStats);
                }
            });
        });

        let allow_decrease = self.settings.allow_stat_decrease;
        let bar_h = if self.pending_count() + self.applying_count() > 0 {
            size::PENDING_BAR_H
        } else {
            0.0
        };
        let mut edits: Vec<(String, StatValue)> = Vec::new();
        let mut reverts: Vec<String> = Vec::new();
        let table_h = ui.available_height() - bar_h;

        ui.allocate_ui(egui::vec2(ui.available_width(), table_h), |ui| {
            TableBuilder::new(ui)
                .id_salt("stats_table")
                .striped(true)
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::remainder().at_least(220.0).clip(true))
                .column(Column::auto().at_least(160.0))
                .column(Column::auto().at_least(90.0))
                .column(Column::auto().at_least(140.0))
                .auto_shrink([false, false])
                .header(ROW_H, |mut h| {
                    for t in [s.col_stat, s.col_value, s.col_type, s.col_flags] {
                        h.col(|ui| {
                            ui.label(
                                RichText::new(t)
                                    .strong()
                                    .text_style(egui::TextStyle::Button),
                            );
                        });
                    }
                })
                .body(|body| {
                    body.rows(ROW_H, stats.len(), |mut row| {
                        let st = &stats[row.index()];
                        let staged = self.pending_stats.get(&st.id).copied();
                        let mut value = staged.unwrap_or(st.value);
                        row.set_selected(staged.is_some());
                        row.col(|ui| {
                            // Steam often has no display name; then show the id once.
                            if st.name == st.id {
                                ui.add(widgets::label_widget(&st.name));
                            } else {
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 0.0;
                                    ui.add(widgets::label_widget(&st.name));
                                    ui.label(small_muted(ui, &st.id));
                                });
                            }
                        });
                        row.col(|ui| {
                            // Server-only stats are shown but cannot be edited.
                            if st.protected {
                                ui.disable();
                            }
                            let changed = match &mut value {
                                StatValue::Int(v) => ui
                                    .add(egui::DragValue::new(v).speed(1.0))
                                    .on_hover_text(&st.name)
                                    .on_disabled_hover_text(s.protected_hint)
                                    .changed(),
                                StatValue::Float(v) => ui
                                    .add(
                                        egui::DragValue::new(v)
                                            .speed(0.1)
                                            .max_decimals(2)
                                            .custom_formatter(|n, _| {
                                                format!("{n:.2}")
                                                    .replace('.', &lang.decimal_sep().to_string())
                                            })
                                            .custom_parser(|t| i18n::parse_decimal(t, lang)),
                                    )
                                    .on_hover_text(&st.name)
                                    .on_disabled_hover_text(s.protected_hint)
                                    .changed(),
                            };
                            if changed {
                                edits.push((st.id.clone(), constrain(st, value, allow_decrease)));
                            }
                            if staged.is_some()
                                && widgets::icon_button_small(
                                    ui,
                                    icon::ARROW_COUNTER_CLOCKWISE,
                                    s.discard,
                                )
                                .clicked()
                            {
                                reverts.push(st.id.clone());
                            }
                        });
                        row.col(|ui| {
                            let t = match st.value {
                                StatValue::Int(_) => s.stat_int,
                                StatValue::Float(_) => s.stat_float,
                            };
                            ui.label(small_muted(ui, t));
                        });
                        row.col(|ui| {
                            if st.protected {
                                widgets::badge(ui, icon::SHIELD, s.protected, p.on_surface_muted)
                                    .on_hover_text(s.protected_hint);
                            }
                            if st.increment_only {
                                widgets::badge(
                                    ui,
                                    icon::LOCK_SIMPLE,
                                    s.increment_only,
                                    p.on_surface_muted,
                                )
                                .on_hover_text(s.increment_only_hint);
                            }
                        });
                    });
                });
        });

        for (id, v) in edits {
            let original = stats.iter().find(|st| st.id == id).map(|st| st.value);
            if Some(v) == original {
                self.pending_stats.remove(&id);
            } else {
                self.pending_stats.insert(id, v);
            }
        }
        for id in reverts {
            self.pending_stats.remove(&id);
        }
        ui.add_space(space::XS);
        self.pending_bar(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stat(value: StatValue, increment_only: bool) -> Stat {
        Stat {
            id: "S".into(),
            name: "S".into(),
            value,
            increment_only,
            protected: false,
        }
    }

    #[test]
    fn increment_only_never_decreases() {
        let st = stat(StatValue::Int(10), true);
        assert_eq!(constrain(&st, StatValue::Int(5), false), StatValue::Int(10));
        assert_eq!(
            constrain(&st, StatValue::Int(15), false),
            StatValue::Int(15)
        );
        let f = stat(StatValue::Float(2.5), true);
        assert_eq!(
            constrain(&f, StatValue::Float(1.0), false),
            StatValue::Float(2.5)
        );
    }

    #[test]
    fn testing_setting_lets_increment_only_decrease() {
        let st = stat(StatValue::Int(10), true);
        assert_eq!(constrain(&st, StatValue::Int(5), true), StatValue::Int(5));
    }

    #[test]
    fn free_stats_accept_any_value() {
        let st = stat(StatValue::Int(10), false);
        assert_eq!(
            constrain(&st, StatValue::Int(-3), false),
            StatValue::Int(-3)
        );
    }
}
