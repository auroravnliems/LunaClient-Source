//! Radio + Media player — cùng tính năng mod Java (`features/Media.java`, `screen/RadioScreen.java`): gọi cầu nối
//! của launcher (HTTP JSON chỉ 127.0.0.1, `src-tauri/src/bridge.rs` của LunaClient). Launcher phát đài và đọc / điều
//! khiển bài đang phát trên máy (SMTC của Windows); game chỉ hiện + bấm. Cổng + token đến từ biến môi trường
//! `LUNACLIENT_BRIDGE_PORT` / `LUNACLIENT_BRIDGE_TOKEN` (launcher đặt khi mở bản Luna; mod Java dùng tham số JVM).
//! Mở game không qua launcher → báo "mở từ launcher".
//!
//! Không có móc vào vòng lặp game: trạng thái được hỏi lại (mỗi 2 giây, luồng nền) khi có chỗ đọc nó — ô HUD hoặc
//! trang tuỳ chỉnh trong menu — nên tắt cả hai thì không gọi mạng gì.

use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::mods;

/// Nhóm đài (id gửi cầu nối, tên hiện) — như mod Java.
pub const GROUPS: [(&str, &str); 6] =
    [("vn", "Việt Nam"), ("lofi", "Lofi"), ("pop", "Pop"), ("edm", "EDM"), ("kpop", "K-Pop"), ("chill", "Chill")];
/// Số đài tối đa hiện trong menu (cầu nối trả ≤ 40).
pub const MAX_STATIONS: usize = 40;
const POLL: Duration = Duration::from_secs(2);

struct Bridge {
    port: u16,
    token: String,
}

static BRIDGE: LazyLock<Option<Bridge>> = LazyLock::new(|| {
    let port = std::env::var("LUNACLIENT_BRIDGE_PORT").ok()?.trim().parse::<u16>().ok().filter(|&p| p > 0)?;
    let token = std::env::var("LUNACLIENT_BRIDGE_TOKEN").ok().filter(|t| !t.trim().is_empty())?;
    Some(Bridge { port, token: token.trim().to_owned() })
});

static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
    ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(2)).timeout(Duration::from_secs(12)).build()
});

/// Game mở từ launcher (có cầu nối).
pub fn connected() -> bool {
    BRIDGE.is_some()
}

// ---------------------------------------------------------------------------------------------- trạng thái

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track {
    pub available: bool,
    pub active: bool,
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub app: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Radio {
    pub available: bool,
    /// playing | loading | paused | stopped
    pub status: String,
    pub name: String,
    pub volume: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Station {
    pub name: String,
    pub url: String,
    pub codec: String,
    pub bitrate: u32,
}

/// Danh sách đài của nhóm đang xem.
#[derive(Clone, Debug)]
enum List {
    Loading,
    Ready(Vec<Station>),
    Failed(String),
}

struct State {
    track: Track,
    radio: Radio,
    group: usize,
    list: Option<List>,
    /// Lần hỏi trạng thái gần nhất (theo từng loại) + đang có yêu cầu chạy.
    media_poll: Option<Instant>,
    radio_poll: Option<Instant>,
    media_busy: bool,
    radio_busy: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    track: Track { available: true, active: false, playing: false, title: String::new(), artist: String::new(), app: String::new() },
    radio: Radio { available: true, status: String::new(), name: String::new(), volume: 0.5 },
    group: 0,
    list: None,
    media_poll: None,
    radio_poll: None,
    media_busy: false,
    radio_busy: false,
});

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn radio_on() -> bool {
    feature("radio")
}

pub fn media_on() -> bool {
    feature("mediaplayer")
}

fn feature(id: &str) -> bool {
    super::active().is_some_and(|c| !c.blocked(id)) && mods::on(id, false)
}

/// Bài đang phát trên máy (hỏi lại nếu cũ hơn 2 giây).
pub fn track() -> Track {
    poll_media();
    state().track.clone()
}

/// Đài đang phát (hỏi lại nếu cũ hơn 2 giây).
pub fn radio() -> Radio {
    poll_radio();
    state().radio.clone()
}

fn poll_media() {
    if !connected() {
        return;
    }
    {
        let mut st = state();
        if st.media_busy || st.media_poll.is_some_and(|t| t.elapsed() < POLL) {
            return;
        }
        st.media_busy = true;
        st.media_poll = Some(Instant::now());
    }
    spawn(|| {
        let v = get("/media");
        let mut st = state();
        st.media_busy = false;
        if let Ok(v) = v {
            st.track = read_track(&v);
        }
    });
}

fn poll_radio() {
    if !connected() {
        return;
    }
    {
        let mut st = state();
        if st.radio_busy || st.radio_poll.is_some_and(|t| t.elapsed() < POLL) {
            return;
        }
        st.radio_busy = true;
        st.radio_poll = Some(Instant::now());
    }
    spawn(|| {
        let v = get("/radio");
        let mut st = state();
        st.radio_busy = false;
        if let Ok(v) = v {
            st.radio = read_radio(&v, st.radio.volume);
        }
    });
}

/// Đọc lại trạng thái ngay ở lần hỏi sau (vừa bấm gì đó).
fn stale() {
    let mut st = state();
    st.media_poll = None;
    st.radio_poll = None;
}

fn read_track(v: &Value) -> Track {
    Track {
        available: flag(v, "available"),
        active: flag(v, "active"),
        playing: flag(v, "playing"),
        title: text(v, "title"),
        artist: text(v, "artist"),
        app: text(v, "app"),
    }
}

fn read_radio(v: &Value, volume: f64) -> Radio {
    Radio {
        available: flag(v, "available"),
        status: text(v, "status"),
        name: text(v, "name"),
        volume: v.get("volume").and_then(Value::as_f64).unwrap_or(volume).clamp(0.0, 1.0),
    }
}

fn flag(v: &Value, k: &str) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(false)
}

fn text(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or_default().trim().to_owned()
}

fn read_stations(v: &Value) -> Result<Vec<Station>, String> {
    if let Some(e) = v.get("error").and_then(Value::as_str) {
        return Err(e.to_owned());
    }
    let arr = v.get("stations").and_then(Value::as_array).ok_or_else(|| "Cầu nối trả dữ liệu lạ".to_owned())?;
    Ok(arr
        .iter()
        .filter_map(|s| {
            let name = text(s, "name");
            let url = text(s, "url");
            (!name.is_empty() && url.starts_with("http")).then(|| Station {
                name,
                url,
                codec: text(s, "codec"),
                bitrate: s.get("bitrate").and_then(Value::as_u64).unwrap_or(0).min(u64::from(u32::MAX)) as u32,
            })
        })
        .take(MAX_STATIONS)
        .collect())
}

// ---------------------------------------------------------------------------------------------- lệnh

/// Điều khiển trình phát trên máy: "toggle" | "next" | "prev".
pub fn command(cmd: &'static str) {
    if !connected() || !media_on() {
        return;
    }
    spawn(move || {
        let _ = post(&format!("/media/{cmd}"), &json!({}));
        stale();
    });
}

/// Phát đài thứ `i` của nhóm đang xem.
pub fn play(i: usize) {
    let Some(s) = station(i) else { return };
    {
        let mut st = state();
        st.radio.status = "loading".to_owned();
        st.radio.name = s.name.clone();
    }
    spawn(move || {
        let r = post("/radio/play", &json!({ "name": s.name, "url": s.url }));
        if let Ok(v) = &r
            && v.get("ok").and_then(Value::as_bool) == Some(false)
        {
            log::warn!("LunaClient: không phát được đài {}: {}", s.name, text(v, "error"));
        }
        stale();
    });
}

pub fn stop() {
    {
        let mut st = state();
        st.radio.status = "stopped".to_owned();
        st.radio.name.clear();
    }
    spawn(|| {
        let _ = post("/radio/stop", &json!({}));
        stale();
    });
}

/// Âm lượng đài ±10%.
pub fn volume_step(up: bool) {
    let v = {
        let mut st = state();
        let v = step_volume(st.radio.volume, up);
        st.radio.volume = v;
        v
    };
    spawn(move || {
        let _ = post("/radio/volume", &json!({ "volume": v }));
    });
}

fn step_volume(v: f64, up: bool) -> f64 {
    // Làm tròn theo bậc 10% để bấm lên/xuống không trôi số lẻ.
    let tenth = (v * 10.0).round() + if up { 1.0 } else { -1.0 };
    (tenth / 10.0).clamp(0.0, 1.0)
}

// ---------------------------------------------------------------------------------------------- danh sách đài

pub fn group() -> usize {
    state().group.min(GROUPS.len() - 1)
}

pub fn group_name() -> &'static str {
    GROUPS[group()].1
}

/// Đổi nhóm đài (`back` = nhóm trước) rồi tải danh sách mới.
pub fn cycle_group(back: bool) {
    {
        let mut st = state();
        let n = GROUPS.len();
        st.group = if back { (st.group + n - 1) % n } else { (st.group + 1) % n };
        st.list = None;
    }
    ensure_list();
}

/// Tải danh sách đài của nhóm đang xem nếu chưa có (gọi khi trang Radio đang mở).
pub fn ensure_list() {
    if !connected() {
        return;
    }
    let g = {
        let mut st = state();
        if st.list.is_some() {
            return;
        }
        st.list = Some(List::Loading);
        st.group
    };
    spawn(move || {
        let r = get(&format!("/radio/stations?group={}", GROUPS[g].0)).and_then(|v| read_stations(&v));
        let mut st = state();
        if st.group == g {
            st.list = Some(match r {
                Ok(l) => List::Ready(l),
                Err(e) => List::Failed(e),
            });
        }
    });
}

/// Tải lại danh sách (sau khi lỗi mạng).
pub fn reload_list() {
    state().list = None;
    ensure_list();
}

/// Số đài đã tải (0 khi đang tải / lỗi).
pub fn station_count() -> usize {
    match &state().list {
        Some(List::Ready(l)) => l.len(),
        _ => 0,
    }
}

pub fn station(i: usize) -> Option<Station> {
    match &state().list {
        Some(List::Ready(l)) => l.get(i).cloned(),
        _ => None,
    }
}

/// Dòng thay cho danh sách khi chưa có đài nào để bấm; None = đã có đài.
pub fn list_status() -> Option<String> {
    if !connected() {
        return Some("Mở game từ launcher LunaClient để nghe radio".to_owned());
    }
    match &state().list {
        None | Some(List::Loading) => Some("Đang tải danh sách đài…".to_owned()),
        Some(List::Failed(e)) => Some(e.clone()),
        Some(List::Ready(l)) if l.is_empty() => Some("Nhóm này chưa có đài".to_owned()),
        Some(List::Ready(_)) => None,
    }
}

/// Danh sách đang lỗi (hiện nút TẢI LẠI).
pub fn list_failed() -> bool {
    matches!(state().list, Some(List::Failed(_)))
}

/// "Lofi Girl" + "MP3 128k".
pub fn station_info(s: &Station) -> String {
    // radio-browser ghi "UNKNOWN" khi không rõ định dạng → bỏ.
    let mut info = if s.codec.eq_ignore_ascii_case("unknown") { String::new() } else { s.codec.clone() };
    if s.bitrate > 0 {
        if !info.is_empty() {
            info.push(' ');
        }
        info.push_str(&format!("{}k", s.bitrate));
    }
    info
}

/// Đài `i` có đang phát / đang mở không.
pub fn is_current(i: usize) -> bool {
    let Some(s) = station(i) else { return false };
    let st = state();
    st.radio.name == s.name && matches!(st.radio.status.as_str(), "playing" | "loading" | "paused")
}

// ---------------------------------------------------------------------------------------------- chữ

/// Dòng trạng thái đài (menu).
pub fn radio_status_text(r: &Radio) -> String {
    if !connected() {
        return "Chưa mở từ launcher".to_owned();
    }
    match r.status.as_str() {
        "playing" => format!("Đang phát: {}", r.name),
        "loading" => format!("Đang mở: {}", r.name),
        "paused" => format!("Tạm dừng: {}", r.name),
        _ if !r.available => "Radio hiện chỉ có trên Windows".to_owned(),
        _ => "Chưa phát đài nào".to_owned(),
    }
}

/// Ô HUD Radio; None khi không phát (ô ẩn như mod Java).
pub fn radio_line(r: &Radio) -> Option<String> {
    match r.status.as_str() {
        "playing" => Some(format!("Radio: {}", r.name)),
        "loading" => Some(format!("Radio: đang mở {}", r.name)),
        "paused" => Some(format!("Radio: tạm dừng {}", r.name)),
        _ => None,
    }
}

/// Ô HUD Media player (2 dòng); trống khi không có bài nào.
pub fn track_lines(t: &Track) -> Vec<String> {
    if !t.active {
        return Vec::new();
    }
    let head = format!("{}{}", if t.playing { "Đang phát: " } else { "Tạm dừng: " }, t.title);
    let sub = match (t.artist.is_empty(), t.app.is_empty()) {
        (true, _) => t.app.clone(),
        (false, true) => t.artist.clone(),
        (false, false) => format!("{} · {}", t.artist, t.app),
    };
    if sub.is_empty() { vec![head] } else { vec![head, sub] }
}

/// Dòng "Đang phát" trong menu Media player.
pub fn track_status_text(t: &Track) -> String {
    if !connected() {
        "Chưa mở từ launcher".to_owned()
    } else if !t.available {
        "Media player hiện chỉ có trên Windows".to_owned()
    } else if t.active {
        if t.artist.is_empty() { t.title.clone() } else { format!("{} — {}", t.title, t.artist) }
    } else {
        "Không có bài nào".to_owned()
    }
}

// ---------------------------------------------------------------------------------------------- HTTP

fn spawn(f: impl FnOnce() + Send + 'static) {
    if let Err(e) = std::thread::Builder::new().name("luna-media".into()).spawn(f) {
        log::debug!("LunaClient: không mở được luồng cầu nối: {e}");
    }
}

fn url(b: &Bridge, path: &str) -> String {
    format!("http://127.0.0.1:{}{path}", b.port)
}

fn answer(r: Result<ureq::Response, ureq::Error>) -> Result<Value, String> {
    let body = match r {
        Ok(resp) => resp.into_string(),
        // Cầu nối trả lỗi kèm JSON `{error}` (vd. 502 khi radio-browser không trả lời).
        Err(ureq::Error::Status(_, resp)) => resp.into_string(),
        Err(e) => {
            log::debug!("LunaClient: cầu nối launcher: {e}");
            return Err("Không gọi được launcher (đã tắt launcher?)".to_owned());
        }
    }
    .map_err(|e| e.to_string())?;
    serde_json::from_str(&body).map_err(|e| e.to_string())
}

fn get(path: &str) -> Result<Value, String> {
    let b = BRIDGE.as_ref().ok_or_else(|| "Chưa mở game từ launcher".to_owned())?;
    answer(AGENT.get(&url(b, path)).set("X-Luna-Token", &b.token).call())
}

fn post(path: &str, body: &Value) -> Result<Value, String> {
    let b = BRIDGE.as_ref().ok_or_else(|| "Chưa mở game từ launcher".to_owned())?;
    answer(
        AGENT
            .post(&url(b, path))
            .set("X-Luna-Token", &b.token)
            .set("Content-Type", "application/json")
            .send_string(&body.to_string()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_trang_thai_cau_noi() {
        let t = read_track(&json!({ "available": true, "active": true, "title": "Bài A", "artist": "Ca sĩ", "playing": true, "app": "Spotify" }));
        assert_eq!(track_lines(&t), vec!["Đang phát: Bài A".to_owned(), "Ca sĩ · Spotify".to_owned()]);
        let t = read_track(&json!({ "available": true, "active": false }));
        assert!(track_lines(&t).is_empty());
        let r = read_radio(&json!({ "available": true, "status": "playing", "name": "Lofi Girl", "volume": 0.3 }), 0.5);
        assert_eq!(radio_line(&r).as_deref(), Some("Radio: Lofi Girl"));
        assert!((r.volume - 0.3).abs() < 1e-9);
        let r = read_radio(&json!({ "available": false, "status": "stopped", "name": "" }), 0.7);
        assert_eq!(radio_line(&r), None);
        assert!((r.volume - 0.7).abs() < 1e-9, "thiếu volume thì giữ số cũ");
    }

    #[test]
    fn doc_danh_sach_dai() {
        let v = json!({ "stations": [
            { "name": "VOV", "url": "https://a/b.mp3", "codec": "MP3", "bitrate": 128 },
            { "name": "", "url": "https://x" },
            { "name": "Hỏng", "url": "rtsp://x" },
            { "name": "AAC", "url": "http://c", "codec": "", "bitrate": 0 },
        ]});
        let l = read_stations(&v).unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!(station_info(&l[0]), "MP3 128k");
        assert_eq!(station_info(&l[1]), "");
        let u = Station { name: "X".into(), url: "http://x".into(), codec: "UNKNOWN".into(), bitrate: 233 };
        assert_eq!(station_info(&u), "233k");
        assert_eq!(read_stations(&json!({ "error": "Không tải được" })).unwrap_err(), "Không tải được");
    }

    #[test]
    fn am_luong_theo_bac_10() {
        assert!((step_volume(0.5, true) - 0.6).abs() < 1e-9);
        assert!((step_volume(0.04, false) - 0.0).abs() < 1e-9);
        assert!((step_volume(1.0, true) - 1.0).abs() < 1e-9);
        assert!((step_volume(0.33, true) - 0.4).abs() < 1e-9);
    }
}
