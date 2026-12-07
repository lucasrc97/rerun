//! Confirmation dialogs, settings, and toast notifications.

use eframe::egui::{self, Align, Align2, Frame, Layout, Margin, RichText, Stroke, Ui};
use egui_phosphor::regular as icon;

use super::chrome::preview_label;
use super::widgets::{self, icon_text, pal, small_muted};
use crate::app::{self, Dialog, JobKind, Preview, RerunApp, ThemeChoice, ToastKind};
use crate::i18n::Lang;
use crate::ops;
use crate::theme::{font, radius, space};

const DIALOG_W: f32 = 440.0;

enum Choice {
    None,
    Cancel,
    Confirm,
}

/// Title, body and two buttons. Enter confirms only for non-destructive actions,
/// never on the frame the dialog opened, and never while a button has focus.
#[allow(clippy::too_many_arguments)]
fn confirm_body(
    ui: &mut Ui,
    glyph: &str,
    title: &str,
    body: &str,
    action: &str,
    danger: bool,
    cancel: &str,
    just_opened: bool,
    option: Option<(&str, &str, &mut bool)>,
) -> Choice {
    let p = pal(ui);
    let mut choice = Choice::None;
    ui.set_width(DIALOG_W);
    ui.horizontal(|ui| {
        let color = if danger { p.error } else { p.primary };
        ui.label(RichText::new(glyph).size(font::ICON_LG_UI).color(color));
        ui.label(widgets::headline_md(title));
    });
    ui.add_space(space::XS);
    ui.add(egui::Label::new(widgets::muted(ui, body)).wrap());
    if let Some((label, hint, value)) = option {
        ui.add_space(space::SM);
        ui.checkbox(value, label).on_hover_text(hint);
        ui.label(widgets::small_muted(ui, hint));
    }
    ui.add_space(space::MD);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let confirm = if danger {
            widgets::danger_button(ui, action, true)
        } else {
            widgets::primary_button(ui, action, true)
        };
        if confirm.clicked() {
            choice = Choice::Confirm;
        }
        let cancel_btn = ui.button(cancel);
        if cancel_btn.clicked() {
            choice = Choice::Cancel;
        }
        // Destructive dialogs start with focus on Cancel.
        if danger && ui.memory(|m| m.focused().is_none()) {
            cancel_btn.request_focus();
        }
    });
    let nothing_focused = ui.memory(|m| m.focused().is_none());
    if matches!(choice, Choice::None)
        && !danger
        && !just_opened
        && nothing_focused
        && ui.input(|i| i.key_pressed(egui::Key::Enter))
    {
        choice = Choice::Confirm;
    }
    choice
}

impl RerunApp {
    pub(crate) fn dialogs(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.dialog else {
            self.dialog_opened = None;
            return;
        };
        let frame_nr = ctx.cumulative_frame_nr();
        let opened_at = match self.dialog_opened {
            Some((d, f)) if d == dialog => f,
            _ => {
                self.dialog_opened = Some((dialog, frame_nr));
                frame_nr
            }
        };
        let just_opened = frame_nr == opened_at;
        if just_opened {
            self.dialog_restart = self.settings.restart_after_file_changes;
        }
        let s = self.s();
        let p = crate::theme::palette(ctx);
        let n_files = self.file_selection.len();
        let n_pending = self.pending_count();

        let modal = egui::Modal::new(egui::Id::unique(("dialog", dialog as u8)))
            .frame(
                Frame::new()
                    .fill(p.surface_raised)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(radius::LG)
                    .inner_margin(Margin::same(space::LG as i8)),
            )
            .show(ctx, |ui| match dialog {
                Dialog::Delete => confirm_body(
                    ui,
                    icon::TRASH,
                    &s.confirm_delete_title.fmt(n_files, &[]),
                    s.confirm_delete_body,
                    s.confirm_delete_action,
                    true,
                    s.cancel,
                    just_opened,
                    Some((
                        s.restart_after_changes,
                        s.restart_after_changes_hint,
                        &mut self.dialog_restart,
                    )),
                ),
                Dialog::UploadReplace => {
                    let names = self.pending_upload_replaced();
                    let body =
                        crate::i18n::fmt(s.confirm_upload_body, &[("names", &names.join(", "))]);
                    confirm_body(
                        ui,
                        icon::UPLOAD_SIMPLE,
                        &s.confirm_upload_title.fmt(names.len(), &[]),
                        &body,
                        s.confirm_upload_action,
                        true,
                        s.cancel,
                        just_opened,
                        None,
                    )
                }
                Dialog::Forget => confirm_body(
                    ui,
                    icon::ERASER,
                    &s.confirm_forget_title.fmt(n_files, &[]),
                    s.confirm_forget_body,
                    s.confirm_forget_action,
                    true,
                    s.cancel,
                    just_opened,
                    Some((
                        s.restart_after_changes,
                        s.restart_after_changes_hint,
                        &mut self.dialog_restart,
                    )),
                ),
                Dialog::LockAll => confirm_body(
                    ui,
                    icon::LOCK,
                    s.confirm_lock_all_title,
                    s.confirm_lock_all_body,
                    s.lock_all,
                    true,
                    s.cancel,
                    just_opened,
                    None,
                ),
                Dialog::ResetStats => confirm_body(
                    ui,
                    icon::ARROW_COUNTER_CLOCKWISE,
                    s.confirm_reset_title,
                    if self.settings.allow_stat_decrease {
                        s.confirm_reset_body_all
                    } else {
                        s.confirm_reset_body
                    },
                    s.reset_stats,
                    true,
                    s.cancel,
                    just_opened,
                    None,
                ),
                Dialog::Apply => confirm_body(
                    ui,
                    icon::CHECK_CIRCLE,
                    &s.confirm_apply_title.fmt(n_pending, &[]),
                    s.confirm_apply_body,
                    s.apply_changes,
                    false,
                    s.cancel,
                    just_opened,
                    None,
                ),
                Dialog::Restart => confirm_body(
                    ui,
                    icon::ARROWS_CLOCKWISE,
                    s.confirm_restart_title,
                    s.confirm_restart_body,
                    s.restart_steam,
                    false,
                    s.cancel,
                    just_opened,
                    None,
                ),
                Dialog::Settings => {
                    if self.settings_body(ui) {
                        Choice::Cancel
                    } else {
                        Choice::None
                    }
                }
            });

        let choice = if modal.should_close() {
            Choice::Cancel
        } else {
            modal.inner
        };
        match choice {
            Choice::None => {}
            Choice::Cancel => {
                self.dialog = None;
                self.pending_upload.clear();
            }
            Choice::Confirm => {
                self.dialog = None;
                match dialog {
                    Dialog::Delete => self.finish_file_action(ctx, true),
                    Dialog::Forget => self.finish_file_action(ctx, false),
                    Dialog::LockAll => self.stage_all_achievements(false),
                    Dialog::ResetStats => self.stage_reset_stats(),
                    Dialog::Apply => self.apply_pending(ctx),
                    Dialog::UploadReplace => {
                        let sources = std::mem::take(&mut self.pending_upload);
                        self.start_upload(ctx, sources);
                    }
                    Dialog::Restart => self.restart_steam(),
                    Dialog::Settings => {}
                }
            }
        }
    }

    /// Names of the cloud files the waiting upload would replace.
    fn pending_upload_replaced(&self) -> Vec<String> {
        let existing = self
            .current_game()
            .map(|g| g.files.clone())
            .unwrap_or_default();
        ops::replaced_by_upload(&self.pending_upload, &existing)
    }

    /// Runs delete or forget, saves the restart choice, and shows one toast.
    fn finish_file_action(&mut self, ctx: &egui::Context, delete: bool) {
        self.settings.restart_after_file_changes = self.dialog_restart;
        if !self.is_demo() {
            let files = self.selected_files();
            let kind = if delete {
                JobKind::Delete
            } else {
                JobKind::Forget
            };
            let started = self.start_job(ctx, kind, self.dialog_restart, move |t| {
                if delete {
                    ops::delete(t, &files)
                } else {
                    ops::forget(t, &files)
                }
            });
            if started {
                self.file_selection.clear();
            }
            return;
        }
        let mut text = self.apply_file_action(delete);
        // Phase 1 works on mock data, so a demo delete never closes the real Steam;
        // the banner stays as the reminder either way.
        if self.dialog_restart {
            text = format!("{text} {}", self.s().restart_skipped_demo);
        }
        self.restart_hint = self.current_game().map(|g| g.app_id);
        self.toast(ToastKind::Info, text);
    }

    /// Returns true when the user closes the dialog.
    fn settings_body(&mut self, ui: &mut Ui) -> bool {
        let s = self.s();
        let mut close = false;
        ui.set_width(DIALOG_W + 40.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(icon::GEAR).size(font::ICON_LG_UI));
            ui.label(widgets::headline_md(s.settings));
        });
        ui.add_space(space::SM);

        ui.label(RichText::new(s.settings_general).strong());
        egui::Grid::new("settings_general")
            .num_columns(2)
            .spacing([space::MD, space::SM])
            .show(ui, |ui| {
                ui.label(s.language);
                let lang = self.lang();
                egui::ComboBox::from_id_salt("settings_lang")
                    .selected_text(lang.native_name())
                    .show_ui(ui, |ui| {
                        for l in Lang::ALL {
                            if ui.selectable_label(lang == l, l.native_name()).clicked() {
                                self.settings.lang = Some(l);
                            }
                        }
                    });
                ui.end_row();
                ui.label(s.theme);
                let before = self.settings.theme;
                widgets::segmented(
                    ui,
                    &mut self.settings.theme,
                    &[
                        (
                            ThemeChoice::System,
                            icon_text(icon::MONITOR, s.theme_system),
                        ),
                        (ThemeChoice::Light, icon_text(icon::SUN, s.theme_light)),
                        (ThemeChoice::Dark, icon_text(icon::MOON, s.theme_dark)),
                    ],
                );
                if before != self.settings.theme {
                    ui.ctx().set_theme(self.settings.theme.preference());
                }
                ui.end_row();
            });

        ui.add_space(space::MD);
        ui.label(RichText::new(s.settings_steam).strong());
        egui::Grid::new("settings_steam")
            .num_columns(2)
            .spacing([space::MD, space::SM])
            .show(ui, |ui| {
                ui.label(s.settings_steam_folder);
                match self.steam.dir() {
                    Some(d) => ui.label(RichText::new(d.display().to_string()).monospace()),
                    None => ui.label(small_muted(ui, s.settings_steam_folder_missing)),
                };
                ui.end_row();
                ui.label(s.debug_menu);
                ui.label(small_muted(
                    ui,
                    if self.steam.marker_enabled() {
                        s.debug_permanent_on
                    } else {
                        s.debug_permanent_off
                    },
                ));
                ui.end_row();
            });
        ui.checkbox(
            &mut self.settings.auto_debug_on_start,
            s.debug_auto_on_start,
        );
        ui.checkbox(
            &mut self.settings.restart_after_file_changes,
            s.restart_after_changes,
        )
        .on_hover_text(s.restart_after_changes_hint);
        ui.checkbox(
            &mut self.settings.allow_stat_decrease,
            s.allow_stat_decrease,
        )
        .on_hover_text(s.allow_stat_decrease_hint);
        ui.checkbox(&mut self.settings.live_reads, s.live_reads)
            .on_hover_text(s.live_reads_hint);
        ui.horizontal(|ui| {
            // Line the explanation up with the checkbox text it belongs to.
            ui.add_space(ui.spacing().icon_width + ui.spacing().icon_spacing);
            ui.add(egui::Label::new(small_muted(ui, s.live_reads_hint)).wrap());
        });

        ui.add_space(space::MD);
        ui.label(RichText::new(s.settings_preview).strong());
        ui.label(small_muted(ui, s.settings_preview_hint));
        ui.horizontal_wrapped(|ui| {
            for pv in [
                Preview::Normal,
                Preview::Loading,
                Preview::NoSteam,
                Preview::Error,
                Preview::Empty,
            ] {
                ui.selectable_value(&mut self.preview, pv, preview_label(pv, s));
            }
        });

        ui.add_space(space::LG);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::primary_button(ui, s.close, true).clicked() {
                close = true;
            }
        });
        close
    }

    pub(crate) fn toasts_ui(&mut self, ctx: &egui::Context) {
        self.toasts.retain(|t| !app::toast_expired(t));
        let s = self.s();
        if self.toasts.is_empty() {
            return;
        }
        let p = crate::theme::palette(ctx);
        let mut dismiss: Option<usize> = None;
        let area = egui::Area::new(egui::Id::unique("toasts"))
            .anchor(
                Align2::RIGHT_BOTTOM,
                egui::vec2(-space::MD, -(crate::theme::size::STATUS_BAR + space::MD)),
            )
            .order(egui::Order::Foreground)
            .interactable(true)
            .show(ctx, |ui| {
                ui.set_max_width(crate::theme::size::TOAST_W);
                for (i, t) in self.toasts.iter().enumerate() {
                    let (glyph, color) = match t.kind {
                        ToastKind::Info => (icon::INFO, p.primary),
                        ToastKind::Success => (icon::CHECK_CIRCLE, p.success),
                        ToastKind::Error => (icon::WARNING_CIRCLE, p.error),
                    };
                    Frame::new()
                        .fill(p.surface_raised)
                        .stroke(Stroke::new(1.0, color))
                        .corner_radius(radius::MD)
                        .inner_margin(Margin::same(space::SM as i8 + 2))
                        .shadow(ctx.global_style().visuals.popup_shadow)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(glyph).color(color));
                                ui.add(egui::Label::new(&t.text).wrap());
                                if widgets::icon_button_small(ui, icon::X, s.dismiss).clicked() {
                                    dismiss = Some(i);
                                }
                            });
                        });
                    ui.add_space(space::XS);
                }
            });
        let hovered = area.response.contains_pointer();
        if let Some(i) = dismiss {
            self.toasts.remove(i);
        }
        // Hovering the toasts pauses their timers.
        if hovered {
            let now = std::time::Instant::now();
            for t in &mut self.toasts {
                t.created = now;
            }
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(500));
    }
}
