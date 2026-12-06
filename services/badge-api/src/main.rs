//! Dịch vụ huy hiệu LunaClient.
//!
//! Mod trong game gửi `heartbeat` mỗi 30 giây khi đang chơi, và hỏi `lookup` với danh sách UUID
//! người chơi xung quanh để biết ai cũng dùng LunaClient (hiện biểu tượng ☾ cạnh tên).
//! Heartbeat kèm id cape LunaClient đang dùng (chỉ nhận id trong `CAPES`) để người dùng khác vẽ đúng cape.
//! Chỉ giữ trong RAM: UUID, thương hiệu, cape, lần cuối thấy (tên chỉ dùng để kiểm tra hợp lệ, không lưu). Hết 120 giây không có tín hiệu thì quên.
//! Không lưu IP; IP chỉ dùng tạm để giới hạn tần suất gọi.
//!
//! Proxy CurseForge (`/cf/v1/...`): launcher tìm/cài mod CurseForge mà không cần khoá trong bộ cài.
//! Khoá chỉ nằm trên VPS (`CURSEFORGE_API_KEY`, đọc từ /etc/luna-badge/curseforge.env), chỉ cho phép vài đường dẫn
//! đọc dữ liệu launcher cần, lưu đệm 5 phút, giới hạn riêng mỗi IP. File mod vẫn tải thẳng từ CDN của CurseForge.
//!
//! Tài khoản LunaClient (`/v1/account/...`, xem `account.rs`): đăng nhập Discord, gắn tài khoản Minecraft — nền cho
//! cosmetics + LunaClient+.
//!
//! Chạy: `LUNA_BADGE_ADDR=127.0.0.1:8095 CURSEFORGE_API_KEY=... luna-badge-api`

use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use axum::{
    Json, Router,
    extract::{ConnectInfo, DefaultBodyLimit, Path, RawQuery, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};

mod account;
mod cosmetics;
mod live;
mod server_status;
mod submissions;


const TTL: Duration = Duration::from_secs(120);
const MAX_USERS: usize = 500_000;
const MAX_LOOKUP: usize = 500;
/// Mỗi IP: tối đa 120 lần gọi / phút (một người chơi thường cần ~6).
const RATE_PER_MIN: u32 = 120;
/// Cape có trong mod (Capes.Cape). Id lạ bị bỏ qua (coi như không dùng cape).
const CAPES: &[&str] = &["moon", "aurora"];

/// Mỗi IP: tối đa 90 lần gọi CurseForge / phút (gõ tìm kiếm + cài một modpack nhỏ).
const CF_RATE_PER_MIN: u32 = 90;
const CF_API: &str = "https://api.curseforge.com/v1";
const CF_CACHE_TTL: Duration = Duration::from_secs(300);
const CF_CACHE_MAX: usize = 4000;

#[derive(Clone)]
struct Online {
    brand: String,
    cape: String,
    seen: Instant,
}

#[derive(Default)]
struct Store {
    users: HashMap<String, Online>,
    rate: HashMap<String, (Instant, u32)>,
    cf_cache: HashMap<String, (Instant, u16, Arc<Vec<u8>>)>,
    account: account::Temp,
}

type Shared = Arc<Mutex<Store>>;

#[derive(Clone)]
struct AppState {
    store: Shared,
    http: reqwest::Client,
    cf_key: Option<Arc<str>>,
    db: account::Db,
    account: Arc<account::Config>,
    review: Arc<submissions::ReviewConfig>,
    /// Kênh trực tiếp WebSocket (`live.rs`).
    live: Arc<live::Hub>,
}

impl axum::extract::FromRef<AppState> for Shared {
    fn from_ref(s: &AppState) -> Shared {
        s.store.clone()
    }
}

/// UUID dạng 32 ký tự hex thường, chấp nhận có hoặc không có gạch nối.
fn norm_uuid(s: &str) -> Option<String> {
    let u: String = s.chars().filter(|c| *c != '-').collect::<String>().to_ascii_lowercase();
    (u.len() == 32 && u.chars().all(|c| c.is_ascii_hexdigit())).then_some(u)
}

fn valid_name(s: &str) -> bool {
    (1..=16).contains(&s.len()) && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn client_ip(headers: &HeaderMap, peer: SocketAddr) -> String {
    // Đứng sau Cloudflare Tunnel: IP thật nằm ở CF-Connecting-IP.
    headers
        .get("cf-connecting-ip")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
        .unwrap_or_else(|| peer.ip().to_string())
}

fn allow(store: &mut Store, ip: String) -> bool {
    allow_n(store, ip, RATE_PER_MIN)
}

fn allow_n(store: &mut Store, key: String, limit: u32) -> bool {
    let now = Instant::now();
    let entry = store.rate.entry(key).or_insert((now, 0));
    if now.duration_since(entry.0) > Duration::from_secs(60) {
        *entry = (now, 0);
    }
    entry.1 += 1;
    entry.1 <= limit
}

/// Đường dẫn CurseForge được phép đi qua proxy (chỉ đọc, đúng những gì launcher dùng).
fn cf_path_allowed(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    let id = |s: &str| !s.is_empty() && s.len() <= 12 && s.chars().all(|c| c.is_ascii_digit());
    match parts.as_slice() {
        ["mods", "search"] => true,
        ["mods", m] => id(m),
        ["mods", m, "files"] => id(m),
        ["mods", m, "files", f] => id(m) && id(f),
        _ => false,
    }
}

async fn cf_status(State(app): State<AppState>) -> Json<serde_json::Value> {
    Json(serde_json::json!({ "configured": app.cf_key.is_some() }))
}

async fn cf_proxy(
    State(app): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(path): Path<String>,
    RawQuery(query): RawQuery,
) -> Response {
    let Some(key) = app.cf_key.clone() else {
        return (StatusCode::SERVICE_UNAVAILABLE, "curseforge-not-configured").into_response();
    };
    if !cf_path_allowed(&path) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let query = query.unwrap_or_default();
    if query.len() > 1024 {
        return StatusCode::URI_TOO_LONG.into_response();
    }
    let url = if query.is_empty() { format!("{CF_API}/{path}") } else { format!("{CF_API}/{path}?{query}") };
    {
        let mut s = app.store.lock().expect("store");
        if !allow_n(&mut s, format!("cf:{}", client_ip(&headers, peer)), CF_RATE_PER_MIN) {
            return StatusCode::TOO_MANY_REQUESTS.into_response();
        }
        if let Some((at, status, body)) = s.cf_cache.get(&url)
            && at.elapsed() < CF_CACHE_TTL
        {
            return json_response(*status, body.clone());
        }
    }
    let res = match app.http.get(&url).header("x-api-key", &*key).header("accept", "application/json").send().await {
        Ok(r) => r,
        Err(_) => return StatusCode::BAD_GATEWAY.into_response(),
    };
    let status = res.status().as_u16();
    if status == 401 || status == 403 {
        // Khoá trên VPS sai / bị thu hồi: báo như chưa cấu hình để launcher ẩn CurseForge.
        return (StatusCode::SERVICE_UNAVAILABLE, "curseforge-key-rejected").into_response();
    }
    let Ok(body) = res.bytes().await else { return StatusCode::BAD_GATEWAY.into_response() };
    let body = Arc::new(body.to_vec());
    if status == 200 || status == 404 {
        let mut s = app.store.lock().expect("store");
        if s.cf_cache.len() >= CF_CACHE_MAX {
            s.cf_cache.retain(|_, (at, _, _)| at.elapsed() < CF_CACHE_TTL);
            if s.cf_cache.len() >= CF_CACHE_MAX {
                s.cf_cache.clear();
            }
        }
        s.cf_cache.insert(url, (Instant::now(), status, body.clone()));
    }
    json_response(status, body)
}

fn json_response(status: u16, body: Arc<Vec<u8>>) -> Response {
    let code = StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_GATEWAY);
    (code, [(header::CONTENT_TYPE, "application/json")], body.as_ref().clone()).into_response()
}

#[derive(Deserialize)]
struct Heartbeat {
    uuid: String,
    name: String,
    #[serde(default)]
    brand: String,
    #[serde(default)]
    cape: String,
}

fn valid_cape(s: &str) -> String {
    if CAPES.contains(&s) { s.to_owned() } else { String::new() }
}

fn valid_brand(s: &str) -> String {
    if s == "tachyon" { "tachyon" } else { "luna" }.to_owned()
}

async fn heartbeat(
    State(app): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(hb): Json<Heartbeat>,
) -> impl IntoResponse {
    let Some(uuid) = norm_uuid(&hb.uuid) else { return StatusCode::BAD_REQUEST };
    if !valid_name(&hb.name) {
        return StatusCode::BAD_REQUEST;
    }
    let brand = valid_brand(&hb.brand);
    let cape = valid_cape(&hb.cape);
    let news = {
        let mut s = app.store.lock().expect("store");
        if !allow(&mut s, client_ip(&headers, peer)) {
            return StatusCode::TOO_MANY_REQUESTS;
        }
        if s.users.len() >= MAX_USERS && !s.users.contains_key(&uuid) {
            return StatusCode::SERVICE_UNAVAILABLE;
        }
        let now = Instant::now();
        // Mới vào (hoặc đã hết hạn) / đổi cape → báo ngay cho client đang nghe kênh trực tiếp.
        let news = s.users.get(&uuid).is_none_or(|o| now.duration_since(o.seen) >= TTL || o.cape != cape || o.brand != brand);
        s.users.insert(uuid.clone(), Online { brand, cape, seen: now });
        news
    };
    if news {
        live::announce(&app, vec![uuid]).await;
    }
    StatusCode::NO_CONTENT
}

#[derive(Deserialize)]
struct Lookup {
    uuids: Vec<String>,
}

#[derive(Serialize)]
struct Badge {
    uuid: String,
    brand: String,
    /// Mod cũ (trước khi có cape) bỏ qua trường lạ, nên thêm vào không làm hỏng bản cũ.
    #[serde(skip_serializing_if = "String::is_empty")]
    cape: String,
    /// Cosmetics đang mặc (tài khoản LunaClient, đã kiểm quyền lúc trả): ô → "id@version" (cosmetics.rs).
    #[serde(skip_serializing_if = "Option::is_none")]
    cosmetics: Option<std::collections::BTreeMap<String, String>>,
}

#[derive(Serialize)]
struct LookupResult {
    users: Vec<Badge>,
}

async fn lookup(
    State(app): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<Lookup>,
) -> Result<Json<LookupResult>, StatusCode> {
    if req.uuids.len() > MAX_LOOKUP {
        return Err(StatusCode::PAYLOAD_TOO_LARGE);
    }
    // Khoá chỉ giữ trong khối này (MutexGuard không được sống qua `.await` bên dưới).
    {
        let mut s = app.store.lock().expect("store");
        if !allow(&mut s, client_ip(&headers, peer)) {
            return Err(StatusCode::TOO_MANY_REQUESTS);
        }
    }
    let uuids: Vec<String> = req.uuids.iter().filter_map(|u| norm_uuid(u)).collect();
    Ok(Json(LookupResult { users: badges_for(&app, &uuids).await }))
}

/// Huy hiệu của những uuid (32 hex thường) đang online bằng LunaClient, kèm cosmetics đã kiểm quyền (một truy vấn SQLite
/// cho cả nhóm). Dùng chung cho `/v1/lookup` và kênh trực tiếp.
async fn badges_for(app: &AppState, uuids: &[String]) -> Vec<Badge> {
    let mut users: Vec<Badge> = {
        let s = app.store.lock().expect("store");
        let now = Instant::now();
        uuids
            .iter()
            .filter_map(|u| {
                s.users
                    .get(u)
                    .filter(|o| now.duration_since(o.seen) < TTL)
                    .map(|o| Badge { uuid: u.clone(), brand: o.brand.clone(), cape: o.cape.clone(), cosmetics: None })
            })
            .collect()
    };
    if users.is_empty() {
        return users;
    }
    let online: Vec<String> = users.iter().map(|b| b.uuid.clone()).collect();
    let db = app.db.clone();
    let mut shown = tokio::task::spawn_blocking(move || db.lock().ok().map(|c| cosmetics::shown_for(&c, &online)))
        .await
        .ok()
        .flatten()
        .unwrap_or_default();
    for b in &mut users {
        b.cosmetics = shown.remove(&b.uuid);
    }
    users
}

async fn health(State(app): State<AppState>) -> String {
    let users = app.store.lock().expect("store").users.len();
    format!("ok {users} live {}", app.live.connections())
}

fn app(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/v1/heartbeat", post(heartbeat))
        .route("/v1/lookup", post(lookup))
        .route("/v1/live", get(live::route))
        .route("/cf/status", get(cf_status))
        .route("/cf/v1/{*path}", get(cf_proxy))
        .route("/v1/account/status", get(account::status))
        .route("/v1/account/discord/callback", get(account::discord_callback))
        .route("/v1/account/link/challenge", post(account::link_challenge))
        .route("/v1/account/link", post(account::link))
        .route("/v1/account/unlink", post(account::unlink))
        .route("/v1/account/cosmetics", get(cosmetics::wardrobe_route))
        .route("/v1/account/cosmetics/equip", post(cosmetics::equip_route))
        .route("/v1/cosmetics/catalog", get(cosmetics::catalog_route))
        .route("/v1/cosmetics/file/{file}", get(cosmetics::file_route))
        .route("/v1/discord/interactions", post(submissions::interactions).layer(DefaultBodyLimit::max(256 * 1024)))
        .merge(browser_routes())
        .merge(server_status::routes())
        .layer(DefaultBodyLimit::max(32 * 1024))
        .with_state(state)
}

/// Đường mà plugin Blockbench (chạy trong trình duyệt / Electron) gọi thẳng: cần CORS. Xác thực bằng token Bearer (không
/// cookie) nên cho mọi nguồn gốc là an toàn. Không bật CORS cho proxy CurseForge và các đường khác.
fn browser_routes() -> Router<AppState> {
    Router::new()
        .route("/v1/account/login/start", post(account::login_start))
        .route("/v1/account/login/poll", post(account::login_poll))
        .route("/v1/account/me", get(account::me))
        .route("/v1/account/logout", post(account::logout))
        .route(
            "/v1/account/cosmetics/submit",
            post(submissions::submit_route).layer(DefaultBodyLimit::max(submissions::MAX_BODY)),
        )
        .route("/v1/account/cosmetics/submissions", get(submissions::mine_route))
        .layer(axum::middleware::from_fn(cors))
}

async fn cors(req: axum::extract::Request, next: axum::middleware::Next) -> Response {
    let preflight = req.method() == axum::http::Method::OPTIONS;
    let mut res = if preflight { StatusCode::NO_CONTENT.into_response() } else { next.run(req).await };
    let h = res.headers_mut();
    h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, header::HeaderValue::from_static("*"));
    if preflight {
        h.insert(header::ACCESS_CONTROL_ALLOW_METHODS, header::HeaderValue::from_static("GET, POST, OPTIONS"));
        h.insert(header::ACCESS_CONTROL_ALLOW_HEADERS, header::HeaderValue::from_static("authorization, content-type"));
        h.insert(header::ACCESS_CONTROL_MAX_AGE, header::HeaderValue::from_static("600"));
    }
    res
}

#[tokio::main]
async fn main() {
    // `luna-badge-api admin …`: quản trị cosmetics / LunaClient+ trên VPS (cosmetics.rs), không mở cổng.
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("admin") {
        std::process::exit(cosmetics::admin_main(&args[2..]));
    }
    let addr: SocketAddr = std::env::var("LUNA_BADGE_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:8095".into())
        .parse()
        .expect("LUNA_BADGE_ADDR không hợp lệ");
    let store: Shared = Arc::default();
    let cf_key = std::env::var("CURSEFORGE_API_KEY").ok().map(|k| k.trim().to_owned()).filter(|k| !k.is_empty());
    println!("CurseForge proxy: {}", if cf_key.is_some() { "có khoá" } else { "chưa có khoá (trả 503)" });
    let db_path = std::env::var("LUNA_DB").unwrap_or_else(|_| "/var/lib/luna-badge/luna.db".into());
    let db = account::open_db(std::path::Path::new(&db_path)).expect("không mở được cơ sở dữ liệu tài khoản (LUNA_DB)");
    let account_cfg = account::Config::from_env();
    let review_cfg = submissions::ReviewConfig::from_env();
    println!("Duyệt cosmetics người chơi: {}", review_cfg.describe());
    println!("Tài khoản Discord: {} (DB {db_path})", if account_cfg.configured() { "đã cấu hình" } else { "CHƯA cấu hình (đăng nhập trả 503)" });
    let state = AppState {
        store: store.clone(),
        http: reqwest::Client::builder()
            .user_agent("LunaClient-proxy/1.0 (luna.asgmc.net)")
            .timeout(Duration::from_secs(15))
            .build()
            .expect("http client"),
        cf_key: cf_key.map(Arc::from),
        db: Arc::new(Mutex::new(db)),
        account: Arc::new(account_cfg),
        review: Arc::new(review_cfg),
        live: Arc::default(),
    };

    // Dọn người chơi đã offline và bộ đếm tần suất cũ.
    let cleaner = store.clone();
    let hub = state.live.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(60));
        loop {
            tick.tick().await;
            let now = Instant::now();
            let live = hub.online_uuids();
            let mut s = cleaner.lock().expect("store");
            // Còn kết nối trực tiếp = còn online (không cần heartbeat HTTP).
            for u in &live {
                if let Some(o) = s.users.get_mut(u) {
                    o.seen = now;
                }
            }
            s.users.retain(|_, o| now.duration_since(o.seen) < TTL);
            s.rate.retain(|_, (t, _)| now.duration_since(*t) < Duration::from_secs(120));
            s.cf_cache.retain(|_, (t, _, _)| now.duration_since(*t) < CF_CACHE_TTL);
            s.account.sweep();
        }
    });

    let listener = tokio::net::TcpListener::bind(addr).await.expect("không mở được cổng");
    println!("luna-badge-api nghe tại {addr}");
    axum::serve(listener, app(state).into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .expect("server lỗi");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid_and_name_rules() {
        assert_eq!(norm_uuid("B50AD385-829D-3141-A216-7E7D7539BA7F").as_deref(), Some("b50ad385829d3141a2167e7d7539ba7f"));
        assert!(norm_uuid("not-a-uuid").is_none());
        assert!(valid_name("Tachyon_VN"));
        assert!(!valid_name("có dấu"));
    }

    #[test]
    fn only_known_capes() {
        assert_eq!(valid_cape("moon"), "moon");
        assert_eq!(valid_cape("aurora"), "aurora");
        assert_eq!(valid_cape(""), "");
        assert_eq!(valid_cape("../../etc"), "");
        let json = serde_json::to_string(&Badge { uuid: "a".into(), brand: "luna".into(), cape: String::new(), cosmetics: None }).unwrap();
        assert!(!json.contains("cape"));
    }

    #[test]
    fn cf_only_known_paths() {
        assert!(cf_path_allowed("mods/search"));
        assert!(cf_path_allowed("mods/394468"));
        assert!(cf_path_allowed("mods/394468/files"));
        assert!(cf_path_allowed("mods/394468/files/5000000"));
        assert!(!cf_path_allowed("mods/abc"));
        assert!(!cf_path_allowed("mods/1/files/2/download-url/x"));
        assert!(!cf_path_allowed("games"));
        assert!(!cf_path_allowed("../mods/search"));
        assert!(!cf_path_allowed("fingerprints"));
    }

    #[test]
    fn rate_limit_resets() {
        let mut s = Store::default();
        for _ in 0..RATE_PER_MIN {
            assert!(allow(&mut s, "1.2.3.4".into()));
        }
        assert!(!allow(&mut s, "1.2.3.4".into()));
        assert!(allow(&mut s, "5.6.7.8".into()));
    }
}
