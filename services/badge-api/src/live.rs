//! Kênh trực tiếp `GET /v1/live` (WebSocket) — huy hiệu + cape + cosmetics hiện gần như tức thì, như các client lớn.
//!
//! HTTP cũ (`heartbeat` 30 giây + `lookup` 15 giây) vẫn chạy cho bản mod cũ; bản mới dùng kênh này và chỉ quay về HTTP khi
//! không mở được kết nối. Một kết nối = một client đang chạy:
//!
//! Client → máy chủ (văn bản JSON, trường `t`):
//! - `{"t":"hello","uuid","name","brand","cape"}` — mình là ai. Thay heartbeat: còn kết nối là còn online (máy chủ tự làm
//!   mới `seen`), đóng kết nối là báo `gone` ngay cho người đang thấy mình.
//! - `{"t":"cape","cape"}` — đổi cape miễn phí.
//! - `{"t":"add","uuids":[…]}` / `{"t":"remove","uuids":[…]}` — người chơi mới hiện / biến mất trong danh sách Tab.
//!   `add` được trả lời ngay bằng `users` của những người đang dùng LunaClient trong số đó.
//! - `{"t":"sync","uuids":[…]}` — thay toàn bộ danh sách đang theo dõi (lúc kết nối lại + định kỳ để tự sửa sai lệch),
//!   trả lời `sync` = trạng thái đầy đủ (client thay hẳn, ai không có trong đó là không dùng LunaClient).
//!
//! Máy chủ → client:
//! - `{"t":"users","users":[Badge…]}` — thêm / cập nhật (vào game, đổi cape, mặc / tháo cosmetics ở launcher).
//! - `{"t":"gone","uuids":[…]}` — thoát game.
//! - `{"t":"sync","users":[Badge…]}` — trả lời `sync`.
//!
//! Giới hạn: 6 kết nối / IP, 50 000 tổng, 500 UUID theo dõi / kết nối, 120 tin / phút / kết nối (vượt = đóng), tin ≤ 32 KB,
//! hàng đợi gửi 64 tin (client đọc chậm thì bỏ tin — lần `sync` kế tiếp sửa lại). Ping 25 giây, im lặng 75 giây = đóng.
//! Như HTTP: không lưu gì xuống đĩa, IP chỉ dùng tạm để đếm kết nối.

use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::json;
use tokio::sync::mpsc;

use crate::{AppState, Badge, MAX_LOOKUP, MAX_USERS, Online, badges_for, client_ip, norm_uuid, valid_brand, valid_cape, valid_name};

pub const MAX_PER_IP: usize = 6;
pub const MAX_CONNS: usize = 50_000;
const MAX_MSG: usize = 32 * 1024;
const MSG_PER_MIN: u32 = 120;
const PING_EVERY: Duration = Duration::from_secs(25);
const IDLE: Duration = Duration::from_secs(75);
const QUEUE: usize = 64;

struct Conn {
    tx: mpsc::Sender<String>,
    ip: String,
    me: Option<String>,
    watch: HashSet<String>,
}

#[derive(Default)]
struct Inner {
    next: u64,
    conns: HashMap<u64, Conn>,
    /// uuid → các kết nối đang theo dõi uuid đó.
    watchers: HashMap<String, HashSet<u64>>,
    per_ip: HashMap<String, usize>,
    /// uuid → kết nối đã `hello` bằng uuid đó (mới nhất thắng: mở 2 game cùng tài khoản).
    online: HashMap<String, u64>,
}

#[derive(Default)]
pub struct Hub {
    inner: Mutex<Inner>,
}

impl Hub {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn register(&self, ip: &str, tx: mpsc::Sender<String>) -> Option<u64> {
        let mut h = self.lock();
        if h.conns.len() >= MAX_CONNS || h.per_ip.get(ip).copied().unwrap_or(0) >= MAX_PER_IP {
            return None;
        }
        h.next += 1;
        let id = h.next;
        *h.per_ip.entry(ip.to_owned()).or_default() += 1;
        h.conns.insert(id, Conn { tx, ip: ip.to_owned(), me: None, watch: HashSet::new() });
        Some(id)
    }

    /// Bỏ kết nối; trả uuid nếu nó là kết nối đang đại diện người chơi đó (cần báo `gone`).
    fn unregister(&self, id: u64) -> Option<String> {
        let mut h = self.lock();
        let conn = h.conns.remove(&id)?;
        if let Some(n) = h.per_ip.get_mut(&conn.ip) {
            *n -= 1;
            if *n == 0 {
                h.per_ip.remove(&conn.ip);
            }
        }
        for u in &conn.watch {
            unwatch(&mut h.watchers, u, id);
        }
        let me = conn.me?;
        (h.online.get(&me) == Some(&id)).then(|| {
            h.online.remove(&me);
            me
        })
    }

    fn set_me(&self, id: u64, uuid: &str) {
        let mut h = self.lock();
        let Some(conn) = h.conns.get_mut(&id) else { return };
        conn.me = Some(uuid.to_owned());
        h.online.insert(uuid.to_owned(), id);
    }

    /// Thêm uuid vào danh sách theo dõi (tối đa `MAX_LOOKUP`); trả những uuid thật sự mới.
    fn watch(&self, id: u64, uuids: Vec<String>) -> Vec<String> {
        let mut h = self.lock();
        let Inner { conns, watchers, .. } = &mut *h;
        let Some(conn) = conns.get_mut(&id) else { return Vec::new() };
        let mut added = Vec::new();
        for u in uuids {
            if conn.watch.len() >= MAX_LOOKUP {
                break;
            }
            if conn.watch.insert(u.clone()) {
                watchers.entry(u.clone()).or_default().insert(id);
                added.push(u);
            }
        }
        added
    }

    fn unwatch_all(&self, id: u64, uuids: &[String]) {
        let mut h = self.lock();
        let Inner { conns, watchers, .. } = &mut *h;
        let Some(conn) = conns.get_mut(&id) else { return };
        for u in uuids {
            if conn.watch.remove(u) {
                unwatch(watchers, u, id);
            }
        }
    }

    /// Thay toàn bộ danh sách theo dõi; trả danh sách mới (đã cắt về `MAX_LOOKUP`).
    fn replace(&self, id: u64, uuids: Vec<String>) -> Vec<String> {
        let old: Vec<String> = self.lock().conns.get(&id).map(|c| c.watch.iter().cloned().collect()).unwrap_or_default();
        self.unwatch_all(id, &old);
        let mut seen = HashSet::new();
        let uuids: Vec<String> = uuids.into_iter().filter(|u| seen.insert(u.clone())).collect();
        self.watch(id, uuids)
    }

    /// Gửi một tin cho mọi kết nối đang theo dõi `uuid`. Hàng đợi đầy = bỏ tin (sync sau sửa lại).
    fn tell_watchers(&self, uuid: &str, text: &str) {
        let h = self.lock();
        for id in h.watchers.get(uuid).into_iter().flatten() {
            if let Some(c) = h.conns.get(id) {
                let _ = c.tx.try_send(text.to_owned());
            }
        }
    }

    /// Những uuid đang online qua kênh này (để làm mới `seen` trong bộ nhớ HTTP).
    pub fn online_uuids(&self) -> Vec<String> {
        self.lock().online.keys().cloned().collect()
    }

    pub fn connections(&self) -> usize {
        self.lock().conns.len()
    }
}

fn unwatch(watchers: &mut HashMap<String, HashSet<u64>>, uuid: &str, id: u64) {
    if let Some(set) = watchers.get_mut(uuid) {
        set.remove(&id);
        if set.is_empty() {
            watchers.remove(uuid);
        }
    }
}

/// Báo cho người đang theo dõi: những uuid này vừa đổi trạng thái (vào game, đổi cape, mặc đồ). Gọi cả từ `equip_route`.
pub async fn announce(app: &AppState, uuids: Vec<String>) {
    let watched: Vec<String> = {
        let h = app.live.lock();
        uuids.into_iter().filter(|u| h.watchers.contains_key(u)).collect()
    };
    if watched.is_empty() {
        return;
    }
    for b in badges_for(app, &watched).await {
        let text = json!({"t": "users", "users": [&b]}).to_string();
        app.live.tell_watchers(&b.uuid, &text);
    }
}

fn announce_gone(app: &AppState, uuid: &str) {
    let text = json!({"t": "gone", "uuids": [uuid]}).to_string();
    app.live.tell_watchers(uuid, &text);
}

#[derive(Deserialize)]
struct In {
    t: String,
    #[serde(default)]
    uuid: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    brand: String,
    #[serde(default)]
    cape: String,
    #[serde(default)]
    uuids: Vec<String>,
}

pub async fn route(
    State(app): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    let ip = client_ip(&headers, peer);
    let (tx, rx) = mpsc::channel(QUEUE);
    let Some(id) = app.live.register(&ip, tx) else { return StatusCode::TOO_MANY_REQUESTS.into_response() };
    ws.max_message_size(MAX_MSG).max_frame_size(MAX_MSG).on_failed_upgrade(|_| ()).on_upgrade(move |socket| async move {
        session(&app, id, socket, rx).await;
        if let Some(me) = app.live.unregister(id) {
            // Kết nối cuối của người chơi đóng: quên ngay (không đợi hết TTL) + báo người đang thấy.
            app.store.lock().expect("store").users.remove(&me);
            announce_gone(&app, &me);
        }
    })
}

async fn session(app: &AppState, id: u64, mut socket: WebSocket, mut rx: mpsc::Receiver<String>) {
    let mut ping = tokio::time::interval(PING_EVERY);
    ping.tick().await;
    let mut last_in = Instant::now();
    let (mut window, mut count) = (Instant::now(), 0u32);
    // Kết nối không `hello` mà để không: vẫn tính vào giới hạn IP, đóng sau IDLE như mọi kết nối im lặng.
    loop {
        tokio::select! {
            msg = socket.recv() => {
                let Some(Ok(msg)) = msg else { return };
                last_in = Instant::now();
                let text = match msg {
                    Message::Text(t) => t,
                    Message::Close(_) => return,
                    Message::Binary(_) => return,
                    _ => continue, // Ping / Pong: tungstenite tự trả Pong.
                };
                if window.elapsed() > Duration::from_secs(60) {
                    (window, count) = (Instant::now(), 0);
                }
                count += 1;
                if count > MSG_PER_MIN {
                    let _ = socket.send(Message::Close(None)).await;
                    return;
                }
                let Ok(m) = serde_json::from_str::<In>(text.as_str()) else { continue };
                if let Some(reply) = handle(app, id, m).await
                    && socket.send(Message::Text(reply.into())).await.is_err()
                {
                    return;
                }
            }
            out = rx.recv() => {
                let Some(out) = out else { return };
                if socket.send(Message::Text(out.into())).await.is_err() {
                    return;
                }
            }
            _ = ping.tick() => {
                if last_in.elapsed() > IDLE || socket.send(Message::Ping(Default::default())).await.is_err() {
                    return;
                }
            }
        }
    }
}

fn clean_uuids(list: Vec<String>) -> Vec<String> {
    list.iter().take(MAX_LOOKUP).filter_map(|u| norm_uuid(u)).collect()
}

/// Xử lý một tin; trả lời (nếu có) gửi lại ngay cho chính kết nối này.
async fn handle(app: &AppState, id: u64, m: In) -> Option<String> {
    match m.t.as_str() {
        "hello" => {
            let uuid = norm_uuid(&m.uuid)?;
            if !valid_name(&m.name) {
                return None;
            }
            {
                let mut s = app.store.lock().expect("store");
                if s.users.len() >= MAX_USERS && !s.users.contains_key(&uuid) {
                    return None;
                }
                s.users.insert(uuid.clone(), Online { brand: valid_brand(&m.brand), cape: valid_cape(&m.cape), seen: Instant::now() });
            }
            app.live.set_me(id, &uuid);
            announce(app, vec![uuid]).await;
            None
        }
        "cape" => {
            let me = app.live.lock().conns.get(&id).and_then(|c| c.me.clone())?;
            {
                let mut s = app.store.lock().expect("store");
                let o = s.users.get_mut(&me)?;
                o.cape = valid_cape(&m.cape);
                o.seen = Instant::now();
            }
            announce(app, vec![me]).await;
            None
        }
        "add" => {
            let added = app.live.watch(id, clean_uuids(m.uuids));
            if added.is_empty() {
                return None;
            }
            let users = badges_for(app, &added).await;
            (!users.is_empty()).then(|| json!({"t": "users", "users": users}).to_string())
        }
        "remove" => {
            app.live.unwatch_all(id, &clean_uuids(m.uuids));
            None
        }
        "sync" => {
            let list = app.live.replace(id, clean_uuids(m.uuids));
            let users: Vec<Badge> = badges_for(app, &list).await;
            Some(json!({"t": "sync", "users": users}).to_string())
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gioi_han_va_don_dep() {
        let hub = Hub::default();
        let mut ids = Vec::new();
        for _ in 0..MAX_PER_IP {
            let (tx, _rx) = mpsc::channel(1);
            ids.push(hub.register("1.2.3.4", tx).expect("dưới giới hạn"));
        }
        let (tx, _rx) = mpsc::channel(1);
        assert!(hub.register("1.2.3.4", tx).is_none(), "quá 6 kết nối / IP");
        let (tx, _rx) = mpsc::channel(1);
        assert!(hub.register("5.6.7.8", tx).is_some(), "IP khác vẫn được");

        let a = ids[0];
        let u = "0123456789abcdef0123456789abcdef".to_owned();
        assert_eq!(hub.watch(a, vec![u.clone(), u.clone()]), vec![u.clone()], "trùng chỉ tính một");
        assert!(hub.lock().watchers.contains_key(&u));
        hub.set_me(a, &u);
        assert_eq!(hub.unregister(a), Some(u.clone()), "kết nối đại diện đóng → báo gone");
        assert!(!hub.lock().watchers.contains_key(&u), "dọn danh sách theo dõi");
        assert_eq!(hub.lock().per_ip.get("1.2.3.4"), Some(&(MAX_PER_IP - 1)));
    }

    #[test]
    fn hai_game_cung_tai_khoan() {
        let hub = Hub::default();
        let (tx1, _r1) = mpsc::channel(1);
        let (tx2, _r2) = mpsc::channel(1);
        let (a, b) = (hub.register("ip", tx1).unwrap(), hub.register("ip", tx2).unwrap());
        let u = "0123456789abcdef0123456789abcdef";
        hub.set_me(a, u);
        hub.set_me(b, u);
        assert_eq!(hub.unregister(a), None, "game cũ đóng nhưng game mới còn → không gone");
        assert_eq!(hub.unregister(b), Some(u.to_owned()));
    }

    #[test]
    fn thay_danh_sach_va_cat_500() {
        let hub = Hub::default();
        let (tx, _r) = mpsc::channel(1);
        let a = hub.register("ip", tx).unwrap();
        let many: Vec<String> = (0..700).map(|i| format!("{i:032x}")).collect();
        assert_eq!(hub.replace(a, many.clone()).len(), MAX_LOOKUP);
        let two = hub.replace(a, many[600..602].to_vec());
        assert_eq!(two.len(), 2);
        assert_eq!(hub.lock().watchers.len(), 2, "danh sách cũ đã gỡ");
    }

    #[test]
    fn bao_tin_dung_nguoi() {
        let hub = Hub::default();
        let (tx1, mut r1) = mpsc::channel(4);
        let (tx2, mut r2) = mpsc::channel(4);
        let (a, b) = (hub.register("ip", tx1).unwrap(), hub.register("ip", tx2).unwrap());
        let u = "0123456789abcdef0123456789abcdef".to_owned();
        hub.watch(a, vec![u.clone()]);
        let _ = b;
        hub.tell_watchers(&u, "x");
        assert_eq!(r1.try_recv().ok().as_deref(), Some("x"));
        assert!(r2.try_recv().is_err(), "b không theo dõi u");
    }
}
