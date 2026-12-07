//! Steam's cloud web page, read through the Steam client's DevTools port.
//!
//! In debug mode (`-cef-enable-debugging`) the Steam client exposes Chrome DevTools on
//! 127.0.0.1:8080. A `fetch` run inside one of its store pages carries the user's Steam
//! login, so it can read `store.steampowered.com/account/remotestorageapp`, which lists
//! every cloud file of a game (Auto-Cloud files included) with a download link. Steam's
//! own pages are never navigated; when no store page is open, rerun opens one and closes
//! it afterwards.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::Duration;

use serde::Deserialize;
use serde_json::json;

use crate::model::{CloudFile, Date, Game, SyncState};
use crate::steam::DEBUG_PORT;

const IO_TIMEOUT: Duration = Duration::from_secs(30);
/// Longest the list script may run (store page load plus every paged fetch).
const SCRIPT_TIMEOUT: Duration = Duration::from_secs(600);
const STORE: &str = "https://store.steampowered.com/";
/// Largest file rerun downloads from a web link.
const MAX_DOWNLOAD: u64 = 1 << 30;

#[derive(Debug, Clone, Deserialize)]
pub struct WebFile {
    pub root: String,
    pub name: String,
    pub size: String,
    pub time: String,
    pub url: String,
}

#[derive(Debug)]
pub enum WebError {
    /// The Steam client is not signed in to its store pages.
    LoginRequired,
    Failed(String),
}

#[derive(Deserialize)]
struct Target {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    url: String,
    #[serde(rename = "webSocketDebuggerUrl")]
    ws: Option<String>,
}

/// Minimal HTTP/1.1 request to the DevTools port (plain HTTP on localhost).
fn devtools_http(method: &str, path: &str) -> Result<String, String> {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, DEBUG_PORT));
    let mut stream =
        TcpStream::connect_timeout(&addr, Duration::from_secs(3)).map_err(|e| e.to_string())?;
    stream.set_read_timeout(Some(IO_TIMEOUT)).ok();
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{DEBUG_PORT}\r\nConnection: close\r\n\r\n"
    );
    stream
        .write_all(request.as_bytes())
        .map_err(|e| e.to_string())?;
    // The DevTools server keeps the connection open despite `Connection: close`, so read
    // the headers, then exactly Content-Length bytes.
    let mut raw = Vec::new();
    let mut buf = [0u8; 8192];
    let header_end = loop {
        let n = stream.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("DevTools closed the connection".into());
        }
        raw.extend_from_slice(&buf[..n]);
        if let Some(i) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
    };
    let headers = String::from_utf8_lossy(&raw[..header_end]).to_ascii_lowercase();
    let length = headers
        .lines()
        .find_map(|l| l.strip_prefix("content-length:"))
        .and_then(|v| v.trim().parse::<usize>().ok());
    let mut body = raw.split_off(header_end);
    match length {
        Some(len) => {
            while body.len() < len {
                let n = stream.read(&mut buf).map_err(|e| e.to_string())?;
                if n == 0 {
                    break;
                }
                body.extend_from_slice(&buf[..n]);
            }
            body.truncate(len);
        }
        None => {
            let _ = stream.read_to_end(&mut body);
        }
    }
    Ok(String::from_utf8_lossy(&body).into_owned())
}

/// The JavaScript run in the store page: pages through the cloud list and returns JSON.
fn list_script(app_id: u32) -> String {
    format!(
        r#"(async () => {{
  // A page rerun just opened may still be loading; same-origin fetches need the store.
  for (let i = 0; i < 75 && location.origin !== 'https://store.steampowered.com'; i++) {{
    await new Promise(r => setTimeout(r, 200));
  }}
  if (location.origin !== 'https://store.steampowered.com') return JSON.stringify({{ error: 'store page did not load' }});
  const out = [];
  let index = 0;
  for (let page = 0; page < 100; page++) {{
    const url = '{STORE}account/remotestorageapp/?appid={app_id}&l=english' + (index ? '&index=' + index : '');
    const r = await fetch(url, {{ credentials: 'include', signal: AbortSignal.timeout(15000) }});
    if (new URL(r.url).pathname.startsWith('/login')) return JSON.stringify({{ login: true }});
    const doc = new DOMParser().parseFromString(await r.text(), 'text/html');
    for (const tr of doc.querySelectorAll('.accountTable tr')) {{
      const tds = tr.querySelectorAll('td');
      if (tds.length < 4) continue;
      const a = tr.querySelector('a[href*="ugc"], a[href*="filedownload"], a[href*="steamusercontent"]');
      out.push({{
        root: tds[0].textContent.trim(),
        name: tds[1].textContent.trim(),
        size: tds[2].textContent.trim(),
        time: tds[3].textContent.trim(),
        url: a ? new URL(a.getAttribute('href'), '{STORE}').href : '',
      }});
    }}
    const next = index + 50;
    const more = [...doc.querySelectorAll('a')].some(a => (a.getAttribute('href') || '').includes('index=' + next));
    if (!more) break;
    index = next;
  }}
  return JSON.stringify({{ files: out }});
}})()"#
    )
}

/// Lists a game's cloud files from Steam's web page.
pub fn list_files(app_id: u32) -> Result<Vec<WebFile>, WebError> {
    let fail = |e: String| WebError::Failed(e);
    let targets: Vec<Target> = serde_json::from_str(&devtools_http("GET", "/json").map_err(fail)?)
        .map_err(|e| fail(e.to_string()))?;
    let mut pages: Vec<&Target> = targets
        .iter()
        .filter(|t| t.kind == "page" && t.url.starts_with(STORE) && t.ws.is_some())
        .collect();
    pages.sort_by_key(|t| {
        if t.url.contains("/account/remotestorage") {
            0
        } else if t.url.contains("marketingmessages") {
            2
        } else {
            1
        }
    });
    let (ws_url, owned) = match pages.first() {
        Some(t) => (t.ws.clone().unwrap_or_default(), None),
        None => {
            let created: Target = serde_json::from_str(
                &devtools_http("PUT", &format!("/json/new?{STORE}")).map_err(fail)?,
            )
            .map_err(|e| fail(e.to_string()))?;
            (created.ws.clone().unwrap_or_default(), Some(created.id))
        }
    };
    // A store page may still be loading or redirecting, which destroys the script's
    // context; wait and run it again a few times.
    let script = list_script(app_id);
    let mut result = evaluate(&ws_url, &script);
    for _ in 0..4 {
        match &result {
            Err(e) if e.contains("context was destroyed") || e.contains("Cannot find context") => {
                std::thread::sleep(Duration::from_secs(2));
                result = evaluate(&ws_url, &script);
            }
            _ => break,
        }
    }
    if let Some(id) = owned {
        let _ = devtools_http("GET", &format!("/json/close/{id}"));
    }
    let value: serde_json::Value =
        serde_json::from_str(&result.map_err(fail)?).map_err(|e| fail(e.to_string()))?;
    if let Some(err) = value["error"].as_str() {
        return Err(WebError::Failed(err.to_owned()));
    }
    if value["login"].as_bool() == Some(true) {
        return Err(WebError::LoginRequired);
    }
    serde_json::from_value(value["files"].clone()).map_err(|e| fail(e.to_string()))
}

/// Runs `expression` in the page behind `ws_url` and returns its string result.
fn evaluate(ws_url: &str, expression: &str) -> Result<String, String> {
    let (mut socket, _) = tungstenite::connect(ws_url).map_err(|e| e.to_string())?;
    if let tungstenite::stream::MaybeTlsStream::Plain(s) = socket.get_mut() {
        s.set_read_timeout(Some(IO_TIMEOUT)).ok();
    }
    let request = json!({
        "id": 1,
        "method": "Runtime.evaluate",
        "params": {"expression": expression, "returnByValue": true, "awaitPromise": true},
    });
    socket
        .send(tungstenite::Message::text(request.to_string()))
        .map_err(|e| e.to_string())?;
    // The script may page through many fetches; wait up to the deadline, not one read.
    let deadline = std::time::Instant::now() + SCRIPT_TIMEOUT;
    loop {
        let msg = match socket.read() {
            Ok(m) => m,
            Err(tungstenite::Error::Io(e))
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) && std::time::Instant::now() < deadline =>
            {
                continue;
            }
            Err(e) => return Err(e.to_string()),
        };
        let Ok(text) = msg.to_text() else { continue };
        let Ok(reply) = serde_json::from_str::<serde_json::Value>(text) else {
            continue;
        };
        if reply["id"] != 1 {
            continue;
        }
        let _ = socket.close(None);
        if let Some(err) = reply["error"]["message"].as_str() {
            return Err(err.to_owned());
        }
        if let Some(err) = reply["result"]["exceptionDetails"]["text"].as_str() {
            return Err(err.to_owned());
        }
        return reply["result"]["result"]["value"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| {
                let mut detail = reply["result"].to_string();
                detail.truncate(300);
                format!("no result from Steam's page: {detail}")
            });
    }
}

/// Downloads a file from a Steam web link. Only HTTPS links are followed.
pub fn download(url: &str) -> Result<Vec<u8>, String> {
    if !url.starts_with("https://") {
        return Err("refused a non-HTTPS link".into());
    }
    // TLS uses rustls with ring, installed once per process. ring lacks
    // post-quantum key exchange (hence the deprecation), which is acceptable
    // for fetching Steam Cloud files; aws-lc would embed build paths.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    // Redirects must stay on HTTPS too.
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .build()
        .into();
    let mut response = agent.get(url).call().map_err(|e| e.to_string())?;
    response
        .body_mut()
        .with_config()
        .limit(MAX_DOWNLOAD)
        .read_to_vec()
        .map_err(|e| e.to_string())
}

/// Steam's root names on the web page, mapped to the root ids in remotecache.vdf.
fn root_id(name: &str) -> Option<i64> {
    let id = match name.to_ascii_lowercase().as_str() {
        "" | "default" | "steam cloud" => 0,
        "gameinstall" => 1,
        "winmydocuments" => 2,
        "winappdatalocal" => 3,
        "winappdataroaming" => 4,
        "winsavedgames" => 9,
        "winprogramdata" => 10,
        "winappdatalocallow" => 12,
        _ => return None,
    };
    Some(id)
}

/// "4.2 MB", "578 KB", "12 B" → bytes.
fn parse_size(text: &str) -> u64 {
    let mut parts = text.split_whitespace();
    let number: f64 = parts
        .next()
        .map(|n| n.replace(',', ""))
        .and_then(|n| n.parse().ok())
        .unwrap_or(0.0);
    let unit = match parts.next().unwrap_or("B").to_ascii_uppercase().as_str() {
        "KB" => 1024.0,
        "MB" => 1024.0 * 1024.0,
        "GB" => 1024.0 * 1024.0 * 1024.0,
        _ => 1.0,
    };
    (number * unit).round() as u64
}

/// "29 Oct, 2026 @ 2:19pm" (the year is left out for the current year) → local date.
fn parse_time(text: &str) -> Option<Date> {
    use chrono::{Datelike, Local, NaiveDateTime, Timelike};
    let clean = text.trim().to_ascii_uppercase();
    let with_year = if clean.contains(',') {
        clean
    } else {
        let year = Local::now().year();
        clean.replacen(" @", &format!(", {year} @"), 1)
    };
    let t = ["%d %b, %Y @ %I:%M%p", "%b %d, %Y @ %I:%M%p"]
        .iter()
        .find_map(|f| NaiveDateTime::parse_from_str(&with_year, f).ok())?;
    Some(Date::new(
        t.year() as u16,
        t.month() as u8,
        t.day() as u8,
        t.hour() as u8,
        t.minute() as u8,
    ))
}

/// Adds download links to known files, and adds files that only the web page lists.
pub fn merge(game: &mut Game, web: Vec<WebFile>) {
    for w in web {
        let id = root_id(&w.root);
        let path = w.name.replace('\\', "/");
        let url = (!w.url.is_empty()).then_some(w.url);
        match game
            .files
            .iter_mut()
            .find(|f| f.path.eq_ignore_ascii_case(&path) && id.is_none_or(|id| id == f.root_id))
        {
            Some(f) => f.url = url,
            None => game.files.push(CloudFile {
                root: match id {
                    Some(id) => crate::library::root_label(id),
                    None => w.root.clone(),
                },
                size: parse_size(&w.size),
                modified: parse_time(&w.time).unwrap_or(Date::new(1970, 1, 1, 0, 0)),
                sync: SyncState::CloudOnly,
                root_id: id.unwrap_or(-1),
                local: None,
                url,
                path,
            }),
        }
    }
    game.files.sort_by_key(|f| f.path.to_lowercase());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Manual check against a running Steam in debug mode:
    /// `RERUN_WEB_APP=<app id> cargo test real_web_list -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn real_web_list() {
        let app: u32 = std::env::var("RERUN_WEB_APP").unwrap().parse().unwrap();
        match list_files(app) {
            Ok(files) => {
                println!("{} files", files.len());
                for f in files.iter().take(5) {
                    println!(
                        "{} | {} | {} -> {} | {} -> {:?} | link: {}",
                        f.root,
                        f.name,
                        f.size,
                        parse_size(&f.size),
                        f.time,
                        parse_time(&f.time),
                        !f.url.is_empty()
                    );
                }
                if let Some(f) = files.iter().find(|f| !f.url.is_empty()) {
                    let data = download(&f.url).unwrap();
                    println!("downloaded {} bytes of {}", data.len(), f.name);
                }
            }
            Err(e) => println!("error: {e:?}"),
        }
    }

    #[test]
    fn sizes() {
        assert_eq!(parse_size("12 B"), 12);
        assert_eq!(parse_size("1.5 KB"), 1536);
        assert_eq!(parse_size("4.2 MB"), 4_404_019);
        assert_eq!(parse_size("1,024 B"), 1024);
    }

    #[test]
    fn times() {
        assert_eq!(
            parse_time("29 Oct, 2026 @ 2:19pm"),
            Some(Date::new(2026, 10, 29, 14, 19))
        );
        assert_eq!(
            parse_time("Oct 29, 2026 @ 9:05am"),
            Some(Date::new(2026, 10, 29, 9, 5))
        );
        assert!(parse_time("3 Jan @ 12:00am").is_some());
        assert_eq!(parse_time("garbage"), None);
    }

    #[test]
    fn roots() {
        assert_eq!(root_id("WinMyDocuments"), Some(2));
        assert_eq!(root_id("Default"), Some(0));
        assert_eq!(root_id("MacHome"), None);
    }

    #[test]
    fn merge_links_and_adds_cloud_only() {
        let mut g = crate::mock::empty_game();
        g.files.push(CloudFile {
            path: "save/a.sav".into(),
            root: "Documents".into(),
            size: 1,
            modified: Date::new(2020, 1, 1, 0, 0),
            sync: SyncState::Synced,
            root_id: 2,
            local: None,
            url: None,
        });
        merge(
            &mut g,
            vec![
                WebFile {
                    root: "WinMyDocuments".into(),
                    name: "save\\a.sav".into(),
                    size: "1 KB".into(),
                    time: "1 Jan, 2026 @ 1:00pm".into(),
                    url: "https://example.invalid/a".into(),
                },
                WebFile {
                    root: "WinMyDocuments".into(),
                    name: "save/b.sav".into(),
                    size: "2 KB".into(),
                    time: "1 Jan, 2026 @ 1:00pm".into(),
                    url: String::new(),
                },
            ],
        );
        assert_eq!(g.files.len(), 2);
        assert_eq!(g.files[0].url.as_deref(), Some("https://example.invalid/a"));
        assert_eq!(g.files[1].sync, SyncState::CloudOnly);
        assert_eq!(g.files[1].size, 2048);
        assert_eq!(g.files[1].url, None);
    }
}
