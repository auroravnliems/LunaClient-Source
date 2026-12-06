//! Cầu nối launcher ↔ mod trong game: máy chủ HTTP JSON chỉ nghe 127.0.0.1, mỗi lần mở launcher một token ngẫu nhiên
//! (truyền vào game qua `-Dlunaclient.bridge.port/token` cho mod Java, biến môi trường `LUNACLIENT_BRIDGE_PORT/TOKEN`
//! cho Horizon bản Luna — `horizon::runner::client_env`). Launcher chạy nền suốt lúc chơi nên lo phần âm thanh:
//! - Media player: đọc / điều khiển bài đang phát trên máy (Spotify, trình duyệt…) qua SMTC của Windows.
//! - Radio: phát đài online bằng MediaPlayer của Windows (tự giải mã MP3/AAC/HLS); danh sách đài lấy từ radio-browser.info.
//!
//! Linux chưa có SMTC/MediaPlayer → trả `available: false`, mod hiện "chỉ có trên Windows".

use std::{
    collections::HashMap,
    hash::{BuildHasher, Hasher},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use luna_core::Core;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

pub struct Bridge {
    pub port: u16,
    pub token: String,
}

impl Bridge {
    /// Tham số JVM để mod biết gọi cầu nối ở đâu.
    pub fn jvm_args(&self) -> String {
        format!("-Dlunaclient.bridge.port={} -Dlunaclient.bridge.token={}", self.port, self.token)
    }
}

fn new_token() -> String {
    let mut out = String::new();
    for _ in 0..2 {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos());
        out.push_str(&format!("{:016x}", h.finish()));
    }
    out
}

struct Shared {
    core: Arc<Core>,
    token: String,
    /// Đệm danh sách đài theo nhóm (10 phút).
    stations: Mutex<HashMap<String, (Instant, Value)>>,
}

pub async fn start(core: Arc<Core>) -> std::io::Result<Bridge> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let port = listener.local_addr()?.port();
    let token = new_token();
    let shared = Arc::new(Shared { core, token: token.clone(), stations: Mutex::new(HashMap::new()) });
    tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else { continue };
            let shared = shared.clone();
            tokio::spawn(async move {
                if let Err(e) = handle(stream, &shared).await {
                    log::debug!("Cầu nối: {e}");
                }
            });
        }
    });
    log::info!("Cầu nối với mod: 127.0.0.1:{port}");
    Ok(Bridge { port, token })
}

async fn handle(mut stream: TcpStream, shared: &Shared) -> std::io::Result<()> {
    // Đọc phần đầu (tối đa 16 KB) rồi thân theo Content-Length.
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 2048];
    let head_end = loop {
        let n = tokio::time::timeout(Duration::from_secs(5), stream.read(&mut chunk)).await??;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break p + 4;
        }
        if buf.len() > 16 * 1024 {
            return Ok(());
        }
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).into_owned();
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or_default().split(' ');
    let method = first.next().unwrap_or_default().to_owned();
    let target = first.next().unwrap_or_default().to_owned();
    let mut headers = HashMap::new();
    for l in lines {
        if let Some((k, v)) = l.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
        }
    }
    let len: usize = headers.get("content-length").and_then(|v| v.parse().ok()).unwrap_or(0).min(64 * 1024);
    let mut body = buf[head_end..].to_vec();
    while body.len() < len {
        let n = tokio::time::timeout(Duration::from_secs(5), stream.read(&mut chunk)).await??;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..n]);
    }

    let (status, value) = if headers.get("x-luna-token") != Some(&shared.token) {
        (403, json!({ "error": "sai token" }))
    } else {
        let (path, query) = target.split_once('?').unwrap_or((&target, ""));
        route(shared, &method, path, query, &body).await
    };
    let text = value.to_string();
    let reason = if status == 200 { "OK" } else { "Error" };
    let resp = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
        text.len()
    );
    stream.write_all(resp.as_bytes()).await?;
    stream.shutdown().await
}

#[derive(Deserialize)]
struct PlayReq {
    name: String,
    url: String,
}

#[derive(Deserialize)]
struct VolumeReq {
    volume: f64,
}

async fn route(shared: &Shared, method: &str, path: &str, query: &str, body: &[u8]) -> (u16, Value) {
    let blocking = |f: fn() -> Value| async move { tokio::task::spawn_blocking(f).await.unwrap_or(Value::Null) };
    match (method, path) {
        ("GET", "/media") => (200, blocking(media::info).await),
        ("POST", "/media/toggle") => (200, blocking(|| media::command(media::Cmd::Toggle)).await),
        ("POST", "/media/next") => (200, blocking(|| media::command(media::Cmd::Next)).await),
        ("POST", "/media/prev") => (200, blocking(|| media::command(media::Cmd::Prev)).await),
        ("GET", "/radio") => (200, radio::state()),
        ("POST", "/radio/play") => match serde_json::from_slice::<PlayReq>(body) {
            Ok(r) => (200, tokio::task::spawn_blocking(move || radio::play(&r.name, &r.url)).await.unwrap_or(Value::Null)),
            Err(e) => (400, json!({ "error": e.to_string() })),
        },
        ("POST", "/radio/stop") => (200, blocking(radio::stop).await),
        ("POST", "/radio/volume") => match serde_json::from_slice::<VolumeReq>(body) {
            Ok(r) => (200, tokio::task::spawn_blocking(move || radio::set_volume(r.volume)).await.unwrap_or(Value::Null)),
            Err(e) => (400, json!({ "error": e.to_string() })),
        },
        ("GET", "/radio/stations") => {
            let group = query.split('&').find_map(|kv| kv.strip_prefix("group=")).unwrap_or("vn").to_owned();
            match stations(shared, &group).await {
                Ok(v) => (200, v),
                Err(e) => (502, json!({ "error": e })),
            }
        }
        _ => (404, json!({ "error": "không có" })),
    }
}

// ------------------------------------------------------------------ danh sách đài (radio-browser.info)

#[derive(Deserialize)]
struct RbStation {
    name: String,
    url_resolved: String,
    #[serde(default)]
    country: String,
    #[serde(default)]
    codec: String,
    #[serde(default)]
    bitrate: u32,
}

#[derive(Serialize)]
struct Station {
    name: String,
    url: String,
    country: String,
    codec: String,
    bitrate: u32,
}

/// Nhóm đài hiện trong mod → tham số tìm của radio-browser.
fn group_query(group: &str) -> &'static str {
    match group {
        "lofi" => "tag=lofi",
        "pop" => "tag=pop",
        "edm" => "tag=edm",
        "kpop" => "tag=kpop",
        "chill" => "tag=chillout",
        _ => "countrycode=VN",
    }
}

async fn stations(shared: &Shared, group: &str) -> Result<Value, String> {
    if let Some((at, v)) = shared.stations.lock().unwrap().get(group)
        && at.elapsed() < Duration::from_secs(600)
    {
        return Ok(v.clone());
    }
    let q = group_query(group);
    let mut last = String::new();
    // Máy chủ radio-browser là cụm tình nguyện, thử lần lượt.
    for host in ["de1", "nl1", "fi1", "at1"] {
        let url = format!(
            "https://{host}.api.radio-browser.info/json/stations/search?{q}&hidebroken=true&order=votes&reverse=true&limit=40"
        );
        match shared.core.http.get(&url).timeout(Duration::from_secs(8)).send().await {
            Ok(r) => match r.json::<Vec<RbStation>>().await {
                Ok(list) => {
                    let out: Vec<Station> = list
                        .into_iter()
                        .filter(|s| s.url_resolved.starts_with("http") && !s.name.trim().is_empty())
                        .map(|s| Station {
                            name: s.name.trim().to_owned(),
                            url: s.url_resolved,
                            country: s.country,
                            codec: s.codec,
                            bitrate: s.bitrate,
                        })
                        .collect();
                    let v = json!({ "stations": out });
                    shared.stations.lock().unwrap().insert(group.to_owned(), (Instant::now(), v.clone()));
                    return Ok(v);
                }
                Err(e) => last = e.to_string(),
            },
            Err(e) => last = e.to_string(),
        }
    }
    Err(format!("Không tải được danh sách đài: {last}"))
}

// ------------------------------------------------------------------ Media player (SMTC)

#[cfg(windows)]
mod media {
    use serde_json::{Value, json};
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    };

    pub enum Cmd {
        Toggle,
        Next,
        Prev,
    }

    fn session() -> Option<Session> {
        Manager::RequestAsync().ok()?.join().ok()?.GetCurrentSession().ok()
    }

    /// "Spotify.exe" → "Spotify", "Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic" → "Media Player".
    fn app_name(id: &str) -> String {
        let base = id.rsplit(['\\', '!']).next().unwrap_or(id);
        let base = base.strip_suffix(".exe").unwrap_or(base);
        match base.to_ascii_lowercase().as_str() {
            "spotify" => "Spotify".into(),
            "chrome" => "Chrome".into(),
            "msedge" => "Edge".into(),
            "firefox" => "Firefox".into(),
            "opera" => "Opera".into(),
            "brave" => "Brave".into(),
            "microsoft.zunemusic" => "Media Player".into(),
            _ => base.to_owned(),
        }
    }

    pub fn info() -> Value {
        let Some(s) = session() else { return json!({ "available": true, "active": false }) };
        let props = s.TryGetMediaPropertiesAsync().and_then(|op| op.join());
        let (title, artist) = match &props {
            Ok(p) => (
                p.Title().map(|t| t.to_string()).unwrap_or_default(),
                p.Artist().map(|t| t.to_string()).unwrap_or_default(),
            ),
            Err(_) => (String::new(), String::new()),
        };
        let playing = s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).map(|st| st == Status::Playing).unwrap_or(false);
        let app = s.SourceAppUserModelId().map(|a| app_name(&a.to_string())).unwrap_or_default();
        json!({ "available": true, "active": !title.is_empty(), "title": title, "artist": artist, "playing": playing, "app": app })
    }

    pub fn command(cmd: Cmd) -> Value {
        let Some(s) = session() else { return json!({ "ok": false }) };
        let op = match cmd {
            Cmd::Toggle => s.TryTogglePlayPauseAsync(),
            Cmd::Next => s.TrySkipNextAsync(),
            Cmd::Prev => s.TrySkipPreviousAsync(),
        };
        json!({ "ok": op.and_then(|o| o.join()).unwrap_or(false) })
    }
}

#[cfg(not(windows))]
mod media {
    use serde_json::{Value, json};

    pub enum Cmd {
        Toggle,
        Next,
        Prev,
    }

    pub fn info() -> Value {
        json!({ "available": false, "active": false })
    }

    pub fn command(_cmd: Cmd) -> Value {
        json!({ "ok": false })
    }
}

// ------------------------------------------------------------------ Radio

#[cfg(windows)]
mod radio {
    use std::sync::Mutex;

    use serde_json::{Value, json};
    use windows::{
        Foundation::Uri,
        Media::{
            Core::MediaSource,
            Playback::{MediaPlaybackState, MediaPlayer},
        },
        core::HSTRING,
    };

    struct State {
        player: Option<MediaPlayer>,
        name: String,
        volume: f64,
    }

    static STATE: Mutex<State> = Mutex::new(State { player: None, name: String::new(), volume: 0.5 });

    pub fn state() -> Value {
        let s = STATE.lock().unwrap();
        let status = s
            .player
            .as_ref()
            .and_then(|p| p.PlaybackSession().ok())
            .and_then(|ps| ps.PlaybackState().ok())
            .map(|st| match st {
                MediaPlaybackState::Playing => "playing",
                MediaPlaybackState::Opening | MediaPlaybackState::Buffering => "loading",
                MediaPlaybackState::Paused => "paused",
                _ => "stopped",
            })
            .unwrap_or("stopped");
        json!({ "available": true, "status": status, "name": s.name, "volume": s.volume })
    }

    pub fn play(name: &str, url: &str) -> Value {
        let mut s = STATE.lock().unwrap();
        let result = (|| -> windows::core::Result<MediaPlayer> {
            let player = match &s.player {
                Some(p) => p.clone(),
                None => {
                    let p = MediaPlayer::new()?;
                    // Không đăng ký vào SMTC: tránh Media player của mod đọc nhầm chính đài này.
                    p.CommandManager()?.SetIsEnabled(false)?;
                    p
                }
            };
            player.SetSource(&MediaSource::CreateFromUri(&Uri::CreateUri(&HSTRING::from(url))?)?)?;
            player.SetVolume(s.volume)?;
            player.Play()?;
            Ok(player)
        })();
        match result {
            Ok(p) => {
                s.player = Some(p);
                s.name = name.to_owned();
                json!({ "ok": true })
            }
            Err(e) => json!({ "ok": false, "error": e.message() }),
        }
    }

    pub fn stop() -> Value {
        let mut s = STATE.lock().unwrap();
        if let Some(p) = s.player.take() {
            let _ = p.Pause();
            let _ = p.Close();
        }
        s.name.clear();
        json!({ "ok": true })
    }

    pub fn set_volume(v: f64) -> Value {
        let mut s = STATE.lock().unwrap();
        s.volume = v.clamp(0.0, 1.0);
        if let Some(p) = &s.player {
            let _ = p.SetVolume(s.volume);
        }
        json!({ "ok": true, "volume": s.volume })
    }
}

#[cfg(not(windows))]
mod radio {
    use serde_json::{Value, json};

    pub fn state() -> Value {
        json!({ "available": false, "status": "stopped", "name": "", "volume": 0.5 })
    }

    pub fn play(_name: &str, _url: &str) -> Value {
        json!({ "ok": false, "error": "Radio hiện chỉ có trên Windows" })
    }

    pub fn stop() -> Value {
        json!({ "ok": true })
    }

    pub fn set_volume(v: f64) -> Value {
        json!({ "ok": true, "volume": v })
    }
}

/// Tắt launcher thì tắt luôn đài đang phát.
pub fn shutdown() {
    let _ = radio::stop();
}

#[cfg(test)]
mod tests {
    use super::*;
    use luna_core::{brand::BrandConfig, paths::Paths};

    /// Mở cầu nối thật cho game thử ngoài launcher (Horizon bản Luna qua horizon-ctl): ghi `cổng token` vào
    /// `%TEMP%/luna-bridge-serve.txt`, giữ `LUNA_BRIDGE_SERVE_SECS` giây (mặc định 300) rồi tắt đài.
    /// `cargo test -p luna-client bridge_serve -- --ignored --nocapture`.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn bridge_serve() {
        let root = std::env::temp_dir().join("luna-bridge-test");
        let core = Core::new(Paths::new(root), BrandConfig::embedded().unwrap()).await.unwrap();
        let b = start(core).await.unwrap();
        let file = std::env::temp_dir().join("luna-bridge-serve.txt");
        std::fs::write(&file, format!("{} {}", b.port, b.token)).unwrap();
        println!("cầu nối 127.0.0.1:{} → {}", b.port, file.display());
        let secs = std::env::var("LUNA_BRIDGE_SERVE_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(300);
        tokio::time::sleep(Duration::from_secs(secs)).await;
        let _ = std::fs::remove_file(&file);
        let _ = tokio::task::spawn_blocking(shutdown).await;
    }

    /// Chạy thật (cần mạng + loa): `cargo test -p luna-client bridge -- --ignored --nocapture`.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn bridge_end_to_end() {
        let root = std::env::temp_dir().join("luna-bridge-test");
        let core = Core::new(Paths::new(root), BrandConfig::embedded().unwrap()).await.unwrap();
        let http = core.http.clone();
        let b = start(core).await.unwrap();
        let url = |p: &str| format!("http://127.0.0.1:{}{p}", b.port);

        let r = http.get(url("/media")).send().await.unwrap();
        assert_eq!(r.status().as_u16(), 403, "thiếu token phải bị chặn");

        let get = |p: &str| {
            let req = http.get(url(p)).header("X-Luna-Token", &b.token);
            async move { req.send().await.unwrap().json::<Value>().await.unwrap() }
        };
        let post = |p: &str, body: Value| {
            let req = http.post(url(p)).header("X-Luna-Token", &b.token).body(body.to_string());
            async move { req.send().await.unwrap().json::<Value>().await.unwrap() }
        };

        println!("media: {}", get("/media").await);
        let list = get("/radio/stations?group=lofi").await;
        let stations = list["stations"].as_array().expect("có danh sách đài");
        println!("lofi: {} đài, đầu tiên: {}", stations.len(), stations[0]);
        assert!(!stations.is_empty());

        let s = &stations[0];
        println!("play: {}", post("/radio/play", json!({ "name": s["name"], "url": s["url"] })).await);
        let mut status = String::new();
        for _ in 0..20 {
            tokio::time::sleep(Duration::from_millis(500)).await;
            let st = get("/radio").await;
            status = st["status"].as_str().unwrap_or_default().to_owned();
            if status == "playing" {
                break;
            }
        }
        println!("radio status: {status}");
        println!("volume: {}", post("/radio/volume", json!({ "volume": 0.2 })).await);
        tokio::time::sleep(Duration::from_secs(2)).await;
        println!("stop: {}", post("/radio/stop", json!({})).await);
        assert_eq!(status, "playing");
    }
}
