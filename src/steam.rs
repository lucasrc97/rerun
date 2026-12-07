//! Steam client integration that does not need the Steamworks SDK:
//! finding the install, checking the CEF DevTools port, and starting Steam in debug mode.
//!
//! Steam exposes its built-in browser's DevTools (CDP) on 127.0.0.1:8080 only when it starts
//! with `-cef-enable-debugging`, or when the file `.cef-enable-remote-debugging` exists in
//! the Steam folder. The cloud file list is read through that port in a later phase.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub const DEBUG_FLAG: &str = "-cef-enable-debugging";
pub const DEBUG_PORT: u16 = 8080;
pub const MARKER_FILE: &str = ".cef-enable-remote-debugging";

const POLL_INTERVAL: Duration = Duration::from_secs(3);
const PROBE_TIMEOUT: Duration = Duration::from_millis(400);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(30);
const RESTART_TIMEOUT: Duration = Duration::from_secs(90);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SteamState {
    Checking,
    NotFound,
    NotRunning,
    RunningNoDebug,
    DebugReady,
    Restarting,
}

/// Locates the Steam install folder.
pub fn find_steam_dir() -> Option<PathBuf> {
    candidate_dirs().into_iter().find(|d| d.is_dir())
}

#[cfg(windows)]
fn candidate_dirs() -> Vec<PathBuf> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    let mut out = Vec::new();
    if let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam") {
        if let Ok(path) = key.get_value::<String, _>("SteamPath") {
            out.push(PathBuf::from(path));
        }
    }
    if let Ok(key) =
        RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SOFTWARE\WOW6432Node\Valve\Steam")
    {
        if let Ok(path) = key.get_value::<String, _>("InstallPath") {
            out.push(PathBuf::from(path));
        }
    }
    if let Some(pf) = std::env::var_os("ProgramFiles(x86)") {
        out.push(PathBuf::from(pf).join("Steam"));
    }
    out
}

#[cfg(not(windows))]
fn candidate_dirs() -> Vec<PathBuf> {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return Vec::new();
    };
    vec![
        home.join(".steam/steam"),
        home.join(".local/share/Steam"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
        // Development under WSL: the Windows Steam client's folder.
        PathBuf::from("/mnt/c/Program Files (x86)/Steam"),
    ]
}

fn steam_command(dir: Option<&Path>) -> Command {
    #[cfg(windows)]
    {
        let exe = dir
            .map(|d| d.join("steam.exe"))
            .unwrap_or_else(|| PathBuf::from("steam.exe"));
        Command::new(exe)
    }
    #[cfg(not(windows))]
    {
        let _ = dir;
        Command::new("steam")
    }
}

#[cfg(windows)]
fn hidden(cmd: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW)
}

#[cfg(not(windows))]
fn hidden(cmd: &mut Command) -> &mut Command {
    cmd
}

/// Whether the Steam client process is running.
pub fn is_running() -> bool {
    #[cfg(windows)]
    let output = hidden(&mut Command::new("tasklist"))
        .args(["/FI", "IMAGENAME eq steam.exe", "/NH"])
        .output();
    #[cfg(not(windows))]
    let output = Command::new("pgrep").args(["-x", "steam"]).output();

    match output {
        #[cfg(windows)]
        Ok(out) => String::from_utf8_lossy(&out.stdout)
            .to_ascii_lowercase()
            .contains("steam.exe"),
        #[cfg(not(windows))]
        Ok(out) => out.status.success(),
        Err(_) => false,
    }
}

/// True when a Chrome DevTools endpoint answers on `127.0.0.1:port`.
/// Another program listening on the port does not count.
pub fn probe_debug_port(port: u16) -> bool {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, PROBE_TIMEOUT) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(PROBE_TIMEOUT));
    let _ = stream.set_write_timeout(Some(PROBE_TIMEOUT));
    let request = "GET /json/version HTTP/1.0\r\nHost: 127.0.0.1\r\n\r\n";
    if stream.write_all(request.as_bytes()).is_err() {
        return false;
    }
    let mut buf = Vec::with_capacity(2048);
    let _ = stream.take(16 * 1024).read_to_end(&mut buf);
    let text = String::from_utf8_lossy(&buf);
    text.contains("webSocketDebuggerUrl") || text.contains("\"Browser\"")
}

pub fn marker_path(dir: &Path) -> PathBuf {
    dir.join(MARKER_FILE)
}

pub fn marker_enabled(dir: &Path) -> bool {
    marker_path(dir).is_file()
}

/// Creates or removes the marker that makes Steam always start with DevTools on.
pub fn set_marker(dir: &Path, enabled: bool) -> std::io::Result<()> {
    let path = marker_path(dir);
    if enabled {
        std::fs::write(path, b"")
    } else if path.exists() {
        std::fs::remove_file(path)
    } else {
        Ok(())
    }
}

/// Asks a running Steam to quit, waits for it, then starts it with the debug flag.
fn restart_blocking(dir: Option<&Path>) -> Result<(), String> {
    if is_running() {
        // Wait for the -shutdown request to exit, so it is reaped and never seen as Steam.
        hidden(&mut steam_command(dir))
            .arg("-shutdown")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|e| e.to_string())?;
        let start = Instant::now();
        while is_running() {
            if start.elapsed() > SHUTDOWN_TIMEOUT {
                return Err("Steam did not close in time".into());
            }
            thread::sleep(Duration::from_millis(500));
        }
        // Steam releases its single-instance lock shortly after the process ends.
        thread::sleep(Duration::from_secs(2));
    }
    let mut child = steam_command(dir)
        .arg(DEBUG_FLAG)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    // Reap the launcher when it exits, so a finished launcher never counts as a running Steam.
    thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

fn detect(dir: Option<&Path>) -> SteamState {
    if probe_debug_port(DEBUG_PORT) {
        SteamState::DebugReady
    } else if is_running() {
        SteamState::RunningNoDebug
    } else if dir.is_none() {
        SteamState::NotFound
    } else {
        SteamState::NotRunning
    }
}

#[derive(Debug)]
struct Shared {
    state: SteamState,
    restarting_since: Option<Instant>,
    last_error: Option<String>,
}

/// Polls Steam in the background and runs restarts off the UI thread.
#[derive(Clone)]
pub struct SteamMonitor {
    shared: Arc<Mutex<Shared>>,
    dir: Option<PathBuf>,
}

impl SteamMonitor {
    pub fn start(repaint: impl Fn() + Send + 'static) -> Self {
        let dir = find_steam_dir();
        let shared = Arc::new(Mutex::new(Shared {
            state: SteamState::Checking,
            restarting_since: None,
            last_error: None,
        }));
        let monitor = Self {
            shared: shared.clone(),
            dir: dir.clone(),
        };
        thread::Builder::new()
            .name("steam-monitor".into())
            .spawn(move || {
                loop {
                    let detected = detect(dir.as_deref());
                    if let Ok(mut s) = shared.lock() {
                        let restarting = s
                            .restarting_since
                            .is_some_and(|t| t.elapsed() < RESTART_TIMEOUT);
                        if restarting && detected != SteamState::DebugReady {
                            s.state = SteamState::Restarting;
                        } else {
                            s.restarting_since = None;
                            s.state = detected;
                        }
                    }
                    repaint();
                    thread::sleep(POLL_INTERVAL);
                }
            })
            .expect("spawn steam monitor thread");
        monitor
    }

    pub fn state(&self) -> SteamState {
        self.shared
            .lock()
            .map(|s| s.state)
            .unwrap_or(SteamState::Checking)
    }

    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    pub fn take_error(&self) -> Option<String> {
        self.shared
            .lock()
            .ok()
            .and_then(|mut s| s.last_error.take())
    }

    pub fn marker_enabled(&self) -> bool {
        self.dir.as_deref().is_some_and(marker_enabled)
    }

    pub fn set_marker(&self, enabled: bool) -> Result<(), String> {
        let dir = self.dir.as_deref().ok_or("Steam folder not found")?;
        set_marker(dir, enabled).map_err(|e| e.to_string())
    }

    /// Restarts Steam with the debug flag in a background thread.
    pub fn restart_in_debug(&self) {
        {
            let Ok(mut s) = self.shared.lock() else {
                return;
            };
            if s.state == SteamState::Restarting {
                return;
            }
            s.state = SteamState::Restarting;
            s.restarting_since = Some(Instant::now());
        }
        let shared = self.shared.clone();
        let dir = self.dir.clone();
        thread::spawn(move || {
            if let Err(err) = restart_blocking(dir.as_deref())
                && let Ok(mut s) = shared.lock()
            {
                s.restarting_since = None;
                s.state = SteamState::Checking;
                s.last_error = Some(err);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn serve_once(body: &'static str) -> u16 {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 512];
                let _ = stream.read(&mut buf);
                let _ = write!(
                    stream,
                    "HTTP/1.0 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        port
    }

    #[test]
    fn probe_accepts_devtools_endpoint() {
        let port = serve_once(
            r#"{"Browser":"Chrome/126","webSocketDebuggerUrl":"ws://127.0.0.1/devtools/browser/x"}"#,
        );
        assert!(probe_debug_port(port));
    }

    #[test]
    fn probe_rejects_other_http_server() {
        let port = serve_once("<html>hello</html>");
        assert!(!probe_debug_port(port));
    }

    #[test]
    fn probe_rejects_closed_port() {
        let port = {
            let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            l.local_addr().unwrap().port()
        };
        assert!(!probe_debug_port(port));
    }

    #[test]
    fn marker_roundtrip() {
        let dir = std::env::temp_dir().join(format!("rerun-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!marker_enabled(&dir));
        set_marker(&dir, true).unwrap();
        assert!(marker_enabled(&dir));
        set_marker(&dir, false).unwrap();
        assert!(!marker_enabled(&dir));
        set_marker(&dir, false).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
