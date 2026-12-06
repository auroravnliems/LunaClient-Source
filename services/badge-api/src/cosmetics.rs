//! Cosmetics tải từ máy chủ (kiểu Essential — chỉ học ý tưởng, KHÔNG dùng code Essential): thêm món mới = đưa gói lên
//! máy chủ, không build lại launcher/mod. Quyền sở hữu do máy chủ quyết: client sửa đổi chỉ tự thấy trên máy mình,
//! người khác chỉ thấy món người đó thật sự sở hữu (người dùng chốt 28/11/2026).
//!
//! Gói (zip, tối đa 16 MB): `cosmetic.json` + ảnh PNG.
//! - cape: `cape.png` (tĩnh) hoặc `frames/000.png…` + `"fps"` (động; mod nạp dần từng khung, không nạp cả trăm texture).
//! - head / back / shoulder: `model.json` (định dạng Luna, chuyển từ Blockbench Box UV) + `texture.png`.
//! - `preview.png` (ảnh cho tủ đồ launcher; tách ra file riêng lúc thêm).
//!
//! Sở hữu (`access`): `free` = ai có tài khoản cũng dùng; `plus` = đang có LunaClient+; `grant` = chỉ người được tặng.
//! Bảng `grants` luôn thắng (được tặng món plus thì hết plus vẫn dùng). Đồ đang mặc: bảng `equipped` (một món mỗi ô).
//! Người khác thấy qua `/v1/lookup` (main.rs): trả `cosmetics {ô: "id@version"}` sau khi kiểm quyền NGAY lúc trả.
//!
//! Quản trị: lệnh `luna-badge-api admin …` trên VPS (xem `admin_main`).

use std::{
    collections::{BTreeMap, HashMap},
    io::Read,
    path::{Path as FsPath, PathBuf},
};

use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use rusqlite::{Connection, OptionalExtension, params, params_from_iter};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::AppState;

pub const SLOTS: &[&str] = &["cape", "head", "back", "shoulder", "hip"];
const ACCESS: &[&str] = &["free", "plus", "grant"];
const MAX_PACK: u64 = 16 * 1024 * 1024;
const MAX_FRAMES: usize = 240;

pub fn init_schema(c: &Connection) -> rusqlite::Result<()> {
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS cosmetics (
             id              TEXT PRIMARY KEY,           -- a-z 0-9 _ , tối đa 40
             name            TEXT NOT NULL,
             kind            TEXT NOT NULL,              -- cape | head | back | shoulder | hip
             access          TEXT NOT NULL,              -- free | plus | grant
             version         INTEGER NOT NULL,
             sha256          TEXT NOT NULL,
             size            INTEGER NOT NULL,
             animated        INTEGER NOT NULL DEFAULT 0,
             status          TEXT NOT NULL DEFAULT 'published', -- published | hidden (việc 6 thêm pending/private)
             creator_account INTEGER,                    -- NULL = đồ chính thức; việc 6: người chơi tự tạo
             sort            INTEGER NOT NULL DEFAULT 0,
             created_at      INTEGER NOT NULL
         );
         CREATE TABLE IF NOT EXISTS grants (
             account_id  INTEGER NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
             cosmetic_id TEXT NOT NULL REFERENCES cosmetics(id) ON DELETE CASCADE,
             source      TEXT NOT NULL,                  -- admin | event | purchase …
             granted_at  INTEGER NOT NULL,
             PRIMARY KEY (account_id, cosmetic_id)
         );
         CREATE TABLE IF NOT EXISTS equipped (
             account_id  INTEGER NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
             slot        TEXT NOT NULL,
             cosmetic_id TEXT NOT NULL REFERENCES cosmetics(id) ON DELETE CASCADE,
             PRIMARY KEY (account_id, slot)
         );",
    )
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

pub fn valid_id(s: &str) -> bool {
    (1..=40).contains(&s.len()) && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

pub fn cosmetics_dir() -> PathBuf {
    std::env::var("LUNA_COSMETICS").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("/var/lib/luna-badge/cosmetics"))
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CatalogItem {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub access: String,
    pub version: i64,
    pub sha256: String,
    pub size: i64,
    pub animated: bool,
}

pub fn catalog(c: &Connection) -> rusqlite::Result<Vec<CatalogItem>> {
    let mut st = c.prepare(
        "SELECT id, name, kind, access, version, sha256, size, animated FROM cosmetics
         WHERE status = 'published' ORDER BY sort, created_at, id",
    )?;
    let rows = st.query_map([], |r| {
        Ok(CatalogItem {
            id: r.get(0)?,
            name: r.get(1)?,
            kind: r.get(2)?,
            access: r.get(3)?,
            version: r.get(4)?,
            sha256: r.get(5)?,
            size: r.get(6)?,
            animated: r.get::<_, i64>(7)? != 0,
        })
    })?;
    rows.collect()
}

/// Tài khoản có được dùng món này không (quy tắc ở đầu tệp).
pub fn owns(c: &Connection, account_id: i64, cosmetic_id: &str) -> bool {
    let row: Option<(String, String, Option<i64>)> = c
        .query_row(
            "SELECT c.access, c.status, a.plus_until FROM cosmetics c, accounts a WHERE c.id = ?1 AND a.id = ?2",
            params![cosmetic_id, account_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .ok()
        .flatten();
    let Some((access, status, plus_until)) = row else { return false };
    if status != "published" {
        return false;
    }
    let granted = c
        .query_row("SELECT 1 FROM grants WHERE account_id = ?1 AND cosmetic_id = ?2", params![account_id, cosmetic_id], |_| Ok(()))
        .optional()
        .ok()
        .flatten()
        .is_some();
    granted
        || match access.as_str() {
            "free" => true,
            "plus" => plus_until.is_some_and(|u| u > now()),
            _ => false,
        }
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Wardrobe {
    pub owned: Vec<String>,
    pub equipped: BTreeMap<String, String>,
}

pub fn wardrobe(c: &Connection, account_id: i64) -> rusqlite::Result<Wardrobe> {
    let ids: Vec<String> = catalog(c)?.into_iter().map(|i| i.id).collect();
    let owned = ids.into_iter().filter(|id| owns(c, account_id, id)).collect();
    let mut st = c.prepare("SELECT slot, cosmetic_id FROM equipped WHERE account_id = ?1")?;
    let equipped = st
        .query_map([account_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .filter_map(Result::ok)
        // Đồ đang mặc mà không còn quyền (hết plus, bị ẩn) thì coi như đã tháo.
        .filter(|(_, id)| owns(c, account_id, id))
        .collect();
    Ok(Wardrobe { owned, equipped })
}

/// Mặc (`Some`) / tháo (`None`) một ô. Err = không sở hữu / sai ô.
pub fn equip(c: &Connection, account_id: i64, slot: &str, id: Option<&str>) -> Result<(), &'static str> {
    if !SLOTS.contains(&slot) {
        return Err("bad-slot");
    }
    match id {
        None => {
            c.execute("DELETE FROM equipped WHERE account_id = ?1 AND slot = ?2", params![account_id, slot]).map_err(|_| "db")?;
        }
        Some(id) => {
            let kind: Option<String> =
                c.query_row("SELECT kind FROM cosmetics WHERE id = ?1", [id], |r| r.get(0)).optional().map_err(|_| "db")?;
            if kind.as_deref() != Some(slot) {
                return Err("bad-slot");
            }
            if !owns(c, account_id, id) {
                return Err("not-owned");
            }
            c.execute(
                "INSERT INTO equipped (account_id, slot, cosmetic_id) VALUES (?1, ?2, ?3)
                 ON CONFLICT(account_id, slot) DO UPDATE SET cosmetic_id = excluded.cosmetic_id",
                params![account_id, slot, id],
            )
            .map_err(|_| "db")?;
        }
    }
    Ok(())
}

/// UUID Minecraft đã gắn với tài khoản.
fn linked_uuids(c: &Connection, account_id: i64) -> Vec<String> {
    let Ok(mut st) = c.prepare("SELECT uuid FROM links WHERE account_id = ?1") else { return Vec::new() };
    st.query_map([account_id], |r| r.get(0)).map(|it| it.filter_map(Result::ok).collect()).unwrap_or_default()
}

/// Đồ đang mặc (đã kiểm quyền) của các UUID Minecraft: uuid → {ô → "id@version"}. Dùng cho /v1/lookup.
pub fn shown_for(c: &Connection, uuids: &[String]) -> HashMap<String, BTreeMap<String, String>> {
    let mut out: HashMap<String, BTreeMap<String, String>> = HashMap::new();
    if uuids.is_empty() {
        return out;
    }
    let marks = vec!["?"; uuids.len()].join(",");
    let sql = format!(
        "SELECT l.uuid, l.account_id, e.slot, c.id, c.version FROM links l
         JOIN equipped e ON e.account_id = l.account_id
         JOIN cosmetics c ON c.id = e.cosmetic_id
         WHERE l.uuid IN ({marks}) AND c.status = 'published'"
    );
    let Ok(mut st) = c.prepare(&sql) else { return out };
    let rows: Vec<(String, i64, String, String, i64)> = match st
        .query_map(params_from_iter(uuids.iter()), |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
    {
        Ok(it) => it.filter_map(Result::ok).collect(),
        Err(_) => return out,
    };
    for (uuid, account, slot, id, version) in rows {
        if owns(c, account, &id) {
            out.entry(uuid).or_default().insert(slot, format!("{id}@{version}"));
        }
    }
    out
}

// ------------------------------------------------------------------------------------------------ Gói

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub format: u32,
    pub id: String,
    pub name: String,
    pub kind: String,
    #[serde(default)]
    pub fps: Option<u32>,
}

#[derive(Debug)]
pub struct PackInfo {
    pub manifest: Manifest,
    pub animated: bool,
    pub preview: Option<Vec<u8>>,
}

fn is_png(b: &[u8]) -> bool {
    b.starts_with(b"\x89PNG\r\n\x1a\n")
}

/// Kiểm tra một gói (dùng cho admin; việc 6 — gói người chơi tải lên — cũng phải qua đây).
pub fn inspect_pack(bytes: &[u8]) -> Result<PackInfo, String> {
    if bytes.len() as u64 > MAX_PACK {
        return Err("gói quá 16 MB".into());
    }
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| format!("không phải zip: {e}"))?;
    let mut files: HashMap<String, Vec<u8>> = HashMap::new();
    let mut total = 0u64;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
        if f.is_dir() {
            continue;
        }
        let name = f.name().map_err(|e| e.to_string())?.into_owned();
        let ok_name = name == "cosmetic.json"
            || name == "model.json"
            || name == "item.json"
            || name == "cape.png"
            || name == "texture.png"
            || name == "preview.png"
            || (name.starts_with("frames/")
                && name.len() == "frames/000.png".len()
                && name[7..10].chars().all(|c| c.is_ascii_digit())
                && name.ends_with(".png"));
        if !ok_name {
            return Err(format!("tệp lạ trong gói: {name}"));
        }
        total += f.size();
        if total > MAX_PACK * 4 {
            return Err("gói giải nén quá lớn".into());
        }
        let mut b = Vec::with_capacity(f.size() as usize);
        f.read_to_end(&mut b).map_err(|e| e.to_string())?;
        if name.ends_with(".png") && !is_png(&b) {
            return Err(format!("{name} không phải PNG"));
        }
        files.insert(name, b);
    }
    let manifest: Manifest = serde_json::from_slice(files.get("cosmetic.json").ok_or("thiếu cosmetic.json")?)
        .map_err(|e| format!("cosmetic.json lỗi: {e}"))?;
    if manifest.format != 1 {
        return Err("chỉ hỗ trợ format 1".into());
    }
    if !valid_id(&manifest.id) {
        return Err("id chỉ gồm a-z, 0-9, _ (tối đa 40)".into());
    }
    if manifest.name.trim().is_empty() || manifest.name.chars().count() > 48 {
        return Err("tên trống hoặc dài quá 48 ký tự".into());
    }
    if !SLOTS.contains(&manifest.kind.as_str()) {
        return Err(format!("kind phải là một trong {SLOTS:?}"));
    }
    let frames = files.keys().filter(|n| n.starts_with("frames/")).count();
    let animated = frames > 0;
    if animated {
        if frames > MAX_FRAMES {
            return Err(format!("tối đa {MAX_FRAMES} khung"));
        }
        for i in 0..frames {
            if !files.contains_key(&format!("frames/{i:03}.png")) {
                return Err(format!("thiếu frames/{i:03}.png (khung phải liên tục từ 000)"));
            }
        }
        if !matches!(manifest.fps, Some(1..=30)) {
            return Err("gói có khung động cần fps 1–30".into());
        }
    }
    if manifest.kind == "cape" {
        if !animated && !files.contains_key("cape.png") {
            return Err("cape tĩnh cần cape.png".into());
        }
    } else {
        // Mô hình: thực thể Box UV (model.json) HOẶC vật phẩm Java (item.json, được có texture động frames/ cho mặt #1).
        let item = files.contains_key("item.json");
        if !files.contains_key("texture.png") || !(item || files.contains_key("model.json")) {
            return Err("mô hình cần texture.png + model.json (Box UV) hoặc item.json (vật phẩm Java)".into());
        }
        if animated && !item {
            return Err("frames/ chỉ dùng cho cape hoặc mô hình vật phẩm (item.json)".into());
        }
        let parsed = files.get(if item { "item.json" } else { "model.json" }).map(|b| serde_json::from_slice::<serde_json::Value>(b));
        if !matches!(parsed, Some(Ok(serde_json::Value::Object(_)))) {
            return Err("model.json / item.json không phải JSON hợp lệ".into());
        }
    }
    Ok(PackInfo { animated, preview: files.remove("preview.png"), manifest })
}

fn pack_path(dir: &FsPath, id: &str, version: i64, ext: &str) -> PathBuf {
    dir.join(format!("{id}-{version}.{ext}"))
}

/// Thêm / cập nhật một món từ gói. version = thời điểm thêm (giây Unix, tối thiểu cũ + 1): luôn tăng kể cả khi cơ sở dữ liệu
/// bị làm lại — client lưu đệm theo "id@version", trùng số cũ là kẹt gói cũ.
pub fn add_pack(c: &Connection, dir: &FsPath, bytes: &[u8], access: &str, sort: i64) -> Result<CatalogItem, String> {
    if !ACCESS.contains(&access) {
        return Err(format!("access phải là một trong {ACCESS:?}"));
    }
    let info = inspect_pack(bytes)?;
    let m = &info.manifest;
    let version: i64 = c
        .query_row("SELECT version FROM cosmetics WHERE id = ?1", [&m.id], |r| r.get(0))
        .optional()
        .map_err(|e| e.to_string())?
        .unwrap_or(0i64)
        .saturating_add(1)
        .max(now());
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    std::fs::write(pack_path(dir, &m.id, version, "zip"), bytes).map_err(|e| e.to_string())?;
    if let Some(p) = &info.preview {
        std::fs::write(pack_path(dir, &m.id, version, "png"), p).map_err(|e| e.to_string())?;
    }
    let sha = Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect::<String>();
    c.execute(
        "INSERT INTO cosmetics (id, name, kind, access, version, sha256, size, animated, sort, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
         ON CONFLICT(id) DO UPDATE SET name = excluded.name, kind = excluded.kind, access = excluded.access,
             version = excluded.version, sha256 = excluded.sha256, size = excluded.size, animated = excluded.animated,
             sort = excluded.sort",
        params![m.id, m.name.trim(), m.kind, access, version, sha, bytes.len() as i64, info.animated as i64, sort, now()],
    )
    .map_err(|e| e.to_string())?;
    Ok(CatalogItem {
        id: m.id.clone(),
        name: m.name.trim().to_owned(),
        kind: m.kind.clone(),
        access: access.to_owned(),
        version,
        sha256: sha,
        size: bytes.len() as i64,
        animated: info.animated,
    })
}

// ------------------------------------------------------------------------------------------------ HTTP

pub async fn catalog_route(State(app): State<AppState>) -> Response {
    let db = app.db.clone();
    let list = tokio::task::spawn_blocking(move || db.lock().ok().and_then(|c| catalog(&c).ok())).await.ok().flatten();
    match list {
        Some(l) => ([(header::CACHE_CONTROL, "public, max-age=60")], Json(serde_json::json!({ "cosmetics": l }))).into_response(),
        None => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `/v1/cosmetics/file/{id}-{version}.zip` và `.png` (ảnh xem trước). Tên tệp chứa version → lưu đệm vĩnh viễn.
pub async fn file_route(Path(file): Path<String>) -> Response {
    let Some((stem, ext)) = file.rsplit_once('.') else { return StatusCode::NOT_FOUND.into_response() };
    let Some((id, ver)) = stem.rsplit_once('-') else { return StatusCode::NOT_FOUND.into_response() };
    if !valid_id(id) || ver.is_empty() || ver.len() > 12 || !ver.chars().all(|c| c.is_ascii_digit()) || !matches!(ext, "zip" | "png") {
        return StatusCode::NOT_FOUND.into_response();
    }
    let path = cosmetics_dir().join(format!("{id}-{ver}.{ext}"));
    match tokio::fs::read(&path).await {
        Ok(b) => (
            [
                (header::CONTENT_TYPE, if ext == "zip" { "application/zip" } else { "image/png" }),
                (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
            ],
            b,
        )
            .into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn authed(app: &AppState, headers: &HeaderMap) -> Option<i64> {
    let token = headers.get(header::AUTHORIZATION)?.to_str().ok()?.strip_prefix("Bearer ")?.trim().to_owned();
    let db = app.db.clone();
    tokio::task::spawn_blocking(move || db.lock().ok().and_then(|c| crate::account::session_account(&c, &token)))
        .await
        .ok()
        .flatten()
}

pub async fn wardrobe_route(State(app): State<AppState>, headers: HeaderMap) -> Response {
    let Some(id) = authed(&app, &headers).await else { return StatusCode::UNAUTHORIZED.into_response() };
    let db = app.db.clone();
    match tokio::task::spawn_blocking(move || db.lock().ok().and_then(|c| wardrobe(&c, id).ok())).await.ok().flatten() {
        Some(w) => Json(w).into_response(),
        None => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

#[derive(Deserialize)]
pub struct EquipReq {
    slot: String,
    id: Option<String>,
}

pub async fn equip_route(State(app): State<AppState>, headers: HeaderMap, Json(req): Json<EquipReq>) -> Response {
    let Some(account) = authed(&app, &headers).await else { return StatusCode::UNAUTHORIZED.into_response() };
    if req.id.as_deref().is_some_and(|i| !valid_id(i)) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let db = app.db.clone();
    let out = tokio::task::spawn_blocking(move || {
        let c = db.lock().ok()?;
        Some(equip(&c, account, &req.slot, req.id.as_deref()).and_then(|()| {
            let w = wardrobe(&c, account).map_err(|_| "db")?;
            Ok((w, linked_uuids(&c, account)))
        }))
    })
    .await
    .ok()
    .flatten();
    match out {
        Some(Ok((w, uuids))) => {
            // Người đang thấy tài khoản này trong game nhận đồ mới ngay (kênh trực tiếp, live.rs).
            crate::live::announce(&app, uuids).await;
            Json(w).into_response()
        }
        Some(Err("not-owned")) => (StatusCode::FORBIDDEN, "not-owned").into_response(),
        Some(Err("bad-slot")) => (StatusCode::BAD_REQUEST, "bad-slot").into_response(),
        _ => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

// ------------------------------------------------------------------------------------------------ Quản trị

const ADMIN_HELP: &str = "Quản trị cosmetics / tài khoản (chạy trên VPS bằng user lunabadge):
  sudo -u lunabadge env LUNA_DB=/var/lib/luna-badge/luna.db LUNA_COSMETICS=/var/lib/luna-badge/cosmetics \\
       /opt/luna-badge/luna-badge-api admin <lệnh>

  list                                   danh sách cosmetics
  add <gói.zip> [free|plus|grant] [sort] thêm / cập nhật một món (mặc định free, sort 0)
  access <id> <free|plus|grant>          đổi cách sở hữu
  hide <id> | show <id>                  ẩn / hiện (ẩn = không ai mặc được, không mất dữ liệu)
  grant <discord_id> <id>                tặng một món        revoke <discord_id> <id>   thu hồi
  plus <discord_id> <số ngày>            cộng thêm LunaClient+ (0 = huỷ)
  who <discord_id | uuid Minecraft>      xem một tài khoản
  subs [all]                             món người chơi gửi đang chờ duyệt (all = 50 món gần nhất)
  approve <số món>                       duyệt (khi bot Discord chưa cấu hình / lỗi)
  reject <số món> <lý do…>               từ chối kèm lý do";

fn account_by_discord(c: &Connection, discord_id: &str) -> Result<i64, String> {
    c.query_row("SELECT id FROM accounts WHERE discord_id = ?1", [discord_id], |r| r.get(0))
        .optional()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("chưa có tài khoản Discord {discord_id} (người đó phải đăng nhập launcher một lần)"))
}

/// `luna-badge-api admin …`: trả mã thoát.
pub fn admin_main(args: &[String]) -> i32 {
    let db_path = std::env::var("LUNA_DB").unwrap_or_else(|_| "/var/lib/luna-badge/luna.db".into());
    let c = match crate::account::open_db(FsPath::new(&db_path)) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Không mở được {db_path}: {e}");
            return 1;
        }
    };
    match run_admin(&c, &cosmetics_dir(), args) {
        Ok(out) => {
            println!("{out}");
            0
        }
        Err(e) => {
            eprintln!("Lỗi: {e}\n\n{ADMIN_HELP}");
            1
        }
    }
}

pub fn run_admin(c: &Connection, dir: &FsPath, args: &[String]) -> Result<String, String> {
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let db = |e: rusqlite::Error| e.to_string();
    match a.as_slice() {
        ["list"] | [] => {
            let mut st = c
                .prepare("SELECT id, name, kind, access, version, status, size FROM cosmetics ORDER BY sort, created_at, id")
                .map_err(db)?;
            let rows: Vec<String> = st
                .query_map([], |r| {
                    Ok(format!(
                        "{:<24} {:<8} {:<6} v{:<3} {:<9} {:>7} KB  {}",
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, i64>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, i64>(6)? / 1024,
                        r.get::<_, String>(1)?
                    ))
                })
                .map_err(db)?
                .filter_map(Result::ok)
                .collect();
            Ok(if rows.is_empty() { "(chưa có món nào)".into() } else { rows.join("\n") })
        }
        ["add", file, rest @ ..] => {
            let access = rest.first().copied().unwrap_or("free");
            let sort = rest.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
            let bytes = std::fs::read(file).map_err(|e| format!("không đọc được {file}: {e}"))?;
            let item = add_pack(c, dir, &bytes, access, sort)?;
            Ok(format!("Đã thêm {} v{} ({}, {}, {} KB)", item.id, item.version, item.kind, item.access, item.size / 1024))
        }
        ["access", id, access] => {
            if !ACCESS.contains(access) {
                return Err(format!("access phải là một trong {ACCESS:?}"));
            }
            let n = c.execute("UPDATE cosmetics SET access = ?1 WHERE id = ?2", params![access, id]).map_err(db)?;
            if n == 0 { Err(format!("không có món {id}")) } else { Ok(format!("{id}: {access}")) }
        }
        [verb @ ("hide" | "show"), id] => {
            let status = if *verb == "hide" { "hidden" } else { "published" };
            let n = c.execute("UPDATE cosmetics SET status = ?1 WHERE id = ?2", params![status, id]).map_err(db)?;
            if n == 0 { Err(format!("không có món {id}")) } else { Ok(format!("{id}: {status}")) }
        }
        ["grant", discord, id] => {
            let acc = account_by_discord(c, discord)?;
            c.execute(
                "INSERT OR REPLACE INTO grants (account_id, cosmetic_id, source, granted_at) VALUES (?1, ?2, 'admin', ?3)",
                params![acc, id, now()],
            )
            .map_err(|e| format!("không tặng được (sai id món?): {e}"))?;
            Ok(format!("Đã tặng {id} cho {discord}"))
        }
        ["revoke", discord, id] => {
            let acc = account_by_discord(c, discord)?;
            c.execute("DELETE FROM grants WHERE account_id = ?1 AND cosmetic_id = ?2", params![acc, id]).map_err(db)?;
            Ok(format!("Đã thu hồi {id} của {discord}"))
        }
        ["plus", discord, days] => {
            let acc = account_by_discord(c, discord)?;
            let days: i64 = days.parse().map_err(|_| "số ngày không hợp lệ".to_string())?;
            if days <= 0 {
                c.execute("UPDATE accounts SET plus_until = NULL WHERE id = ?1", [acc]).map_err(db)?;
                return Ok(format!("Đã huỷ LunaClient+ của {discord}"));
            }
            // Cộng dồn từ hạn hiện tại (còn hạn) hoặc từ bây giờ.
            let cur: Option<i64> = c.query_row("SELECT plus_until FROM accounts WHERE id = ?1", [acc], |r| r.get(0)).map_err(db)?;
            let until = cur.filter(|u| *u > now()).unwrap_or_else(now) + days * 86_400;
            c.execute("UPDATE accounts SET plus_until = ?1 WHERE id = ?2", params![until, acc]).map_err(db)?;
            Ok(format!("LunaClient+ của {discord} tới unix {until} (+{days} ngày)"))
        }
        ["who", key] => {
            let acc = match crate::norm_uuid(key) {
                Some(u) if key.len() >= 32 => crate::account::account_of_uuid(c, &u).ok_or("UUID này chưa gắn tài khoản")?,
                _ => account_by_discord(c, key)?,
            };
            let v = crate::account::account_view(c, acc).ok_or("không đọc được tài khoản")?;
            let w = wardrobe(c, acc).map_err(db)?;
            Ok(format!(
                "{} (Discord {}) plus={} | Minecraft: {} | sở hữu: {} | đang mặc: {:?}",
                v.name,
                v.discord_id,
                v.plus,
                v.links.iter().map(|l| l.name.as_str()).collect::<Vec<_>>().join(", "),
                w.owned.join(", "),
                w.equipped
            ))
        }
        [verb @ ("subs" | "approve" | "reject"), ..] if !verb.is_empty() => crate::submissions::run_admin(c, dir, &a),
        _ => Err("lệnh không hợp lệ".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn db() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        crate::account::init_schema(&c).unwrap();
        init_schema(&c).unwrap();
        c
    }

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nfake";

    fn pack(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            let o = zip::write::SimpleFileOptions::default();
            for (n, b) in files {
                z.start_file(*n, o).unwrap();
                z.write_all(b).unwrap();
            }
            z.finish().unwrap();
        }
        buf.into_inner()
    }

    fn cape(id: &str) -> Vec<u8> {
        let j = format!(r#"{{"format":1,"id":"{id}","name":"Cape {id}","kind":"cape"}}"#);
        pack(&[("cosmetic.json", j.as_bytes()), ("cape.png", PNG), ("preview.png", PNG)])
    }

    #[test]
    fn pack_validation() {
        assert!(inspect_pack(&cape("moon")).is_ok());
        let anim = pack(&[
            ("cosmetic.json", br#"{"format":1,"id":"neon","name":"Neon","kind":"cape","fps":20}"#),
            ("frames/000.png", PNG),
            ("frames/001.png", PNG),
        ]);
        assert!(inspect_pack(&anim).unwrap().animated);
        let gap = pack(&[
            ("cosmetic.json", br#"{"format":1,"id":"neon","name":"Neon","kind":"cape","fps":20}"#),
            ("frames/000.png", PNG),
            ("frames/002.png", PNG),
        ]);
        assert!(inspect_pack(&gap).unwrap_err().contains("001"));
        let evil = pack(&[("cosmetic.json", br#"{"format":1,"id":"x","name":"X","kind":"cape"}"#), ("../x.png", PNG)]);
        assert!(inspect_pack(&evil).unwrap_err().contains("tệp lạ"));
        let notpng = pack(&[("cosmetic.json", br#"{"format":1,"id":"x","name":"X","kind":"cape"}"#), ("cape.png", b"GIF89a")]);
        assert!(inspect_pack(&notpng).is_err());
        let hat = pack(&[("cosmetic.json", br#"{"format":1,"id":"hat","name":"Hat","kind":"head"}"#), ("texture.png", PNG)]);
        assert!(inspect_pack(&hat).unwrap_err().contains("model.json"));
        let staff = pack(&[
            ("cosmetic.json", br#"{"format":1,"id":"staff","name":"Staff","kind":"shoulder","fps":10}"#),
            ("item.json", br#"{"elements":[]}"#),
            ("texture.png", PNG),
            ("frames/000.png", PNG),
        ]);
        assert!(inspect_pack(&staff).unwrap().animated);
        let boxanim = pack(&[
            ("cosmetic.json", br#"{"format":1,"id":"b","name":"B","kind":"hip","fps":10}"#),
            ("model.json", br#"{}"#),
            ("texture.png", PNG),
            ("frames/000.png", PNG),
        ]);
        assert!(inspect_pack(&boxanim).is_err());
        let badid = pack(&[("cosmetic.json", br#"{"format":1,"id":"Bad-Id","name":"X","kind":"cape"}"#), ("cape.png", PNG)]);
        assert!(inspect_pack(&badid).is_err());
    }

    #[test]
    fn ownership_equip_and_lookup() {
        let c = db();
        let dir = std::env::temp_dir().join(format!("luna-cos-test-{}", std::process::id()));
        let a = crate::account::upsert_account(&c, "1", "A", None).unwrap();
        let uuid = "b50ad385829d3141a2167e7d7539ba7f";
        crate::account::link_uuid(&c, a, uuid, "Steve").unwrap();
        add_pack(&c, &dir, &cape("moon"), "free", 0).unwrap();
        add_pack(&c, &dir, &cape("eclipse"), "plus", 1).unwrap();
        add_pack(&c, &dir, &cape("gift"), "grant", 2).unwrap();
        // Cập nhật = version tăng (thời điểm thêm, luôn > bản cũ).
        let v1 = catalog(&c).unwrap().iter().find(|i| i.id == "moon").unwrap().version;
        let v2 = add_pack(&c, &dir, &cape("moon"), "free", 0).unwrap().version;
        assert!(v2 > v1 && v1 >= now() - 60);
        assert!(dir.join(format!("moon-{v2}.zip")).exists() && dir.join(format!("moon-{v2}.png")).exists());

        assert_eq!(wardrobe(&c, a).unwrap().owned, vec!["moon"]);
        assert_eq!(equip(&c, a, "cape", Some("eclipse")), Err("not-owned"));
        assert_eq!(equip(&c, a, "head", Some("moon")), Err("bad-slot"));
        equip(&c, a, "cape", Some("moon")).unwrap();
        assert_eq!(shown_for(&c, &[uuid.into()])[uuid]["cape"], format!("moon@{v2}"));

        // LunaClient+ mở món plus; hết hạn thì người khác không còn thấy.
        run_admin(&c, &dir, &["plus".into(), "1".into(), "30".into()]).unwrap();
        equip(&c, a, "cape", Some("eclipse")).unwrap();
        assert!(shown_for(&c, &[uuid.into()])[uuid]["cape"].starts_with("eclipse@"));
        c.execute("UPDATE accounts SET plus_until = ?1", [now() - 1]).unwrap();
        assert!(shown_for(&c, &[uuid.into()]).is_empty());
        assert!(wardrobe(&c, a).unwrap().equipped.is_empty());

        // Tặng thì dùng được dù không có plus; ẩn món thì không ai thấy.
        run_admin(&c, &dir, &["grant".into(), "1".into(), "gift".into()]).unwrap();
        equip(&c, a, "cape", Some("gift")).unwrap();
        assert!(shown_for(&c, &[uuid.into()])[uuid]["cape"].starts_with("gift@"));
        run_admin(&c, &dir, &["hide".into(), "gift".into()]).unwrap();
        assert!(shown_for(&c, &[uuid.into()]).is_empty());
        assert!(catalog(&c).unwrap().iter().all(|i| i.id != "gift"));
        assert!(run_admin(&c, &dir, &["who".into(), uuid.into()]).unwrap().contains("Steve"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
