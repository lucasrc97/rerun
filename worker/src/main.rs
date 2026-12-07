//! `rerun-worker <app_id>`: talks to the running Steam client as one game.
//!
//! Steam binds a process to a single App ID, so the main app starts one short-lived worker
//! per request. The request is one JSON object on stdin (see [`Request`]); the reply is one
//! JSON object on stdout. Errors go to stderr with a non-zero exit code.

use std::ffi::CString;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use steamworks::sys;

/// How long to wait for Steam to sync the user's stats.
const STATS_TIMEOUT: Duration = Duration::from_secs(10);
/// How long to wait for the global unlock percentages before giving up on them.
const GLOBAL_TIMEOUT: Duration = Duration::from_secs(6);
/// How long to wait for Steam to confirm that changed stats were stored.
const STORE_TIMEOUT: Duration = Duration::from_secs(10);
/// Upload chunk size; Steam's stream API takes at most 100 MiB per chunk.
const CHUNK: usize = 8 * 1024 * 1024;
/// Steam's invalid write-stream handle.
const INVALID_STREAM: u64 = u64::MAX;

#[derive(Deserialize)]
struct Request {
    /// Refuse to act when Steam is signed in to a different account than rerun shows.
    #[serde(default)]
    account_id: Option<u32>,
    #[serde(flatten)]
    command: Command,
}

#[derive(Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum Command {
    /// Achievements, stats and the cloud file list.
    Read { stats: Vec<StatRef> },
    /// Sets achievements and stats, then stores them.
    Apply {
        achievements: Vec<(String, bool)>,
        stats: Vec<StatSet>,
    },
    /// Copies cloud files to local paths.
    CloudRead { files: Vec<FileCopy> },
    /// Uploads local files to the cloud.
    CloudWrite { files: Vec<FileCopy> },
    /// Deletes files from the cloud and from Steam's local cloud folder.
    CloudDelete { names: Vec<String> },
    /// Removes files from the cloud and keeps the local copy.
    CloudForget { names: Vec<String> },
}

#[derive(Deserialize)]
struct StatRef {
    id: String,
    float: bool,
}

#[derive(Deserialize)]
struct StatSet {
    id: String,
    #[serde(default)]
    int: Option<i64>,
    #[serde(default)]
    float: Option<f64>,
}

#[derive(Deserialize)]
struct FileCopy {
    /// Name in the cloud.
    name: String,
    /// Local file: the destination for reads, the source for writes.
    path: PathBuf,
}

#[derive(Serialize)]
struct Achievement {
    id: String,
    name: String,
    description: String,
    hidden: bool,
    unlocked: bool,
    unlocked_at: u32,
    global_percent: Option<f32>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum Value {
    Int(i64),
    Float(f64),
}

#[derive(Serialize)]
struct Stat {
    id: String,
    value: Value,
}

#[derive(Serialize)]
struct CloudFile {
    name: String,
    size: u64,
    timestamp: i64,
    persisted: bool,
    exists: bool,
}

#[derive(Serialize)]
struct Cloud {
    enabled_account: bool,
    enabled_app: bool,
    quota_total: Option<u64>,
    quota_available: Option<u64>,
    files: Vec<CloudFile>,
}

#[derive(Serialize)]
struct ReadReply {
    achievements: Vec<Achievement>,
    stats: Vec<Stat>,
    cloud: Cloud,
}

/// Per-item outcome for commands that act on several items.
#[derive(Serialize, Default)]
struct BatchReply {
    done: Vec<String>,
    failed: Vec<(String, String)>,
}

fn main() {
    match run() {
        Ok(json) => {
            let mut out = io::stdout().lock();
            let _ = writeln!(out, "{json}");
        }
        Err(err) => {
            eprintln!("{err}");
            std::process::exit(1);
        }
    }
}

fn run() -> Result<String, String> {
    let app_id: u32 = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .filter(|id| *id > 0)
        .ok_or("usage: rerun-worker <app_id> < request.json")?;
    let mut input = String::new();
    io::stdin()
        .read_to_string(&mut input)
        .map_err(|e| e.to_string())?;
    let request: Request = serde_json::from_str(&input).map_err(|e| format!("bad request: {e}"))?;

    let client = steamworks::Client::init_app(app_id).map_err(|e| format!("steam: {e}"))?;
    let me = client.user().steam_id();
    if let Some(expected) = request.account_id
        && me.account_id().raw() != expected
    {
        return Err("steam: signed in to a different account than rerun shows".into());
    }

    let json = match request.command {
        Command::Read { stats } => {
            wait_for_stats(&client)?;
            serde_json::to_string(&read(&client, &stats))
        }
        Command::Apply {
            achievements,
            stats,
        } => {
            wait_for_stats(&client)?;
            serde_json::to_string(&apply(&client, &achievements, &stats)?)
        }
        Command::CloudRead { files } => serde_json::to_string(&cloud_read(&client, &files)),
        Command::CloudWrite { files } => serde_json::to_string(&cloud_write(&files)?),
        Command::CloudDelete { names } => {
            serde_json::to_string(&cloud_each(&client, &names, |f| f.delete()))
        }
        Command::CloudForget { names } => {
            serde_json::to_string(&cloud_each(&client, &names, |f| f.forget()))
        }
    };
    json.map_err(|e| e.to_string())
}

/// Runs Steam callbacks until `done` returns true or `timeout` passes.
fn pump(client: &steamworks::Client, timeout: Duration, done: impl Fn() -> bool) {
    let start = Instant::now();
    while !done() && start.elapsed() < timeout {
        client.run_callbacks();
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Waits until Steam has synced this user's stats; before that every achievement reads
/// as locked and nothing can be set.
fn wait_for_stats(client: &steamworks::Client) -> Result<(), String> {
    let me = client.user().steam_id();
    let received = Arc::new(Mutex::new(None::<bool>));
    let flag = Arc::clone(&received);
    let _handle = client.register_callback(move |cb: steamworks::UserStatsReceived| {
        if cb.steam_id == me {
            *flag.lock().unwrap() = Some(cb.result.is_ok());
        }
    });
    client.user_stats().request_user_stats(me.raw());
    pump(client, STATS_TIMEOUT, || received.lock().unwrap().is_some());
    let result = *received.lock().unwrap();
    match result {
        Some(true) => Ok(()),
        Some(false) => Err("steam: could not load this game's stats".into()),
        None => Err("steam: timed out loading this game's stats".into()),
    }
}

fn read(client: &steamworks::Client, wanted: &[StatRef]) -> ReadReply {
    let stats = client.user_stats();

    let done = Arc::new(Mutex::new(None::<bool>));
    let flag = Arc::clone(&done);
    stats.request_global_achievement_percentages(move |res| {
        *flag.lock().unwrap() = Some(res.is_ok());
    });
    pump(client, GLOBAL_TIMEOUT, || done.lock().unwrap().is_some());
    let have_global = done.lock().unwrap().unwrap_or(false);

    let mut achievements = Vec::new();
    for id in stats.get_achievement_names().unwrap_or_default() {
        let helper = stats.achievement(&id);
        let (unlocked, unlocked_at) = helper
            .get_achievement_and_unlock_time()
            .unwrap_or((false, 0));
        let attr = |key| {
            helper
                .get_achievement_display_attribute(key)
                .unwrap_or("")
                .to_owned()
        };
        achievements.push(Achievement {
            name: attr("name"),
            description: attr("desc"),
            hidden: attr("hidden") == "1",
            unlocked,
            unlocked_at,
            global_percent: if have_global {
                helper.get_achievement_achieved_percent().ok()
            } else {
                None
            },
            id,
        });
    }

    let stats_out = wanted
        .iter()
        .filter_map(|s| {
            let value = if s.float {
                Value::Float(f64::from(stats.get_stat_f32(&s.id).ok()?))
            } else {
                Value::Int(i64::from(stats.get_stat_i32(&s.id).ok()?))
            };
            Some(Stat {
                id: s.id.clone(),
                value,
            })
        })
        .collect();

    ReadReply {
        achievements,
        stats: stats_out,
        cloud: cloud_list(client),
    }
}

fn cloud_list(client: &steamworks::Client) -> Cloud {
    let rs = client.remote_storage();
    let files = rs
        .files()
        .into_iter()
        .map(|info| {
            let file = rs.file(&info.name);
            CloudFile {
                size: info.size,
                timestamp: file.timestamp(),
                persisted: file.is_persisted(),
                exists: file.exists(),
                name: info.name,
            }
        })
        .collect();
    let (mut total, mut available) = (0u64, 0u64);
    // SAFETY: the client is initialized; the pointers are valid for the call.
    let quota = unsafe {
        let raw = sys::SteamAPI_SteamRemoteStorage_v016();
        !raw.is_null()
            && sys::SteamAPI_ISteamRemoteStorage_GetQuota(raw, &mut total, &mut available)
    };
    Cloud {
        enabled_account: rs.is_cloud_enabled_for_account(),
        enabled_app: rs.is_cloud_enabled_for_app(),
        quota_total: quota.then_some(total),
        quota_available: quota.then_some(available),
        files,
    }
}

fn apply(
    client: &steamworks::Client,
    achievements: &[(String, bool)],
    stats_in: &[StatSet],
) -> Result<BatchReply, String> {
    let stats = client.user_stats();
    let mut reply = BatchReply::default();
    for (id, unlock) in achievements {
        let helper = stats.achievement(id);
        let ok = if *unlock {
            helper.set()
        } else {
            helper.clear()
        };
        match ok {
            Ok(()) => reply.done.push(id.clone()),
            Err(()) => reply.failed.push((id.clone(), "rejected by Steam".into())),
        }
    }
    for s in stats_in {
        // Steam's stat API is 32-bit; out-of-range values are refused, not wrapped.
        let ok = match (s.int, s.float) {
            (Some(v), _) => match i32::try_from(v) {
                Ok(v) => stats.set_stat_i32(&s.id, v),
                Err(_) => Err(()),
            },
            (None, Some(v)) => stats.set_stat_f32(&s.id, v as f32),
            (None, None) => Err(()),
        };
        match ok {
            Ok(()) => reply.done.push(s.id.clone()),
            Err(()) => reply
                .failed
                .push((s.id.clone(), "rejected by Steam".into())),
        }
    }
    if reply.done.is_empty() {
        return Ok(reply);
    }

    let stored = Arc::new(Mutex::new(None::<bool>));
    let flag = Arc::clone(&stored);
    let _handle = client.register_callback(move |cb: steamworks::UserStatsStored| {
        *flag.lock().unwrap() = Some(cb.result.is_ok());
    });
    stats
        .store_stats()
        .map_err(|()| "steam: could not store the changes".to_owned())?;
    pump(client, STORE_TIMEOUT, || stored.lock().unwrap().is_some());
    let result = *stored.lock().unwrap();
    match result {
        Some(true) => Ok(reply),
        Some(false) => Err("steam: the server refused the changes".into()),
        None => Err("steam: timed out storing the changes".into()),
    }
}

fn cloud_read(client: &steamworks::Client, files: &[FileCopy]) -> BatchReply {
    let rs = client.remote_storage();
    let mut reply = BatchReply::default();
    for f in files {
        let result = (|| -> Result<(), String> {
            let file = rs.file(&f.name);
            if !file.exists() {
                return Err("not on this computer".into());
            }
            let mut data = Vec::new();
            file.read()
                .read_to_end(&mut data)
                .map_err(|e| e.to_string())?;
            if let Some(dir) = f.path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            std::fs::write(&f.path, data).map_err(|e| e.to_string())
        })();
        match result {
            Ok(()) => reply.done.push(f.name.clone()),
            Err(e) => reply.failed.push((f.name.clone(), e)),
        }
    }
    reply
}

/// Uploads with Steam's stream API, cancelling on any failure so a partial file never
/// replaces the cloud copy.
fn cloud_write(files: &[FileCopy]) -> Result<BatchReply, String> {
    // SAFETY: the client is initialized for the life of this process.
    let rs = unsafe { sys::SteamAPI_SteamRemoteStorage_v016() };
    if rs.is_null() {
        return Err("steam: remote storage is not available".into());
    }
    let mut reply = BatchReply::default();
    for f in files {
        let result = (|| -> Result<(), String> {
            let data = std::fs::read(&f.path).map_err(|e| e.to_string())?;
            let name = CString::new(f.name.as_str()).map_err(|e| e.to_string())?;
            // SAFETY: `rs` is valid, `name` outlives the calls, chunks point into `data`.
            unsafe {
                let handle =
                    sys::SteamAPI_ISteamRemoteStorage_FileWriteStreamOpen(rs, name.as_ptr());
                if handle == INVALID_STREAM {
                    return Err("Steam refused the upload (cloud full or disabled?)".into());
                }
                for chunk in data.chunks(CHUNK) {
                    let ok = sys::SteamAPI_ISteamRemoteStorage_FileWriteStreamWriteChunk(
                        rs,
                        handle,
                        chunk.as_ptr().cast(),
                        chunk.len() as i32,
                    );
                    if !ok {
                        sys::SteamAPI_ISteamRemoteStorage_FileWriteStreamCancel(rs, handle);
                        return Err("upload failed".into());
                    }
                }
                if !sys::SteamAPI_ISteamRemoteStorage_FileWriteStreamClose(rs, handle) {
                    return Err("Steam did not accept the file".into());
                }
            }
            Ok(())
        })();
        match result {
            Ok(()) => reply.done.push(f.name.clone()),
            Err(e) => reply.failed.push((f.name.clone(), e)),
        }
    }
    Ok(reply)
}

fn cloud_each(
    client: &steamworks::Client,
    names: &[String],
    act: impl Fn(&steamworks::SteamFile) -> bool,
) -> BatchReply {
    let rs = client.remote_storage();
    let mut reply = BatchReply::default();
    for name in names {
        if act(&rs.file(name)) {
            reply.done.push(name.clone());
        } else {
            reply
                .failed
                .push((name.clone(), "rejected by Steam".into()));
        }
    }
    reply
}
