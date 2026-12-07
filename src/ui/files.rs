//! Cloud files tab: toolbar, table or folder view, selection.

use std::collections::BTreeMap;

use eframe::egui::{self, Align, Layout, RichText, Ui};
use egui_extras::{Column, TableBuilder};
use egui_phosphor::regular as icon;

use super::widgets::{self, icon_text, pal, small_muted};
use crate::app::{Dialog, FileView, JobKind, RerunApp, WebState};
use crate::i18n::{self, Strings};
use crate::model::{CloudFile, SyncState};
use crate::ops;
use crate::steam::SteamState;
use crate::theme::{Palette, font, size, space};

const ROW_H: f32 = 30.0;
const SHOW_ROOT_W: f32 = 780.0;

pub(crate) fn sync_badge(
    s: &Strings,
    p: &Palette,
    sync: SyncState,
) -> (&'static str, &'static str, egui::Color32) {
    match sync {
        SyncState::Synced => (icon::CLOUD_CHECK, s.sync_synced, p.success),
        SyncState::LocalOnly => (icon::HARD_DRIVE, s.sync_local_only, p.on_surface_muted),
        SyncState::CloudOnly => (icon::CLOUD_ARROW_DOWN, s.sync_cloud_only, p.primary),
        SyncState::Conflict => (icon::CLOUD_WARNING, s.sync_conflict, p.warning),
        SyncState::Pending => (icon::ARROWS_CLOCKWISE, s.sync_pending, p.warning),
    }
}

fn file_icon(path: &str) -> &'static str {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "bmp" => icon::IMAGE,
        "ini" | "json" | "cfg" | "txt" | "xml" => icon::FILE_TEXT,
        "db" => icon::DATABASE,
        _ => icon::FILE,
    }
}

/// Case-insensitive regex filter, compiled once per frame.
/// An invalid pattern falls back to a plain substring match.
pub(crate) enum FileFilter {
    All,
    Regex(regex::Regex),
    Substring(String),
}

impl FileFilter {
    pub(crate) fn new(pattern: &str) -> Self {
        if pattern.is_empty() {
            return FileFilter::All;
        }
        match regex::RegexBuilder::new(pattern)
            .case_insensitive(true)
            .size_limit(1 << 20)
            .build()
        {
            Ok(re) => FileFilter::Regex(re),
            Err(_) => FileFilter::Substring(pattern.to_lowercase()),
        }
    }

    pub(crate) fn matches(&self, path: &str) -> bool {
        match self {
            FileFilter::All => true,
            FileFilter::Regex(re) => re.is_match(path),
            FileFilter::Substring(sub) => path.to_lowercase().contains(sub),
        }
    }
}

impl RerunApp {
    pub(crate) fn files_tab(&mut self, ui: &mut Ui) {
        let s = self.s();
        let lang = self.lang();
        let p = pal(ui);
        let Some(game) = self.current_game() else {
            return;
        };
        let files: Vec<CloudFile> = game.files.clone();
        let has_files = !files.is_empty();
        let filter = FileFilter::new(&self.file_search);
        let visible: Vec<&CloudFile> = files.iter().filter(|f| filter.matches(&f.path)).collect();
        // Actions only ever apply to files the user can see.
        self.file_selection
            .retain(|key| visible.iter().any(|f| &f.key() == key));
        let selected_n = self.file_selection.len();

        if self.restart_hint.is_some() && self.restart_hint == self.current_game().map(|g| g.app_id)
        {
            let mut restart = false;
            let mut close = false;
            widgets::card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(icon::ARROWS_CLOCKWISE)
                            .color(p.primary)
                            .size(font::ICON_MD),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        close = widgets::icon_button_small(ui, icon::X, s.dismiss).clicked();
                        restart = ui
                            .button(icon_text(icon::ARROWS_CLOCKWISE, s.restart_steam))
                            .clicked();
                        ui.with_layout(
                            Layout::left_to_right(Align::Center).with_main_wrap(true),
                            |ui| {
                                ui.add(
                                    egui::Label::new(widgets::muted(ui, s.restart_banner)).wrap(),
                                );
                            },
                        );
                    });
                });
            });
            if restart {
                // Always confirm: a restart closes games, and Steam may already be in debug mode.
                self.restart_hint = None;
                self.dialog = Some(Dialog::Restart);
            }
            if close {
                self.restart_hint = None;
            }
            ui.add_space(space::SM);
        }

        let web_state = self.current_game().and_then(|g| self.web.get(&g.app_id));
        let login = matches!(web_state, Some(WebState::LoginRequired));
        let reading = matches!(self.current_live(), Some(crate::app::Live::Loading(_)));
        let web_note = match web_state {
            Some(WebState::LoginRequired) => Some(s.web_login_required.to_owned()),
            Some(WebState::Failed(err)) => Some(i18n::fmt(s.web_failed, &[("err", err)])),
            _ => None,
        };
        if let Some(note) = web_note.filter(|_| !self.is_demo()) {
            let mut open = false;
            let mut retry = false;
            widgets::card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(icon::WARNING)
                            .color(p.warning)
                            .size(font::ICON_MD),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if reading {
                            ui.add(egui::Spinner::new());
                        } else {
                            retry = ui
                                .button(icon_text(icon::ARROWS_CLOCKWISE, s.retry))
                                .clicked();
                        }
                        if login {
                            open = ui
                                .button(icon_text(icon::ARROW_SQUARE_OUT, s.open_in_steam))
                                .clicked();
                        }
                        ui.with_layout(
                            Layout::left_to_right(Align::Center).with_main_wrap(true),
                            |ui| {
                                ui.add(egui::Label::new(widgets::muted(ui, &note)).wrap());
                            },
                        );
                    });
                });
            });
            if open {
                // Steam's own browser signs in to the store, which the web list needs.
                widgets::open_external(
                    "steam://openurl/https://store.steampowered.com/account/remotestorage",
                );
            }
            if retry {
                let ctx = ui.ctx().clone();
                self.start_live(&ctx, true);
            }
            ui.add_space(space::SM);
        }

        if self.steam_state() != SteamState::DebugReady && has_files {
            let mut start = false;
            widgets::card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(icon::WARNING)
                            .color(p.warning)
                            .size(font::ICON_MD),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.steam.state() != SteamState::Restarting {
                            start = ui
                                .button(icon_text(icon::BUG, s.debug_restart_now))
                                .clicked();
                        }
                        ui.with_layout(
                            Layout::left_to_right(Align::Center).with_main_wrap(true),
                            |ui| {
                                ui.add(
                                    egui::Label::new(widgets::muted(ui, s.needs_debug_for_files))
                                        .wrap(),
                                );
                            },
                        );
                    });
                });
            });
            if start {
                self.request_debug_mode();
            }
            ui.add_space(space::SM);
        }

        // Toolbar: one row when wide, actions and filters on two rows when narrow.
        let mut action: Option<&'static str> = None;
        // One row only if last frame's action buttons plus the filters fit.
        let filters_min = self.file_filters_fixed_w + widgets::search_field_min_w() + space::SM;
        let wide = ui.available_width() >= self.file_actions_w + filters_min;
        let before = (self.file_actions_w, self.file_filters_fixed_w);
        ui.horizontal(|ui| {
            let start = ui.cursor().left();
            self.file_actions(ui, selected_n, has_files, &mut action);
            self.file_actions_w = ui.cursor().left() - start;
            if wide {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.file_filters(ui, &mut action);
                });
            }
        });
        if !wide {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.file_filters(ui, &mut action);
                });
            });
        }
        if before != (self.file_actions_w, self.file_filters_fixed_w) {
            // Widths changed (language, selection): lay out again with the new sizes.
            ui.ctx().request_repaint();
        }
        if let Some(a) = action {
            let ctx = ui.ctx().clone();
            self.file_action(&ctx, a);
        }
        ui.add_space(space::XS);

        if !has_files {
            widgets::empty_state(
                ui,
                icon::CLOUD_SLASH,
                p.on_surface_muted,
                s.tab_files,
                s.no_cloud_files,
                None,
            );
            return;
        }

        // Keyboard: Ctrl+A selects visible files, Delete asks to delete the selection.
        // Shortcuts work everywhere except while typing in a text field.
        let no_text_focus = !ui.ctx().egui_wants_keyboard_input();
        if no_text_focus && self.dialog.is_none() {
            let select_all = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::A);
            if ui.input_mut(|i| i.consume_shortcut(&select_all)) {
                self.file_selection = visible.iter().map(|f| f.key()).collect();
            }
            if !self.file_selection.is_empty()
                && self.job.is_none()
                && ui.input(|i| i.key_pressed(egui::Key::Delete))
            {
                self.dialog = Some(Dialog::Delete);
            }
        }

        if visible.is_empty() {
            ui.add_space(space::MD);
            ui.label(small_muted(ui, s.no_files_match));
            return;
        }

        // Selection summary line above the list.
        let sel_size: u64 = files
            .iter()
            .filter(|f| self.file_selection.contains(&f.key()))
            .map(|f| f.size)
            .sum();
        ui.horizontal(|ui| {
            let all = visible
                .iter()
                .all(|f| self.file_selection.contains(&f.key()));
            let mut all_box = all;
            if ui.checkbox(&mut all_box, s.select_all).changed() {
                if all_box {
                    self.file_selection.extend(visible.iter().map(|f| f.key()));
                } else {
                    for f in &visible {
                        self.file_selection.remove(&f.key());
                    }
                }
            }
            if selected_n > 0 {
                ui.label(small_muted(
                    ui,
                    s.selected_count
                        .fmt(selected_n, &[("size", &i18n::format_bytes(sel_size, lang))]),
                ));
            }
        });

        match self.file_view {
            FileView::Table => self.files_table(ui, &visible),
            FileView::Tree => self.files_tree(ui, &visible),
        }
    }

    fn files_table(&mut self, ui: &mut Ui, visible: &[&CloudFile]) {
        let s = self.s();
        let lang = self.lang();
        let p = pal(ui);
        let mut toggled: Option<String> = None;
        let show_root = ui.available_width() >= SHOW_ROOT_W;

        let mut table = TableBuilder::new(ui)
            .id_salt("files_table")
            .striped(true)
            .resizable(true)
            .sense(egui::Sense::click())
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::exact(28.0))
            .column(Column::remainder().at_least(160.0).clip(true));
        if show_root {
            table = table.column(Column::auto().at_least(120.0));
        }
        table
            .column(Column::auto().at_least(80.0))
            .column(Column::auto().at_least(130.0))
            .column(Column::exact(124.0))
            .auto_shrink([false, false])
            .header(ROW_H, |mut h| {
                h.col(|_| {});
                let titles = [
                    s.col_name,
                    s.col_root,
                    s.col_size,
                    s.col_modified,
                    s.col_status,
                ];
                for title in titles.into_iter().filter(|t| show_root || *t != s.col_root) {
                    h.col(|ui| {
                        ui.label(
                            RichText::new(title)
                                .strong()
                                .text_style(egui::TextStyle::Button),
                        );
                    });
                }
            })
            .body(|body| {
                body.rows(ROW_H, visible.len(), |mut row| {
                    let f = visible[row.index()];
                    let mut checked = self.file_selection.contains(&f.key());
                    row.set_selected(checked);
                    row.col(|ui| {
                        let r = ui.add(egui::Checkbox::without_text(&mut checked));
                        let name = s.select_file_named.replace("{name}", &f.path);
                        r.widget_info(|| {
                            egui::WidgetInfo::selected(egui::Role::CheckBox, true, checked, &name)
                        });
                        if r.on_hover_text(&f.path).changed() {
                            toggled = Some(f.key());
                        }
                    });
                    row.col(|ui| {
                        ui.label(RichText::new(file_icon(&f.path)).color(p.on_surface_muted));
                        ui.add(widgets::label_widget(&f.path));
                    });
                    if show_root {
                        row.col(|ui| {
                            ui.label(small_muted(ui, f.root.as_str()));
                        });
                    }
                    row.col(|ui| {
                        ui.label(i18n::format_bytes(f.size, lang));
                    });
                    row.col(|ui| {
                        ui.label(small_muted(ui, f.modified.format_datetime(lang)));
                    });
                    row.col(|ui| {
                        let (g, t, c) = sync_badge(s, &p, f.sync);
                        widgets::badge(ui, g, t, c);
                    });
                    if row.response().clicked() {
                        toggled = Some(f.key());
                    }
                });
            });

        if let Some(path) = toggled
            && !self.file_selection.remove(&path)
        {
            self.file_selection.insert(path);
        }
    }

    fn files_tree(&mut self, ui: &mut Ui, visible: &[&CloudFile]) {
        let s = self.s();
        let lang = self.lang();
        let p = pal(ui);
        let mut folders: BTreeMap<&str, Vec<&CloudFile>> = BTreeMap::new();
        for f in visible {
            folders.entry(f.folder()).or_default().push(f);
        }
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (folder, items) in folders {
                    let title = if folder.is_empty() { "/" } else { folder };
                    let size: u64 = items.iter().map(|f| f.size).sum();
                    egui::CollapsingHeader::new(icon_text(
                        icon::FOLDER,
                        &format!(
                            "{title}   ·   {}   ·   {}",
                            items.len(),
                            i18n::format_bytes(size, lang)
                        ),
                    ))
                    .id_salt(("folder", folder))
                    .default_open(true)
                    .show(ui, |ui| {
                        for f in items {
                            ui.horizontal(|ui| {
                                let mut checked = self.file_selection.contains(&f.key());
                                let r = ui.add(egui::Checkbox::without_text(&mut checked));
                                let name = s.select_file_named.replace("{name}", &f.path);
                                r.widget_info(|| {
                                    egui::WidgetInfo::selected(
                                        egui::Role::CheckBox,
                                        true,
                                        checked,
                                        &name,
                                    )
                                });
                                if r.changed() {
                                    if checked {
                                        self.file_selection.insert(f.key());
                                    } else {
                                        self.file_selection.remove(&f.key());
                                    }
                                }
                                ui.label(
                                    RichText::new(file_icon(&f.path)).color(p.on_surface_muted),
                                );
                                ui.label(f.file_name());
                                ui.label(small_muted(ui, i18n::format_bytes(f.size, lang)));
                                let (g, t, c) = sync_badge(s, &p, f.sync);
                                widgets::badge(ui, g, t, c);
                            });
                        }
                    });
                }
            });
    }

    fn file_actions(
        &mut self,
        ui: &mut Ui,
        selected_n: usize,
        has_files: bool,
        action: &mut Option<&'static str>,
    ) {
        let s = self.s();
        // One change at a time: write actions wait for the running one. Upload and
        // Forget need Steam itself; downloads and deletes of Auto-Cloud files don't.
        let idle = self.job.is_none();
        let steam_up = self.steam_up();
        let reason = |base: &'static str, needs_steam: bool, needs_selection: bool| {
            if !idle {
                s.job_busy
            } else if needs_steam && !steam_up {
                s.steam_needed
            } else if needs_selection && selected_n == 0 {
                s.select_files_first
            } else {
                base
            }
        };
        if widgets::tool_button(
            ui,
            icon::UPLOAD_SIMPLE,
            s.upload,
            idle && steam_up,
            reason(s.upload_hint, true, false),
        )
        .clicked()
        {
            *action = Some(s.upload);
        }
        if widgets::tool_button(
            ui,
            icon::DOWNLOAD_SIMPLE,
            s.download,
            idle && selected_n > 0,
            reason("", false, true),
        )
        .clicked()
        {
            *action = Some(s.download);
        }
        if widgets::tool_button(
            ui,
            icon::ARCHIVE,
            s.backup_all,
            has_files && idle,
            reason("", false, false),
        )
        .clicked()
        {
            *action = Some(s.backup_all);
        }
        ui.separator();
        if widgets::tool_button_danger(
            ui,
            icon::TRASH,
            s.delete,
            idle && selected_n > 0,
            reason(s.delete_hint, false, true),
        )
        .clicked()
        {
            self.dialog = Some(Dialog::Delete);
        }
        if widgets::tool_button_danger(
            ui,
            icon::ERASER,
            s.forget,
            idle && steam_up && selected_n > 0,
            reason(s.forget_hint, true, true),
        )
        .clicked()
        {
            self.dialog = Some(Dialog::Forget);
        }
    }

    /// Refresh, view switch and filter, laid out right to left.
    fn file_filters(&mut self, ui: &mut Ui, action: &mut Option<&'static str>) {
        let s = self.s();
        let start = ui.cursor().right();
        if widgets::icon_button(ui, icon::ARROWS_CLOCKWISE, s.refresh).clicked() {
            *action = Some(s.refresh);
        }
        widgets::segmented(
            ui,
            &mut self.file_view,
            &[
                (FileView::Table, icon_text(icon::TABLE, s.view_table)),
                (FileView::Tree, icon_text(icon::TREE_STRUCTURE, s.view_tree)),
            ],
        );
        self.file_filters_fixed_w = start - ui.cursor().right();
        let w = ui.available_width().min(size::SEARCH_MAX_W);
        widgets::search_field(
            ui,
            &mut self.file_search,
            s.search_files,
            w,
            false,
            s.clear_search,
        );
    }

    /// The files the user selected, in the current game.
    pub(crate) fn selected_files(&self) -> Vec<CloudFile> {
        self.current_game()
            .map(|g| {
                g.files
                    .iter()
                    .filter(|f| self.file_selection.contains(&f.key()))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Runs a toolbar action: refresh, upload, download or back up.
    fn file_action(&mut self, ctx: &egui::Context, action: &'static str) {
        let s = self.s();
        if self.is_demo() {
            self.demo_toast(action);
            return;
        }
        if action == s.refresh {
            self.reload_library(ctx);
        } else if action == s.upload {
            let Some(sources) = rfd::FileDialog::new()
                .set_title(s.upload_title)
                .pick_files()
            else {
                return;
            };
            let existing = self
                .current_game()
                .map(|g| g.files.clone())
                .unwrap_or_default();
            if ops::replaced_by_upload(&sources, &existing).is_empty() {
                self.start_upload(ctx, sources);
            } else {
                // Replacing a cloud file is destructive: confirm, naming the files.
                self.pending_upload = sources;
                self.dialog = Some(Dialog::UploadReplace);
            }
        } else if action == s.download {
            let files = self.selected_files();
            let Some(dest) = rfd::FileDialog::new()
                .set_title(s.download_title)
                .pick_folder()
            else {
                return;
            };
            self.start_job(ctx, JobKind::Download, false, move |t| {
                ops::download(t, &files, &dest)
            });
        } else if action == s.backup_all {
            let files = self
                .current_game()
                .map(|g| g.files.clone())
                .unwrap_or_default();
            self.start_job(ctx, JobKind::Backup, false, move |t| ops::backup(t, &files));
        }
    }

    pub(crate) fn start_upload(&mut self, ctx: &egui::Context, sources: Vec<std::path::PathBuf>) {
        let existing = self
            .current_game()
            .map(|g| g.files.clone())
            .unwrap_or_default();
        self.start_job(ctx, JobKind::Upload, false, move |t| {
            ops::upload(t, &sources, &existing)
        });
    }

    /// Demo: applies delete or forget to the mock data and returns the toast text.
    pub(crate) fn apply_file_action(&mut self, delete: bool) -> String {
        let selection = std::mem::take(&mut self.file_selection);
        let n = selection.len();
        if let Some(game) = self.current_game_mut() {
            if delete {
                game.files.retain(|f| !selection.contains(&f.key()));
            } else {
                for f in game
                    .files
                    .iter_mut()
                    .filter(|f| selection.contains(&f.key()))
                {
                    f.sync = SyncState::LocalOnly;
                }
            }
        }
        let s = self.s();
        let label = if delete { s.delete } else { s.forget };
        i18n::fmt(s.demo_action, &[("action", &format!("{label} ({n})"))])
    }
}

#[cfg(test)]
mod tests {
    use super::FileFilter;

    fn matches_filter(path: &str, pattern: &str) -> bool {
        FileFilter::new(pattern).matches(path)
    }

    #[test]
    fn empty_filter_matches_everything() {
        assert!(matches_filter("saves/a.sav", ""));
    }

    #[test]
    fn substring_is_case_insensitive() {
        assert!(matches_filter("Saves/Slot1/World.sav", "slot1"));
        assert!(!matches_filter("saves/slot1/world.sav", "slot2"));
    }

    #[test]
    fn anchors_and_wildcards() {
        assert!(matches_filter("saves/slot1/world.sav", "^saves/"));
        assert!(!matches_filter("config/saves.ini", "^saves/"));
        assert!(matches_filter("saves/slot1/world.sav", ".sav$"));
        assert!(!matches_filter("saves/slot1/world.sav.bak", "\\.sav$"));
        assert!(matches_filter("saves/slot1/world.sav", "^saves/.*world.*$"));
        assert!(!matches_filter(
            "saves/slot1/player.sav",
            "^saves/.*world.*$"
        ));
        assert!(matches_filter("abc", "a.c"));
        assert!(matches_filter("abc", "^abc$"));
        assert!(!matches_filter("abcd", "^abc$"));
    }

    #[test]
    fn invalid_regex_falls_back_to_substring() {
        assert!(matches_filter("a(b.sav", "a(b"));
        assert!(!matches_filter("abc", "a(z"));
    }
}
