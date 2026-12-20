//! Application state and the top-level layout.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use eframe::egui::{self, CentralPanel, Frame, Margin, Panel, Stroke, ThemePreference};
use serde::{Deserialize, Serialize};

use crate::cdp::WebError;
use crate::i18n::{Lang, Strings};
use crate::library::{self, Library};
use crate::live::{self, LiveError, ReadResult};
use crate::mock;
use crate::model::{Achievement, Game, Stat, StatValue};
use crate::ops::{self, Outcome, Target};
use crate::queue::{ApplyQueue, Batch};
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
    /// Read a game's progress through the Steam client when it is selected. Steam shows
    /// the user as playing that game for a few seconds while it reads.
    pub live_reads: bool,
    /// Testing: let increment-only stats go down. Steam's servers may still refuse it.
    pub allow_stat_decrease: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            lang: None,
            theme: ThemeChoice::System,
            auto_debug_on_start: false,
            restart_after_file_changes: true,
            live_reads: true,
            allow_stat_decrease: false,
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
    UploadReplace,
    Restart,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

/// Where the library comes from.
pub enum Source {
    /// Fictional games, for design screenshots.
    #[cfg_attr(not(feature = "devshot"), allow(dead_code))]
    Demo,
    /// The real library has not been read (yet).
    Pending,
    /// The signed-in Steam account, read from the Steam folder.
    Steam { dir: PathBuf, account_id: u32 },
}

/// Why the library could not be read; turned into text when drawn, in the current language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryError {
    SteamNotFound,
    NoAccount,
}

/// Progress of reading the library from the Steam folder.
pub enum LibraryLoad {
    Done,
    Loading(Receiver<Result<(PathBuf, Library), String>>),
    Failed(LibraryError),
}

/// Progress of reading one game's achievements and stats through the Steam client.
pub enum Live {
    Loading(Receiver<ReadResult>),
    Done,
    /// Steam was not running, so only the local cache is shown.
    CacheOnly,
    /// Automatic reads are off in the settings; the user starts one.
    Manual,
    Failed(LiveError),
}

/// What Steam's cloud web page gave for a game (it needs Steam in debug mode).
pub enum WebState {
    Loaded,
    LoginRequired,
    Failed(String),
}

/// A change to Steam data running in the background.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobKind {
    Apply,
    Upload,
    Download,
    Backup,
    Delete,
    Forget,
}

pub struct Job {
    pub app_id: u32,
    pub kind: JobKind,
    /// Restart Steam when the job finishes (the Delete/Forget dialog option).
    pub restart_after: bool,
    rx: Receiver<Outcome>,
}

pub struct Toast {
    pub text: String,
    pub kind: ToastKind,
    pub created: Instant,
}

pub struct RerunApp {
    pub settings: Settings,
    pub steam: SteamMonitor,
    pub games: Vec<Game>,
    pub source: Source,
    pub library_load: LibraryLoad,
    /// Live reads per App ID; a game is read at most once per library load.
    pub live: BTreeMap<u32, Live>,
    /// Web page results per App ID.
    pub web: BTreeMap<u32, WebState>,
    /// The change to Steam data that is running, if any; one at a time.
    pub job: Option<Job>,
    /// Confirmed achievement and stat changes, sent one batch at a time.
    applies: ApplyQueue,
    /// Games whose running read started before a change was stored, so it must run again.
    stale_reads: BTreeSet<u32>,
    /// An "Open by App ID" lookup running in the background.
    pub app_id_load: Option<(u32, Receiver<Option<Game>>)>,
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
    /// Files picked for an upload that waits for the "replace" confirmation.
    pub pending_upload: Vec<PathBuf>,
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

impl RerunApp {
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
            games: Vec::new(),
            source: Source::Pending,
            app_id_load: None,
            web: BTreeMap::new(),
            job: None,
            library_load: LibraryLoad::Done,
            live: BTreeMap::new(),
            empty_game: mock::empty_game(),
            selected: None,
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
            applies: ApplyQueue::default(),
            stale_reads: BTreeSet::new(),
            pending_ach: BTreeMap::new(),
            pending_stats: BTreeMap::new(),
            dialog: None,
            pending_upload: Vec::new(),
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
            // Design screenshots use the fictional games unless RERUN_REAL asks otherwise.
            app.games = mock::games();
            app.selected = Some(0);
            app.devshot = crate::devshot::DevShot::from_env(&mut app, &cc.egui_ctx);
            match &app.devshot {
                // Screenshots must not restart the real Steam client.
                Some(shot) if shot.real_app.is_none() => {
                    app.auto_debug_checked = true;
                    app.source = Source::Demo;
                    return app;
                }
                Some(_) => {
                    app.auto_debug_checked = true;
                    app.games.clear();
                    app.selected = None;
                }
                None => {
                    app.games.clear();
                    app.selected = None;
                }
            }
        }
        app.reload_library(&cc.egui_ctx);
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

    /// How many confirmed changes to the current game Steam has not stored yet.
    pub fn applying_count(&self) -> usize {
        self.current_game()
            .map_or(0, |g| self.applies.count(g.app_id))
    }

    /// The state an achievement of the current game has once queued changes are stored.
    pub fn base_achievement(&self, a: &Achievement) -> bool {
        self.current_game()
            .and_then(|g| self.applies.achievement(g.app_id, &a.id))
            .unwrap_or(a.unlocked)
    }

    /// The value a stat of the current game has once queued changes are stored.
    pub fn base_stat(&self, st: &Stat) -> StatValue {
        self.current_game()
            .and_then(|g| self.applies.stat(g.app_id, &st.id))
            .unwrap_or(st.value)
    }

    pub fn is_demo(&self) -> bool {
        matches!(self.source, Source::Demo)
    }

    /// Reads the library from the Steam folder on a background thread.
    pub fn reload_library(&mut self, ctx: &egui::Context) {
        let Some(dir) = self.steam.dir().map(PathBuf::from) else {
            self.library_load = LibraryLoad::Failed(LibraryError::SteamNotFound);
            return;
        };
        let lang = self.lang();
        let (tx, rx) = std::sync::mpsc::channel();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(library::load(&dir, lang).map(|lib| (dir, lib)));
            repaint.request_repaint();
        });
        self.library_load = LibraryLoad::Loading(rx);
    }

    fn poll_library(&mut self) {
        let LibraryLoad::Loading(rx) = &self.library_load else {
            return;
        };
        let Ok(result) = rx.try_recv() else {
            return;
        };
        match result {
            Ok((dir, lib)) => {
                let keep = self.current_game().map(|g| g.app_id);
                self.source = Source::Steam {
                    dir,
                    account_id: lib.account_id,
                };
                self.games = lib.games;
                self.live.clear();
                self.selected = keep.and_then(|id| self.games.iter().position(|g| g.app_id == id));
                self.library_load = LibraryLoad::Done;
                #[cfg(feature = "devshot")]
                if let Some(id) = self.devshot.as_ref().and_then(|d| d.real_app)
                    && let Some(i) = self.games.iter().position(|g| g.app_id == id)
                {
                    self.select_game(i);
                }
            }
            // The loader's only failure is a Steam folder with no signed-in account.
            Err(_) => self.library_load = LibraryLoad::Failed(LibraryError::NoAccount),
        }
    }

    /// Reads the selected game through the Steam client. Runs every frame: it starts a
    /// read once per game and library load, after Steam's state has settled, and only
    /// when the setting allows it. `force` reads again (the retry button).
    pub fn start_live(&mut self, ctx: &egui::Context, force: bool) {
        if self.is_demo() || self.preview != Preview::Normal {
            return;
        }
        let Some(game) = self.selected.and_then(|i| self.games.get(i)) else {
            return;
        };
        let steam = self.steam.state();
        let steam_up = matches!(steam, SteamState::RunningNoDebug | SteamState::DebugReady);
        match self.live.get(&game.app_id) {
            // Never two reads of one game at a time, even on retry.
            Some(Live::Loading(_)) => return,
            // A cache-only view is stale once Steam is running: read again.
            Some(Live::CacheOnly) if steam_up => {}
            Some(_) if !force => return,
            _ => {}
        }
        let state = match steam {
            // Wait: a worker started now would fail and leave a stale error behind.
            SteamState::Checking | SteamState::Restarting => return,
            SteamState::NotRunning | SteamState::NotFound => Live::CacheOnly,
            SteamState::RunningNoDebug | SteamState::DebugReady => {
                if !force && !self.settings.live_reads {
                    Live::Manual
                } else {
                    let repaint = ctx.clone();
                    let with_web = steam == SteamState::DebugReady;
                    Live::Loading(live::spawn_read(
                        game,
                        self.account_id(),
                        with_web,
                        move || repaint.request_repaint(),
                    ))
                }
            }
        };
        self.live.insert(game.app_id, state);
    }

    fn poll_live(&mut self, ctx: &egui::Context) {
        let mut finished = Vec::new();
        for (id, state) in &self.live {
            if let Live::Loading(rx) = state
                && let Ok(result) = rx.try_recv()
            {
                finished.push((*id, result));
            }
        }
        for (id, result) in finished {
            let ReadResult { worker, web } = result;
            let stale = self.stale_reads.remove(&id);
            let state = match worker {
                // Its values may predate the stored changes: keep ours and read again.
                Ok(_) if stale => Live::Done,
                Ok(out) => {
                    if let Some(game) = self.games.iter_mut().find(|g| g.app_id == id) {
                        live::merge(game, out);
                    }
                    if self.current_game().is_some_and(|g| g.app_id == id) {
                        self.prune_pending();
                    }
                    Live::Done
                }
                Err(err) => Live::Failed(err),
            };
            match web {
                Some(Ok(files)) => {
                    if let Some(game) = self.games.iter_mut().find(|g| g.app_id == id) {
                        crate::cdp::merge(game, files);
                    }
                    self.web.insert(id, WebState::Loaded);
                }
                Some(Err(WebError::LoginRequired)) => {
                    self.web.insert(id, WebState::LoginRequired);
                }
                Some(Err(WebError::Failed(e))) => {
                    self.web.insert(id, WebState::Failed(e));
                }
                None => {
                    self.web.remove(&id);
                }
            }
            self.live.insert(id, state);
            if stale {
                if self.current_game().is_some_and(|g| g.app_id == id) {
                    self.start_live(ctx, true);
                } else {
                    // Read when the game is selected again.
                    self.live.remove(&id);
                }
            }
        }
    }

    /// Whether writes can reach Steam now (always in the demo).
    pub fn steam_up(&self) -> bool {
        self.is_demo()
            || matches!(
                self.steam.state(),
                SteamState::RunningNoDebug | SteamState::DebugReady
            )
    }

    /// Whether confirmed changes can be sent now or as soon as Steam finishes starting.
    pub fn can_apply(&self) -> bool {
        self.steam_up()
            || matches!(
                self.steam.state(),
                SteamState::Checking | SteamState::Restarting
            )
    }

    pub fn account_id(&self) -> Option<u32> {
        match &self.source {
            Source::Steam { account_id, .. } => Some(*account_id),
            _ => None,
        }
    }

    /// Starts a change to Steam data for the current game on a background thread.
    /// Returns false (with a message) when another change is still running.
    pub fn start_job(
        &mut self,
        ctx: &egui::Context,
        kind: JobKind,
        restart_after: bool,
        work: impl FnOnce(&Target) -> Outcome + Send + 'static,
    ) -> bool {
        if self.job.is_some() {
            let text = self.s().job_busy;
            self.toast(ToastKind::Info, text);
            return false;
        }
        let Some(app_id) = self.current_game().map(|g| g.app_id) else {
            return false;
        };
        let target = Target {
            app_id,
            account_id: self.account_id(),
            s: self.s(),
        };
        self.spawn_job(ctx, kind, restart_after, target, work);
        true
    }

    fn spawn_job(
        &mut self,
        ctx: &egui::Context,
        kind: JobKind,
        restart_after: bool,
        target: Target,
        work: impl FnOnce(&Target) -> Outcome + Send + 'static,
    ) {
        let app_id = target.app_id;
        let (tx, rx) = std::sync::mpsc::channel();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(work(&target));
            repaint.request_repaint();
        });
        self.job = Some(Job {
            app_id,
            kind,
            restart_after,
            rx,
        });
    }

    /// Queues the staged changes of the current game, leaving the pending bar free for more.
    pub fn queue_pending(&mut self, ctx: &egui::Context) {
        let Some(app_id) = self.current_game().map(|g| g.app_id) else {
            return;
        };
        if self.pending_count() == 0 {
            return;
        }
        self.applies.push(Batch {
            app_id,
            account_id: self.account_id(),
            ach: std::mem::take(&mut self.pending_ach),
            stats: std::mem::take(&mut self.pending_stats),
        });
        self.send_next_apply(ctx);
    }

    /// Sends the next queued batch when no other change runs and Steam is up. Runs every
    /// frame; when Steam is closed, the changes go back to the pending bar.
    fn send_next_apply(&mut self, ctx: &egui::Context) {
        if self.job.is_some() || !self.applies.has_waiting() {
            return;
        }
        if !self.can_apply() {
            for batch in self.applies.take_waiting() {
                self.restage(batch);
            }
            let text = self.s().steam_needed;
            self.toast(ToastKind::Error, text);
            return;
        }
        if !self.steam_up() {
            return;
        }
        let Some(batch) = self.applies.start_next() else {
            return;
        };
        let target = Target {
            app_id: batch.app_id,
            account_id: batch.account_id,
            s: self.s(),
        };
        let ach: Vec<_> = batch.ach.into_iter().collect();
        let stats: Vec<_> = batch.stats.into_iter().collect();
        self.spawn_job(ctx, JobKind::Apply, false, target, move |t| {
            ops::apply(t, &ach, &stats)
        });
    }

    /// Puts changes Steam did not store back in the pending bar, unless the user changed
    /// the same item since or moved to another game.
    fn restage(&mut self, batch: Batch) {
        if self.current_game().is_none_or(|g| g.app_id != batch.app_id) {
            return;
        }
        for (id, want) in batch.ach {
            if self.applies.achievement(batch.app_id, &id).is_none() {
                self.pending_ach.entry(id).or_insert(want);
            }
        }
        for (id, want) in batch.stats {
            if self.applies.stat(batch.app_id, &id).is_none() {
                self.pending_stats.entry(id).or_insert(want);
            }
        }
        self.prune_pending();
    }

    /// Records what Steam stored, restages the rest, and reads the game again.
    fn finish_apply(&mut self, ctx: &egui::Context, outcome: &Outcome) {
        let Some(mut batch) = self.applies.finish() else {
            return;
        };
        let app_id = batch.app_id;
        if let Some(game) = self.games.iter_mut().find(|g| g.app_id == app_id) {
            take_stored(game, &mut batch, &outcome.done_ids);
        }
        self.restage(batch);
        if matches!(self.live.get(&app_id), Some(Live::Loading(_))) {
            self.stale_reads.insert(app_id);
        } else if self.applies.count(app_id) == 0
            && self.current_game().is_some_and(|g| g.app_id == app_id)
        {
            self.start_live(ctx, true);
        }
    }

    fn poll_job(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.job else {
            return;
        };
        let Ok(outcome) = job.rx.try_recv() else {
            return;
        };
        let (app_id, kind, restart_after) = (job.app_id, job.kind, job.restart_after);
        self.job = None;
        let s = self.s();
        let label = self.job_label(kind);
        let backup = matches!(kind, JobKind::Delete | JobKind::Upload);
        let (toast_kind, text) = job_summary(s, label, &outcome, backup);
        self.toast(toast_kind, text);
        if kind == JobKind::Apply {
            self.finish_apply(ctx, &outcome);
        }
        let changed_files = matches!(kind, JobKind::Upload | JobKind::Delete | JobKind::Forget);
        if changed_files && outcome.done > 0 {
            if restart_after {
                self.restart_hint = None;
                self.restart_steam();
            } else {
                self.restart_hint = Some(app_id);
            }
            // The library re-reads remotecache.vdf and the disk; the live read follows.
            self.reload_library(ctx);
        }
    }

    pub fn job_label(&self, kind: JobKind) -> &'static str {
        let s = self.s();
        match kind {
            JobKind::Apply => s.apply_changes,
            JobKind::Upload => s.upload,
            JobKind::Download => s.download,
            JobKind::Backup => s.backup_all,
            JobKind::Delete => s.delete,
            JobKind::Forget => s.forget,
        }
    }

    /// Drops staged changes that no longer change anything after fresh values arrived.
    fn prune_pending(&mut self) {
        let Some(game) = self.current_game() else {
            return;
        };
        let ach: BTreeMap<String, bool> = self
            .pending_ach
            .clone()
            .into_iter()
            .filter(|(id, want)| {
                game.achievements
                    .iter()
                    .any(|a| &a.id == id && self.base_achievement(a) != *want)
            })
            .collect();
        let stats: BTreeMap<String, StatValue> = self
            .pending_stats
            .clone()
            .into_iter()
            .filter(|(id, want)| {
                game.stats
                    .iter()
                    .any(|s| &s.id == id && self.base_stat(s) != *want)
            })
            .collect();
        self.pending_ach = ach;
        self.pending_stats = stats;
    }

    pub fn library_error_text(&self, err: LibraryError) -> &'static str {
        match err {
            LibraryError::SteamNotFound => self.s().steam_not_found_body,
            LibraryError::NoAccount => self.s().library_no_account,
        }
    }

    pub fn live_error_text(&self, err: &LiveError) -> String {
        match err {
            LiveError::Missing => self.s().live_worker_missing.to_owned(),
            LiveError::Timeout => self.s().live_timeout.to_owned(),
            LiveError::Failed(detail) => detail.clone(),
        }
    }

    /// The live-read state of the game the workspace shows.
    pub fn current_live(&self) -> Option<&Live> {
        if self.is_demo() || self.preview != Preview::Normal {
            return None;
        }
        self.live.get(&self.current_game()?.app_id)
    }

    /// Adds a game by App ID from the Steam folder (on a background thread, since it may
    /// read appinfo.vdf), or selects it when already listed.
    pub fn open_app_id(&mut self, ctx: &egui::Context, app_id: u32) {
        if let Some(i) = self.games.iter().position(|g| g.app_id == app_id) {
            self.select_game(i);
            return;
        }
        let s = self.s();
        match &self.source {
            Source::Demo => {
                let action = format!("{} {app_id}", s.add_app_id);
                self.demo_toast(&action);
            }
            Source::Pending => {
                let text = match self.library_load {
                    LibraryLoad::Failed(_) => s.library_failed_title,
                    _ => s.loading_library,
                };
                self.toast(ToastKind::Info, text);
            }
            Source::Steam { .. } if self.app_id_load.is_some() => {}
            Source::Steam { dir, account_id } => {
                let (dir, account_id, lang) = (dir.clone(), *account_id, self.lang());
                let (tx, rx) = std::sync::mpsc::channel();
                let repaint = ctx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(library::load_one(&dir, account_id, app_id, lang));
                    repaint.request_repaint();
                });
                self.app_id_load = Some((app_id, rx));
            }
        }
    }

    fn poll_app_id(&mut self) {
        let Some((app_id, rx)) = &self.app_id_load else {
            return;
        };
        let app_id = *app_id;
        let Ok(result) = rx.try_recv() else {
            return;
        };
        self.app_id_load = None;
        let s = self.s();
        match result {
            Some(game) => {
                let text = crate::i18n::fmt(s.app_id_added, &[("name", &game.name)]);
                self.games.push(game);
                let index = self.games.len() - 1;
                self.select_game(index);
                self.toast(ToastKind::Success, text);
            }
            None => {
                let text = crate::i18n::fmt(s.app_id_not_found, &[("id", &app_id.to_string())]);
                self.toast(ToastKind::Info, text);
            }
        }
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

    /// Demo only: reports that an action was not performed on the fictional data.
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

/// Moves the changes Steam confirmed from `batch` into `game`, so the new state shows
/// before the next read. What stays in `batch` was not stored.
fn take_stored(game: &mut Game, batch: &mut Batch, done: &[String]) {
    for id in done {
        if let Some(state) = batch.ach.remove(id)
            && let Some(a) = game.achievements.iter_mut().find(|a| &a.id == id)
        {
            a.unlocked = state;
            // The read that follows brings the date.
            a.unlocked_at = None;
        }
        if let Some(value) = batch.stats.remove(id)
            && let Some(st) = game.stats.iter_mut().find(|s| &s.id == id)
        {
            st.value = value;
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

impl eframe::App for RerunApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_library();
        self.poll_live(&ctx);
        self.poll_app_id();
        self.poll_job(&ctx);
        self.send_next_apply(&ctx);
        self.start_live(&ctx, false);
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
        {
            let ready = !matches!(self.library_load, LibraryLoad::Loading(_))
                && !self.live.values().any(|l| matches!(l, Live::Loading(_)));
            if let Some(shot) = self.devshot.as_mut() {
                shot.tick(&ctx, ready);
            }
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

/// The result toast of a finished job. `backup` says the folder holds backups (delete,
/// upload) rather than the files the user asked for (download, back up all).
pub fn job_summary(s: &Strings, label: &str, o: &Outcome, backup: bool) -> (ToastKind, String) {
    use crate::i18n::fmt;
    if let Some(err) = &o.error {
        return (
            ToastKind::Error,
            fmt(s.job_failed, &[("action", label), ("err", err)]),
        );
    }
    if o.done == 0 && o.failed.is_empty() {
        return (ToastKind::Info, fmt(s.job_nothing, &[("action", label)]));
    }
    let mut text = s.job_done.fmt(o.done, &[("action", label)]);
    if let Some((name, err)) = o.failed.first() {
        text.push(' ');
        text.push_str(
            &s.job_some_failed
                .fmt(o.failed.len(), &[("name", name), ("err", err)]),
        );
    }
    if let Some(folder) = &o.folder
        && o.done > 0
    {
        let template = if backup {
            s.job_backup_in
        } else {
            s.job_saved_to
        };
        text.push(' ');
        text.push_str(&fmt(template, &[("folder", &folder.display().to_string())]));
    }
    let kind = if o.failed.is_empty() {
        ToastKind::Success
    } else {
        ToastKind::Error
    };
    (kind, text)
}

/// Errors stay until dismissed; other toasts last longer when their text is longer.
pub fn toast_expired(t: &Toast) -> bool {
    if t.kind == ToastKind::Error {
        return false;
    }
    let extra = Duration::from_millis(60 * t.text.chars().count() as u64);
    t.created.elapsed() > TOAST_DURATION + extra
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_confirmed_changes_reach_the_game() {
        let achievement = |id: &str| Achievement {
            id: id.into(),
            name: id.into(),
            description: String::new(),
            unlocked: false,
            unlocked_at: None,
            hidden: false,
            global_percent: None,
            protected: false,
        };
        let mut game = Game {
            app_id: 10,
            name: "Test".into(),
            playtime_hours: 0,
            cloud_quota: None,
            files: Vec::new(),
            achievements: vec![achievement("A"), achievement("B")],
            stats: vec![Stat {
                id: "kills".into(),
                name: "Kills".into(),
                value: StatValue::Int(1),
                increment_only: false,
                protected: false,
            }],
        };
        let mut batch = Batch {
            app_id: 10,
            account_id: None,
            ach: BTreeMap::from([("A".into(), true), ("B".into(), true)]),
            stats: BTreeMap::from([("kills".into(), StatValue::Int(7))]),
        };
        take_stored(&mut game, &mut batch, &["A".into(), "kills".into()]);
        assert!(game.achievements[0].unlocked);
        assert!(!game.achievements[1].unlocked);
        assert_eq!(game.stats[0].value, StatValue::Int(7));
        assert_eq!(batch.ach.keys().collect::<Vec<_>>(), ["B"]);
        assert!(batch.stats.is_empty());
    }
}
