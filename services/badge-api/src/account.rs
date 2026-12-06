//! Tài khoản LunaClient (tuỳ chọn — người dùng chốt 28/11/2026): đăng nhập bằng Discord, gắn nhiều tài khoản Minecraft.
//! Là nền cho cosmetics tải từ máy chủ và gói LunaClient+ (quyền sở hữu do máy chủ quyết, không tin client).
//!
//! Đăng nhập (giống luồng mã thiết bị, không cần cổng localhost trên máy người chơi):
//! 1. Launcher tạo `verifier` ngẫu nhiên, gửi `POST /v1/account/login/start {verifierHash}` (sha256 hex) → `{id, url}`.
//! 2. Launcher mở `url` (trang đồng ý của Discord, `state = id`). Discord chuyển về `/v1/account/discord/callback`;
//!    dịch vụ đổi `code` lấy thông tin người dùng, tạo phiên, giữ kết quả trong bộ nhớ ≤10 phút.
//! 3. Launcher hỏi `POST /v1/account/login/poll {id, verifier}` tới khi nhận `{token, account}` (chỉ một lần).
//!    Ai thấy được `id` (nằm trên URL) mà không có `verifier` cũng không lấy được token.
//!
//! Gắn tài khoản Minecraft: `POST /v1/account/link/challenge {uuid}` → `serverId`; launcher gọi `session/minecraft/join`
//! của Mojang bằng token Microsoft của nó; `POST /v1/account/link {name, serverId}` → dịch vụ hỏi Mojang `hasJoined`.
//! Một UUID chỉ thuộc một tài khoản; xác minh lại ở tài khoản khác thì UUID chuyển sang đó (người có token mới là chủ).
//!
//! Lưu trữ: SQLite (`LUNA_DB`, mặc định `/var/lib/luna-badge/luna.db`). Token phiên chỉ lưu sha256; phiên bỏ không 90 ngày thì hết hạn.
//! Cấu hình: `DISCORD_CLIENT_ID`, `DISCORD_CLIENT_SECRET` (EnvironmentFile /etc/luna-badge/discord.env), `LUNA_PUBLIC_URL`.

use std::{
    collections::HashMap,
    net::SocketAddr,
    path::Path as FsPath,
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use axum::{
    Json,
    extract::{ConnectInfo, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{Html, IntoResponse, Response},
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{AppState, allow_n, client_ip, norm_uuid, valid_name};

const DISCORD_AUTHORIZE: &str = "https://discord.com/oauth2/authorize";
const DISCORD_TOKEN: &str = "https://discord.com/api/oauth2/token";
const DISCORD_ME: &str = "https://discord.com/api/users/@me";
const HAS_JOINED: &str = "https://sessionserver.mojang.com/session/minecraft/hasJoined";

const LOGIN_TTL: Duration = Duration::from_secs(600);
const LOGIN_MAX: usize = 10_000;
const CHALLENGE_TTL: Duration = Duration::from_secs(120);
const CHALLENGE_MAX: usize = 10_000;
/// Phiên không dùng quá 90 ngày thì hết hạn.
const SESSION_IDLE_SECS: i64 = 90 * 24 * 3600;
/// Mỗi IP: số lần gọi các đường tài khoản mỗi phút (đăng nhập hỏi lại 2 giây/lần ≈ 30/phút).
pub const ACCOUNT_RATE_PER_MIN: u32 = 90;
/// Một tài khoản gắn tối đa ngần này tài khoản Minecraft.
const MAX_LINKS: i64 = 10;

// ------------------------------------------------------------------------------------------- Cấu hình

pub struct Config {
    discord_id: String,
    discord_secret: String,
    public_url: String,
}

impl Config {
    pub fn from_env() -> Self {
        let get = |k: &str| std::env::var(k).ok().map(|v| v.trim().to_owned()).unwrap_or_default();
        let public_url = get("LUNA_PUBLIC_URL");
        Self {
            discord_id: get("DISCORD_CLIENT_ID"),
            discord_secret: get("DISCORD_CLIENT_SECRET"),
            public_url: if public_url.is_empty() { "https://luna-badge.asgmc.net".into() } else { public_url },
        }
    }

    pub fn configured(&self) -> bool {
        !self.discord_id.is_empty() && !self.discord_secret.is_empty()
    }

    fn redirect_uri(&self) -> String {
        format!("{}/v1/account/discord/callback", self.public_url.trim_end_matches('/'))
    }
}

// ------------------------------------------------------------------------------------- Trạng thái tạm

struct Pending {
    verifier_hash: String,
    created: Instant,
    /// Some(Ok(token, account_id)) khi Discord đã đồng ý; Some(Err(lý do)) khi từ chối / lỗi.
    result: Option<Result<(String, i64), String>>,
}

#[derive(Default)]
pub struct Temp {
    logins: HashMap<String, Pending>,
    /// serverId → (account_id, uuid, lúc tạo)
    challenges: HashMap<String, (i64, String, Instant)>,
}

impl Temp {
    pub fn sweep(&mut self) {
        self.logins.retain(|_, p| p.created.elapsed() < LOGIN_TTL);
        self.challenges.retain(|_, (_, _, at)| at.elapsed() < CHALLENGE_TTL);
    }
}

// ------------------------------------------------------------------------------------------ Cơ sở dữ liệu

pub type Db = Arc<Mutex<Connection>>;

pub fn open_db(path: &FsPath) -> rusqlite::Result<Connection> {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let c = Connection::open(path)?;
    init_schema(&c)?;
    crate::cosmetics::init_schema(&c)?;
    crate::submissions::init_schema(&c)?;
    Ok(c)
}

pub fn init_schema(c: &Connection) -> rusqlite::Result<()> {
    c.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA foreign_keys = ON;
         PRAGMA busy_timeout = 5000;
         CREATE TABLE IF NOT EXISTS accounts (
             id          INTEGER PRIMARY KEY,
             discord_id  TEXT NOT NULL UNIQUE,
             name        TEXT NOT NULL,
             avatar      TEXT,
             created_at  INTEGER NOT NULL,
             plus_until  INTEGER            -- LunaClient+ (unix giây), NULL = không có
         );
         CREATE TABLE IF NOT EXISTS links (
             uuid        TEXT PRIMARY KEY,  -- UUID Minecraft 32 hex thường
             account_id  INTEGER NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
             name        TEXT NOT NULL,
             linked_at   INTEGER NOT NULL
         );
         CREATE INDEX IF NOT EXISTS links_account ON links(account_id);
         CREATE TABLE IF NOT EXISTS sessions (
             token_hash  TEXT PRIMARY KEY,
             account_id  INTEGER NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
             created_at  INTEGER NOT NULL,
             last_used   INTEGER NOT NULL
         );",
    )
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn sha256_hex(s: &str) -> String {
    hex(&Sha256::digest(s.as_bytes()))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn random_hex(bytes: usize) -> Option<String> {
    let mut b = vec![0u8; bytes];
    getrandom::getrandom(&mut b).ok()?;
    Some(hex(&b))
}

fn is_hex(s: &str, len: usize) -> bool {
    s.len() == len && s.chars().all(|c| c.is_ascii_hexdigit())
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LinkView {
    pub uuid: String,
    pub name: String,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AccountView {
    pub id: i64,
    pub discord_id: String,
    pub name: String,
    pub avatar_url: Option<String>,
    /// Đang có LunaClient+ (plus_until còn hạn).
    pub plus: bool,
    pub plus_until: Option<i64>,
    pub links: Vec<LinkView>,
}

pub fn upsert_account(c: &Connection, discord_id: &str, name: &str, avatar: Option<&str>) -> rusqlite::Result<i64> {
    c.execute(
        "INSERT INTO accounts (discord_id, name, avatar, created_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(discord_id) DO UPDATE SET name = excluded.name, avatar = excluded.avatar",
        params![discord_id, name, avatar, now()],
    )?;
    c.query_row("SELECT id FROM accounts WHERE discord_id = ?1", [discord_id], |r| r.get(0))
}

/// Tạo phiên mới, trả token gốc (chỉ token gốc rời khỏi máy chủ, DB giữ sha256).
pub fn create_session(c: &Connection, account_id: i64) -> Option<String> {
    let token = random_hex(32)?;
    let t = now();
    c.execute(
        "INSERT INTO sessions (token_hash, account_id, created_at, last_used) VALUES (?1, ?2, ?3, ?3)",
        params![sha256_hex(&token), account_id, t],
    )
    .ok()?;
    Some(token)
}

/// Token → id tài khoản (cập nhật last_used; phiên quá hạn bị xoá).
pub fn session_account(c: &Connection, token: &str) -> Option<i64> {
    if !is_hex(token, 64) {
        return None;
    }
    let h = sha256_hex(token);
    let row: Option<(i64, i64)> = c
        .query_row("SELECT account_id, last_used FROM sessions WHERE token_hash = ?1", [&h], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()
        .ok()?;
    let (id, last) = row?;
    let t = now();
    if t - last > SESSION_IDLE_SECS {
        let _ = c.execute("DELETE FROM sessions WHERE token_hash = ?1", [&h]);
        return None;
    }
    // Ghi last_used tối đa mỗi giờ một lần (đỡ ghi đĩa mỗi lần mở launcher).
    if t - last > 3600 {
        let _ = c.execute("UPDATE sessions SET last_used = ?1 WHERE token_hash = ?2", params![t, h]);
    }
    Some(id)
}

pub fn account_view(c: &Connection, id: i64) -> Option<AccountView> {
    let (discord_id, name, avatar, plus_until): (String, String, Option<String>, Option<i64>) = c
        .query_row("SELECT discord_id, name, avatar, plus_until FROM accounts WHERE id = ?1", [id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .optional()
        .ok()??;
    let mut st = c.prepare("SELECT uuid, name FROM links WHERE account_id = ?1 ORDER BY linked_at").ok()?;
    let links = st
        .query_map([id], |r| Ok(LinkView { uuid: r.get(0)?, name: r.get(1)? }))
        .ok()?
        .filter_map(Result::ok)
        .collect();
    let avatar_url = avatar
        .filter(|a| a.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        .map(|a| format!("https://cdn.discordapp.com/avatars/{discord_id}/{a}.png?size=128"));
    Some(AccountView {
        id,
        plus: plus_until.is_some_and(|u| u > now()),
        plus_until,
        discord_id,
        name,
        avatar_url,
        links,
    })
}

/// Gắn UUID vào tài khoản (chuyển từ tài khoản khác nếu có). Err = đã đủ số tài khoản gắn.
pub fn link_uuid(c: &Connection, account_id: i64, uuid: &str, name: &str) -> Result<(), &'static str> {
    let already: Option<i64> =
        c.query_row("SELECT account_id FROM links WHERE uuid = ?1", [uuid], |r| r.get(0)).optional().map_err(|_| "db")?;
    if already != Some(account_id) {
        let n: i64 =
            c.query_row("SELECT COUNT(*) FROM links WHERE account_id = ?1", [account_id], |r| r.get(0)).map_err(|_| "db")?;
        if n >= MAX_LINKS {
            return Err("too-many-links");
        }
    }
    c.execute(
        "INSERT INTO links (uuid, account_id, name, linked_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(uuid) DO UPDATE SET account_id = excluded.account_id, name = excluded.name, linked_at = excluded.linked_at",
        params![uuid, account_id, name, now()],
    )
    .map_err(|_| "db")?;
    Ok(())
}

/// Tài khoản LunaClient đang sở hữu UUID Minecraft này (cosmetics tra theo đây).
pub fn account_of_uuid(c: &Connection, uuid: &str) -> Option<i64> {
    c.query_row("SELECT account_id FROM links WHERE uuid = ?1", [uuid], |r| r.get(0)).optional().ok()?
}

// --------------------------------------------------------------------------------------------- HTTP

fn bearer(headers: &HeaderMap) -> Option<String> {
    let v = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    v.strip_prefix("Bearer ").map(|t| t.trim().to_owned())
}

/// Chạy việc SQLite trên luồng chặn (không giữ luồng async).
pub(crate) async fn with_db<T: Send + 'static>(db: &Db, f: impl FnOnce(&Connection) -> T + Send + 'static) -> Option<T> {
    let db = db.clone();
    tokio::task::spawn_blocking(move || {
        let c = db.lock().ok()?;
        Some(f(&c))
    })
    .await
    .ok()
    .flatten()
}

fn limited(app: &AppState, headers: &HeaderMap, peer: SocketAddr) -> bool {
    let mut s = app.store.lock().expect("store");
    !allow_n(&mut s, format!("acct:{}", client_ip(headers, peer)), ACCOUNT_RATE_PER_MIN)
}

/// Xác thực phiên từ header Authorization.
pub(crate) async fn authed(app: &AppState, headers: &HeaderMap) -> Option<i64> {
    let token = bearer(headers)?;
    with_db(&app.db, move |c| session_account(c, &token)).await.flatten()
}

pub async fn status(State(app): State<AppState>) -> Json<serde_json::Value> {
    Json(serde_json::json!({ "discord": app.account.configured() }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartReq {
    verifier_hash: String,
}

pub async fn login_start(
    State(app): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<StartReq>,
) -> Response {
    if limited(&app, &headers, peer) {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    }
    if !app.account.configured() {
        return (StatusCode::SERVICE_UNAVAILABLE, "discord-not-configured").into_response();
    }
    if !is_hex(&req.verifier_hash, 64) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let Some(id) = random_hex(16) else { return StatusCode::INTERNAL_SERVER_ERROR.into_response() };
    {
        let mut s = app.store.lock().expect("store");
        s.account.sweep();
        if s.account.logins.len() >= LOGIN_MAX {
            return StatusCode::SERVICE_UNAVAILABLE.into_response();
        }
        s.account.logins.insert(
            id.clone(),
            Pending { verifier_hash: req.verifier_hash.to_ascii_lowercase(), created: Instant::now(), result: None },
        );
    }
    let url = reqwest::Url::parse_with_params(
        DISCORD_AUTHORIZE,
        &[
            ("client_id", app.account.discord_id.as_str()),
            ("response_type", "code"),
            ("scope", "identify"),
            ("redirect_uri", app.account.redirect_uri().as_str()),
            ("state", id.as_str()),
            ("prompt", "none"),
        ],
    )
    .map(|u| u.to_string())
    .unwrap_or_default();
    Json(serde_json::json!({ "id": id, "url": url })).into_response()
}

#[derive(Deserialize)]
pub struct CallbackQuery {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

#[derive(Deserialize)]
struct DiscordToken {
    access_token: String,
}

#[derive(Deserialize)]
struct DiscordUser {
    id: String,
    username: String,
    global_name: Option<String>,
    avatar: Option<String>,
}

fn page(ok: bool, title: &str, body: &str) -> Response {
    let color = if ok { "#55EDFF" } else { "#FF6B8A" };
    let html = format!(
        "<!doctype html><html lang=\"vi\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\">\
         <title>LunaClient</title><style>body{{margin:0;min-height:100vh;display:grid;place-items:center;background:#090713;\
         color:#f4eefe;font:16px/1.6 system-ui,sans-serif}}main{{max-width:440px;padding:32px;border:1px solid #2b2140;\
         background:#171125;text-align:center}}h1{{color:{color};font-size:22px;margin:0 0 8px}}p{{margin:0;color:#b9add0}}</style>\
         </head><body><main><h1>{title}</h1><p>{body}</p></main></body></html>"
    );
    (if ok { StatusCode::OK } else { StatusCode::BAD_REQUEST }, Html(html)).into_response()
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn finish(app: &AppState, state: &str, result: Result<(String, i64), String>) {
    let mut s = app.store.lock().expect("store");
    if let Some(p) = s.account.logins.get_mut(state) {
        p.result = Some(result);
    }
}

pub async fn discord_callback(State(app): State<AppState>, Query(q): Query<CallbackQuery>) -> Response {
    let Some(state) = q.state.filter(|s| is_hex(s, 32)) else {
        return page(false, "Liên kết không hợp lệ", "Hãy bấm lại nút đăng nhập trong launcher.");
    };
    let known = app.store.lock().expect("store").account.logins.get(&state).is_some_and(|p| p.result.is_none());
    if !known {
        return page(false, "Phiên đăng nhập đã hết hạn", "Hãy bấm lại nút đăng nhập trong launcher.");
    }
    let Some(code) = q.code.filter(|c| !c.is_empty() && c.len() < 200) else {
        let reason = if q.error.as_deref() == Some("access_denied") { "denied" } else { "discord-error" };
        finish(&app, &state, Err(reason.into()));
        return page(false, "Chưa đăng nhập", "Bạn đã huỷ trên Discord. Có thể đóng trang này.");
    };

    let token = app
        .http
        .post(DISCORD_TOKEN)
        .form(&[
            ("client_id", app.account.discord_id.as_str()),
            ("client_secret", app.account.discord_secret.as_str()),
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("redirect_uri", app.account.redirect_uri().as_str()),
        ])
        .send()
        .await;
    let token = match token {
        Ok(r) if r.status().is_success() => r.json::<DiscordToken>().await.ok(),
        _ => None,
    };
    let Some(token) = token else {
        finish(&app, &state, Err("discord-error".into()));
        return page(false, "Discord không phản hồi", "Thử đăng nhập lại sau ít phút.");
    };
    let user = match app.http.get(DISCORD_ME).bearer_auth(&token.access_token).send().await {
        Ok(r) if r.status().is_success() => r.json::<DiscordUser>().await.ok(),
        _ => None,
    };
    let Some(user) = user.filter(|u| !u.id.is_empty() && u.id.len() <= 25 && u.id.chars().all(|c| c.is_ascii_digit())) else {
        finish(&app, &state, Err("discord-error".into()));
        return page(false, "Không đọc được tài khoản Discord", "Thử đăng nhập lại sau ít phút.");
    };
    let name: String = user.global_name.filter(|n| !n.trim().is_empty()).unwrap_or(user.username).chars().take(64).collect();
    let shown = html_escape(&name);
    let (discord_id, avatar) = (user.id, user.avatar);
    let created = with_db(&app.db, move |c| {
        let id = upsert_account(c, &discord_id, &name, avatar.as_deref()).ok()?;
        Some((create_session(c, id)?, id))
    })
    .await
    .flatten();
    match created {
        Some(ok) => {
            finish(&app, &state, Ok(ok));
            page(true, "Đăng nhập thành công", &format!("Xin chào {shown}! Quay lại launcher LunaClient, có thể đóng trang này."))
        }
        None => {
            finish(&app, &state, Err("server-error".into()));
            page(false, "Máy chủ đang lỗi", "Thử đăng nhập lại sau ít phút.")
        }
    }
}

#[derive(Deserialize)]
pub struct PollReq {
    id: String,
    verifier: String,
}

pub async fn login_poll(
    State(app): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<PollReq>,
) -> Response {
    if limited(&app, &headers, peer) {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    }
    if !is_hex(&req.id, 32) || req.verifier.len() < 32 || req.verifier.len() > 128 {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let result = {
        let mut s = app.store.lock().expect("store");
        let Some(p) = s.account.logins.get(&req.id) else { return StatusCode::GONE.into_response() };
        if p.verifier_hash != sha256_hex(&req.verifier) {
            return StatusCode::FORBIDDEN.into_response();
        }
        if p.result.is_none() {
            return StatusCode::ACCEPTED.into_response();
        }
        // Lấy ra đúng một lần.
        s.account.logins.remove(&req.id).and_then(|p| p.result)
    };
    match result {
        Some(Ok((token, id))) => match with_db(&app.db, move |c| account_view(c, id)).await.flatten() {
            Some(account) => Json(serde_json::json!({ "token": token, "account": account })).into_response(),
            None => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        },
        Some(Err(reason)) => (StatusCode::UNAUTHORIZED, reason).into_response(),
        None => StatusCode::GONE.into_response(),
    }
}

pub async fn me(State(app): State<AppState>, headers: HeaderMap) -> Response {
    let Some(id) = authed(&app, &headers).await else { return StatusCode::UNAUTHORIZED.into_response() };
    match with_db(&app.db, move |c| account_view(c, id)).await.flatten() {
        Some(a) => Json(a).into_response(),
        None => StatusCode::UNAUTHORIZED.into_response(),
    }
}

pub async fn logout(State(app): State<AppState>, headers: HeaderMap) -> Response {
    let Some(token) = bearer(&headers) else { return StatusCode::NO_CONTENT.into_response() };
    if is_hex(&token, 64) {
        let h = sha256_hex(&token);
        with_db(&app.db, move |c| c.execute("DELETE FROM sessions WHERE token_hash = ?1", [h]).ok()).await;
    }
    StatusCode::NO_CONTENT.into_response()
}

#[derive(Deserialize)]
pub struct ChallengeReq {
    uuid: String,
}

pub async fn link_challenge(
    State(app): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<ChallengeReq>,
) -> Response {
    if limited(&app, &headers, peer) {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    }
    let Some(id) = authed(&app, &headers).await else { return StatusCode::UNAUTHORIZED.into_response() };
    let Some(uuid) = norm_uuid(&req.uuid) else { return StatusCode::BAD_REQUEST.into_response() };
    // serverId của Mojang: 40 ký tự hex (như challenge Arcana cũ).
    let Some(server_id) = random_hex(20) else { return StatusCode::INTERNAL_SERVER_ERROR.into_response() };
    let mut s = app.store.lock().expect("store");
    s.account.sweep();
    if s.account.challenges.len() >= CHALLENGE_MAX {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    s.account.challenges.insert(server_id.clone(), (id, uuid, Instant::now()));
    Json(serde_json::json!({ "serverId": server_id })).into_response()
}

#[derive(Deserialize)]
pub struct LinkReq {
    name: String,
    #[serde(rename = "serverId")]
    server_id: String,
}

#[derive(Deserialize)]
struct HasJoined {
    id: String,
}

pub async fn link(
    State(app): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<LinkReq>,
) -> Response {
    if limited(&app, &headers, peer) {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    }
    let Some(account) = authed(&app, &headers).await else { return StatusCode::UNAUTHORIZED.into_response() };
    if !valid_name(&req.name) || !is_hex(&req.server_id, 40) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let expected = {
        let mut s = app.store.lock().expect("store");
        match s.account.challenges.remove(&req.server_id) {
            Some((acc, uuid, at)) if acc == account && at.elapsed() < CHALLENGE_TTL => uuid,
            _ => return StatusCode::UNAUTHORIZED.into_response(),
        }
    };
    let res = app
        .http
        .get(HAS_JOINED)
        .query(&[("username", req.name.as_str()), ("serverId", req.server_id.as_str())])
        .send()
        .await;
    let Ok(res) = res else { return StatusCode::BAD_GATEWAY.into_response() };
    if res.status() != reqwest::StatusCode::OK {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let Ok(joined) = res.json::<HasJoined>().await else { return StatusCode::BAD_GATEWAY.into_response() };
    if norm_uuid(&joined.id).as_deref() != Some(expected.as_str()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let name = req.name;
    let out = with_db(&app.db, move |c| link_uuid(c, account, &expected, &name).map(|()| account_view(c, account))).await;
    match out {
        Some(Ok(Some(view))) => Json(view).into_response(),
        Some(Err("too-many-links")) => (StatusCode::CONFLICT, "too-many-links").into_response(),
        _ => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

#[derive(Deserialize)]
pub struct UnlinkReq {
    uuid: String,
}

pub async fn unlink(State(app): State<AppState>, headers: HeaderMap, Json(req): Json<UnlinkReq>) -> Response {
    let Some(account) = authed(&app, &headers).await else { return StatusCode::UNAUTHORIZED.into_response() };
    let Some(uuid) = norm_uuid(&req.uuid) else { return StatusCode::BAD_REQUEST.into_response() };
    let out = with_db(&app.db, move |c| {
        c.execute("DELETE FROM links WHERE uuid = ?1 AND account_id = ?2", params![uuid, account]).ok()?;
        account_view(c, account)
    })
    .await
    .flatten();
    match out {
        Some(view) => Json(view).into_response(),
        None => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        init_schema(&c).unwrap();
        c
    }

    #[test]
    fn session_roundtrip_and_hash_only() {
        let c = db();
        let id = upsert_account(&c, "123456789", "Luna", Some("abc_def")).unwrap();
        // Đăng nhập lại cùng Discord = cùng tài khoản, cập nhật tên.
        assert_eq!(upsert_account(&c, "123456789", "Luna 2", None).unwrap(), id);
        let token = create_session(&c, id).unwrap();
        assert_eq!(session_account(&c, &token), Some(id));
        assert_eq!(session_account(&c, &"0".repeat(64)), None);
        assert_eq!(session_account(&c, "không-phải-hex"), None);
        let stored: String = c.query_row("SELECT token_hash FROM sessions", [], |r| r.get(0)).unwrap();
        assert_ne!(stored, token, "DB chỉ giữ sha256 của token");
        let v = account_view(&c, id).unwrap();
        assert_eq!(v.name, "Luna 2");
        assert!(!v.plus);
        assert_eq!(v.avatar_url, None);
    }

    #[test]
    fn idle_session_expires() {
        let c = db();
        let id = upsert_account(&c, "1", "A", None).unwrap();
        let token = create_session(&c, id).unwrap();
        c.execute("UPDATE sessions SET last_used = last_used - ?1", [SESSION_IDLE_SECS + 10]).unwrap();
        assert_eq!(session_account(&c, &token), None);
        let n: i64 = c.query_row("SELECT COUNT(*) FROM sessions", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn uuid_moves_to_newest_verified_owner_and_link_cap() {
        let c = db();
        let a = upsert_account(&c, "1", "A", None).unwrap();
        let b = upsert_account(&c, "2", "B", None).unwrap();
        let u = "b50ad385829d3141a2167e7d7539ba7f";
        link_uuid(&c, a, u, "Steve").unwrap();
        assert_eq!(account_of_uuid(&c, u), Some(a));
        link_uuid(&c, b, u, "Steve").unwrap();
        assert_eq!(account_of_uuid(&c, u), Some(b));
        assert!(account_view(&c, a).unwrap().links.is_empty());
        for i in 0..MAX_LINKS - 1 {
            link_uuid(&c, b, &format!("{i:032x}"), "X").unwrap();
        }
        assert_eq!(link_uuid(&c, b, &"f".repeat(32), "X"), Err("too-many-links"));
        // Gắn lại UUID đã thuộc chính tài khoản đó thì không tính là thêm.
        assert_eq!(link_uuid(&c, b, u, "Steve2"), Ok(()));
    }

    #[test]
    fn plus_flag_follows_expiry() {
        let c = db();
        let id = upsert_account(&c, "1", "A", None).unwrap();
        c.execute("UPDATE accounts SET plus_until = ?1 WHERE id = ?2", params![now() + 3600, id]).unwrap();
        assert!(account_view(&c, id).unwrap().plus);
        c.execute("UPDATE accounts SET plus_until = ?1 WHERE id = ?2", params![now() - 1, id]).unwrap();
        assert!(!account_view(&c, id).unwrap().plus);
    }

    #[test]
    fn escapes_discord_names_in_page() {
        assert_eq!(html_escape("<b>\"x\"&"), "&lt;b&gt;&quot;x&quot;&amp;");
    }
}
