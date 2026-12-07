//! Fictional sample data for the phase 1 design review. No real game is represented.

use crate::model::{Achievement, CloudFile, Date, Game, Stat, StatValue, SyncState};

fn f(path: &str, root: &str, size: u64, modified: Date, sync: SyncState) -> CloudFile {
    CloudFile {
        path: path.into(),
        root: root.into(),
        size,
        modified,
        sync,
        root_id: 1,
        local: None,
        url: None,
    }
}

fn a(
    id: &str,
    name: &str,
    desc: &str,
    unlocked: Option<Date>,
    hidden: bool,
    pct: f32,
) -> Achievement {
    Achievement {
        id: id.into(),
        name: name.into(),
        description: desc.into(),
        unlocked: unlocked.is_some(),
        unlocked_at: unlocked,
        hidden,
        global_percent: Some(pct),
        protected: false,
    }
}

fn s(id: &str, name: &str, value: StatValue, increment_only: bool) -> Stat {
    Stat {
        id: id.into(),
        name: name.into(),
        value,
        increment_only,
        protected: false,
    }
}

const MB: u64 = 1024 * 1024;
const KB: u64 = 1024;

pub fn games() -> Vec<Game> {
    use SyncState::*;
    vec![
        Game {
            app_id: 1_204_330,
            name: "Hollow Lantern".into(),
            playtime_hours: 142,
            cloud_quota: Some(200 * MB),
            files: vec![
                f(
                    "saves/slot1/world.sav",
                    "WinAppDataLocal",
                    18 * MB + 300 * KB,
                    Date::new(2026, 11, 30, 22, 14),
                    Synced,
                ),
                f(
                    "saves/slot1/player.sav",
                    "WinAppDataLocal",
                    412 * KB,
                    Date::new(2026, 11, 30, 22, 14),
                    Synced,
                ),
                f(
                    "saves/slot2/world.sav",
                    "WinAppDataLocal",
                    9 * MB + 800 * KB,
                    Date::new(2026, 10, 2, 19, 40),
                    Conflict,
                ),
                f(
                    "saves/slot2/player.sav",
                    "WinAppDataLocal",
                    398 * KB,
                    Date::new(2026, 10, 2, 19, 40),
                    Synced,
                ),
                f(
                    "saves/autosave.sav",
                    "WinAppDataLocal",
                    17 * MB,
                    Date::new(2026, 12, 6, 23, 51),
                    LocalOnly,
                ),
                f(
                    "config/settings.ini",
                    "WinMyDocuments",
                    3 * KB,
                    Date::new(2026, 9, 14, 10, 2),
                    Synced,
                ),
                f(
                    "config/keybinds.json",
                    "WinMyDocuments",
                    7 * KB,
                    Date::new(2026, 9, 14, 10, 2),
                    CloudOnly,
                ),
                f(
                    "screenshots/thumb_0042.png",
                    "GameInstall",
                    640 * KB,
                    Date::new(2026, 8, 1, 16, 30),
                    Synced,
                ),
            ],
            achievements: vec![
                a(
                    "ACH_FIRST_LIGHT",
                    "First light",
                    "Light the lantern for the first time.",
                    Some(Date::new(2025, 4, 2, 20, 11)),
                    false,
                    92.4,
                ),
                a(
                    "ACH_DEEP_WELL",
                    "Down the well",
                    "Reach the bottom of the old well.",
                    Some(Date::new(2025, 4, 9, 21, 3)),
                    false,
                    61.8,
                ),
                a(
                    "ACH_NO_DAMAGE",
                    "Untouched",
                    "Finish a chapter without taking damage.",
                    None,
                    false,
                    7.2,
                ),
                a(
                    "ACH_ALL_MOTHS",
                    "Moth keeper",
                    "Collect all 40 moths.",
                    None,
                    false,
                    3.1,
                ),
                a(
                    "ACH_SECRET_END",
                    "The other door",
                    "Find the hidden ending.",
                    None,
                    true,
                    1.4,
                ),
                a(
                    "ACH_SPEED",
                    "Lights out",
                    "Finish the game in under 3 hours.",
                    None,
                    false,
                    0.6,
                ),
                a(
                    "ACH_CHAPTER_3",
                    "Halfway home",
                    "Complete chapter 3.",
                    Some(Date::new(2025, 5, 1, 23, 45)),
                    false,
                    44.0,
                ),
                a(
                    "ACH_MERCHANT",
                    "Good customer",
                    "Buy every item from the merchant.",
                    Some(Date::new(2025, 6, 18, 18, 20)),
                    false,
                    18.9,
                ),
            ],
            stats: vec![
                s("STAT_MOTHS", "Moths collected", StatValue::Int(27), true),
                s("STAT_DEATHS", "Deaths", StatValue::Int(311), true),
                s(
                    "STAT_DISTANCE",
                    "Distance walked (km)",
                    StatValue::Float(842.5),
                    true,
                ),
                s(
                    "STAT_BEST_TIME",
                    "Best chapter time (s)",
                    StatValue::Float(1312.0),
                    false,
                ),
                s("STAT_LANTERN_OIL", "Lantern oil", StatValue::Int(64), false),
            ],
        },
        Game {
            app_id: 2_051_120,
            name: "Signal Drift".into(),
            playtime_hours: 38,
            cloud_quota: Some(50 * MB),
            files: vec![
                f(
                    "profile.dat",
                    "WinAppDataRoaming",
                    96 * KB,
                    Date::new(2026, 12, 1, 12, 0),
                    Synced,
                ),
                f(
                    "runs/history.db",
                    "WinAppDataRoaming",
                    2 * MB + 100 * KB,
                    Date::new(2026, 12, 1, 12, 0),
                    Synced,
                ),
            ],
            achievements: vec![
                a(
                    "A_BOOT",
                    "Boot sequence",
                    "Start your first run.",
                    Some(Date::new(2026, 11, 20, 9, 30)),
                    false,
                    98.0,
                ),
                a(
                    "A_SECTOR_5",
                    "Far out",
                    "Reach sector 5.",
                    None,
                    false,
                    22.5,
                ),
                a(
                    "A_PACIFIST",
                    "Radio silence",
                    "Win a run without firing.",
                    None,
                    true,
                    0.9,
                ),
            ],
            stats: vec![s("S_RUNS", "Runs started", StatValue::Int(54), true)],
        },
        Game {
            app_id: 990_080,
            name: "Copperline Rails".into(),
            playtime_hours: 260,
            cloud_quota: Some(1024 * MB),
            files: (1..=14)
                .map(|i| {
                    f(
                        &format!("maps/network_{i:02}.rail"),
                        "GameInstall",
                        (i as u64) * 3 * MB,
                        Date::new(2026, 7, i as u8, 14, 5),
                        if i % 5 == 0 { CloudOnly } else { Synced },
                    )
                })
                .collect(),
            achievements: vec![],
            stats: vec![],
        },
        Game {
            app_id: 1_440_900,
            name: "Quiet Orchard".into(),
            playtime_hours: 12,
            cloud_quota: None,
            files: vec![],
            achievements: vec![
                a(
                    "ORCH_PLANT",
                    "Green thumb",
                    "Plant your first tree.",
                    Some(Date::new(2026, 2, 3, 15, 0)),
                    false,
                    88.1,
                ),
                a(
                    "ORCH_HARVEST",
                    "Bushels",
                    "Harvest 1,000 apples.",
                    None,
                    false,
                    12.6,
                ),
            ],
            stats: vec![
                s("ORCH_APPLES", "Apples harvested", StatValue::Int(420), true),
                s("ORCH_TREES", "Trees planted", StatValue::Int(38), true),
            ],
        },
        Game {
            app_id: 730_555,
            name: "Paper Kingdoms".into(),
            playtime_hours: 3,
            cloud_quota: Some(10 * MB),
            files: vec![f(
                "save.json",
                "WinMyDocuments",
                12 * KB,
                Date::new(2026, 3, 9, 8, 45),
                Synced,
            )],
            achievements: vec![],
            stats: vec![],
        },
    ]
}

/// A game with nothing in it, for the empty-state preview.
pub fn empty_game() -> Game {
    Game {
        app_id: 480_001,
        name: "Blank Canvas".into(),
        playtime_hours: 0,
        cloud_quota: None,
        files: vec![],
        achievements: vec![],
        stats: vec![],
    }
}
