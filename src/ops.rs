//! Changes to Steam data. Each function blocks, so the app runs it on a background thread.
//!
//! Safety rules:
//! - Before a file is deleted or overwritten, a copy goes to rerun's backup folder; if the
//!   copy fails, the file is left alone.
//! - Names from Steam are cleaned before they become local paths (no `..`, no drive
//!   letters), so a file can never be written outside the folder the user picked.
//! - Cloud API operations only apply to root 0 ("Steam Cloud") files; Auto-Cloud files
//!   live in normal folders that Steam syncs on its own.

use std::path::{Component, Path, PathBuf};

use serde_json::json;

use crate::i18n::{self, Strings};
use crate::live::{self, BatchReply, LiveError};
use crate::model::{CloudFile, StatValue};

/// What happened, for the result toast.
#[derive(Debug, Default)]
pub struct Outcome {
    pub done: usize,
    /// Ids or names the worker confirmed (apply: achievement and stat ids).
    pub done_ids: Vec<String>,
    pub failed: Vec<(String, String)>,
    /// The folder files went to (download, backup), to show to the user.
    pub folder: Option<PathBuf>,
    /// A failure of the whole operation, such as Steam not answering.
    pub error: Option<String>,
}

impl Outcome {
    fn fail(error: String) -> Self {
        Self {
            error: Some(error),
            ..Self::default()
        }
    }

    fn absorb(&mut self, reply: BatchReply) {
        self.done += reply.done.len();
        self.done_ids.extend(reply.done);
        self.failed.extend(reply.failed);
    }
}

/// Who and what an operation acts on.
#[derive(Clone)]
pub struct Target {
    pub app_id: u32,
    pub account_id: Option<u32>,
    pub s: &'static Strings,
}

impl Target {
    fn call(&self, request: serde_json::Value) -> Result<BatchReply, String> {
        live::call(self.app_id, self.account_id, request).map_err(|e| self.error_text(e))
    }

    fn error_text(&self, err: LiveError) -> String {
        match err {
            LiveError::Missing => self.s.live_worker_missing.to_owned(),
            LiveError::Timeout => self.s.live_timeout.to_owned(),
            LiveError::Failed(detail) => detail,
        }
    }
}

/// Sets achievements and stats, then stores them on Steam.
pub fn apply(
    t: &Target,
    achievements: &[(String, bool)],
    stats: &[(String, StatValue)],
) -> Outcome {
    match t.call(live::apply_request(achievements, stats)) {
        Ok(reply) => {
            let mut out = Outcome::default();
            out.absorb(reply);
            out
        }
        Err(e) => Outcome::fail(e),
    }
}

/// Copies files into `dest/<root>/<path>`, from the disk, the Steam Cloud API or the
/// web download link, whichever is available first.
pub fn download(t: &Target, files: &[CloudFile], dest: &Path) -> Outcome {
    let mut out = Outcome {
        folder: Some(dest.to_path_buf()),
        ..Outcome::default()
    };
    let mut via_api = Vec::new();
    for f in files {
        let target = dest
            .join(safe_relative(&f.root))
            .join(safe_relative(&f.path));
        match copy_one(f, &target) {
            Ok(true) => out.done += 1,
            Ok(false) if f.root_id == 0 => via_api.push((f.path.clone(), target)),
            Ok(false) => out
                .failed
                .push((f.path.clone(), t.s.file_not_available.to_owned())),
            Err(e) => out.failed.push((f.path.clone(), e)),
        }
    }
    if !via_api.is_empty() {
        let files: Vec<_> = via_api
            .iter()
            .map(|(name, path)| json!({"name": name, "path": path}))
            .collect();
        match t.call(json!({"cmd": "cloud_read", "files": files})) {
            Ok(reply) => out.absorb(reply),
            Err(e) => out
                .failed
                .extend(via_api.into_iter().map(|(name, _)| (name, e.clone()))),
        }
    }
    out
}

/// Tries the local copy, then the web link. Ok(false): neither is available.
fn copy_one(f: &CloudFile, target: &Path) -> Result<bool, String> {
    if let Some(local) = f.local.as_deref().filter(|p| p.is_file()) {
        ensure_parent(target)?;
        std::fs::copy(local, target).map_err(|e| e.to_string())?;
        return Ok(true);
    }
    if let Some(url) = f.url.as_deref() {
        let data = crate::cdp::download(url)?;
        ensure_parent(target)?;
        std::fs::write(target, data).map_err(|e| e.to_string())?;
        return Ok(true);
    }
    Ok(false)
}

fn ensure_parent(path: &Path) -> Result<(), String> {
    match path.parent() {
        Some(dir) => std::fs::create_dir_all(dir).map_err(|e| e.to_string()),
        None => Ok(()),
    }
}

/// Uploads local files to the Steam Cloud root, named after each file. Cloud files that
/// would be replaced are backed up first.
pub fn upload(t: &Target, sources: &[PathBuf], existing: &[CloudFile]) -> Outcome {
    // A file that matches a cloud name apart from case replaces it under the cloud's
    // spelling, so it never sits next to the old copy.
    let named: Vec<(String, &PathBuf)> = sources
        .iter()
        .filter_map(|p| {
            let picked = p.file_name()?.to_string_lossy().into_owned();
            let name = existing
                .iter()
                .find(|f| f.root_id == 0 && f.path.eq_ignore_ascii_case(&picked))
                .map_or(picked, |f| f.path.clone());
            Some((name, p))
        })
        .collect();
    let replaced: Vec<CloudFile> = existing
        .iter()
        .filter(|f| f.root_id == 0 && named.iter().any(|(n, _)| f.path == *n))
        .cloned()
        .collect();
    if !replaced.is_empty() {
        let backup = backup(t, &replaced);
        if backup.error.is_some() || !backup.failed.is_empty() {
            let reason = backup
                .error
                .or_else(|| backup.failed.first().map(|(_, e)| e.clone()))
                .unwrap_or_default();
            return Outcome::fail(i18n::fmt(t.s.backup_failed, &[("err", &reason)]));
        }
    }
    let files: Vec<_> = named
        .iter()
        .map(|(name, path)| json!({"name": name, "path": path}))
        .collect();
    match t.call(json!({"cmd": "cloud_write", "files": files})) {
        Ok(reply) => {
            let mut out = Outcome::default();
            out.absorb(reply);
            out
        }
        Err(e) => Outcome::fail(e),
    }
}

/// Copies files into a new timestamped folder under rerun's backup folder.
pub fn backup(t: &Target, files: &[CloudFile]) -> Outcome {
    match backup_dir(t.app_id) {
        Some(dir) => download(t, files, &dir),
        None => Outcome::fail(t.s.backup_no_folder.to_owned()),
    }
}

/// Deletes files: Steam Cloud files through the API (cloud and Steam's local copy),
/// Auto-Cloud files from the disk, which Steam then removes from the cloud on its next
/// sync. Everything is backed up first; a file whose backup failed is not deleted.
pub fn delete(t: &Target, files: &[CloudFile]) -> Outcome {
    let mut out = backup(t, files);
    if let Some(err) = out.error.take() {
        return Outcome::fail(i18n::fmt(t.s.backup_failed, &[("err", &err)]));
    }
    let backup_folder = out.folder.take();
    let unsafe_to_delete: Vec<String> = std::mem::take(&mut out.failed)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    let mut result = Outcome {
        folder: backup_folder,
        ..Outcome::default()
    };
    for name in &unsafe_to_delete {
        result
            .failed
            .push((name.clone(), t.s.not_backed_up.to_owned()));
    }
    let deletable: Vec<&CloudFile> = files
        .iter()
        .filter(|f| !unsafe_to_delete.contains(&f.path))
        .collect();

    let api: Vec<&String> = deletable
        .iter()
        .filter(|f| f.root_id == 0)
        .map(|f| &f.path)
        .collect();
    if !api.is_empty() {
        match t.call(json!({"cmd": "cloud_delete", "names": api})) {
            Ok(reply) => result.absorb(reply),
            Err(e) => result
                .failed
                .extend(api.iter().map(|n| ((*n).clone(), e.clone()))),
        }
    }
    for f in deletable.iter().filter(|f| f.root_id != 0) {
        match f.local.as_deref().filter(|p| p.is_file()) {
            Some(path) => match std::fs::remove_file(path) {
                Ok(()) => result.done += 1,
                Err(e) => result.failed.push((f.path.clone(), e.to_string())),
            },
            None => result
                .failed
                .push((f.path.clone(), t.s.autocloud_not_local.to_owned())),
        }
    }
    result
}

/// Cloud files that uploading `sources` would replace, for the confirmation.
pub fn replaced_by_upload(sources: &[PathBuf], existing: &[CloudFile]) -> Vec<String> {
    existing
        .iter()
        .filter(|f| {
            f.root_id == 0
                && sources.iter().any(|p| {
                    p.file_name()
                        .is_some_and(|n| f.path.eq_ignore_ascii_case(&n.to_string_lossy()))
                })
        })
        .map(|f| f.path.clone())
        .collect()
}

/// Removes Steam Cloud files from the cloud and keeps the local copy. Auto-Cloud files
/// are synced from their folder, so Steam offers no way to forget them.
pub fn forget(t: &Target, files: &[CloudFile]) -> Outcome {
    let mut out = Outcome::default();
    let api: Vec<&String> = files
        .iter()
        .filter(|f| f.root_id == 0)
        .map(|f| &f.path)
        .collect();
    for f in files.iter().filter(|f| f.root_id != 0) {
        out.failed
            .push((f.path.clone(), t.s.autocloud_no_forget.to_owned()));
    }
    if !api.is_empty() {
        match t.call(json!({"cmd": "cloud_forget", "names": api})) {
            Ok(reply) => out.absorb(reply),
            Err(e) => out
                .failed
                .extend(api.iter().map(|n| ((*n).clone(), e.clone()))),
        }
    }
    out
}

/// `<data>/rerun/backups/<app id>/<date-time>`, created on first use.
pub fn backup_dir(app_id: u32) -> Option<PathBuf> {
    let base = data_dir()?
        .join("rerun")
        .join("backups")
        .join(app_id.to_string());
    let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S").to_string();
    Some(base.join(stamp))
}

pub fn backups_root() -> Option<PathBuf> {
    Some(data_dir()?.join("rerun").join("backups"))
}

fn data_dir() -> Option<PathBuf> {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    if cfg!(windows) {
        env("LOCALAPPDATA")
    } else {
        env("XDG_DATA_HOME").or_else(|| env("HOME").map(|h| h.join(".local").join("share")))
    }
}

/// Turns a name from Steam into a relative path that stays inside its folder: only
/// normal components are kept, so `..`, roots and drive letters are dropped.
pub fn safe_relative(name: &str) -> PathBuf {
    name.split(['/', '\\'])
        .filter(|part| {
            let p = Path::new(part);
            matches!(p.components().next(), Some(Component::Normal(_)))
                && p.components().count() == 1
                && !part.contains(':')
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_relative_stays_inside() {
        assert_eq!(
            safe_relative("saves/a.sav"),
            PathBuf::from("saves").join("a.sav")
        );
        assert_eq!(
            safe_relative("../../etc/passwd"),
            PathBuf::from("etc").join("passwd")
        );
        assert_eq!(
            safe_relative("C:\\Windows\\x.dll"),
            PathBuf::from("Windows").join("x.dll")
        );
        assert_eq!(safe_relative("/abs/./b"), PathBuf::from("abs").join("b"));
        assert_eq!(safe_relative(".."), PathBuf::new());
    }

    fn cloud(path: &str, root_id: i64) -> CloudFile {
        CloudFile {
            path: path.into(),
            root: String::new(),
            size: 0,
            modified: crate::model::Date::new(2026, 1, 1, 0, 0),
            sync: crate::model::SyncState::Synced,
            root_id,
            local: None,
            url: None,
        }
    }

    #[test]
    fn upload_replaces_only_steam_cloud_names_ignoring_case() {
        let existing = [
            cloud("Save1.sav", 0),
            cloud("other.sav", 2),
            cloud("dir/x.sav", 0),
        ];
        let picked = [
            PathBuf::from("/tmp/save1.sav"),
            PathBuf::from("/tmp/other.sav"),
        ];
        assert_eq!(
            replaced_by_upload(&picked, &existing),
            vec!["Save1.sav".to_owned()]
        );
    }

    #[test]
    fn same_path_in_two_roots_has_two_keys() {
        assert_ne!(cloud("save.dat", 0).key(), cloud("save.dat", 2).key());
    }

    #[test]
    fn job_summary_reports_partial_failures() {
        use crate::app::{ToastKind, job_summary};
        let s = crate::i18n::Lang::En.strings();
        let ok = Outcome {
            done: 2,
            ..Outcome::default()
        };
        assert_eq!(job_summary(s, "Delete", &ok, true).0, ToastKind::Success);
        let partial = Outcome {
            done: 1,
            failed: vec![("a.sav".into(), "rejected by Steam".into())],
            ..Outcome::default()
        };
        let (kind, text) = job_summary(s, "Delete", &partial, true);
        assert_eq!(kind, ToastKind::Error);
        assert!(text.contains("a.sav") && text.contains("1 failed"));
        let nothing = Outcome::default();
        assert_eq!(job_summary(s, "Upload", &nothing, false).0, ToastKind::Info);
        assert_eq!(
            job_summary(s, "Upload", &Outcome::fail("x".into()), false).0,
            ToastKind::Error
        );
    }

    #[test]
    fn backup_dir_is_per_app() {
        if let Some(dir) = backup_dir(42) {
            assert!(
                dir.parent()
                    .unwrap()
                    .ends_with(Path::new("rerun/backups/42"))
            );
        }
    }
}
