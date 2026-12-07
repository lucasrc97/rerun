//! Data the views display. Phase 1 fills it from `mock`; later phases from Steam.

use crate::i18n::Lang;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
}

impl Date {
    pub const fn new(year: u16, month: u8, day: u8, hour: u8, minute: u8) -> Self {
        Self {
            year,
            month,
            day,
            hour,
            minute,
        }
    }

    /// Converts a Unix timestamp (UTC) to local time.
    pub fn from_unix(secs: i64) -> Option<Self> {
        use chrono::{Datelike, Local, TimeZone, Timelike};
        let t = Local.timestamp_opt(secs, 0).single()?;
        Some(Self::new(
            u16::try_from(t.year()).ok()?,
            t.month() as u8,
            t.day() as u8,
            t.hour() as u8,
            t.minute() as u8,
        ))
    }

    /// Date only, in the language's regional order.
    pub fn format_date(&self, lang: Lang) -> String {
        match lang {
            Lang::En => format!("{}-{:02}-{:02}", self.year, self.month, self.day),
            Lang::PtBr => format!("{:02}/{:02}/{}", self.day, self.month, self.year),
        }
    }

    pub fn format_datetime(&self, lang: Lang) -> String {
        format!(
            "{} {:02}:{:02}",
            self.format_date(lang),
            self.hour,
            self.minute
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncState {
    Synced,
    LocalOnly,
    CloudOnly,
    Conflict,
    /// Steam has not finished syncing this file.
    Pending,
}

#[derive(Clone, Debug)]
pub struct CloudFile {
    /// Path relative to the root, with `/` separators.
    pub path: String,
    /// Where the file lives on disk, such as "Documents" or "Game folder".
    pub root: String,
    pub size: u64,
    pub modified: Date,
    pub sync: SyncState,
    /// Steam's root id: 0 is the Steam Cloud API folder, others are Auto-Cloud folders.
    pub root_id: i64,
    /// Where the file is on this computer, when the root folder is known.
    pub local: Option<std::path::PathBuf>,
    /// Download link from Steam's cloud web page, when it was loaded.
    pub url: Option<String>,
}

impl CloudFile {
    /// Identifies a file across roots: the same path can exist in several roots.
    pub fn key(&self) -> String {
        format!("{}\u{1f}{}", self.root_id, self.path)
    }

    pub fn file_name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }

    pub fn folder(&self) -> &str {
        match self.path.rfind('/') {
            Some(i) => &self.path[..i],
            None => "",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Achievement {
    pub id: String,
    pub name: String,
    pub description: String,
    pub unlocked: bool,
    pub unlocked_at: Option<Date>,
    pub hidden: bool,
    /// Share of players who unlocked it, 0–100, when known.
    pub global_percent: Option<f32>,
    /// Only the game's servers may change it (schema permission bits).
    pub protected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StatValue {
    Int(i64),
    Float(f64),
}

#[derive(Clone, Debug)]
pub struct Stat {
    pub id: String,
    pub name: String,
    pub value: StatValue,
    pub increment_only: bool,
    /// Only the game's servers may change it (schema permission bits).
    pub protected: bool,
}

#[derive(Clone, Debug)]
pub struct Game {
    pub app_id: u32,
    pub name: String,
    pub playtime_hours: u32,
    /// Cloud quota in bytes, when known (only the Steam API reports it).
    pub cloud_quota: Option<u64>,
    pub files: Vec<CloudFile>,
    pub achievements: Vec<Achievement>,
    pub stats: Vec<Stat>,
}

impl Game {
    pub fn cloud_used(&self) -> u64 {
        self.files
            .iter()
            .filter(|f| f.sync != SyncState::LocalOnly)
            .map(|f| f.size)
            .sum()
    }

    pub fn unlocked_count(&self) -> usize {
        self.achievements.iter().filter(|a| a.unlocked).count()
    }

    /// Two-letter initials for the placeholder avatar.
    pub fn initials(&self) -> String {
        let mut words = self
            .name
            .split_whitespace()
            .filter_map(|w| w.chars().next());
        let first = words.next().unwrap_or('?');
        match words.next() {
            Some(second) => format!("{first}{second}"),
            None => first.to_string(),
        }
        .to_uppercase()
    }

    /// Stable hue for the placeholder avatar, from the App ID.
    pub fn hue(&self) -> f32 {
        (self.app_id.wrapping_mul(2_654_435_761) % 360) as f32 / 360.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, size: u64, sync: SyncState) -> CloudFile {
        CloudFile {
            path: path.into(),
            root: "GameInstall".into(),
            size,
            modified: Date::new(2026, 1, 2, 3, 4),
            sync,
            root_id: 1,
            local: None,
            url: None,
        }
    }

    #[test]
    fn file_name_and_folder() {
        let f = file("saves/slot1/data.sav", 1, SyncState::Synced);
        assert_eq!(f.file_name(), "data.sav");
        assert_eq!(f.folder(), "saves/slot1");
        let g = file("config.ini", 1, SyncState::Synced);
        assert_eq!(g.file_name(), "config.ini");
        assert_eq!(g.folder(), "");
    }

    #[test]
    fn cloud_usage_ignores_local_only_files() {
        let game = Game {
            app_id: 1,
            name: "Test".into(),
            playtime_hours: 0,
            cloud_quota: Some(100),
            files: vec![
                file("a", 10, SyncState::Synced),
                file("b", 20, SyncState::LocalOnly),
                file("c", 30, SyncState::CloudOnly),
            ],
            achievements: vec![],
            stats: vec![],
        };
        assert_eq!(game.cloud_used(), 40);
    }

    #[test]
    fn dates_follow_language() {
        let d = Date::new(2026, 3, 4, 9, 5);
        assert_eq!(d.format_date(Lang::En), "2026-03-04");
        assert_eq!(d.format_date(Lang::PtBr), "04/03/2026");
        assert_eq!(d.format_datetime(Lang::PtBr), "04/03/2026 09:05");
    }

    #[test]
    fn initials() {
        let mut g = Game {
            app_id: 1,
            name: "hollow star".into(),
            playtime_hours: 0,
            cloud_quota: None,
            files: vec![],
            achievements: vec![],
            stats: vec![],
        };
        assert_eq!(g.initials(), "HS");
        g.name = "Drift".into();
        assert_eq!(g.initials(), "D");
    }
}
