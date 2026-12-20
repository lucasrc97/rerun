//! Every user-facing string, in English and Brazilian Portuguese.
//! A missing translation is a compile error because both tables fill the same struct.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lang {
    #[default]
    En,
    PtBr,
}

impl Lang {
    pub const ALL: [Lang; 2] = [Lang::En, Lang::PtBr];

    pub fn native_name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::PtBr => "Português (Brasil)",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Lang::En => "EN",
            Lang::PtBr => "PT",
        }
    }

    pub fn strings(self) -> &'static Strings {
        match self {
            Lang::En => &EN,
            Lang::PtBr => &PT_BR,
        }
    }

    /// Picks the language from a locale tag such as `pt-BR` or `pt_BR.UTF-8`.
    pub fn from_locale(tag: &str) -> Lang {
        if tag.to_ascii_lowercase().starts_with("pt") {
            Lang::PtBr
        } else {
            Lang::En
        }
    }

    /// Decimal separator used in this language's number format.
    pub fn decimal_sep(self) -> char {
        match self {
            Lang::En => '.',
            Lang::PtBr => ',',
        }
    }
}

/// Singular and plural forms; `{n}` is replaced with the count.
pub struct Plural {
    pub one: &'static str,
    pub other: &'static str,
}

impl Plural {
    /// Formats the form for `n`, then fills `{n}` and any extra placeholders.
    pub fn fmt(&self, n: usize, extra: &[(&str, &str)]) -> String {
        let template = if n == 1 { self.one } else { self.other };
        let count = n.to_string();
        let mut args = vec![("n", count.as_str())];
        args.extend_from_slice(extra);
        fmt(template, &args)
    }
}

pub struct Strings {
    // Top bar and Steam status
    pub steam_debug_ready: &'static str,
    pub steam_no_debug: &'static str,
    pub steam_not_running: &'static str,
    pub steam_not_found: &'static str,
    pub steam_restarting: &'static str,
    pub steam_checking: &'static str,
    pub steam_debug_tooltip: &'static str,
    pub debug_menu: &'static str,
    pub debug_restart_now: &'static str,
    pub debug_restart_now_hint: &'static str,
    pub debug_enable_permanent: &'static str,
    pub debug_enable_permanent_hint: &'static str,
    pub debug_disable_permanent: &'static str,
    pub debug_auto_on_start: &'static str,
    pub debug_permanent_on: &'static str,
    pub debug_permanent_off: &'static str,
    pub theme_system: &'static str,
    pub theme_light: &'static str,
    pub theme_dark: &'static str,
    pub theme: &'static str,
    pub language: &'static str,
    pub settings: &'static str,

    // Sidebar
    pub library: &'static str,
    pub search_games: &'static str,
    pub filter_all: &'static str,
    pub filter_cloud: &'static str,
    pub filter_achievements: &'static str,
    pub games_count: Plural,
    pub files_short: Plural,
    pub no_games_match: &'static str,
    pub add_app_id: &'static str,
    pub app_id_hint: &'static str,

    // Empty and error states
    pub select_game_title: &'static str,
    pub select_game_body: &'static str,
    pub loading: &'static str,
    pub steam_required_title: &'static str,
    pub steam_required_body: &'static str,
    pub start_steam_debug: &'static str,
    pub error_title: &'static str,
    pub error_body: &'static str,
    pub retry: &'static str,

    // Game header
    pub playtime_hours: &'static str,
    pub cloud_usage: &'static str,
    pub achievements_progress: &'static str,
    pub open_store_page: &'static str,

    // Tabs
    pub tab_files: &'static str,
    pub tab_achievements: &'static str,
    pub tab_stats: &'static str,

    // Files
    pub upload: &'static str,
    pub download: &'static str,
    pub backup_all: &'static str,
    pub delete: &'static str,
    pub forget: &'static str,
    pub refresh: &'static str,
    pub search_files: &'static str,
    pub view_table: &'static str,
    pub view_tree: &'static str,
    pub col_name: &'static str,
    pub col_root: &'static str,
    pub col_size: &'static str,
    pub col_modified: &'static str,
    pub col_status: &'static str,
    pub sync_synced: &'static str,
    pub sync_local_only: &'static str,
    pub sync_cloud_only: &'static str,
    pub sync_conflict: &'static str,
    pub sync_pending: &'static str,
    pub no_cloud_files: &'static str,
    pub no_files_match: &'static str,
    pub selected_count: Plural,
    pub select_all: &'static str,
    pub delete_hint: &'static str,
    pub forget_hint: &'static str,
    pub needs_debug_for_files: &'static str,

    // Achievements
    pub ach_all: &'static str,
    pub ach_unlocked: &'static str,
    pub ach_locked: &'static str,
    pub search_achievements: &'static str,
    pub unlock_all: &'static str,
    pub lock_all: &'static str,
    pub hidden: &'static str,
    pub rarity: &'static str,
    pub unlocked_on: &'static str,
    pub no_achievements: &'static str,
    pub no_achievements_match: &'static str,
    pub sort_by: &'static str,
    pub sort_name: &'static str,
    pub sort_rarity: &'static str,
    pub sort_state: &'static str,
    pub will_unlock: &'static str,
    pub will_lock: &'static str,

    // Stats
    pub col_stat: &'static str,
    pub col_value: &'static str,
    pub col_type: &'static str,
    pub col_flags: &'static str,
    pub increment_only: &'static str,
    pub increment_only_hint: &'static str,
    pub no_stats: &'static str,
    pub stat_int: &'static str,
    pub stat_float: &'static str,
    pub reset_stats: &'static str,

    // Pending changes
    pub pending_changes: Plural,
    pub applying_changes: Plural,
    pub discard: &'static str,
    pub apply_changes: &'static str,

    // Dialogs
    pub cancel: &'static str,
    pub close: &'static str,
    pub confirm_delete_title: Plural,
    pub confirm_delete_body: &'static str,
    pub confirm_delete_action: &'static str,
    pub confirm_forget_title: Plural,
    pub confirm_forget_body: &'static str,
    pub confirm_forget_action: &'static str,
    pub confirm_lock_all_title: &'static str,
    pub confirm_lock_all_body: &'static str,
    pub confirm_reset_title: &'static str,
    pub confirm_reset_body: &'static str,
    pub confirm_apply_title: Plural,
    pub confirm_apply_body: &'static str,
    pub confirm_restart_title: &'static str,
    pub confirm_restart_body: &'static str,
    pub restart_steam: &'static str,
    pub settings_general: &'static str,
    pub settings_steam: &'static str,
    pub settings_steam_folder: &'static str,
    pub settings_steam_folder_missing: &'static str,
    pub settings_preview: &'static str,
    pub settings_preview_hint: &'static str,
    pub preview_normal: &'static str,
    pub preview_loading: &'static str,
    pub preview_no_steam: &'static str,
    pub preview_error: &'static str,
    pub preview_empty: &'static str,

    // Toasts and status bar
    pub demo_action: &'static str,
    pub demo_badge: &'static str,
    pub job_busy: &'static str,
    pub job_running: &'static str,
    pub job_failed: &'static str,
    pub job_done: Plural,
    pub job_some_failed: Plural,
    pub job_backup_in: &'static str,
    pub job_nothing: &'static str,
    pub steam_needed: &'static str,
    pub only_protected_left: &'static str,
    pub confirm_upload_title: Plural,
    pub confirm_upload_body: &'static str,
    pub confirm_upload_action: &'static str,
    pub job_saved_to: &'static str,
    pub file_not_available: &'static str,
    pub backup_failed: &'static str,
    pub backup_no_folder: &'static str,
    pub not_backed_up: &'static str,
    pub autocloud_not_local: &'static str,
    pub autocloud_no_forget: &'static str,
    pub web_login_required: &'static str,
    pub web_failed: &'static str,
    pub protected: &'static str,
    pub protected_hint: &'static str,
    pub upload_title: &'static str,
    pub download_title: &'static str,
    pub open_backups: &'static str,
    pub open_in_steam: &'static str,
    pub allow_stat_decrease: &'static str,
    pub confirm_reset_body_all: &'static str,
    pub allow_stat_decrease_hint: &'static str,
    pub upload_hint: &'static str,
    pub live_timeout: &'static str,
    pub library_no_account: &'static str,
    pub live_reads: &'static str,
    pub live_reads_hint: &'static str,
    pub live_manual: &'static str,
    pub read_now: &'static str,
    pub loading_library: &'static str,
    pub library_failed_title: &'static str,
    pub steam_not_found_body: &'static str,
    pub live_loading: &'static str,
    pub live_cache_only: &'static str,
    pub live_failed: &'static str,
    pub live_worker_missing: &'static str,
    pub app_id_not_found: &'static str,
    pub app_id_added: &'static str,
    pub clear_search: &'static str,
    pub restart_after_changes: &'static str,
    pub restart_after_changes_hint: &'static str,
    pub restart_banner: &'static str,
    pub restart_skipped_demo: &'static str,
    pub dismiss: &'static str,
    pub select_files_first: &'static str,
    pub nothing_to_reset: &'static str,
    pub select_file_named: &'static str,
    pub debug_marker_created: &'static str,
    pub debug_marker_removed: &'static str,
    pub debug_marker_failed: &'static str,
    pub restart_started: &'static str,
    pub restart_failed: &'static str,
    pub changes_applied: &'static str,
    pub changes_discarded: &'static str,
}

pub static EN: Strings = Strings {
    steam_debug_ready: "Steam debug mode on",
    steam_no_debug: "Steam without debug mode",
    steam_not_running: "Steam is not running",
    steam_not_found: "Steam not found",
    steam_restarting: "Restarting Steam…",
    steam_checking: "Checking Steam…",
    steam_debug_tooltip: "Cloud file listing needs Steam started with -cef-enable-debugging (DevTools on 127.0.0.1:8080).",
    debug_menu: "Steam debug mode",
    debug_restart_now: "Restart Steam in debug mode",
    debug_restart_now_hint: "Closes Steam and starts it again with -cef-enable-debugging.",
    debug_enable_permanent: "Always start Steam in debug mode",
    debug_enable_permanent_hint: "Creates the .cef-enable-remote-debugging file in the Steam folder, so the flag is no longer needed. Takes effect at the next Steam start.",
    debug_disable_permanent: "Stop starting Steam in debug mode",
    debug_auto_on_start: "When rerun opens, restart Steam in debug mode if needed",
    debug_permanent_on: "Permanent debug mode: on",
    debug_permanent_off: "Permanent debug mode: off",
    theme_system: "System",
    theme_light: "Light",
    theme_dark: "Dark",
    theme: "Theme",
    language: "Language",
    settings: "Settings",

    library: "Library",
    search_games: "Search games",
    filter_all: "All",
    filter_cloud: "Cloud",
    filter_achievements: "Achievements",
    games_count: Plural {
        one: "{n} game",
        other: "{n} games",
    },
    files_short: Plural {
        one: "{n} file",
        other: "{n} files",
    },
    no_games_match: "No game matches this search.",
    add_app_id: "Open by App ID",
    app_id_hint: "App ID",

    select_game_title: "Select a game",
    select_game_body: "Pick a game in the library to see its cloud files, achievements and statistics.",
    loading: "Loading…",
    steam_required_title: "Steam is not running",
    steam_required_body: "rerun reads your library, achievements and cloud files from the Steam client. Start Steam in debug mode to continue.",
    start_steam_debug: "Start Steam in debug mode",
    error_title: "Could not load this game",
    error_body: "Steam did not answer for this App ID. Check that you own the game and that Steam is online.",
    retry: "Try again",

    playtime_hours: "{n} h played",
    cloud_usage: "Cloud storage",
    achievements_progress: "Achievements",
    open_store_page: "Store page",

    tab_files: "Cloud files",
    tab_achievements: "Achievements",
    tab_stats: "Statistics",

    upload: "Upload",
    download: "Download",
    backup_all: "Back up all",
    delete: "Delete",
    forget: "Forget",
    refresh: "Refresh",
    search_files: "Filter files (regex)",
    view_table: "Table",
    view_tree: "Folders",
    col_name: "Name",
    col_root: "Root",
    col_size: "Size",
    col_modified: "Modified",
    col_status: "Status",
    sync_synced: "Synced",
    sync_local_only: "Local only",
    sync_cloud_only: "Cloud only",
    sync_conflict: "Conflict",
    sync_pending: "Not synced",
    no_cloud_files: "This game has no files in Steam Cloud.",
    no_files_match: "No file matches this filter.",
    selected_count: Plural {
        one: "{n} selected · {size}",
        other: "{n} selected · {size}",
    },
    select_all: "Select all",
    delete_hint: "Removes the files from Steam Cloud and from this computer.",
    forget_hint: "Removes the files from Steam Cloud and keeps the local copy.",
    needs_debug_for_files: "File names and download links come from Steam's web view. Turn on Steam debug mode to load them.",

    ach_all: "All",
    ach_unlocked: "Unlocked",
    ach_locked: "Locked",
    search_achievements: "Search achievements",
    unlock_all: "Unlock all",
    lock_all: "Lock all",
    hidden: "Hidden",
    rarity: "{p} of players",
    unlocked_on: "Unlocked {date}",
    no_achievements: "This game has no achievements.",
    no_achievements_match: "No achievement matches this filter.",
    sort_by: "Sort",
    sort_name: "Name",
    sort_rarity: "Rarity",
    sort_state: "State",
    will_unlock: "Will unlock",
    will_lock: "Will lock",

    col_stat: "Statistic",
    col_value: "Value",
    col_type: "Type",
    col_flags: "Rules",
    increment_only: "Increment only",
    increment_only_hint: "Steam rejects a lower value for this statistic.",
    no_stats: "This game has no statistics.",
    stat_int: "Integer",
    stat_float: "Decimal",
    reset_stats: "Reset all",

    pending_changes: Plural {
        one: "{n} change not applied",
        other: "{n} changes not applied",
    },
    applying_changes: Plural {
        one: "Applying {n} change…",
        other: "Applying {n} changes…",
    },
    discard: "Discard",
    apply_changes: "Apply changes",

    cancel: "Cancel",
    close: "Close",
    confirm_delete_title: Plural {
        one: "Delete {n} file?",
        other: "Delete {n} files?",
    },
    confirm_delete_body: "The files are removed from Steam Cloud and from this computer. A copy goes to rerun's backups folder first. Auto-Cloud files (Documents, AppData…) are removed from this computer; Steam updates the cloud the next time you play and close the game.",
    confirm_delete_action: "Delete from cloud and disk",
    confirm_forget_title: Plural {
        one: "Forget {n} file?",
        other: "Forget {n} files?",
    },
    confirm_forget_body: "The files are removed from Steam Cloud. The copy on this computer stays. Only Steam Cloud files can be forgotten; Auto-Cloud files are skipped.",
    confirm_forget_action: "Remove from cloud",
    confirm_lock_all_title: "Lock all achievements?",
    confirm_lock_all_body: "Every achievement is marked as locked; protected achievements are not changed. Nothing is written until you apply the changes.",
    confirm_reset_title: "Reset all statistics?",
    confirm_reset_body: "Every statistic that can decrease goes back to 0. Increment-only and protected statistics keep their value. Nothing is written until you apply the changes.",
    confirm_apply_title: Plural {
        one: "Apply {n} change?",
        other: "Apply {n} changes?",
    },
    confirm_apply_body: "rerun writes these changes to your Steam account for this game. Unlocks are visible to friends and the unlock date is today. Steam shows you as playing it while this runs.",
    confirm_restart_title: "Restart Steam?",
    confirm_restart_body: "Steam closes and starts again with -cef-enable-debugging. Downloads and games running in Steam stop.",
    restart_steam: "Restart Steam",
    settings_general: "General",
    settings_steam: "Steam",
    settings_steam_folder: "Steam folder",
    settings_steam_folder_missing: "Not found",
    settings_preview: "Design preview",
    settings_preview_hint: "Shows a screen state with mock data, to review the design.",
    preview_normal: "Normal",
    preview_loading: "Loading",
    preview_no_steam: "Steam not running",
    preview_error: "Error",
    preview_empty: "Empty game",

    demo_action: "{action}: demo only, nothing was changed.",
    demo_badge: "Demo data",
    library_no_account: "No Steam account was found in the Steam folder. Open Steam and sign in once, then try again.",
    live_reads: "Read progress from Steam when a game is selected",
    live_reads_hint: "Gives exact achievements and stats. While it reads (a few seconds), Steam shows you as playing that game.",
    live_manual: "Showing the last progress saved on this computer (may be incomplete).",
    read_now: "Read from Steam",
    live_timeout: "Steam did not answer in time",
    job_busy: "Another change is still running. Wait for it to finish.",
    job_running: "{action}: in progress…",
    job_failed: "{action} failed: {err}",
    job_done: Plural {
        one: "{action}: 1 item done.",
        other: "{action}: {n} items done.",
    },
    job_some_failed: Plural {
        one: "1 failed ({name}: {err}).",
        other: "{n} failed (first: {name}: {err}).",
    },
    job_backup_in: "Backup in {folder}",
    job_nothing: "{action}: nothing to do.",
    steam_needed: "Start Steam to send changes.",
    only_protected_left: "Only protected items are left; they cannot be changed.",
    confirm_upload_title: Plural {
        one: "Replace 1 cloud file?",
        other: "Replace {n} cloud files?",
    },
    confirm_upload_body: "Files with the same name are already in Steam Cloud: {names}. They are backed up, then replaced.",
    confirm_upload_action: "Back up and replace",
    job_saved_to: "Saved to {folder}",
    file_not_available: "not on this computer and no download link (turn on Steam debug mode)",
    backup_failed: "the backup failed, so nothing was changed ({err})",
    backup_no_folder: "no folder for backups was found",
    not_backed_up: "not deleted: it could not be backed up first",
    autocloud_not_local: "not on this computer",
    autocloud_no_forget: "Auto-Cloud files are synced from their folder and cannot be forgotten; delete them instead",
    web_login_required: "Steam's cloud page needs a sign-in to list every file. Open it in Steam once, then try again.",
    web_failed: "Could not read Steam's cloud page ({err}). Showing the files known on this computer.",
    protected: "Protected",
    protected_hint: "Only the game's servers can change this.",
    upload_title: "Files to upload to Steam Cloud",
    download_title: "Folder to save the files in",
    open_backups: "Open backups folder",
    open_in_steam: "Open in Steam",
    confirm_reset_body_all: "Every statistic goes back to 0, increment-only ones included (testing setting). Protected statistics keep their value. Nothing is written until you apply the changes.",
    allow_stat_decrease: "Allow lowering increment-only statistics (testing)",
    allow_stat_decrease_hint: "Lifts rerun's rule only. Steam's servers may still refuse a lower value, and the game may not expect it.",
    upload_hint: "Uploads go to the game's Steam Cloud folder; a file with the same name is backed up, then replaced.",
    loading_library: "Reading your Steam library…",
    library_failed_title: "Could not read your Steam library",
    steam_not_found_body: "Steam was not found on this computer. Install Steam, sign in once, then try again.",
    live_loading: "Reading progress from Steam…",
    live_cache_only: "Steam is closed: showing the last progress saved on this computer (may be incomplete).",
    live_failed: "Could not read from Steam ({err}). Showing the last progress saved on this computer.",
    live_worker_missing: "rerun-worker.exe is missing next to rerun.exe",
    app_id_not_found: "App ID {id} has no files, achievements or stats on this computer.",
    app_id_added: "Added {name}.",
    clear_search: "Clear search",
    restart_after_changes: "Restart Steam when done (recommended)",
    restart_after_changes_hint: "Steam can keep showing deleted files, or restore them, until it restarts.",
    restart_banner: "Changes sent to Steam. If the files still show up or come back, restart Steam to finish.",
    restart_skipped_demo: "Restart Steam: demo only, Steam was not restarted.",
    dismiss: "Dismiss",
    select_files_first: "Select one or more files first.",
    nothing_to_reset: "No statistic can be reset.",
    select_file_named: "Select {name}",
    debug_marker_created: "Steam will start in debug mode from now on. Restart Steam to apply.",
    debug_marker_removed: "Steam will start normally from now on.",
    debug_marker_failed: "Could not change the Steam folder: {err}",
    restart_started: "Restarting Steam in debug mode…",
    restart_failed: "Could not restart Steam: {err}",
    changes_applied: "Changes applied (demo).",
    changes_discarded: "Changes discarded.",
};

pub static PT_BR: Strings = Strings {
    steam_debug_ready: "Steam em modo debug",
    steam_no_debug: "Steam sem modo debug",
    steam_not_running: "Steam não está aberta",
    steam_not_found: "Steam não encontrada",
    steam_restarting: "Reiniciando a Steam…",
    steam_checking: "Verificando a Steam…",
    steam_debug_tooltip: "Listar os arquivos da nuvem exige a Steam aberta com -cef-enable-debugging (DevTools em 127.0.0.1:8080).",
    debug_menu: "Modo debug da Steam",
    debug_restart_now: "Reiniciar a Steam em modo debug",
    debug_restart_now_hint: "Fecha a Steam e abre de novo com -cef-enable-debugging.",
    debug_enable_permanent: "Sempre abrir a Steam em modo debug",
    debug_enable_permanent_hint: "Cria o arquivo .cef-enable-remote-debugging na pasta da Steam, e o parâmetro deixa de ser necessário. Vale a partir da próxima abertura da Steam.",
    debug_disable_permanent: "Parar de abrir a Steam em modo debug",
    debug_auto_on_start: "Ao abrir o rerun, reiniciar a Steam em modo debug se precisar",
    debug_permanent_on: "Modo debug permanente: ligado",
    debug_permanent_off: "Modo debug permanente: desligado",
    theme_system: "Sistema",
    theme_light: "Claro",
    theme_dark: "Escuro",
    theme: "Tema",
    language: "Idioma",
    settings: "Configurações",

    library: "Biblioteca",
    search_games: "Buscar jogos",
    filter_all: "Todos",
    filter_cloud: "Nuvem",
    filter_achievements: "Conquistas",
    games_count: Plural {
        one: "{n} jogo",
        other: "{n} jogos",
    },
    files_short: Plural {
        one: "{n} arquivo",
        other: "{n} arquivos",
    },
    no_games_match: "Nenhum jogo corresponde à busca.",
    add_app_id: "Abrir por App ID",
    app_id_hint: "App ID",

    select_game_title: "Selecione um jogo",
    select_game_body: "Escolha um jogo na biblioteca para ver os arquivos na nuvem, as conquistas e as estatísticas.",
    loading: "Carregando…",
    steam_required_title: "A Steam não está aberta",
    steam_required_body: "O rerun lê a biblioteca, as conquistas e os arquivos da nuvem pelo cliente da Steam. Abra a Steam em modo debug para continuar.",
    start_steam_debug: "Abrir a Steam em modo debug",
    error_title: "Não foi possível carregar este jogo",
    error_body: "A Steam não respondeu para este App ID. Confira se o jogo é seu e se a Steam está online.",
    retry: "Tentar de novo",

    playtime_hours: "{n} h jogadas",
    cloud_usage: "Armazenamento na nuvem",
    achievements_progress: "Conquistas",
    open_store_page: "Página na loja",

    tab_files: "Arquivos na nuvem",
    tab_achievements: "Conquistas",
    tab_stats: "Estatísticas",

    upload: "Enviar",
    download: "Baixar",
    backup_all: "Backup de tudo",
    delete: "Excluir",
    forget: "Esquecer",
    refresh: "Atualizar",
    search_files: "Filtrar arquivos (regex)",
    view_table: "Tabela",
    view_tree: "Pastas",
    col_name: "Nome",
    col_root: "Raiz",
    col_size: "Tamanho",
    col_modified: "Modificado",
    col_status: "Status",
    sync_synced: "Sincronizado",
    sync_local_only: "Só local",
    sync_cloud_only: "Só na nuvem",
    sync_conflict: "Conflito",
    sync_pending: "Não sincronizado",
    no_cloud_files: "Este jogo não tem arquivos na Steam Cloud.",
    no_files_match: "Nenhum arquivo corresponde ao filtro.",
    selected_count: Plural {
        one: "{n} selecionado · {size}",
        other: "{n} selecionados · {size}",
    },
    select_all: "Selecionar tudo",
    delete_hint: "Remove os arquivos da Steam Cloud e deste computador.",
    forget_hint: "Remove os arquivos da Steam Cloud e mantém a cópia local.",
    needs_debug_for_files: "Os nomes dos arquivos e os links de download vêm da página web da Steam. Ative o modo debug da Steam para carregá-los.",

    ach_all: "Todas",
    ach_unlocked: "Desbloqueadas",
    ach_locked: "Bloqueadas",
    search_achievements: "Buscar conquistas",
    unlock_all: "Desbloquear todas",
    lock_all: "Bloquear todas",
    hidden: "Oculta",
    rarity: "{p} dos jogadores",
    unlocked_on: "Desbloqueada em {date}",
    no_achievements: "Este jogo não tem conquistas.",
    no_achievements_match: "Nenhuma conquista corresponde ao filtro.",
    sort_by: "Ordenar",
    sort_name: "Nome",
    sort_rarity: "Raridade",
    sort_state: "Estado",
    will_unlock: "Será desbloqueada",
    will_lock: "Será bloqueada",

    col_stat: "Estatística",
    col_value: "Valor",
    col_type: "Tipo",
    col_flags: "Regras",
    increment_only: "Só aumenta",
    increment_only_hint: "A Steam recusa um valor menor para esta estatística.",
    no_stats: "Este jogo não tem estatísticas.",
    stat_int: "Inteiro",
    stat_float: "Decimal",
    reset_stats: "Zerar todas",

    pending_changes: Plural {
        one: "{n} alteração não aplicada",
        other: "{n} alterações não aplicadas",
    },
    applying_changes: Plural {
        one: "Aplicando {n} alteração…",
        other: "Aplicando {n} alterações…",
    },
    discard: "Descartar",
    apply_changes: "Aplicar alterações",

    cancel: "Cancelar",
    close: "Fechar",
    confirm_delete_title: Plural {
        one: "Excluir {n} arquivo?",
        other: "Excluir {n} arquivos?",
    },
    confirm_delete_body: "Os arquivos são removidos da Steam Cloud e deste computador. Antes, uma cópia vai para a pasta de backups do rerun. Arquivos Auto-Cloud (Documentos, AppData…) são removidos deste computador; a Steam atualiza a nuvem na próxima vez que você jogar e fechar o jogo.",
    confirm_delete_action: "Excluir da nuvem e do disco",
    confirm_forget_title: Plural {
        one: "Esquecer {n} arquivo?",
        other: "Esquecer {n} arquivos?",
    },
    confirm_forget_body: "Os arquivos são removidos da Steam Cloud. A cópia neste computador continua. Só arquivos da Steam Cloud podem ser esquecidos; arquivos Auto-Cloud são ignorados.",
    confirm_forget_action: "Remover da nuvem",
    confirm_lock_all_title: "Bloquear todas as conquistas?",
    confirm_lock_all_body: "Todas as conquistas ficam marcadas como bloqueadas; as protegidas não são alteradas. Nada é gravado até você aplicar as alterações.",
    confirm_reset_title: "Zerar todas as estatísticas?",
    confirm_reset_body: "Todas as estatísticas que podem diminuir voltam a 0. As que só aumentam e as protegidas mantêm o valor. Nada é gravado até você aplicar as alterações.",
    confirm_apply_title: Plural {
        one: "Aplicar {n} alteração?",
        other: "Aplicar {n} alterações?",
    },
    confirm_apply_body: "O rerun grava estas alterações na sua conta Steam para este jogo. Os desbloqueios ficam visíveis para amigos, com a data de hoje. Enquanto isso, a Steam mostra você jogando.",
    confirm_restart_title: "Reiniciar a Steam?",
    confirm_restart_body: "A Steam fecha e abre de novo com -cef-enable-debugging. Downloads e jogos abertos pela Steam param.",
    restart_steam: "Reiniciar a Steam",
    settings_general: "Geral",
    settings_steam: "Steam",
    settings_steam_folder: "Pasta da Steam",
    settings_steam_folder_missing: "Não encontrada",
    settings_preview: "Prévia do design",
    settings_preview_hint: "Mostra um estado de tela com dados de exemplo, para revisar o design.",
    preview_normal: "Normal",
    preview_loading: "Carregando",
    preview_no_steam: "Steam fechada",
    preview_error: "Erro",
    preview_empty: "Jogo vazio",

    demo_action: "{action}: só demonstração, nada foi alterado.",
    demo_badge: "Dados de exemplo",
    library_no_account: "Nenhuma conta foi encontrada na pasta da Steam. Abra a Steam e entre na conta uma vez, depois tente de novo.",
    live_reads: "Ler o progresso pela Steam ao selecionar um jogo",
    live_reads_hint: "Mostra conquistas e estatísticas exatas. Durante a leitura (alguns segundos), a Steam mostra você jogando esse jogo.",
    live_manual: "Mostrando o último progresso salvo neste computador (pode estar incompleto).",
    read_now: "Ler pela Steam",
    live_timeout: "a Steam não respondeu a tempo",
    job_busy: "Outra alteração ainda está em andamento. Aguarde terminar.",
    job_running: "{action}: em andamento…",
    job_failed: "{action} falhou: {err}",
    job_done: Plural {
        one: "{action}: 1 item concluído.",
        other: "{action}: {n} itens concluídos.",
    },
    job_some_failed: Plural {
        one: "1 falhou ({name}: {err}).",
        other: "{n} falharam (primeiro: {name}: {err}).",
    },
    job_backup_in: "Backup em {folder}",
    job_nothing: "{action}: nada a fazer.",
    steam_needed: "Abra a Steam para enviar alterações.",
    only_protected_left: "Só restam itens protegidos; eles não podem ser alterados.",
    confirm_upload_title: Plural {
        one: "Substituir 1 arquivo na nuvem?",
        other: "Substituir {n} arquivos na nuvem?",
    },
    confirm_upload_body: "Já existem arquivos com o mesmo nome na Steam Cloud: {names}. Eles recebem backup e depois são substituídos.",
    confirm_upload_action: "Fazer backup e substituir",
    job_saved_to: "Salvo em {folder}",
    file_not_available: "não está neste computador e não tem link de download (ative o modo debug da Steam)",
    backup_failed: "o backup falhou, então nada foi alterado ({err})",
    backup_no_folder: "nenhuma pasta para backups foi encontrada",
    not_backed_up: "não apagado: não foi possível fazer o backup antes",
    autocloud_not_local: "não está neste computador",
    autocloud_no_forget: "arquivos Auto-Cloud são sincronizados da pasta deles e não podem ser esquecidos; apague-os",
    web_login_required: "A página da nuvem da Steam pede login para listar todos os arquivos. Abra-a na Steam uma vez e tente de novo.",
    web_failed: "Não foi possível ler a página da nuvem da Steam ({err}). Mostrando os arquivos conhecidos neste computador.",
    protected: "Protegida",
    protected_hint: "Só os servidores do jogo podem alterar isto.",
    upload_title: "Arquivos para enviar à Steam Cloud",
    download_title: "Pasta onde salvar os arquivos",
    open_backups: "Abrir pasta de backups",
    open_in_steam: "Abrir na Steam",
    confirm_reset_body_all: "Todas as estatísticas voltam a 0, inclusive as que só aumentam (configuração de teste). As protegidas mantêm o valor. Nada é gravado até você aplicar as alterações.",
    allow_stat_decrease: "Permitir diminuir estatísticas que só aumentam (teste)",
    allow_stat_decrease_hint: "Só remove a regra do rerun. Os servidores da Steam ainda podem recusar um valor menor, e o jogo pode não esperar isso.",
    upload_hint: "Os envios vão para a pasta Steam Cloud do jogo; um arquivo com o mesmo nome recebe backup e é substituído.",
    loading_library: "Lendo sua biblioteca da Steam…",
    library_failed_title: "Não foi possível ler sua biblioteca da Steam",
    steam_not_found_body: "A Steam não foi encontrada neste computador. Instale a Steam, entre na conta uma vez e tente de novo.",
    live_loading: "Lendo o progresso pela Steam…",
    live_cache_only: "A Steam está fechada: mostrando o último progresso salvo neste computador (pode estar incompleto).",
    live_failed: "Não foi possível ler pela Steam ({err}). Mostrando o último progresso salvo neste computador.",
    live_worker_missing: "o rerun-worker.exe não está junto do rerun.exe",
    app_id_not_found: "O App ID {id} não tem arquivos, conquistas nem estatísticas neste computador.",
    app_id_added: "{name} adicionado.",
    clear_search: "Limpar busca",
    restart_after_changes: "Reiniciar a Steam ao concluir (recomendado)",
    restart_after_changes_hint: "A Steam pode continuar mostrando os arquivos excluídos, ou restaurá-los, até reiniciar.",
    restart_banner: "Alterações enviadas à Steam. Se os arquivos continuarem aparecendo ou voltarem, reinicie a Steam para concluir.",
    restart_skipped_demo: "Reiniciar a Steam: só demonstração, a Steam não foi reiniciada.",
    dismiss: "Fechar aviso",
    select_files_first: "Selecione um ou mais arquivos antes.",
    nothing_to_reset: "Nenhuma estatística pode ser zerada.",
    select_file_named: "Selecionar {name}",
    debug_marker_created: "A Steam vai abrir em modo debug daqui em diante. Reinicie a Steam para valer.",
    debug_marker_removed: "A Steam vai abrir normalmente daqui em diante.",
    debug_marker_failed: "Não foi possível alterar a pasta da Steam: {err}",
    restart_started: "Reiniciando a Steam em modo debug…",
    restart_failed: "Não foi possível reiniciar a Steam: {err}",
    changes_applied: "Alterações aplicadas (demonstração).",
    changes_discarded: "Alterações descartadas.",
};

/// Replaces `{key}` placeholders.
pub fn fmt(template: &str, args: &[(&str, &str)]) -> String {
    let mut out = template.to_owned();
    for (k, v) in args {
        out = out.replace(&format!("{{{k}}}"), v);
    }
    out
}

/// Human-readable byte size with the language's decimal separator.
pub fn format_bytes(bytes: u64, lang: Lang) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    // Step up while the value would display as 1024.0 or more after rounding.
    while (value * 10.0).round() / 10.0 >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    let text = if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    };
    text.replace('.', &lang.decimal_sep().to_string())
}

/// Parses a decimal typed in the language's format ("1,000.5" in English, "1.000,5" in pt-BR).
pub fn parse_decimal(text: &str, lang: Lang) -> Option<f64> {
    let t = text.trim();
    let normalized = match lang {
        Lang::En => t.replace(',', ""),
        Lang::PtBr => t.replace('.', "").replace(',', "."),
    };
    normalized.parse().ok()
}

/// Formats a percentage (0–100) with one decimal and the language's separator.
pub fn format_percent(value: f32, lang: Lang) -> String {
    format!("{value:.1}%").replace('.', &lang.decimal_sep().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_detection() {
        assert_eq!(Lang::from_locale("pt-BR"), Lang::PtBr);
        assert_eq!(Lang::from_locale("pt_BR.UTF-8"), Lang::PtBr);
        assert_eq!(Lang::from_locale("en-US"), Lang::En);
        assert_eq!(Lang::from_locale(""), Lang::En);
    }

    #[test]
    fn placeholders_are_replaced() {
        assert_eq!(EN.games_count.fmt(3, &[]), "3 games");
        assert_eq!(EN.games_count.fmt(1, &[]), "1 game");
        assert_eq!(PT_BR.files_short.fmt(1, &[]), "1 arquivo");
        assert_eq!(PT_BR.files_short.fmt(0, &[]), "0 arquivos");
        assert_eq!(
            PT_BR.selected_count.fmt(2, &[("size", "1,5 MB")]),
            "2 selecionados · 1,5 MB"
        );
    }

    #[test]
    fn bytes_use_language_separator() {
        assert_eq!(format_bytes(512, Lang::En), "512 B");
        assert_eq!(format_bytes(1536, Lang::En), "1.5 KB");
        assert_eq!(format_bytes(1536, Lang::PtBr), "1,5 KB");
        assert_eq!(format_bytes(3 * 1024 * 1024, Lang::PtBr), "3,0 MB");
        assert_eq!(format_bytes(1_048_575, Lang::En), "1.0 MB");
        assert_eq!(format_bytes(1023, Lang::En), "1023 B");
    }

    #[test]
    fn decimals_parse_in_language_format() {
        assert_eq!(parse_decimal("1,000.5", Lang::En), Some(1000.5));
        assert_eq!(parse_decimal("1.000,5", Lang::PtBr), Some(1000.5));
        assert_eq!(parse_decimal("2,5", Lang::PtBr), Some(2.5));
        assert_eq!(parse_decimal("abc", Lang::En), None);
    }

    #[test]
    fn percent_uses_language_separator() {
        assert_eq!(format_percent(12.34, Lang::En), "12.3%");
        assert_eq!(format_percent(12.34, Lang::PtBr), "12,3%");
    }
}
