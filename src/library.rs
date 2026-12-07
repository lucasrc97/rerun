//! Builds the game library from the Steam client's local files. Read-only: nothing
//! here writes to the Steam folder, and the Steam API is not needed.
//!
//! - Installed games: `steamapps/libraryfolders.vdf` and `appmanifest_<id>.acf`.
//! - Cloud files: `userdata/<account>/<app>/remotecache.vdf`.
//! - Achievements and stats: `appcache/stats/UserGameStatsSchema_<app>.bin` (definitions)
//!   and `UserGameStats_<account>_<app>.bin` (this account's progress, cached by Steam).
//! - Names of games that are not installed: `appcache/appinfo.vdf`.
//! - Playtime: `userdata/<account>/config/localconfig.vdf`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::i18n::Lang;
use crate::model::{Achievement, CloudFile, Date, Game, Stat, StatValue, SyncState};
use crate::vdf::{self, Kv};

/// The Steam client's own app id; it keeps a remotecache too, but it is not a game.
const STEAM_CLIENT_APP: u32 = 7;
/// Offset between a SteamID64 and the 32-bit account id used in folder names.
const STEAMID64_BASE: u64 = 76_561_197_960_265_728;

#[derive(Debug)]
pub struct Library {
    pub account_id: u32,
    pub games: Vec<Game>,
}

/// Reads the whole library for the most recent account.
pub fn load(steam_dir: &Path, lang: Lang) -> Result<Library, String> {
    let account_id = find_account(steam_dir)
        .ok_or_else(|| "no Steam account found in the userdata folder".to_owned())?;
    let user_dir = steam_dir.join("userdata").join(account_id.to_string());
    let stats_dir = steam_dir.join("appcache").join("stats");

    let installed = installed_apps(steam_dir);
    let cloud_apps = cloud_apps(&user_dir);
    let stats_apps = stats_apps(&stats_dir, account_id);

    let mut ids: BTreeSet<u32> = BTreeSet::new();
    ids.extend(installed.keys());
    ids.extend(&cloud_apps);
    ids.extend(&stats_apps);
    ids.remove(&STEAM_CLIENT_APP);
    ids.remove(&0);

    // appinfo gives names of games that are not installed, and the type of every app,
    // so installed tools (redistributables, runtimes) can be left out too.
    let appinfo = std::fs::read(steam_dir.join("appcache").join("appinfo.vdf"))
        .ok()
        .and_then(|data| vdf::appinfo_names(&data, &ids).ok())
        .unwrap_or_default();
    let playtime = playtimes(&user_dir);

    let mut games = Vec::new();
    for id in ids {
        let kind = appinfo.get(&id).map(|(_, k)| k.clone()).unwrap_or_default();
        let (name, install_dir) = match installed.get(&id) {
            Some(app) => (app.name.clone(), Some(app.install_dir.clone())),
            None => match appinfo.get(&id) {
                Some((name, _)) => (name.clone(), None),
                None => (format!("App {id}"), None),
            },
        };
        // Tools, demos and soundtracks also keep caches; only games are listed.
        if !kind.is_empty() && !kind.eq_ignore_ascii_case("game") {
            continue;
        }
        let files = if cloud_apps.contains(&id) {
            read_cloud_files(&user_dir, id, install_dir.as_deref())
        } else {
            Vec::new()
        };
        let (achievements, stats) = if stats_apps.contains(&id) {
            read_stats(&stats_dir, account_id, id, lang)
        } else {
            (Vec::new(), Vec::new())
        };
        games.push(Game {
            app_id: id,
            name,
            playtime_hours: playtime.get(&id).copied().unwrap_or(0) / 60,
            cloud_quota: None,
            files,
            achievements,
            stats,
        });
    }
    games.sort_by_key(|g| g.name.to_lowercase());
    Ok(Library { account_id, games })
}

/// Loads one game by App ID, for "Open by App ID". None when Steam has nothing for it.
pub fn load_one(steam_dir: &Path, account_id: u32, app_id: u32, lang: Lang) -> Option<Game> {
    let user_dir = steam_dir.join("userdata").join(account_id.to_string());
    let stats_dir = steam_dir.join("appcache").join("stats");
    let installed = installed_apps(steam_dir);
    let install_dir = installed.get(&app_id).map(|a| a.install_dir.clone());
    let files = read_cloud_files(&user_dir, app_id, install_dir.as_deref());
    let (achievements, stats) = read_stats(&stats_dir, account_id, app_id, lang);
    let name = match installed.get(&app_id) {
        Some(app) => app.name.clone(),
        None => {
            let wanted = [app_id].into_iter().collect();
            std::fs::read(steam_dir.join("appcache").join("appinfo.vdf"))
                .ok()
                .and_then(|d| vdf::appinfo_names(&d, &wanted).ok())
                .and_then(|m| m.get(&app_id).map(|(n, _)| n.clone()))
                .unwrap_or_else(|| format!("App {app_id}"))
        }
    };
    if files.is_empty() && achievements.is_empty() && stats.is_empty() && install_dir.is_none() {
        return None;
    }
    Some(Game {
        app_id,
        name,
        playtime_hours: playtimes(&user_dir).get(&app_id).copied().unwrap_or(0) / 60,
        cloud_quota: None,
        files,
        achievements,
        stats,
    })
}

fn read_text(path: &Path) -> Option<Kv> {
    let text = std::fs::read_to_string(path).ok()?;
    vdf::parse_text(&text).ok()
}

/// The most recent account in `loginusers.vdf`, or the only folder in `userdata`.
fn find_account(steam_dir: &Path) -> Option<u32> {
    let userdata = steam_dir.join("userdata");
    let exists = |id: u32| userdata.join(id.to_string()).is_dir();
    if let Some(users) = read_text(&steam_dir.join("config").join("loginusers.vdf"))
        .and_then(|kv| kv.get("users").cloned())
    {
        let mut accounts: Vec<(bool, u32)> = users
            .entries()
            .iter()
            .filter_map(|(sid, user)| {
                let id64: u64 = sid.parse().ok()?;
                let account = u32::try_from(id64.checked_sub(STEAMID64_BASE)?).ok()?;
                let recent = user.i64_at("MostRecent") == Some(1);
                Some((recent, account))
            })
            .filter(|(_, a)| exists(*a))
            .collect();
        accounts.sort_by_key(|(recent, _)| !recent);
        if let Some((_, a)) = accounts.first() {
            return Some(*a);
        }
    }
    // Fallback: the most recently changed numeric folder.
    std::fs::read_dir(&userdata)
        .ok()?
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let id: u32 = e.file_name().to_str()?.parse().ok()?;
            let modified = e.metadata().and_then(|m| m.modified()).ok()?;
            Some((modified, id))
        })
        .filter(|(_, id)| *id != 0)
        .max()
        .map(|(_, id)| id)
}

struct InstalledApp {
    name: String,
    install_dir: PathBuf,
}

fn library_folders(steam_dir: &Path) -> Vec<PathBuf> {
    let mut out = vec![steam_dir.to_path_buf()];
    if let Some(kv) = read_text(&steam_dir.join("steamapps").join("libraryfolders.vdf"))
        && let Some(root) = kv.get("libraryfolders")
    {
        for (_, folder) in root.entries() {
            if let Some(path) = folder.str_at("path") {
                let p = PathBuf::from(path);
                if p.is_dir() && !out.iter().any(|o| same_dir(o, &p)) {
                    out.push(p);
                }
            }
        }
    }
    out
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

fn installed_apps(steam_dir: &Path) -> BTreeMap<u32, InstalledApp> {
    let mut out = BTreeMap::new();
    for lib in library_folders(steam_dir) {
        let apps = lib.join("steamapps");
        let Ok(entries) = std::fs::read_dir(&apps) else {
            continue;
        };
        for e in entries.filter_map(|e| e.ok()) {
            let name = e.file_name();
            let Some(name) = name.to_str() else { continue };
            if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
                continue;
            }
            let Some(state) = read_text(&e.path()).and_then(|kv| kv.get("AppState").cloned())
            else {
                continue;
            };
            let Some(id) = state.i64_at("appid").and_then(|v| u32::try_from(v).ok()) else {
                continue;
            };
            let app_name = state.str_at("name").unwrap_or_else(|| format!("App {id}"));
            let dir = state.str_at("installdir").unwrap_or_default();
            out.insert(
                id,
                InstalledApp {
                    name: app_name,
                    install_dir: apps.join("common").join(dir),
                },
            );
        }
    }
    out
}

fn numeric_dirs(dir: &Path) -> Vec<u32> {
    std::fs::read_dir(dir)
        .map(|it| {
            it.filter_map(|e| e.ok())
                .filter_map(|e| e.file_name().to_str()?.parse().ok())
                .collect()
        })
        .unwrap_or_default()
}

fn cloud_apps(user_dir: &Path) -> BTreeSet<u32> {
    numeric_dirs(user_dir)
        .into_iter()
        .filter(|id| {
            user_dir
                .join(id.to_string())
                .join("remotecache.vdf")
                .is_file()
        })
        .collect()
}

/// Apps with both a schema and progress cached for this account.
fn stats_apps(stats_dir: &Path, account_id: u32) -> BTreeSet<u32> {
    let prefix = format!("UserGameStats_{account_id}_");
    std::fs::read_dir(stats_dir)
        .map(|it| {
            it.filter_map(|e| e.ok())
                .filter_map(|e| {
                    let name = e.file_name().to_str()?.to_owned();
                    let id: u32 = name
                        .strip_prefix(&prefix)?
                        .strip_suffix(".bin")?
                        .parse()
                        .ok()?;
                    stats_dir
                        .join(format!("UserGameStatsSchema_{id}.bin"))
                        .is_file()
                        .then_some(id)
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Minutes played per app.
fn playtimes(user_dir: &Path) -> BTreeMap<u32, u32> {
    let Some(kv) = read_text(&user_dir.join("config").join("localconfig.vdf")) else {
        return BTreeMap::new();
    };
    let Some(apps) = kv.path(&["UserLocalConfigStore", "Software", "Valve", "Steam", "apps"])
    else {
        return BTreeMap::new();
    };
    apps.entries()
        .iter()
        .filter_map(|(id, app)| {
            let id: u32 = id.parse().ok()?;
            let minutes = u32::try_from(app.i64_at("Playtime")?).ok()?;
            Some((id, minutes))
        })
        .collect()
}

// ------------------------------------------------------------------ cloud

/// Display name of a Steam Cloud root folder.
pub fn root_label(root: i64) -> String {
    match root {
        0 => "Steam Cloud".into(),
        1 => "Game folder".into(),
        2 => "Documents".into(),
        3 => "AppData\\Local".into(),
        4 => "AppData\\Roaming".into(),
        9 => "Saved Games".into(),
        10 => "ProgramData".into(),
        12 => "AppData\\LocalLow".into(),
        other => format!("Root {other}"),
    }
}

/// The local folder a root refers to, when it can be resolved on this system.
fn root_dir(
    root: i64,
    user_dir: &Path,
    app_id: u32,
    install_dir: Option<&Path>,
) -> Option<PathBuf> {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    match root {
        0 => Some(user_dir.join(app_id.to_string()).join("remote")),
        1 => install_dir.map(Path::to_path_buf),
        2 if cfg!(windows) => env("USERPROFILE").map(|p| p.join("Documents")),
        3 if cfg!(windows) => env("LOCALAPPDATA"),
        4 if cfg!(windows) => env("APPDATA"),
        9 if cfg!(windows) => env("USERPROFILE").map(|p| p.join("Saved Games")),
        10 if cfg!(windows) => env("ProgramData"),
        12 if cfg!(windows) => env("USERPROFILE").map(|p| p.join("AppData").join("LocalLow")),
        _ => None,
    }
}

fn read_cloud_files(user_dir: &Path, app_id: u32, install_dir: Option<&Path>) -> Vec<CloudFile> {
    let path = user_dir.join(app_id.to_string()).join("remotecache.vdf");
    let Some(kv) = read_text(&path) else {
        return Vec::new();
    };
    let Some(app) = kv.get(&app_id.to_string()) else {
        return Vec::new();
    };
    parse_remotecache(
        app,
        // Cleaned, so a file can only resolve inside its root folder (deletes act on it).
        |root, rel| {
            root_dir(root, user_dir, app_id, install_dir)
                .map(|d| d.join(crate::ops::safe_relative(rel)))
        },
        |p| p.is_file(),
    )
}

/// Turns a remotecache block into files. `resolve(root, path)` gives the file's place on
/// disk, or None when the root folder is unknown on this system.
fn parse_remotecache(
    app: &Kv,
    resolve: impl Fn(i64, &str) -> Option<PathBuf>,
    exists: impl Fn(&Path) -> bool,
) -> Vec<CloudFile> {
    let mut files: Vec<CloudFile> = app
        .entries()
        .iter()
        .filter(|(_, v)| matches!(v, Kv::Obj(_)))
        .filter_map(|(path, entry)| {
            let root = entry.i64_at("root").unwrap_or(0);
            let size = entry
                .i64_at("size")
                .and_then(|s| u64::try_from(s).ok())
                .unwrap_or(0);
            let time = entry
                .i64_at("time")
                .or_else(|| entry.i64_at("remotetime"))?;
            let syncstate = entry.i64_at("syncstate").unwrap_or(0);
            let local = resolve(root, path);
            let sync = match local.as_deref().map(&exists) {
                Some(false) => SyncState::CloudOnly,
                _ if syncstate == 1 => SyncState::Synced,
                _ => SyncState::Pending,
            };
            Some(CloudFile {
                path: path.replace('\\', "/"),
                root: root_label(root),
                size,
                modified: Date::from_unix(time).unwrap_or(Date::new(1970, 1, 1, 0, 0)),
                sync,
                root_id: root,
                local,
                url: None,
            })
        })
        .collect();
    files.sort_by_key(|f| f.path.to_lowercase());
    files
}

// ------------------------------------------------------------ achievements

/// Steam's language names for localized schema strings.
fn steam_language(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "english",
        Lang::PtBr => "brazilian",
    }
}

/// A schema display string: either plain text or a table of languages.
fn localized(node: Option<&Kv>, lang: Lang) -> String {
    match node {
        Some(Kv::Obj(_)) => {
            let n = node.expect("checked");
            n.str_at(steam_language(lang))
                .or_else(|| n.str_at("english"))
                .or_else(|| {
                    n.entries()
                        .iter()
                        .find_map(|(k, v)| (k != "token").then(|| v.as_str()).flatten())
                })
                .unwrap_or_default()
        }
        Some(other) => other.as_str().unwrap_or_default(),
        None => String::new(),
    }
}

fn stat_kind(stat: &Kv) -> Option<i64> {
    // Older schemas store the type as a number, newer ones as a name.
    match stat.get("type")? {
        Kv::Str(s) => match s.to_ascii_uppercase().as_str() {
            "INT" => Some(1),
            "FLOAT" => Some(2),
            "AVGRATE" => Some(3),
            "ACHIEVEMENTS" => Some(4),
            "GROUPACHIEVEMENTS" => Some(5),
            other => other.parse().ok(),
        },
        other => other.as_i64(),
    }
}

fn read_stats(
    stats_dir: &Path,
    account_id: u32,
    app_id: u32,
    lang: Lang,
) -> (Vec<Achievement>, Vec<Stat>) {
    let schema = std::fs::read(stats_dir.join(format!("UserGameStatsSchema_{app_id}.bin")))
        .ok()
        .and_then(|d| vdf::parse_binary(&d).ok());
    let user = std::fs::read(stats_dir.join(format!("UserGameStats_{account_id}_{app_id}.bin")))
        .ok()
        .and_then(|d| vdf::parse_binary(&d).ok());
    match schema {
        Some(schema) => parse_stats(&schema, user.as_ref(), app_id, lang),
        None => (Vec::new(), Vec::new()),
    }
}

fn parse_stats(
    schema: &Kv,
    user: Option<&Kv>,
    app_id: u32,
    lang: Lang,
) -> (Vec<Achievement>, Vec<Stat>) {
    let Some(stats) = schema.path(&[&app_id.to_string(), "stats"]) else {
        return (Vec::new(), Vec::new());
    };
    let cache = user.and_then(|u| u.get("cache"));
    let mut achievements = Vec::new();
    let mut values = Vec::new();

    for (stat_id, stat) in stats.entries() {
        let saved = cache.and_then(|c| c.get(stat_id));
        let data = saved.and_then(|s| s.i64_at("data")).unwrap_or(0) as i32;
        match stat_kind(stat) {
            Some(4) | Some(5) => {
                let times = saved.and_then(|s| s.get("AchievementTimes"));
                for (bit, def) in stat.get("bits").map(Kv::entries).unwrap_or(&[]) {
                    let Ok(bit_index) = bit.parse::<u32>() else {
                        continue;
                    };
                    if bit_index > 31 {
                        continue;
                    }
                    let unlocked = (data as u32) & (1 << bit_index) != 0;
                    let display = def.get("display");
                    let unlocked_at = times
                        .and_then(|t| t.i64_at(bit))
                        .filter(|&t| t > 0)
                        .and_then(Date::from_unix);
                    achievements.push(Achievement {
                        id: def
                            .str_at("name")
                            .unwrap_or_else(|| format!("{stat_id}_{bit}")),
                        name: localized(display.and_then(|d| d.get("name")), lang),
                        description: localized(display.and_then(|d| d.get("desc")), lang),
                        unlocked,
                        unlocked_at: if unlocked { unlocked_at } else { None },
                        hidden: display.and_then(|d| d.i64_at("hidden")) == Some(1),
                        global_percent: None,
                        // SAM's rule: either of the two low bits means server-only.
                        protected: def.i64_at("permission").unwrap_or(0) & 3 != 0,
                    });
                }
            }
            Some(kind @ 1..=3) => {
                let id = stat.str_at("name").unwrap_or_else(|| stat_id.clone());
                let shown = localized(stat.path(&["display", "name"]), lang);
                let value = if kind == 1 {
                    StatValue::Int(i64::from(data))
                } else {
                    StatValue::Float(f64::from(f32::from_bits(data as u32)))
                };
                values.push(Stat {
                    name: if shown.is_empty() { id.clone() } else { shown },
                    id,
                    value,
                    increment_only: stat.i64_at("incrementonly") == Some(1),
                    protected: stat.i64_at("permission").unwrap_or(0) & 2 != 0,
                });
            }
            _ => {}
        }
    }
    (achievements, values)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remotecache_sync_states() {
        let kv = vdf::parse_text(
            r#""10" {
                "ChangeNumber" "5"
                "saves/a.sav" { "root" "0" "size" "100" "time" "1700000000" "syncstate" "1" }
                "saves/b.sav" { "root" "0" "size" "50" "time" "1700000000" "syncstate" "1" }
                "c.cfg" { "root" "2" "size" "7" "time" "1700000000" "syncstate" "3" }
            }"#,
        )
        .unwrap();
        let app = kv.get("10").unwrap();
        let files = parse_remotecache(
            app,
            |root, path| (root == 0).then(|| PathBuf::from(path)),
            |p| p == Path::new("saves/a.sav"),
        );
        assert_eq!(files.len(), 3);
        let by = |p: &str| files.iter().find(|f| f.path == p).unwrap();
        assert_eq!(by("saves/a.sav").sync, SyncState::Synced);
        assert_eq!(by("saves/b.sav").sync, SyncState::CloudOnly);
        assert_eq!(by("c.cfg").sync, SyncState::Pending);
        assert_eq!(by("c.cfg").root, "Documents");
        assert_eq!(by("saves/a.sav").size, 100);
    }

    fn obj(items: Vec<(&str, Kv)>) -> Kv {
        Kv::Obj(items.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
    }

    fn s(v: &str) -> Kv {
        Kv::Str(v.to_owned())
    }

    #[test]
    fn achievements_and_stats_from_schema() {
        let schema = obj(vec![(
            "99",
            obj(vec![(
                "stats",
                obj(vec![
                    (
                        "1",
                        obj(vec![
                            ("type", s("INT")),
                            ("name", s("KILLS")),
                            ("display", obj(vec![("name", s("Kills"))])),
                            ("incrementonly", Kv::Int(1)),
                        ]),
                    ),
                    (
                        "2",
                        obj(vec![
                            ("type", s("FLOAT")),
                            ("name", s("DIST")),
                            ("display", obj(vec![("name", s(""))])),
                        ]),
                    ),
                    (
                        "3",
                        obj(vec![
                            ("type", Kv::Int(4)),
                            (
                                "bits",
                                obj(vec![
                                    (
                                        "0",
                                        obj(vec![
                                            ("name", s("ACH_A")),
                                            (
                                                "display",
                                                obj(vec![
                                                    (
                                                        "name",
                                                        obj(vec![
                                                            ("english", s("First")),
                                                            ("brazilian", s("Primeira")),
                                                        ]),
                                                    ),
                                                    ("desc", obj(vec![("english", s("Do it"))])),
                                                    ("hidden", s("1")),
                                                ]),
                                            ),
                                        ]),
                                    ),
                                    ("1", obj(vec![("name", s("ACH_B"))])),
                                ]),
                            ),
                        ]),
                    ),
                ]),
            )]),
        )]);
        let user = obj(vec![(
            "cache",
            obj(vec![
                ("1", obj(vec![("data", Kv::Int(42))])),
                ("2", obj(vec![("data", Kv::Int(2.5f32.to_bits() as i32))])),
                (
                    "3",
                    obj(vec![
                        ("data", Kv::Int(0b01)),
                        ("AchievementTimes", obj(vec![("0", Kv::Int(1_700_000_000))])),
                    ]),
                ),
            ]),
        )]);

        let (ach, stats) = parse_stats(&schema, Some(&user), 99, Lang::PtBr);
        assert_eq!(ach.len(), 2);
        assert_eq!(ach[0].id, "ACH_A");
        assert_eq!(ach[0].name, "Primeira");
        assert_eq!(ach[0].description, "Do it");
        assert!(ach[0].hidden && ach[0].unlocked && ach[0].unlocked_at.is_some());
        assert!(!ach[1].unlocked);

        assert_eq!(stats.len(), 2);
        assert_eq!(stats[0].name, "Kills");
        assert_eq!(stats[0].value, StatValue::Int(42));
        assert!(stats[0].increment_only);
        assert_eq!(stats[1].name, "DIST");
        assert_eq!(stats[1].value, StatValue::Float(2.5));

        let (en, _) = parse_stats(&schema, None, 99, Lang::En);
        assert_eq!(en[0].name, "First");
        assert!(!en[0].unlocked);
    }

    #[test]
    fn account_id_from_steamid64() {
        assert_eq!(76_561_197_960_278_073u64 - STEAMID64_BASE, 12_345);
    }

    /// Loads a real Steam folder: `RERUN_STEAM_DIR=<path> cargo test real_library -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn real_library() {
        let dir = std::env::var("RERUN_STEAM_DIR").expect("set RERUN_STEAM_DIR");
        let t = std::time::Instant::now();
        let lib = load(Path::new(&dir), Lang::PtBr).unwrap();
        println!("loaded {} games in {:?}", lib.games.len(), t.elapsed());
        for g in &lib.games {
            println!(
                "{:>8} {:<40} files={:<4} ach={}/{:<4} stats={:<4} {}h",
                g.app_id,
                g.name.chars().take(40).collect::<String>(),
                g.files.len(),
                g.unlocked_count(),
                g.achievements.len(),
                g.stats.len(),
                g.playtime_hours
            );
        }
    }
}
