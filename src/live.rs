//! Live achievements and stats, read through the Steam client by `rerun-worker`.
//!
//! Steam binds a process to one App ID, so each game is read by a short-lived worker
//! process (shipped next to the main executable). The local cache that `library` reads is
//! often empty for games not played recently; the worker gives the true progress.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::model::{Achievement, Date, Game, StatValue};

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
pub struct WorkerOutput {
    pub achievements: Vec<WorkerAchievement>,
    pub stats: Vec<WorkerStat>,
}

/// Why a worker could not run; `Missing` gets its own localized message.
#[derive(Debug)]
pub enum LiveError {
    Missing,
    Timeout,
    /// Details from the OS or the Steam client, shown as they are.
    Failed(String),
}

/// Longest a worker may run; it has its own shorter Steam timeouts, so this only
/// catches a worker stuck inside the Steam client.
const WORKER_TIMEOUT: Duration = Duration::from_secs(30);

fn worker_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let name = if cfg!(windows) {
        "rerun-worker.exe"
    } else {
        "rerun-worker"
    };
    Some(exe.parent()?.join(name)).filter(|p| p.is_file())
}

/// The stdin lines that tell the worker which stats to read and how.
fn stat_request(game: &Game) -> String {
    game.stats
        .iter()
        .map(|s| match s.value {
            StatValue::Int(_) => format!("i {}\n", s.id),
            StatValue::Float(_) => format!("f {}\n", s.id),
        })
        .collect()
}

/// Starts the worker for `game` on a background thread; `repaint` runs when it finishes.
pub fn spawn(
    game: &Game,
    repaint: impl Fn() + Send + 'static,
) -> Receiver<Result<WorkerOutput, LiveError>> {
    let (tx, rx) = mpsc::channel();
    let app_id = game.app_id;
    let request = stat_request(game);
    std::thread::spawn(move || {
        let _ = tx.send(run(app_id, &request));
        repaint();
    });
    rx
}

fn run(app_id: u32, request: &str) -> Result<WorkerOutput, LiveError> {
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
    }
    // Read both pipes on their own threads so a full pipe cannot stall the worker.
    let stdout = drain(child.stdout.take());
    let stderr = drain(child.stderr.take());
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() > WORKER_TIMEOUT => {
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

/// Applies live progress to `game`. Names and descriptions from the local schema win,
/// since they follow rerun's language; the worker's follow the Steam client's.
pub fn merge(game: &mut Game, live: WorkerOutput) {
    // An empty answer means Steam listed nothing, not that the game lost its achievements.
    if !live.achievements.is_empty() {
        merge_achievements(game, live.achievements);
    }
    merge_stats(game, live.stats);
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
            }],
            stats: vec![
                Stat {
                    id: "kills".into(),
                    name: "Kills".into(),
                    value: StatValue::Int(0),
                    increment_only: true,
                },
                Stat {
                    id: "dist".into(),
                    name: "Distance".into(),
                    value: StatValue::Float(0.0),
                    increment_only: false,
                },
            ],
        }
    }

    #[test]
    fn parses_worker_json_and_merges() {
        let json = r#"{"achievements":[
            {"id":"A","name":"Steam name","description":"d","hidden":false,"unlocked":true,"unlocked_at":1700000000,"global_percent":12.5},
            {"id":"B","name":"","description":"","hidden":true,"unlocked":false,"unlocked_at":0,"global_percent":null}],
            "stats":[{"id":"kills","value":42},{"id":"dist","value":3.5},{"id":"unknown","value":1}]}"#;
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
    fn stat_request_marks_types() {
        assert_eq!(stat_request(&game()), "i kills\nf dist\n");
    }
}
