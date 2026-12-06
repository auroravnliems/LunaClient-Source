//! Số người đang chơi Luna Network cho web luna.asgmc.net (`GET /v1/server/status`).
//!
//! Web tĩnh không tự ping server Minecraft được → dịch vụ này làm thay: Server List Ping (handshake trạng thái +
//! yêu cầu status) tới `LUNA_SERVER_ADDR` (mặc định `lunanw.online:23313` — đích của SRV `_minecraft._tcp.lunanw.online`,
//! tra 29/11/2026), giữ đệm 60 giây để nhiều người xem cùng lúc không dồn ping vào server. Ping lỗi / quá 3 giây → 503
//! (web ẩn con số, không hiện 0).

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Status {
    pub online: u32,
    pub max: u32,
}

/// VarInt kiểu Minecraft: 7 bit mỗi byte, bit cao = còn byte sau; số âm dùng đủ 5 byte (bù hai 32 bit).
pub fn write_varint(buf: &mut Vec<u8>, v: i32) {
    let mut u = v as u32;
    loop {
        if u & !0x7F == 0 {
            buf.push(u as u8);
            return;
        }
        buf.push((u as u8 & 0x7F) | 0x80);
        u >>= 7;
    }
}

/// Đọc một VarInt ở đầu `bytes` → (giá trị, số byte đã đọc). Thiếu byte / dài quá 5 byte → None.
pub fn read_varint(bytes: &[u8]) -> Option<(i32, usize)> {
    let mut v: u32 = 0;
    for (i, &b) in bytes.iter().enumerate().take(5) {
        v |= u32::from(b & 0x7F) << (7 * i);
        if b & 0x80 == 0 {
            return Some((v as i32, i + 1));
        }
    }
    None
}

/// Lấy `players.online` / `players.max` từ JSON trạng thái của server. Thiếu hoặc âm → None.
pub fn parse_status(json: &str) -> Option<Status> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let p = v.get("players")?;
    let online = u32::try_from(p.get("online")?.as_i64()?).ok()?;
    let max = u32::try_from(p.get("max")?.as_i64()?).ok()?;
    Some(Status { online, max })
}

/// Server List Ping: handshake (id 0, protocol -1, next state 1) + status request (id 0) → gói JSON.
async fn ping(addr: &str) -> std::io::Result<Status> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let bad = |m: &str| std::io::Error::new(std::io::ErrorKind::InvalidData, m.to_string());
    let (host, port) = addr.rsplit_once(':').ok_or_else(|| bad("địa chỉ thiếu cổng"))?;
    let port: u16 = port.parse().map_err(|_| bad("cổng sai"))?;
    let mut stream = tokio::net::TcpStream::connect((host, port)).await?;

    let mut body = Vec::new();
    write_varint(&mut body, 0x00);
    write_varint(&mut body, -1);
    write_varint(&mut body, host.len() as i32);
    body.extend_from_slice(host.as_bytes());
    body.extend_from_slice(&port.to_be_bytes());
    write_varint(&mut body, 1);
    let mut packet = Vec::new();
    write_varint(&mut packet, body.len() as i32);
    packet.extend_from_slice(&body);
    packet.extend_from_slice(&[0x01, 0x00]); // status request: độ dài 1, id 0
    stream.write_all(&packet).await?;

    // Đọc tới khi đủ một gói: [độ dài][id 0][độ dài chuỗi][JSON]. Giới hạn 64 KiB.
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        if let Some((len, n)) = read_varint(&buf) {
            let len = usize::try_from(len).map_err(|_| bad("độ dài âm"))?;
            if len > 65_536 {
                return Err(bad("gói quá lớn"));
            }
            if buf.len() >= n + len {
                let pkt = &buf[n..n + len];
                let (id, k) = read_varint(pkt).ok_or_else(|| bad("thiếu id"))?;
                if id != 0 {
                    return Err(bad("id gói lạ"));
                }
                let (slen, m) = read_varint(&pkt[k..]).ok_or_else(|| bad("thiếu độ dài chuỗi"))?;
                let slen = usize::try_from(slen).map_err(|_| bad("độ dài chuỗi âm"))?;
                let json = pkt.get(k + m..k + m + slen).ok_or_else(|| bad("chuỗi cụt"))?;
                let json = std::str::from_utf8(json).map_err(|_| bad("không phải UTF-8"))?;
                return parse_status(json).ok_or_else(|| bad("JSON thiếu players"));
            }
        }
        let n = stream.read(&mut chunk).await?;
        if n == 0 {
            return Err(bad("server đóng kết nối"));
        }
        buf.extend_from_slice(&chunk[..n]);
        if buf.len() > 70_000 {
            return Err(bad("gói quá lớn"));
        }
    }
}

/// Đệm theo địa chỉ: lúc lấy + kết quả (None = ping lỗi). Thành công giữ 60 s, lỗi giữ 20 s — server tắt thì yêu cầu
/// dồn tới vẫn không mở kết nối mới liên tục (endpoint công khai, không để bị dùng làm công cụ dội kết nối vào proxy).
static CACHE: LazyLock<Mutex<HashMap<String, (Instant, Option<Status>)>>> = LazyLock::new(Default::default);
/// Chỉ một lần ping chạy cùng lúc; yêu cầu tới sau chờ rồi đọc đệm.
static PING_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
/// Số lần đã ping từng địa chỉ (để test kiểm đệm / gộp yêu cầu).
static PINGS: LazyLock<Mutex<HashMap<String, u32>>> = LazyLock::new(Default::default);
const TTL_OK: Duration = Duration::from_secs(60);
const TTL_FAIL: Duration = Duration::from_secs(20);
const TIMEOUT: Duration = Duration::from_secs(3);

pub fn ping_count(addr: &str) -> u32 {
    PINGS.lock().map(|m| m.get(addr).copied().unwrap_or(0)).unwrap_or(0)
}

fn cached(addr: &str) -> Option<Option<Status>> {
    let map = CACHE.lock().ok()?;
    let (at, st) = map.get(addr)?;
    let ttl = if st.is_some() { TTL_OK } else { TTL_FAIL };
    (at.elapsed() < ttl).then_some(*st)
}

fn respond(st: Option<Status>) -> Response {
    match st {
        Some(st) => (
            StatusCode::OK,
            [(header::CACHE_CONTROL, "public, max-age=30"), (header::CONTENT_TYPE, "application/json")],
            serde_json::to_string(&st).unwrap_or_default(),
        )
            .into_response(),
        None => (StatusCode::SERVICE_UNAVAILABLE, [(header::CACHE_CONTROL, "public, max-age=15")], "unavailable").into_response(),
    }
}

/// Trạng thái server ở `addr`: đọc đệm, không có thì ping (một lần ping mỗi lúc); lỗi / quá 3 s → 503.
pub async fn status_for(addr: &str) -> Response {
    if let Some(st) = cached(addr) {
        return respond(st);
    }
    let _guard = PING_LOCK.lock().await;
    if let Some(st) = cached(addr) {
        return respond(st);
    }
    if let Ok(mut m) = PINGS.lock() {
        *m.entry(addr.to_string()).or_default() += 1;
    }
    let st = match tokio::time::timeout(TIMEOUT, ping(addr)).await {
        Ok(Ok(st)) => Some(st),
        Ok(Err(e)) => {
            eprintln!("[server-status] Không ping được {addr}: {e}");
            None
        }
        Err(_) => {
            eprintln!("[server-status] Ping {addr} quá {}s", TIMEOUT.as_secs());
            None
        }
    };
    if let Ok(mut map) = CACHE.lock() {
        map.insert(addr.to_string(), (Instant::now(), st));
    }
    respond(st)
}

pub async fn route() -> Response {
    let addr = std::env::var("LUNA_SERVER_ADDR").unwrap_or_else(|_| "lunanw.online:23313".into());
    status_for(&addr).await
}

/// Route công khai, chỉ đọc: web luna.asgmc.net gọi từ trình duyệt nên cần CORS (dữ liệu công khai, không cookie → "*").
pub fn routes<S: Clone + Send + Sync + 'static>() -> Router<S> {
    Router::new()
        .route("/v1/server/status", get(route))
        .layer(axum::middleware::from_fn(cors))
}

async fn cors(req: axum::extract::Request, next: axum::middleware::Next) -> Response {
    let mut res = next.run(req).await;
    res.headers_mut().insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, header::HeaderValue::from_static("*"));
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varint_roundtrip() {
        for v in [0, 1, 127, 128, 255, 25565, 2_147_483_647, -1] {
            let mut buf = Vec::new();
            write_varint(&mut buf, v);
            assert_eq!(read_varint(&buf), Some((v, buf.len())), "giá trị {v}");
        }
        let mut buf = Vec::new();
        write_varint(&mut buf, 300);
        assert_eq!(buf, vec![0xAC, 0x02]);
    }

    #[test]
    fn read_varint_incomplete_is_none() {
        assert_eq!(read_varint(&[0x80]), None);
        assert_eq!(read_varint(&[]), None);
    }

    #[test]
    fn parse_status_reads_players() {
        let j = r#"{"version":{"name":"1.21","protocol":774},"players":{"max":2027,"online":21},"description":"Luna"}"#;
        assert_eq!(parse_status(j), Some(Status { online: 21, max: 2027 }));
    }

    #[test]
    fn parse_status_rejects_missing_players() {
        assert_eq!(parse_status(r#"{"version":{}}"#), None);
        assert_eq!(parse_status("không phải json"), None);
        assert_eq!(parse_status(r#"{"players":{"max":10,"online":-3}}"#), None);
    }

    #[tokio::test]
    async fn status_unavailable_returns_503() {
        // Cổng 1 trên máy này không có gì nghe → kết nối bị từ chối ngay.
        let res = status_for("127.0.0.1:1").await;
        assert_eq!(res.status(), StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn failure_is_cached() {
        let addr = "127.0.0.1:1";
        assert_eq!(status_for(addr).await.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(status_for(addr).await.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(ping_count(addr), 1, "lần lỗi phải được đệm, không ping lại ngay");
    }

    #[tokio::test]
    async fn concurrent_requests_ping_once() {
        let addr = "127.0.0.1:2";
        let all = futures_join(addr, 8).await;
        assert!(all.iter().all(|c| *c == StatusCode::SERVICE_UNAVAILABLE));
        assert_eq!(ping_count(addr), 1, "nhiều yêu cầu cùng lúc chỉ được ping một lần");
    }

    async fn futures_join(addr: &'static str, n: usize) -> Vec<StatusCode> {
        let handles: Vec<_> = (0..n).map(|_| tokio::spawn(async move { status_for(addr).await.status() })).collect();
        let mut out = Vec::new();
        for h in handles {
            out.push(h.await.expect("task"));
        }
        out
    }

    #[tokio::test]
    async fn route_has_cors_header() {
        // Web luna.asgmc.net gọi từ trình duyệt (khác nguồn gốc) → phải có Access-Control-Allow-Origin.
        unsafe { std::env::set_var("LUNA_SERVER_ADDR", "127.0.0.1:3") };
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let port = listener.local_addr().expect("addr").port();
        tokio::spawn(async move { axum::serve(listener, routes::<()>()).await.ok() });
        let res = reqwest::get(format!("http://127.0.0.1:{port}/v1/server/status")).await.expect("get");
        assert_eq!(res.status(), reqwest::StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(
            res.headers().get("access-control-allow-origin").and_then(|v| v.to_str().ok()),
            Some("*")
        );
    }
}
