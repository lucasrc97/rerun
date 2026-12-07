//! Application state and the top-level layout.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use eframe::egui::{self, CentralPanel, Frame, Margin, Panel, Stroke, ThemePreference};
use serde::{Deserialize, Serialize};

use crate::i18n::{Lang, Strings};
use crate::mock;
use crate::model::{Game, StatValue};
use crate::steam::{SteamMonitor, SteamState};
use crate::theme::{self, size, space};

const TOAST_DURATION: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeChoice {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeChoice {
    pub fn preference(self) -> ThemePreference {
        match self {
            ThemeChoice::System => ThemePreference::System,
            ThemeChoice::Light => ThemePreference::Light,
            ThemeChoice::Dark => ThemePreference::Dark,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub lang: Option<Lang>,
    pub theme: ThemeChoice,
    pub auto_debug_on_start: bool,
    /// Offer (checked by default) to restart Steam after deleting or forgetting files.
    pub restart_after_file_changes: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            lang: None,
            theme: ThemeChoice::System,
            auto_debug_on_start: false,
            restart_after_file_changes: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Files,
    Achievements,
    Stats,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preview {
    Normal,
    Loading,
    NoSteam,
    Error,
    Empty,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameFilter {
    All,
    Cloud,
    Achievements,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AchFilter {
    All,
    Unlocked,
    Locked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AchSort {
    Name,
    Rarity,
    State,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileView {
    Table,
    Tree,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialog {
    Delete,
    Forget,
    LockAll,
    ResetStats,
    Apply,
    Restart,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

pub struct Toast {
    pub text: String,
    pub kind: ToastKind,
    pub created: Instant,
}

pub struct HangarApp {
    pub settings: Settings,
    pub steam: SteamMonitor,
    pub games: Vec<Game>,
    pub empty_game: Game,
    pub selected: Option<usize>,
    pub tab: Tab,
    pub preview: Preview,

    pub game_search: String,
    pub game_filter: GameFilter,
    pub app_id_input: String,

    pub file_search: String,
    pub file_view: FileView,
    pub file_selection: BTreeSet<String>,
    /// Width of the file action buttons, measured each frame for the toolbar layout.
    pub file_actions_w: f32,
    /// Width of the refresh button and view switch, measured each frame.
    pub file_filters_fixed_w: f32,

    pub ach_search: String,
    pub ach_filter: AchFilter,
    pub ach_sort: AchSort,

    /// Staged achievement states, keyed by achievement id, for the selected game.
    pub pending_ach: BTreeMap<String, bool>,
    /// Staged statistic values, keyed by stat id, for the selected game.
    pub pending_stats: BTreeMap<String, StatValue>,

    pub dialog: Option<Dialog>,
    /// App ID whose files tab shows the "restart Steam to finish" banner.
    pub restart_hint: Option<u32>,
    /// The restart checkbox of the open Delete or Forget dialog; saved only on confirm.
    pub dialog_restart: bool,
    /// The dialog last drawn and the frame it opened on, to ignore the key that opened it.
    pub dialog_opened: Option<(Dialog, u64)>,
    pub toasts: Vec<Toast>,
    pub focus_search: bool,
    auto_debug_checked: bool,
    #[cfg(feature = "devshot")]
    devshot: Option<crate::devshot::DevShot>,
}

impl HangarApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut fonts = egui::FontDefinitions::default();
        egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
        cc.egui_ctx.set_fonts(fonts);
        theme::install(&cc.egui_ctx);

        let settings: Settings = cc
            .storage
            .and_then(|s| eframe::get_value(s, eframe::APP_KEY))
            .unwrap_or_default();
        cc.egui_ctx.set_theme(settings.theme.preference());

        let ctx = cc.egui_ctx.clone();
        let steam = SteamMonitor::start(move || ctx.request_repaint());

        #[allow(unused_mut)]
        let mut app = Self {
            settings,
            steam,
            games: mock::games(),
            empty_game: mock::empty_game(),
            selected: Some(0),
            tab: Tab::Files,
            preview: Preview::Normal,
            game_search: String::new(),
            game_filter: GameFilter::All,
            app_id_input: String::new(),
            file_search: String::new(),
            file_view: FileView::Table,
            file_selection: BTreeSet::new(),
            file_actions_w: 520.0,
            file_filters_fixed_w: 260.0,
            ach_search: String::new(),
            ach_filter: AchFilter::All,
            ach_sort: AchSort::Name,
            pending_ach: BTreeMap::new(),
            pending_stats: BTreeMap::new(),
            dialog: None,
            restart_hint: None,
            dialog_restart: true,
            dialog_opened: None,
            toasts: Vec::new(),
            focus_search: false,
            auto_debug_checked: false,
            #[cfg(feature = "devshot")]
            devshot: None,
        };
        #[cfg(feature = "devshot")]
        {
            app.devshot = crate::devshot::DevShot::from_env(&mut app, &cc.egui_ctx);
            if app.devshot.is_some() {
                // Screenshots must not restart the real Steam client.
                app.auto_debug_checked = true;
            }
        }
        app
    }

    pub fn lang(&self) -> Lang {
        self.settings.lang.unwrap_or_else(system_lang)
    }

    pub fn s(&self) -> &'static Strings {
        self.lang().strings()
    }

    /// The game the workspace shows, honoring the design preview.
    pub fn current_game(&self) -> Option<&Game> {
        if self.preview == Preview::Empty {
            return Some(&self.empty_game);
        }
        self.selected.and_then(|i| self.games.get(i))
    }

    pub fn current_game_mut(&mut self) -> Option<&mut Game> {
        if self.preview == Preview::Empty {
            return Some(&mut self.empty_game);
        }
        self.selected.and_then(|i| self.games.get_mut(i))
    }

    /// Steam state, overridden by the design preview.
    pub fn steam_state(&self) -> SteamState {
        match self.preview {
            Preview::NoSteam => SteamState::NotRunning,
            _ => self.steam.state(),
        }
    }

    pub fn pending_count(&self) -> usize {
        self.pending_ach.len() + self.pending_stats.len()
    }

    pub fn select_game(&mut self, index: usize) {
        if self.selected != Some(index) {
            self.selected = Some(index);
            self.file_selection.clear();
            self.pending_ach.clear();
            self.pending_stats.clear();
            self.file_search.clear();
            self.ach_search.clear();
        }
    }

    pub fn toast(&mut self, kind: ToastKind, text: impl Into<String>) {
        self.toasts.push(Toast {
            text: text.into(),
            kind,
            created: Instant::now(),
        });
    }

    pub fn demo_toast(&mut self, action: &str) {
        let text = crate::i18n::fmt(self.s().demo_action, &[("action", action)]);
        self.toast(ToastKind::Info, text);
    }

    pub fn set_marker(&mut self, enabled: bool) {
        let s = self.s();
        match self.steam.set_marker(enabled) {
            Ok(()) => {
                let text = if enabled {
                    s.debug_marker_created
                } else {
                    s.debug_marker_removed
                };
                self.toast(ToastKind::Success, text);
            }
            Err(err) => {
                let text = crate::i18n::fmt(s.debug_marker_failed, &[("err", &err)]);
                self.toast(ToastKind::Error, text);
            }
        }
    }

    pub fn restart_steam(&mut self) {
        self.steam.restart_in_debug();
        let text = self.s().restart_started;
        self.toast(ToastKind::Info, text);
    }

    /// Opens Steam in debug mode: starts it directly only when it is known to be closed,
    /// and asks first in every other state, since a restart closes running games.
    pub fn request_debug_mode(&mut self) {
        match self.steam.state() {
            SteamState::NotRunning => self.restart_steam(),
            SteamState::DebugReady | SteamState::Restarting => {}
            SteamState::RunningNoDebug | SteamState::Checking | SteamState::NotFound => {
                self.dialog = Some(Dialog::Restart)
            }
        }
    }

    fn handle_steam_errors(&mut self) {
        if let Some(err) = self.steam.take_error() {
            let text = crate::i18n::fmt(self.s().restart_failed, &[("err", &err)]);
            self.toast(ToastKind::Error, text);
        }
    }

    fn auto_debug(&mut self) {
        if self.auto_debug_checked {
            return;
        }
        let state = self.steam.state();
        if state == SteamState::Checking {
            return;
        }
        self.auto_debug_checked = true;
        if self.settings.auto_debug_on_start
            && matches!(state, SteamState::RunningNoDebug | SteamState::NotRunning)
        {
            self.restart_steam();
        }
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let find = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::F);
        if ctx.input_mut(|i| i.consume_shortcut(&find)) {
            self.focus_search = true;
        }
    }
}

fn system_lang() -> Lang {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()))
        .map(|v| Lang::from_locale(&v))
        .or_else(windows_lang)
        .unwrap_or_default()
}

#[cfg(windows)]
fn windows_lang() -> Option<Lang> {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Control Panel\International")
        .ok()?;
    let name: String = key.get_value("LocaleName").ok()?;
    Some(Lang::from_locale(&name))
}

#[cfg(not(windows))]
fn windows_lang() -> Option<Lang> {
    None
}

impl eframe::App for HangarApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_steam_errors();
        self.auto_debug();
        self.shortcuts(&ctx);
        let p = theme::palette(&ctx);

        Panel::top("top_bar")
            .exact_size(size::TOP_BAR)
            .frame(
                Frame::new()
                    .fill(p.surface_raised)
                    .stroke(Stroke::new(1.0, p.border))
                    .inner_margin(Margin::symmetric(space::MD as i8, 0)),
            )
            .show(ui, |ui| self.top_bar(ui));

        Panel::bottom("status_bar")
            .exact_size(size::STATUS_BAR)
            .frame(
                Frame::new()
                    .fill(p.surface_raised)
                    .stroke(Stroke::new(1.0, p.border))
                    .inner_margin(Margin::symmetric(space::MD as i8, 0)),
            )
            .show(ui, |ui| self.status_bar(ui));

        Panel::left("library")
            .resizable(true)
            .default_size(size::SIDEBAR_DEFAULT)
            .size_range(size::SIDEBAR_MIN..=size::SIDEBAR_MAX)
            .frame(
                Frame::new()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0, p.border))
                    .inner_margin(Margin::same(space::SM as i8 + 4)),
            )
            .show(ui, |ui| self.sidebar(ui));

        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(p.surface)
                    .inner_margin(Margin::same(space::LG as i8 - 4)),
            )
            .show(ui, |ui| self.workspace(ui));

        self.dialogs(&ctx);
        self.toasts_ui(&ctx);
        self.focus_search = false;
        #[cfg(feature = "devshot")]
        if let Some(shot) = self.devshot.as_mut() {
            shot.tick(&ctx);
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        #[cfg(feature = "devshot")]
        if self.devshot.is_some() {
            // Screenshot runs change theme and language; keep the user's saved settings.
            return;
        }
        eframe::set_value(storage, eframe::APP_KEY, &self.settings);
    }
}

/// Errors stay until dismissed; other toasts last longer when their text is longer.
pub fn toast_expired(t: &Toast) -> bool {
    if t.kind == ToastKind::Error {
        return false;
    }
    let extra = Duration::from_millis(60 * t.text.chars().count() as u64);
    t.created.elapsed() > TOAST_DURATION + extra
}
