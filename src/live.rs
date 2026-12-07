//! Talks to the Steam client through `rerun-worker`.
//!
//! Steam binds a process to one App ID, so each request runs a short-lived worker process
//! (shipped next to the main executable): one JSON request on stdin, one JSON reply on
//! stdout. Reads give exact achievement progress (the local cache that `library` reads is
//! often empty) and the Steam Cloud API file list; writes apply achievements, stats and
//! cloud file changes.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::json;

use crate::cdp::{WebError, WebFile};
use crate::model::{Achievement, CloudFile, Date, Game, StatValue, SyncState};

#[derive(Debug, Deserialize)]
pub struct WorkerAchievement {
    pub id: String,
    pub name: String,
    pub description: String,
    pub hidden: bool,
    pub unlocked: bool,
    pub unlocked_at: u32,
    pub global_percent: Option<f32>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum WorkerValue {
    Int(i64),
    Float(f64),
}

#[derive(Debug, Deserialize)]
pub struct WorkerStat {
    pub id: String,
    pub value: WorkerValue,
}

#[derive(Debug, Deserialize)]
pub struct WorkerFile {
    pub name: String,
    pub size: u64,
    pub timestamp: i64,
    pub persisted: bool,
    pub exists: bool,
}

#[derive(Debug, Deserialize)]
pub struct WorkerCloud {
    pub quota_total: Option<u64>,
    pub files: Vec<WorkerFile>,
}

#[derive(Debug, Deserialize)]
pub struct WorkerOutput {
    pub achievements: Vec<WorkerAchievement>,
    pub stats: Vec<WorkerStat>,
    pub cloud: Option<WorkerCloud>,
}

/// Per-item outcome of a write.
#[derive(Debug, Default, Deserialize)]
pub struct BatchReply {
    pub done: Vec<String>,
    pub failed: Vec<(String, String)>,
}

/// Why a worker could not run; `Missing` and `Timeout` get localized messages.
#[derive(Debug)]
pub enum LiveError {
    Missing,
    Timeout,
    /// Details from the OS or the Steam client, shown as they are.
    Failed(String),
}

/// Longest a read or a stats write may run; the worker has its own shorter Steam
/// timeouts, so this only catches a worker stuck inside the Steam client.
const WORKER_TIMEOUT: Duration = Duration::from_secs(30);
/// Cloud transfers move whole files, so they get longer.
const TRANSFER_TIMEOUT: Duration = Duration::from_secs(300);

fn worker_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let name = if cfg!(windows) {
        "rerun-worker.exe"
    } else {
        "rerun-worker"
    };
    Some(exe.parent()?.join(name)).filter(|p| p.is_file())
}

/// The read request: which stats to read and how.
fn read_request(game: &Game) -> serde_json::Value {
    let stats: Vec<_> = game
        .stats
        .iter()
        .map(|s| json!({"id": s.id, "float": matches!(s.value, StatValue::Float(_))}))
        .collect();
    json!({"cmd": "read", "stats": stats})
}

/// The apply request for staged achievement and stat changes.
pub fn apply_request(
    achievements: &[(String, bool)],
    stats: &[(String, StatValue)],
) -> serde_json::Value {
    let stats: Vec<_> = stats
        .iter()
        .map(|(id, v)| match v {
            StatValue::Int(i) => json!({"id": id, "int": i}),
            StatValue::Float(f) => json!({"id": id, "float": f}),
        })
        .collect();
    json!({"cmd": "apply", "achievements": achievements, "stats": stats})
}

/// Runs one worker request and waits for its reply. Blocks: call it off the UI thread.
/// `account_id` makes the worker refuse to act for a different signed-in account.
pub fn call<T: DeserializeOwned>(
    app_id: u32,
    account_id: Option<u32>,
    mut request: serde_json::Value,
) -> Result<T, LiveError> {
    if let (Some(id), Some(obj)) = (account_id, request.as_object_mut()) {
        obj.insert("account_id".into(), json!(id));
    }
    let timeout = match request["cmd"].as_str() {
        Some("cloud_read" | "cloud_write") => TRANSFER_TIMEOUT,
        _ => WORKER_TIMEOUT,
    };
    run(app_id, &request.to_string(), timeout)
}

/// What a read brought back: the worker's answer, and the web file list when Steam was
/// in debug mode.
pub struct ReadResult {
    pub worker: Result<WorkerOutput, LiveError>,
    pub web: Option<Result<Vec<WebFile>, WebError>>,
}

/// Reads a game's achievements, stats and cloud files on a background thread;
/// `repaint` runs when it finishes.
pub fn spawn_read(
    game: &Game,
    account_id: Option<u32>,
    with_web: bool,
    repaint: impl Fn() + Send + 'static,
) -> Receiver<ReadResult> {
    let (tx, rx) = mpsc::channel();
    let app_id = game.app_id;
    let request = read_request(game);
    std::thread::spawn(move || {
        let worker = call(app_id, account_id, request);
        let web = with_web.then(|| crate::cdp::list_files(app_id));
        let _ = tx.send(ReadResult { worker, web });
        repaint();
    });
    rx
}

fn run<T: DeserializeOwned>(app_id: u32, request: &str, timeout: Duration) -> Result<T, LiveError> {
    let path = worker_path().ok_or(LiveError::Missing)?;
    let mut cmd = Command::new(path);
    cmd.arg(app_id.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = cmd.spawn().map_err(|e| LiveError::Failed(e.to_string()))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(request.as_bytes())
            .map_err(|e| LiveError::Failed(e.to_string()))?;
        // Dropping stdin closes it, so the worker sees the end of the request.
    }
    // Read both pipes on their own threads so a full pipe cannot stall the worker.
    let stdout = drain(child.stdout.take());
    let stderr = drain(child.stderr.take());
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() > timeout => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(LiveError::Timeout);
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(e) => return Err(LiveError::Failed(e.to_string())),
        }
    };
    let stdout = stdout.join().unwrap_or_default();
    let stderr = stderr.join().unwrap_or_default();
    if !status.success() {
        // The Steam API prints its own diagnostics first; the worker's message is last.
        let err = String::from_utf8_lossy(&stderr);
        let line = err
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("");
        return Err(LiveError::Failed(line.trim().to_owned()));
    }
    let text = String::from_utf8_lossy(&stdout);
    let json = text
        .lines()
        .rev()
        .find(|l| l.starts_with('{'))
        .unwrap_or("");
    serde_json::from_str(json).map_err(|e| LiveError::Failed(e.to_string()))
}

fn drain<R: std::io::Read + Send + 'static>(pipe: Option<R>) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut p) = pipe {
            let _ = p.read_to_end(&mut buf);
        }
        buf
    })
}

/// Applies a read to `game`. Names and descriptions from the local schema win, since
/// they follow rerun's language; the worker's follow the Steam client's.
pub fn merge(game: &mut Game, live: WorkerOutput) {
    // An empty answer means Steam listed nothing, not that the game lost its achievements.
    if !live.achievements.is_empty() {
        merge_achievements(game, live.achievements);
    }
    merge_stats(game, live.stats);
    if let Some(cloud) = live.cloud {
        merge_cloud(game, cloud);
    }
}

fn merge_achievements(game: &mut Game, live: Vec<WorkerAchievement>) {
    let mut merged = Vec::with_capacity(live.len());
    for w in live {
        let known = game.achievements.iter().find(|a| a.id == w.id);
        let pick = |schema: Option<&String>, steam: String| match schema {
            Some(text) if !text.is_empty() => text.clone(),
            _ if steam.is_empty() => w.id.clone(),
            _ => steam,
        };
        merged.push(Achievement {
            name: pick(known.map(|a| &a.name), w.name),
            description: pick(known.map(|a| &a.description), w.description),
            unlocked: w.unlocked,
            unlocked_at: (w.unlocked && w.unlocked_at > 0)
                .then(|| Date::from_unix(i64::from(w.unlocked_at)))
                .flatten(),
            hidden: w.hidden,
            global_percent: w.global_percent,
            protected: known.is_some_and(|a| a.protected),
            id: w.id,
        });
    }
    game.achievements = merged;
}

fn merge_stats(game: &mut Game, live: Vec<WorkerStat>) {
    for w in live {
        if let Some(stat) = game.stats.iter_mut().find(|s| s.id == w.id) {
            stat.value = match (stat.value, w.value) {
                (StatValue::Int(_), WorkerValue::Int(v)) => StatValue::Int(v),
                (StatValue::Float(_), WorkerValue::Float(v)) => StatValue::Float(v),
                (StatValue::Float(_), WorkerValue::Int(v)) => StatValue::Float(v as f64),
                (StatValue::Int(_), WorkerValue::Float(v)) => StatValue::Int(v as i64),
            };
        }
    }
}

/// The Steam Cloud API sees only root 0 files; Auto-Cloud files keep their local entry.
fn merge_cloud(game: &mut Game, cloud: WorkerCloud) {
    if let Some(total) = cloud.quota_total.filter(|t| *t > 0) {
        game.cloud_quota = Some(total);
    }
    let remote_dir = game.files.iter().find(|f| f.root_id == 0).and_then(|f| {
        let local = f.local.as_ref()?;
        let depth = f.path.split('/').count();
        local.ancestors().nth(depth).map(PathBuf::from)
    });
    for w in cloud.files {
        let sync = if !w.persisted {
            SyncState::LocalOnly
        } else if w.exists {
            SyncState::Synced
        } else {
            SyncState::CloudOnly
        };
        let modified = Date::from_unix(w.timestamp).unwrap_or(Date::new(1970, 1, 1, 0, 0));
        match game
            .files
            .iter_mut()
            .find(|f| f.root_id == 0 && f.path.eq_ignore_ascii_case(&w.name))
        {
            Some(f) => {
                f.size = w.size;
                f.modified = modified;
                f.sync = sync;
            }
            None => game.files.push(CloudFile {
                local: remote_dir
                    .as_ref()
                    .map(|d| d.join(crate::ops::safe_relative(&w.name))),
                path: w.name,
                root: crate::library::root_label(0),
                size: w.size,
                modified,
                sync,
                root_id: 0,
                url: None,
            }),
        }
    }
    game.files.sort_by_key(|f| f.path.to_lowercase());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Stat;

    fn game() -> Game {
        Game {
            app_id: 10,
            name: "Test".into(),
            playtime_hours: 0,
            cloud_quota: None,
            files: Vec::new(),
            achievements: vec![Achievement {
                id: "A".into(),
                name: "Nome local".into(),
                description: "Descrição".into(),
                unlocked: false,
                unlocked_at: None,
                hidden: false,
                global_percent: None,
                protected: false,
            }],
            stats: vec![
                Stat {
                    id: "kills".into(),
                    name: "Kills".into(),
                    value: StatValue::Int(0),
                    increment_only: true,
                    protected: false,
                },
                Stat {
                    id: "dist".into(),
                    name: "Distance".into(),
                    value: StatValue::Float(0.0),
                    increment_only: false,
                    protected: false,
                },
            ],
        }
    }

    #[test]
    fn parses_worker_json_and_merges() {
        let json = r#"{"achievements":[
            {"id":"A","name":"Steam name","description":"d","hidden":false,"unlocked":true,"unlocked_at":1700000000,"global_percent":12.5},
            {"id":"B","name":"","description":"","hidden":true,"unlocked":false,"unlocked_at":0,"global_percent":null}],
            "stats":[{"id":"kills","value":42},{"id":"dist","value":3.5},{"id":"unknown","value":1}],"cloud":null}"#;
        let out: WorkerOutput = serde_json::from_str(json).unwrap();
        let mut g = game();
        merge(&mut g, out);
        assert_eq!(g.achievements.len(), 2);
        let a = &g.achievements[0];
        assert_eq!(a.name, "Nome local", "the localized schema name wins");
        assert!(a.unlocked && a.unlocked_at.is_some());
        assert_eq!(a.global_percent, Some(12.5));
        let b = &g.achievements[1];
        assert_eq!(b.name, "B", "falls back to the id when no name is known");
        assert!(b.hidden && b.unlocked_at.is_none());
        assert_eq!(g.stats[0].value, StatValue::Int(42));
        assert_eq!(g.stats[1].value, StatValue::Float(3.5));
    }

    #[test]
    fn float_stat_accepts_whole_number_json() {
        let out: WorkerOutput =
            serde_json::from_str(r#"{"achievements":[],"stats":[{"id":"dist","value":3}]}"#)
                .unwrap();
        let mut g = game();
        merge(&mut g, out);
        assert_eq!(g.stats[1].value, StatValue::Float(3.0));
    }

    #[test]
    fn requests_mark_stat_types() {
        let read = read_request(&game());
        assert_eq!(read["cmd"], "read");
        assert_eq!(read["stats"][0]["float"], false);
        assert_eq!(read["stats"][1]["float"], true);
        let apply = apply_request(
            &[("A".into(), true)],
            &[
                ("kills".into(), StatValue::Int(3)),
                ("dist".into(), StatValue::Float(1.5)),
            ],
        );
        assert_eq!(apply["achievements"][0][1], true);
        assert_eq!(apply["stats"][0]["int"], 3);
        assert_eq!(apply["stats"][1]["float"], 1.5);
    }

    #[test]
    fn cloud_api_files_merge_into_root_zero() {
        let mut g = game();
        g.files.push(CloudFile {
            path: "save/a.sav".into(),
            root: "Steam Cloud".into(),
            size: 1,
            modified: Date::new(2020, 1, 1, 0, 0),
            sync: SyncState::Pending,
            root_id: 0,
            local: Some(PathBuf::from("/steam/remote/save/a.sav")),
            url: None,
        });
        let out: WorkerOutput = serde_json::from_str(
            r#"{"achievements":[],"stats":[],"cloud":{"quota_total":100,"files":[
            {"name":"save/a.sav","size":9,"timestamp":1700000000,"persisted":true,"exists":true},
            {"name":"save/b.sav","size":5,"timestamp":1700000000,"persisted":true,"exists":false}]}}"#,
        )
        .unwrap();
        merge(&mut g, out);
        assert_eq!(g.cloud_quota, Some(100));
        assert_eq!(g.files.len(), 2);
        assert_eq!(g.files[0].size, 9);
        assert_eq!(g.files[0].sync, SyncState::Synced);
        assert_eq!(g.files[1].sync, SyncState::CloudOnly);
        assert_eq!(
            g.files[1].local.as_deref(),
            Some(std::path::Path::new("/steam/remote/save/b.sav"))
        );
    }
}
