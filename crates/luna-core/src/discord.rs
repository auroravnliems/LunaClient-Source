//! Discord Rich Presence qua IPC (named pipe `discord-ipc-N` của app Discord trên máy).
//!
//! Mỗi [`Channel`] là một kết nối riêng với một Application ID, chạy trên luồng riêng
//! (IPC là blocking). Hai kênh dùng hai ID khác nhau thì Discord hiện hai hoạt động cùng lúc:
//! kênh launcher (gắn PID launcher) và kênh server (gắn PID tiến trình Java của game).
//! Discord chưa mở thì kênh tự thử kết nối lại mỗi 15 giây, không báo lỗi lên giao diện.

use std::{
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use discord_rich_presence::{DiscordIpc, DiscordIpcClient};
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Activity {
    pub details: String,
    pub state: String,
    /// Khoá ảnh đã tải lên Discord Developer Portal (Rich Presence → Art Assets) hoặc link https.
    pub large_image: String,
    pub large_text: String,
    pub small_image: Option<String>,
    pub small_text: Option<String>,
    /// Mốc bắt đầu (giây Unix) để Discord hiện "đã chơi 12:34".
    pub start: Option<i64>,
    /// Tối đa 2 nút (nhãn, link).
    pub buttons: Vec<(String, String)>,
    /// Tiến trình sở hữu hoạt động; Discord tự xoá hoạt động khi tiến trình này tắt.
    pub pid: u32,
}

/// Discord yêu cầu chuỗi 2–128 ký tự.
fn fit(s: &str) -> String {
    let mut s: String = s.chars().take(128).collect();
    while s.chars().count() < 2 {
        s.push(' ');
    }
    s
}

impl Activity {
    fn payload(&self) -> Value {
        let mut assets = json!({ "large_image": self.large_image, "large_text": fit(&self.large_text) });
        if let Some(img) = &self.small_image {
            assets["small_image"] = json!(img);
            assets["small_text"] = json!(fit(self.small_text.as_deref().unwrap_or_default()));
        }
        let mut activity = json!({
            "type": 0,
            "details": fit(&self.details),
            "state": fit(&self.state),
            "assets": assets,
            "instance": false,
        });
        if let Some(start) = self.start {
            activity["timestamps"] = json!({ "start": start });
        }
        let buttons: Vec<Value> = self
            .buttons
            .iter()
            .filter(|(l, u)| !l.is_empty() && u.starts_with("http"))
            .take(2)
            .map(|(l, u)| json!({ "label": l.chars().take(32).collect::<String>(), "url": u }))
            .collect();
        if !buttons.is_empty() {
            activity["buttons"] = json!(buttons);
        }
        activity
    }
}

enum Cmd {
    Set(Option<Activity>),
    Stop,
}

/// Một kết nối Rich Presence. Huỷ (`drop`) thì hoạt động bị xoá và luồng dừng.
pub struct Channel {
    pub app_id: String,
    tx: mpsc::Sender<Cmd>,
}

impl Channel {
    /// `None` nếu chưa cấu hình Application ID.
    pub fn spawn(app_id: &str) -> Option<Self> {
        let app_id = app_id.trim().to_owned();
        if app_id.is_empty() || !app_id.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let (tx, rx) = mpsc::channel();
        let id = app_id.clone();
        thread::Builder::new().name(format!("discord-{id}")).spawn(move || run(id, rx)).ok()?;
        Some(Self { app_id, tx })
    }

    pub fn set(&self, activity: Option<Activity>) {
        let _ = self.tx.send(Cmd::Set(activity));
    }
}

impl Drop for Channel {
    fn drop(&mut self) {
        let _ = self.tx.send(Cmd::Stop);
    }
}

fn send_activity(client: &mut DiscordIpcClient, activity: &Option<Activity>) -> bool {
    let (pid, act) = match activity {
        Some(a) => (a.pid, a.payload()),
        None => (std::process::id(), Value::Null),
    };
    let data = json!({
        "cmd": "SET_ACTIVITY",
        "args": { "pid": pid, "activity": act },
        "nonce": uuid::Uuid::new_v4().to_string(),
    });
    client.send(data, 1).is_ok()
}

fn run(app_id: String, rx: mpsc::Receiver<Cmd>) {
    const RETRY: Duration = Duration::from_secs(15);
    // Gửi lại định kỳ để phát hiện Discord bị tắt/mở lại (lỗi ghi pipe → kết nối lại).
    const REFRESH: Duration = Duration::from_secs(60);

    let mut desired: Option<Activity> = None;
    let mut shown: Option<Option<Activity>> = None; // Some(x) = Discord đang hiện x
    let mut client: Option<DiscordIpcClient> = None;
    let mut last_send = Instant::now();

    loop {
        match rx.recv_timeout(RETRY) {
            Ok(Cmd::Set(a)) => desired = a,
            Ok(Cmd::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        // Gộp các lệnh đến dồn dập (ví dụ tiến độ tải) thành một lần gửi.
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                Cmd::Set(a) => desired = a,
                Cmd::Stop => {
                    shutdown(client);
                    return;
                }
            }
        }
        if desired.is_none() && client.is_none() {
            continue;
        }
        if client.is_none() {
            let mut c = DiscordIpcClient::new(&app_id);
            if c.connect().is_err() {
                continue; // Discord chưa mở: thử lại sau.
            }
            client = Some(c);
            shown = None;
        }
        let stale = last_send.elapsed() > REFRESH;
        if shown.as_ref() != Some(&desired) || stale {
            let c = client.as_mut().expect("vừa kết nối");
            if send_activity(c, &desired) {
                shown = Some(desired.clone());
                last_send = Instant::now();
            } else {
                let _ = c.close();
                client = None;
                shown = None;
            }
        }
    }
    shutdown(client);
}

fn shutdown(client: Option<DiscordIpcClient>) {
    if let Some(mut c) = client {
        let _ = send_activity(&mut c, &None);
        let _ = c.close();
    }
}

/// Đọc dòng log của game: trả về host nếu game đang kết nối vào một server.
/// Minecraft (vanilla, Fabric, Forge, NeoForge) đều ghi `Connecting to <host>, <port>`.
pub fn parse_connecting(line: &str) -> Option<(String, u16)> {
    let rest = &line[line.find("Connecting to ")? + "Connecting to ".len()..];
    let (host, port) = rest.trim().rsplit_once(", ")?;
    let port: u16 = port.trim().trim_end_matches(|c: char| !c.is_ascii_digit()).parse().ok()?;
    Some((host.trim().to_ascii_lowercase(), port))
}

/// Game chuyển sang chơi đơn (thế giới tích hợp) → không còn ở server nào.
pub fn is_singleplayer_start(line: &str) -> bool {
    line.contains("Starting integrated minecraft server")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_connect_lines() {
        assert_eq!(
            parse_connecting("[21:40:12] [Render thread/INFO]: Connecting to lunanw.online, 23313"),
            Some(("lunanw.online".into(), 23313))
        );
        assert_eq!(parse_connecting("[Render thread/INFO]: Connecting to 1.2.3.4, 25565"), Some(("1.2.3.4".into(), 25565)));
        assert_eq!(parse_connecting("Loading world"), None);
        assert!(is_singleplayer_start("[Server thread/INFO]: Starting integrated minecraft server version 1.21.11"));
    }

    #[test]
    fn payload_respects_discord_limits() {
        let a = Activity {
            details: "x".into(),
            state: "Đang chơi".into(),
            large_image: "logo".into(),
            large_text: "LunaClient".into(),
            start: Some(1),
            buttons: vec![
                ("Vào Discord".into(), "https://discord.gg/abc".into()),
                ("Sai link".into(), "javascript:alert(1)".into()),
            ],
            pid: 1,
            ..Default::default()
        };
        let p = a.payload();
        assert_eq!(p["details"], "x ");
        assert_eq!(p["buttons"].as_array().unwrap().len(), 1);
        assert_eq!(p["timestamps"]["start"], 1);
    }
}
