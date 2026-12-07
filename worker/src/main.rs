//! `rerun-worker <app_id>`: reads one game's achievements and stats through the running
//! Steam client and prints them as one JSON object on stdout.
//!
//! Steam binds a process to a single App ID, so the main app starts one worker per game.
//! Stdin lists the stats to read, one per line: `i <name>` (integer) or `f <name>` (float).

use std::io::{self, BufRead, Write};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;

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
struct Output {
    achievements: Vec<Achievement>,
    stats: Vec<Stat>,
}

/// How long to wait for Steam to sync the user's stats.
const STATS_TIMEOUT: Duration = Duration::from_secs(10);
/// How long to wait for the global unlock percentages before giving up on them.
const GLOBAL_TIMEOUT: Duration = Duration::from_secs(6);

fn main() {
    if let Err(err) = run() {
        eprintln!("{err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let app_id: u32 = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .filter(|id| *id > 0)
        .ok_or("usage: rerun-worker <app_id>")?;

    let mut wanted: Vec<(bool, String)> = Vec::new();
    for line in io::stdin().lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        if let Some(name) = line.strip_prefix("i ") {
            wanted.push((false, name.to_owned()));
        } else if let Some(name) = line.strip_prefix("f ") {
            wanted.push((true, name.to_owned()));
        }
    }

    let client = steamworks::Client::init_app(app_id).map_err(|e| format!("steam: {e}"))?;
    let stats = client.user_stats();

    // Wait until Steam has synced this user's stats; before that every achievement reads
    // as locked. Newer SDKs sync on init, so the explicit request only speeds things up.
    let me = client.user().steam_id();
    let received = Arc::new(Mutex::new(None::<bool>));
    let flag = Arc::clone(&received);
    let _handle = client.register_callback(move |cb: steamworks::UserStatsReceived| {
        if cb.steam_id == me {
            *flag.lock().unwrap() = Some(cb.result.is_ok());
        }
    });
    stats.request_user_stats(me.raw());
    let start = Instant::now();
    while received.lock().unwrap().is_none() && start.elapsed() < STATS_TIMEOUT {
        client.run_callbacks();
        std::thread::sleep(Duration::from_millis(50));
    }
    match *received.lock().unwrap() {
        Some(true) => {}
        Some(false) => return Err("steam: could not load this game's stats".into()),
        None => return Err("steam: timed out loading this game's stats".into()),
    }

    let done = Arc::new(Mutex::new(None::<bool>));
    let flag = Arc::clone(&done);
    stats.request_global_achievement_percentages(move |res| {
        *flag.lock().unwrap() = Some(res.is_ok());
    });
    let start = Instant::now();
    while done.lock().unwrap().is_none() && start.elapsed() < GLOBAL_TIMEOUT {
        client.run_callbacks();
        std::thread::sleep(Duration::from_millis(50));
    }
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
        .into_iter()
        .filter_map(|(float, id)| {
            let value = if float {
                Value::Float(f64::from(stats.get_stat_f32(&id).ok()?))
            } else {
                Value::Int(i64::from(stats.get_stat_i32(&id).ok()?))
            };
            Some(Stat { id, value })
        })
        .collect();

    let out = Output {
        achievements,
        stats: stats_out,
    };
    let json = serde_json::to_string(&out).map_err(|e| e.to_string())?;
    let mut stdout = io::stdout().lock();
    writeln!(stdout, "{json}").map_err(|e| e.to_string())
}
