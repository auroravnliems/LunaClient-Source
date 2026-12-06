//! Hoạt động Discord của launcher và của server.
//!
//! - Kênh launcher (Application ID của thương hiệu): "Trong launcher" → "Đang tải…" → "Đang chơi Minecraft …".
//! - Kênh server (Application ID riêng của server, nếu có): bật khi log game báo đang kết nối vào server đó,
//!   tắt khi vào chơi đơn, sang server khác hoặc tắt game. Gắn với PID của game nên Discord hiện song song.
//!   Server không có ID riêng thì thông tin server được gộp vào hoạt động launcher.

use std::sync::Arc;

use luna_core::{
    Core,
    brand::PresetServer,
    discord::{self, Activity, Channel},
    instances::Instance,
    servers,
};
use tokio::sync::Mutex;

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

#[derive(Clone)]
struct Game {
    name: String,
    version: String,
    loader: &'static str,
    pid: u32,
    since: i64,
}

#[derive(Clone)]
enum Phase {
    Idle,
    Preparing { name: String, version: String, loader: &'static str },
    Playing { game: Game, server: Option<(PresetServer, i64)>, singleplayer: bool },
}

struct Inner {
    phase: Phase,
    launcher: Option<Channel>,
    server: Option<Channel>,
    /// (server, các host nhận diện: địa chỉ ghi trong config + đích SRV), tra một lần.
    known: Option<Vec<(PresetServer, Vec<String>)>>,
}

pub struct Presence {
    core: Arc<Core>,
    opened_at: i64,
    inner: Mutex<Inner>,
}

impl Presence {
    pub fn new(core: Arc<Core>) -> Self {
        Self {
            core,
            opened_at: now(),
            inner: Mutex::new(Inner { phase: Phase::Idle, launcher: None, server: None, known: None }),
        }
    }

    pub async fn set_idle(&self) {
        self.inner.lock().await.phase = Phase::Idle;
        self.refresh().await;
    }

    pub async fn set_preparing(&self, inst: &Instance) {
        self.inner.lock().await.phase =
            Phase::Preparing { name: inst.name.clone(), version: inst.game_version.clone(), loader: inst.loader.label() };
        self.refresh().await;
    }

    pub async fn set_playing(&self, inst: &Instance, pid: u32) {
        // Tra SRV của server cài sẵn trước để nhận ra dòng log "Connecting to <đích SRV>".
        let need_known = self.inner.lock().await.known.is_none();
        if need_known {
            let mut known = Vec::new();
            for s in &self.core.brand.servers {
                let (host, _) = servers::split_address(&s.address);
                let (target, _) = servers::resolve(&s.address).await;
                known.push((s.clone(), vec![host.to_ascii_lowercase(), target.to_ascii_lowercase()]));
            }
            self.inner.lock().await.known = Some(known);
        }
        let game = Game {
            name: inst.name.clone(),
            version: inst.game_version.clone(),
            loader: inst.loader.label(),
            pid,
            since: now(),
        };
        self.inner.lock().await.phase = Phase::Playing { game, server: None, singleplayer: false };
        self.refresh().await;
    }

    /// Gọi với mỗi dòng log của game.
    pub async fn on_log(&self, line: &str) {
        let connecting = discord::parse_connecting(line);
        let single = connecting.is_none() && discord::is_singleplayer_start(line);
        if connecting.is_none() && !single {
            return;
        }
        {
            let mut inner = self.inner.lock().await;
            let known = inner.known.clone().unwrap_or_default();
            let Phase::Playing { server, singleplayer, .. } = &mut inner.phase else { return };
            if let Some((host, _)) = connecting {
                *singleplayer = false;
                let matched = known.into_iter().find(|(_, hosts)| hosts.contains(&host)).map(|(s, _)| s);
                let same = matched.as_ref().map(|m| &m.address) == server.as_ref().map(|(s, _)| &s.address);
                if !same {
                    *server = matched.map(|s| (s, now()));
                }
            } else {
                *server = None;
                *singleplayer = true;
            }
        }
        self.refresh().await;
    }

    /// Tính lại hoạt động từ trạng thái hiện tại + cài đặt (bật/tắt, thương hiệu).
    pub async fn refresh(&self) {
        let (enabled, brand_id) = {
            let s = self.core.settings.read().await;
            (s.discord_presence, s.brand.clone())
        };
        let brand = self.core.brand.brand(&brand_id).clone();
        let cfg = &self.core.brand.discord;
        let mut inner = self.inner.lock().await;

        if !enabled {
            inner.launcher = None;
            inner.server = None;
            return;
        }

        // Kênh launcher theo thương hiệu đang chọn (đổi thương hiệu thì đổi ứng dụng Discord).
        let launcher_id = self.core.brand.launcher_discord_id(&brand_id);
        if inner.launcher.as_ref().map(|c| c.app_id.as_str()) != Some(launcher_id.trim()) {
            inner.launcher = Channel::spawn(&launcher_id);
        }

        // Kênh server: chỉ khi đang ở trong server có Application ID riêng.
        let server_now = match &inner.phase {
            Phase::Playing { server: Some((s, since)), game, .. } => Some((s.clone(), *since, game.clone())),
            _ => None,
        };
        let server_app = server_now.as_ref().map(|(s, ..)| s.discord_app_id.trim().to_owned()).filter(|id| !id.is_empty());
        match (&server_now, &server_app) {
            (Some((s, since, game)), Some(app)) => {
                if inner.server.as_ref().map(|c| c.app_id.as_str()) != Some(app.as_str()) {
                    inner.server = Channel::spawn(app);
                }
                if let Some(ch) = &inner.server {
                    ch.set(Some(Activity {
                        details: format!("Đang ở {}", s.name),
                        state: if s.description.is_empty() {
                            format!("Minecraft {} · {}", game.version, game.loader)
                        } else {
                            s.description.clone()
                        },
                        large_image: s.discord_image.clone().unwrap_or_else(|| "logo-cute".into()),
                        large_text: s.name.clone(),
                        start: Some(*since),
                        buttons: s.buttons.iter().map(|b| (b.label.clone(), b.url.clone())).collect(),
                        pid: game.pid,
                        ..Default::default()
                    }));
                }
            }
            _ => inner.server = None,
        }

        let separate_server = server_app.is_some() && inner.server.is_some();
        let launcher_pid = std::process::id();
        let activity = match &inner.phase {
            Phase::Idle => Activity {
                details: "Trong launcher".into(),
                state: "Đang chọn phiên bản".into(),
                start: Some(self.opened_at),
                pid: launcher_pid,
                ..Default::default()
            },
            Phase::Preparing { name, version, loader } => Activity {
                details: format!("Đang tải Minecraft {version}"),
                state: format!("{loader} · {name}"),
                pid: launcher_pid,
                ..Default::default()
            },
            Phase::Playing { game, server, singleplayer } => {
                let (details, state, start) = match (server, separate_server, singleplayer) {
                    (Some((s, since)), false, _) => {
                        (format!("Đang chơi {}", s.name), format!("Minecraft {} · {}", game.version, game.loader), *since)
                    }
                    (_, _, true) => {
                        ("Đang chơi đơn".to_owned(), format!("Minecraft {} · {}", game.version, game.loader), game.since)
                    }
                    _ => (format!("Đang chơi Minecraft {}", game.version), format!("{} · {}", game.loader, game.name), game.since),
                };
                Activity {
                    details,
                    state,
                    start: Some(start),
                    pid: launcher_pid,
                    ..Default::default()
                }
            }
        };
        if let Some(ch) = &inner.launcher {
            ch.set(Some(Activity {
                large_image: cfg.large_image.clone(),
                large_text: brand.name.clone(),
                buttons: cfg.buttons.iter().map(|b| (b.label.clone(), b.url.clone())).collect(),
                ..activity
            }));
        }
    }
}
