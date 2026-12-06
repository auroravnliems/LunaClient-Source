//! Việc 6 (28/11/2026): người chơi tự làm cosmetic bằng Blockbench rồi đăng lên, staff duyệt bằng nút trong Discord.
//!
//! Luồng: plugin Blockbench (`plugins/blockbench/lunaclient_upload.js`) gửi `.bbmodel` (Box UV) + ảnh chụp lên
//! `POST /v1/account/cosmetics/submit` → MÁY CHỦ tự chuyển sang gói Luna (cùng quy tắc `scripts/make-cosmetic-pack.py`,
//! client không được tự dựng gói) → qua `cosmetics::inspect_pack` → lưu chờ duyệt ở `<LUNA_COSMETICS>/submissions/` →
//! bot gửi vào kênh staff (ảnh + tệp .bbmodel + nút Duyệt / Từ chối). Discord gọi lại `POST /v1/discord/interactions`
//! (Interactions Endpoint URL của app LunaClient, kiểm chữ ký Ed25519) → duyệt = thêm vào cosmetics, tặng người tạo
//! (`grants` nguồn `creator`); từ chối = hỏi lý do bằng hộp thoại, người tạo thấy lý do. Bot nhắn riêng báo kết quả (nếu
//! người đó mở tin nhắn riêng).
//!
//! Hạn mức (giờ Việt Nam, theo tháng dương lịch): 2 món còn hiệu lực (đang chờ + đã duyệt), tối đa 6 lần gửi kể cả bị từ
//! chối (chống spam kênh staff). "Cho mọi người dùng" = món duyệt xong là `free`; không thì `grant` (chỉ người tạo).
//!
//! Cấu hình (env, xem deploy/luna-badge.service): `DISCORD_PUBLIC_KEY` (công khai), `DISCORD_REVIEW_CHANNEL`,
//! `DISCORD_REVIEWER_ROLE` (tuỳ chọn; thiếu thì cần quyền Quản lý tin nhắn), `DISCORD_BOT_TOKEN` (bí mật, discord.env).
//! Thiếu token/kênh: vẫn nhận món, staff duyệt bằng `luna-badge-api admin subs|approve|reject`.

use std::{
    collections::HashMap,
    io::{Cursor, Write},
    path::{Path as FsPath, PathBuf},
};

use axum::{
    Json,
    body::Bytes,
    extract::{ConnectInfo, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use base64::Engine as _;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::AppState;

pub const PLAYER_KINDS: &[&str] = &["head", "back", "shoulder", "hip"];
pub const PER_MONTH: i64 = 2;
pub const PER_MONTH_TOTAL: i64 = 6;
/// Thân yêu cầu gửi món (JSON: .bbmodel có texture nhúng base64 + ảnh chụp). nginx đặt cùng mức cho đường này.
pub const MAX_BODY: usize = 8 * 1024 * 1024;
const MAX_CUBES: usize = 512;
const MAX_DEPTH: usize = 32;
const MAX_TEXTURE: u32 = 1024;
const MAX_PREVIEW: usize = 1024 * 1024;
const NECK: [f64; 3] = [0.0, 24.0, 0.0];
const DISCORD_API: &str = "https://discord.com/api/v10";
/// Quyền "Quản lý tin nhắn" của Discord.
const MANAGE_MESSAGES: u64 = 1 << 13;

pub fn init_schema(c: &Connection) -> rusqlite::Result<()> {
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS submissions (
             id          INTEGER PRIMARY KEY AUTOINCREMENT,
             account_id  INTEGER NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
             name        TEXT NOT NULL,
             kind        TEXT NOT NULL,
             share       INTEGER NOT NULL,            -- 1 = duyệt xong ai cũng dùng (free), 0 = chỉ người tạo
             cubes       INTEGER NOT NULL,
             status      TEXT NOT NULL DEFAULT 'pending', -- pending | approved | rejected
             reason      TEXT,
             cosmetic_id TEXT NOT NULL DEFAULT '',
             message_id  TEXT,
             decided_by  TEXT,
             created_at  INTEGER NOT NULL,
             decided_at  INTEGER
         );
         CREATE INDEX IF NOT EXISTS submissions_account ON submissions(account_id, created_at);",
    )
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn dir_of(cosmetics: &FsPath) -> PathBuf {
    cosmetics.join("submissions")
}

fn file(cosmetics: &FsPath, id: i64, ext: &str) -> PathBuf {
    dir_of(cosmetics).join(format!("{id}.{ext}"))
}

// ------------------------------------------------------------------------------------------------ Hạn mức theo tháng

/// Ngày (tính từ 1970-01-01) → (năm, tháng). Thuật toán civil_from_days của Howard Hinnant.
fn civil(days: i64) -> (i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Đầu tháng hiện tại theo giờ Việt Nam (UTC+7), trả về giây Unix.
pub fn month_start(t: i64) -> i64 {
    const VN: i64 = 7 * 3600;
    let (y, m) = civil((t + VN).div_euclid(86_400));
    days_from_civil(y, m, 1) * 86_400 - VN
}

/// (còn hiệu lực, tổng) số món gửi trong tháng này.
fn used(c: &Connection, account: i64, t: i64) -> rusqlite::Result<(i64, i64)> {
    c.query_row(
        "SELECT COALESCE(SUM(status != 'rejected'), 0), COUNT(*) FROM submissions WHERE account_id = ?1 AND created_at >= ?2",
        params![account, month_start(t)],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
}

// ------------------------------------------------------------------------------------------------ .bbmodel → gói Luna

fn num3(v: Option<&Value>) -> Option<[f64; 3]> {
    let a = v?.as_array()?;
    if a.len() != 3 {
        return None;
    }
    let p = [a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?];
    p.iter().all(|x| x.is_finite() && x.abs() < 10_000.0).then_some(p)
}

fn mc_local(v: [f64; 3], p: [f64; 3]) -> [f64; 3] {
    [-(v[0] - p[0]), -(v[1] - p[1]), v[2] - p[2]]
}

fn rot(r: Option<[f64; 3]>) -> [f64; 3] {
    r.map(|r| [-r[0].to_radians(), -r[1].to_radians(), r[2].to_radians()]).unwrap_or([0.0; 3])
}

fn nonzero(r: Option<[f64; 3]>) -> bool {
    r.is_some_and(|r| r.iter().any(|x| x.abs() > 1e-6))
}

fn hidden(v: &Value) -> bool {
    v.get("visibility") == Some(&Value::Bool(false)) || v.get("export") == Some(&Value::Bool(false))
}

fn label(v: &Value) -> String {
    v.get("name").and_then(Value::as_str).unwrap_or("?").chars().take(40).collect()
}

struct Conv<'a> {
    elements: HashMap<&'a str, &'a Value>,
    count: usize,
}

impl Conv<'_> {
    fn cube(&mut self, e: &Value, origin: [f64; 3], mirror: bool) -> Result<Value, String> {
        if e.get("box_uv") == Some(&Value::Bool(false)) {
            return Err(format!("Khối '{}' dùng UV từng mặt — hãy bật Box UV cho cả mô hình", label(e)));
        }
        let t = e.get("type").and_then(Value::as_str).unwrap_or("cube");
        if t != "cube" {
            return Err(format!("Chỉ hỗ trợ khối lập phương (gặp '{t}' ở '{}')", label(e)));
        }
        let (Some(f), Some(to)) = (num3(e.get("from")), num3(e.get("to"))) else {
            return Err(format!("Khối '{}' thiếu toạ độ", label(e)));
        };
        let size = [to[0] - f[0], to[1] - f[1], to[2] - f[2]];
        if size.iter().any(|s| !(0.0..=64.0).contains(s)) {
            return Err(format!("Khối '{}' có kích thước lạ", label(e)));
        }
        self.count += 1;
        if self.count > MAX_CUBES {
            return Err(format!("Tối đa {MAX_CUBES} khối"));
        }
        let uv = e
            .get("uv_offset")
            .and_then(Value::as_array)
            .filter(|a| a.len() == 2)
            .and_then(|a| Some([a[0].as_f64()?, a[1].as_f64()?]))
            .unwrap_or([0.0, 0.0]);
        let inflate = e.get("inflate").and_then(Value::as_f64).filter(|x| x.abs() <= 16.0).unwrap_or(0.0);
        let mirror = mirror || e.get("mirror_uv").and_then(Value::as_bool).unwrap_or(false);
        Ok(json!({
            "origin": [origin[0] - to[0], origin[1] - to[1], f[2] - origin[2]],
            "size": size,
            "uv": uv,
            "inflate": inflate,
            "mirror": mirror,
        }))
    }

    fn element_into(&mut self, part: &mut Value, e: &Value, origin: [f64; 3], mirror: bool) -> Result<(), String> {
        if hidden(e) {
            return Ok(());
        }
        let r = num3(e.get("rotation"));
        if nonzero(r) {
            // Khối tự xoay → một phần con xoay quanh tâm của khối.
            let o = num3(e.get("origin")).unwrap_or(origin);
            let cube = self.cube(e, o, mirror)?;
            part["children"].as_array_mut().expect("children").push(json!({
                "pivot": mc_local(o, origin), "rotation": rot(r), "cubes": [cube], "children": []
            }));
        } else {
            let cube = self.cube(e, origin, mirror)?;
            part["cubes"].as_array_mut().expect("cubes").push(cube);
        }
        Ok(())
    }

    fn group(&mut self, g: &Value, parent: [f64; 3], mirror: bool, depth: usize) -> Result<Value, String> {
        if depth > MAX_DEPTH {
            return Err("Nhóm lồng nhau quá sâu".into());
        }
        let o = num3(g.get("origin")).unwrap_or(parent);
        let mirror = mirror || g.get("mirror_uv").and_then(Value::as_bool).unwrap_or(false);
        let mut part = json!({ "pivot": mc_local(o, parent), "rotation": rot(num3(g.get("rotation"))), "cubes": [], "children": [] });
        for c in g.get("children").and_then(Value::as_array).into_iter().flatten() {
            self.child(&mut part, c, o, mirror, depth + 1)?;
        }
        Ok(part)
    }

    fn child(&mut self, part: &mut Value, c: &Value, origin: [f64; 3], mirror: bool, depth: usize) -> Result<(), String> {
        match c {
            Value::String(id) => {
                if let Some(e) = self.elements.get(id.as_str()).copied() {
                    self.element_into(part, e, origin, mirror)?;
                }
            }
            Value::Object(_) if !hidden(c) => {
                let g = self.group(c, origin, mirror, depth)?;
                part["children"].as_array_mut().expect("children").push(g);
            }
            _ => {}
        }
        Ok(())
    }
}

/// Kích thước ảnh PNG đọc từ khối IHDR.
pub fn png_size(b: &[u8]) -> Option<(u32, u32)> {
    if b.len() < 24 || !b.starts_with(b"\x89PNG\r\n\x1a\n") || &b[12..16] != b"IHDR" {
        return None;
    }
    Some((u32::from_be_bytes(b[16..20].try_into().ok()?), u32::from_be_bytes(b[20..24].try_into().ok()?)))
}

fn data_png(s: &str) -> Option<Vec<u8>> {
    let b64 = s.strip_prefix("data:image/png;base64,").unwrap_or(s);
    base64::engine::general_purpose::STANDARD.decode(b64.trim()).ok()
}

#[derive(Debug)]
pub struct Converted {
    pub model_json: Vec<u8>,
    pub texture: Vec<u8>,
    pub cubes: usize,
}

/// Chuyển .bbmodel (Box UV) → model.json + texture.png — y hệt `convert_model` + `model_files` của make-cosmetic-pack.py.
pub fn convert_bbmodel(d: &Value, kind: &str) -> Result<Converted, String> {
    if d.pointer("/meta/box_uv") == Some(&Value::Bool(false)) {
        return Err("Mô hình phải dùng Box UV (File → Project → bật Box UV). UV từng mặt chưa hỗ trợ.".into());
    }
    let res = d.get("resolution");
    let rw = res.and_then(|r| r.get("width")).and_then(Value::as_f64).unwrap_or(64.0);
    let rh = res.and_then(|r| r.get("height")).and_then(Value::as_f64).unwrap_or(32.0);
    if !(1.0..=4096.0).contains(&rw) || !(1.0..=4096.0).contains(&rh) {
        return Err("Độ phân giải UV không hợp lệ".into());
    }
    let (rw, rh) = (rw as u32, rh as u32);
    let elements = d
        .get("elements")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|e| Some((e.get("uuid")?.as_str()?, e)))
        .collect();
    let mut conv = Conv { elements, count: 0 };
    let mut root = json!({ "pivot": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0], "cubes": [], "children": [] });
    for item in d.get("outliner").and_then(Value::as_array).into_iter().flatten() {
        conv.child(&mut root, item, NECK, false, 0)?;
    }
    if conv.count == 0 {
        return Err("Mô hình không có khối nào (nhớ để khối trong outliner và không tắt xuất)".into());
    }
    let texture = d
        .get("textures")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find_map(|t| t.get("source")?.as_str().filter(|s| s.starts_with("data:image/png;base64,")).and_then(data_png))
        .ok_or("Không thấy texture PNG nhúng trong mô hình (lưu texture vào dự án trước khi đăng)")?;
    let (tw, th) = png_size(&texture).ok_or("Texture không phải PNG")?;
    if tw == 0 || th == 0 || tw > MAX_TEXTURE || th > MAX_TEXTURE {
        return Err(format!("Texture tối đa {MAX_TEXTURE}×{MAX_TEXTURE} (đang {tw}×{th})"));
    }
    if u64::from(tw) * u64::from(rh) != u64::from(th) * u64::from(rw) {
        return Err(format!("Texture {tw}×{th} không cùng tỉ lệ với độ phân giải UV {rw}×{rh}"));
    }
    let attach = if kind == "head" { "head" } else { "body" };
    let model = json!({ "format": 1, "attach": attach, "textureSize": [rw, rh], "root": root });
    Ok(Converted { model_json: serde_json::to_vec(&model).map_err(|e| e.to_string())?, texture, cubes: conv.count })
}

/// Dựng gói zip (đúng định dạng `cosmetics::inspect_pack`).
pub fn build_pack(id: &str, name: &str, kind: &str, conv: &Converted, preview: &[u8]) -> Result<Vec<u8>, String> {
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let manifest = serde_json::to_vec(&json!({ "format": 1, "id": id, "name": name, "kind": kind })).map_err(|e| e.to_string())?;
    for (n, b) in [("cosmetic.json", &manifest[..]), ("model.json", &conv.model_json), ("texture.png", &conv.texture), ("preview.png", preview)] {
        z.start_file(n, opt).map_err(|e| e.to_string())?;
        z.write_all(b).map_err(|e| e.to_string())?;
    }
    Ok(z.finish().map_err(|e| e.to_string())?.into_inner())
}

/// Tên hiển thị: bỏ ký tự điều khiển, gộp khoảng trắng, 1–48 ký tự.
pub fn clean_name(s: &str) -> Option<String> {
    let n = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let n: String = n.chars().filter(|c| !c.is_control()).collect();
    (!n.is_empty() && n.chars().count() <= 48).then_some(n)
}

// ------------------------------------------------------------------------------------------------ Lưu + duyệt

#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SubView {
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub share: bool,
    pub cubes: i64,
    pub status: String,
    pub reason: Option<String>,
    pub cosmetic_id: String,
    pub created_at: i64,
}

fn sub_view(c: &Connection, id: i64) -> rusqlite::Result<Option<SubView>> {
    c.query_row(
        "SELECT id, name, kind, share, cubes, status, reason, cosmetic_id, created_at FROM submissions WHERE id = ?1",
        [id],
        row_view,
    )
    .optional()
}

fn row_view(r: &rusqlite::Row<'_>) -> rusqlite::Result<SubView> {
    Ok(SubView {
        id: r.get(0)?,
        name: r.get(1)?,
        kind: r.get(2)?,
        share: r.get::<_, i64>(3)? != 0,
        cubes: r.get(4)?,
        status: r.get(5)?,
        reason: r.get(6)?,
        cosmetic_id: r.get(7)?,
        created_at: r.get(8)?,
    })
}

#[derive(Debug, PartialEq)]
pub enum SubmitError {
    Bad(String),
    Quota,
    Internal,
}

/// Lưu một món mới (đã kiểm). Trả về món + Discord id/tên người tạo + số đã dùng trong tháng (cho tin nhắn staff).
#[allow(clippy::too_many_arguments)]
pub fn store_submission(
    c: &Connection,
    cosmetics: &FsPath,
    account: i64,
    name: &str,
    kind: &str,
    share: bool,
    conv: &Converted,
    preview: Option<&[u8]>,
    bbmodel: &[u8],
    t: i64,
) -> Result<(SubView, i64), SubmitError> {
    let (active, total) = used(c, account, t).map_err(|_| SubmitError::Internal)?;
    if active >= PER_MONTH || total >= PER_MONTH_TOTAL {
        return Err(SubmitError::Quota);
    }
    let preview = preview.unwrap_or(&conv.texture);
    c.execute(
        "INSERT INTO submissions (account_id, name, kind, share, cubes, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![account, name, kind, share as i64, conv.cubes as i64, t],
    )
    .map_err(|_| SubmitError::Internal)?;
    let id = c.last_insert_rowid();
    let cosmetic_id = format!("u{account}_{id}");
    let fail = |e: SubmitError| {
        let _ = c.execute("DELETE FROM submissions WHERE id = ?1", [id]);
        e
    };
    // Gói do máy chủ dựng vẫn phải qua đúng bộ kiểm như gói admin.
    let pack = build_pack(&cosmetic_id, name, kind, conv, preview)
        .and_then(|p| crate::cosmetics::inspect_pack(&p).map(|_| p))
        .map_err(|e| fail(SubmitError::Bad(format!("Gói không hợp lệ: {e}"))))?;
    let saved = std::fs::create_dir_all(dir_of(cosmetics))
        .and_then(|()| std::fs::write(file(cosmetics, id, "zip"), &pack))
        .and_then(|()| std::fs::write(file(cosmetics, id, "png"), preview))
        .and_then(|()| std::fs::write(file(cosmetics, id, "bbmodel"), bbmodel));
    if let Err(e) = saved {
        eprintln!("[submit] ghi tệp món #{id} lỗi: {e}");
        return Err(fail(SubmitError::Internal));
    }
    c.execute("UPDATE submissions SET cosmetic_id = ?1 WHERE id = ?2", params![cosmetic_id, id]).map_err(|_| SubmitError::Internal)?;
    let view = sub_view(c, id).ok().flatten().ok_or(SubmitError::Internal)?;
    Ok((view, active + 1))
}

/// Duyệt: thêm vào cosmetics (free nếu chia sẻ, không thì grant), tặng người tạo. Trả về (món, discord id người tạo).
pub fn approve(c: &Connection, cosmetics: &FsPath, id: i64, by: &str) -> Result<(SubView, String), String> {
    let (account, share, status): (i64, i64, String) = c
        .query_row("SELECT account_id, share, status FROM submissions WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("không có món #{id}"))?;
    if status != "pending" {
        return Err(format!("món #{id} đã xử lý ({status})"));
    }
    let pack = std::fs::read(file(cosmetics, id, "zip")).map_err(|e| format!("không đọc được gói #{id}: {e}"))?;
    let item = crate::cosmetics::add_pack(c, cosmetics, &pack, if share != 0 { "free" } else { "grant" }, 100)?;
    c.execute("UPDATE cosmetics SET creator_account = ?1 WHERE id = ?2", params![account, item.id]).map_err(|e| e.to_string())?;
    c.execute(
        "INSERT OR REPLACE INTO grants (account_id, cosmetic_id, source, granted_at) VALUES (?1, ?2, 'creator', ?3)",
        params![account, item.id, now()],
    )
    .map_err(|e| e.to_string())?;
    c.execute(
        "UPDATE submissions SET status = 'approved', decided_by = ?1, decided_at = ?2 WHERE id = ?3",
        params![by, now(), id],
    )
    .map_err(|e| e.to_string())?;
    let discord = creator_discord(c, account)?;
    Ok((sub_view(c, id).map_err(|e| e.to_string())?.ok_or("mất món")?, discord))
}

pub fn reject(c: &Connection, id: i64, by: &str, reason: &str) -> Result<(SubView, String), String> {
    let reason: String = reason.trim().chars().filter(|c| !c.is_control() || *c == '\n').take(300).collect();
    if reason.is_empty() {
        return Err("cần lý do từ chối".into());
    }
    let n = c
        .execute(
            "UPDATE submissions SET status = 'rejected', reason = ?1, decided_by = ?2, decided_at = ?3
             WHERE id = ?4 AND status = 'pending'",
            params![reason, by, now(), id],
        )
        .map_err(|e| e.to_string())?;
    if n == 0 {
        return Err(format!("món #{id} không có hoặc đã xử lý"));
    }
    let account: i64 = c.query_row("SELECT account_id FROM submissions WHERE id = ?1", [id], |r| r.get(0)).map_err(|e| e.to_string())?;
    let discord = creator_discord(c, account)?;
    Ok((sub_view(c, id).map_err(|e| e.to_string())?.ok_or("mất món")?, discord))
}

fn creator_discord(c: &Connection, account: i64) -> Result<String, String> {
    c.query_row("SELECT discord_id FROM accounts WHERE id = ?1", [account], |r| r.get(0)).map_err(|e| e.to_string())
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MySubs {
    pub used: i64,
    pub limit: i64,
    pub items: Vec<SubView>,
}

pub fn my_submissions(c: &Connection, account: i64) -> rusqlite::Result<MySubs> {
    let (used, _) = used(c, account, now())?;
    let mut st = c.prepare(
        "SELECT id, name, kind, share, cubes, status, reason, cosmetic_id, created_at FROM submissions
         WHERE account_id = ?1 ORDER BY id DESC LIMIT 50",
    )?;
    let items = st.query_map([account], row_view)?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(MySubs { used, limit: PER_MONTH, items })
}

// ------------------------------------------------------------------------------------------------ Discord

#[derive(Default)]
pub struct ReviewConfig {
    pub bot_token: Option<String>,
    pub channel: Option<String>,
    pub reviewer_role: Option<String>,
    pub public_key: Option<ed25519_dalek::VerifyingKey>,
}

fn env(k: &str) -> Option<String> {
    std::env::var(k).ok().map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}

fn unhex<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != N * 2 {
        return None;
    }
    let mut out = [0u8; N];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(s.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(out)
}

impl ReviewConfig {
    pub fn from_env() -> Self {
        let public_key = env("DISCORD_PUBLIC_KEY").and_then(|k| ed25519_dalek::VerifyingKey::from_bytes(&unhex::<32>(&k)?).ok());
        Self {
            bot_token: env("DISCORD_BOT_TOKEN"),
            channel: env("DISCORD_REVIEW_CHANNEL").filter(|c| c.chars().all(|x| x.is_ascii_digit())),
            reviewer_role: env("DISCORD_REVIEWER_ROLE"),
            public_key,
        }
    }

    pub fn describe(&self) -> String {
        format!(
            "bot {} · kênh {} · khoá công khai {} · vai trò duyệt {}",
            if self.bot_token.is_some() { "có" } else { "thiếu" },
            self.channel.as_deref().unwrap_or("thiếu"),
            if self.public_key.is_some() { "có" } else { "thiếu" },
            self.reviewer_role.as_deref().unwrap_or("(quyền Quản lý tin nhắn)")
        )
    }
}

/// Kiểm chữ ký Discord (timestamp + thân yêu cầu, Ed25519).
pub fn verify_discord(key: &ed25519_dalek::VerifyingKey, headers: &HeaderMap, body: &[u8]) -> bool {
    let h = |n: &str| headers.get(n).and_then(|v| v.to_str().ok());
    let (Some(sig), Some(ts)) = (h("x-signature-ed25519"), h("x-signature-timestamp")) else { return false };
    let Some(sig) = unhex::<64>(sig) else { return false };
    let mut msg = ts.as_bytes().to_vec();
    msg.extend_from_slice(body);
    key.verify_strict(&msg, &ed25519_dalek::Signature::from_bytes(&sig)).is_ok()
}

const KIND_VI: &[(&str, &str)] = &[("head", "Đầu"), ("back", "Lưng"), ("shoulder", "Vai"), ("hip", "Hông")];

fn kind_vi(k: &str) -> &str {
    KIND_VI.iter().find(|(a, _)| *a == k).map(|(_, b)| *b).unwrap_or(k)
}

/// Tin nhắn gửi kênh staff: ảnh chụp + tệp .bbmodel (mở được bằng Blockbench) + nút Duyệt / Từ chối.
fn review_payload(s: &SubView, creator: &str, creator_name: &str, used: i64) -> Value {
    json!({
        "allowed_mentions": { "parse": [] },
        "embeds": [{
            "title": format!("Cosmetic mới chờ duyệt · #{}", s.id),
            "description": format!("**{}**", s.name.replace('*', "").replace('_', "\\_")),
            "color": 0x55EDFF,
            "fields": [
                { "name": "Người tạo", "value": format!("<@{creator}> ({})", creator_name.replace('*', "")), "inline": true },
                { "name": "Ô", "value": kind_vi(&s.kind), "inline": true },
                { "name": "Số khối", "value": s.cubes.to_string(), "inline": true },
                { "name": "Sau khi duyệt", "value": if s.share { "Mọi người dùng được" } else { "Chỉ người tạo" }, "inline": true },
                { "name": "Tháng này", "value": format!("{used}/{PER_MONTH}"), "inline": true },
                { "name": "Mã món", "value": format!("`{}`", s.cosmetic_id), "inline": true },
            ],
            "image": { "url": "attachment://preview.png" },
        }],
        "components": [{ "type": 1, "components": [
            { "type": 2, "style": 3, "label": "Duyệt", "custom_id": format!("lsub:ok:{}", s.id) },
            { "type": 2, "style": 4, "label": "Từ chối", "custom_id": format!("lsub:no:{}", s.id) },
        ]}],
        "attachments": [{ "id": 0, "filename": "preview.png" }, { "id": 1, "filename": format!("{}.bbmodel", s.cosmetic_id) }],
    })
}

async fn post_review(app: &AppState, s: &SubView, creator: &str, creator_name: &str, used: i64) -> Option<String> {
    let cfg = &app.review;
    let (Some(token), Some(channel)) = (&cfg.bot_token, &cfg.channel) else { return None };
    let dir = crate::cosmetics::cosmetics_dir();
    let png = tokio::fs::read(file(&dir, s.id, "png")).await.ok()?;
    let bb = tokio::fs::read(file(&dir, s.id, "bbmodel")).await.ok()?;
    let form = reqwest::multipart::Form::new()
        .text("payload_json", review_payload(s, creator, creator_name, used).to_string())
        .part("files[0]", reqwest::multipart::Part::bytes(png).file_name("preview.png").mime_str("image/png").ok()?)
        .part("files[1]", reqwest::multipart::Part::bytes(bb).file_name(format!("{}.bbmodel", s.cosmetic_id)));
    let res = app
        .http
        .post(format!("{DISCORD_API}/channels/{channel}/messages"))
        .header("Authorization", format!("Bot {token}"))
        .multipart(form)
        .send()
        .await;
    match res {
        Ok(r) if r.status().is_success() => r.json::<Value>().await.ok()?.get("id")?.as_str().map(str::to_owned),
        Ok(r) => {
            eprintln!("[submit] Discord từ chối tin nhắn món #{}: HTTP {}", s.id, r.status());
            None
        }
        Err(e) => {
            eprintln!("[submit] không gửi được Discord món #{}: {e}", s.id);
            None
        }
    }
}

/// Nhắn riêng người tạo (bỏ qua lỗi: người đó có thể tắt tin nhắn riêng).
async fn notify_creator(app: AppState, discord_id: String, text: String) {
    let Some(token) = app.review.bot_token.clone() else { return };
    let auth = format!("Bot {token}");
    let Ok(r) = app.http.post(format!("{DISCORD_API}/users/@me/channels")).header("Authorization", &auth).json(&json!({ "recipient_id": discord_id })).send().await else {
        return;
    };
    let Some(ch) = r.json::<Value>().await.ok().and_then(|v| v.get("id")?.as_str().map(str::to_owned)) else { return };
    let _ = app
        .http
        .post(format!("{DISCORD_API}/channels/{ch}/messages"))
        .header("Authorization", &auth)
        .json(&json!({ "content": text, "allowed_mentions": { "parse": [] } }))
        .send()
        .await;
}

fn decision_text(s: &SubView) -> String {
    if s.status == "approved" {
        format!("LunaClient: cosmetic **{}** của bạn đã được duyệt. Mở tab Tủ đồ trong launcher để mặc.", s.name)
    } else {
        format!("LunaClient: cosmetic **{}** của bạn chưa được duyệt. Lý do: {}", s.name, s.reason.as_deref().unwrap_or("(không ghi)"))
    }
}

fn ephemeral(text: &str) -> Response {
    Json(json!({ "type": 4, "data": { "content": text, "flags": 64 } })).into_response()
}

/// Sửa tin nhắn duyệt: đổi màu, thêm dòng kết quả, bỏ nút.
fn decided_message(msg: Option<&Value>, s: &SubView, reviewer: &str) -> Response {
    let mut embed = msg.and_then(|m| m.pointer("/embeds/0")).cloned().unwrap_or_else(|| json!({ "title": format!("#{}", s.id) }));
    let (color, result) = if s.status == "approved" {
        (0x4ADE80, format!("Đã duyệt bởi {reviewer}"))
    } else {
        (0xFF6B8A, format!("Từ chối bởi {reviewer}: {}", s.reason.as_deref().unwrap_or("")))
    };
    embed["color"] = json!(color);
    if let Some(f) = embed.get_mut("fields").and_then(Value::as_array_mut) {
        f.push(json!({ "name": "Kết quả", "value": result.chars().take(1000).collect::<String>(), "inline": false }));
    }
    Json(json!({ "type": 7, "data": { "embeds": [embed], "components": [], "allowed_mentions": { "parse": [] } } })).into_response()
}

fn may_review(cfg: &ReviewConfig, i: &Value) -> bool {
    if cfg.channel.as_deref().is_none_or(|ch| i.get("channel_id").and_then(Value::as_str) != Some(ch)) {
        return false;
    }
    let Some(member) = i.get("member") else { return false };
    match &cfg.reviewer_role {
        Some(role) => member.get("roles").and_then(Value::as_array).is_some_and(|r| r.iter().any(|x| x.as_str() == Some(role))),
        None => member.get("permissions").and_then(Value::as_str).and_then(|p| p.parse::<u64>().ok()).is_some_and(|p| p & MANAGE_MESSAGES != 0),
    }
}

/// `POST /v1/discord/interactions` — Interactions Endpoint URL của app Discord LunaClient.
pub async fn interactions(State(app): State<AppState>, headers: HeaderMap, body: Bytes) -> Response {
    let Some(key) = app.review.public_key else { return StatusCode::SERVICE_UNAVAILABLE.into_response() };
    if !verify_discord(&key, &headers, &body) {
        return (StatusCode::UNAUTHORIZED, "bad signature").into_response();
    }
    let Ok(i) = serde_json::from_slice::<Value>(&body) else { return StatusCode::BAD_REQUEST.into_response() };
    let kind = i.get("type").and_then(Value::as_u64).unwrap_or(0);
    if kind == 1 {
        return Json(json!({ "type": 1 })).into_response();
    }
    let custom = i.pointer("/data/custom_id").and_then(Value::as_str).unwrap_or("");
    let mut parts = custom.splitn(3, ':');
    let (Some("lsub"), Some(action), Some(id)) = (parts.next(), parts.next(), parts.next().and_then(|x| x.parse::<i64>().ok())) else {
        return ephemeral("Nút không còn dùng được.");
    };
    if !may_review(&app.review, &i) {
        return ephemeral("Bạn không có quyền duyệt cosmetic.");
    }
    let user = i.pointer("/member/user");
    let reviewer_id = user.and_then(|u| u.get("id")).and_then(Value::as_str).unwrap_or("?").to_owned();
    let reviewer_name = user
        .and_then(|u| u.get("global_name").and_then(Value::as_str).or_else(|| u.get("username").and_then(Value::as_str)))
        .unwrap_or("?")
        .to_owned();
    let by = format!("{reviewer_id}:{reviewer_name}");
    let message = i.get("message").cloned();
    match (kind, action) {
        (3, "ok") => {
            let dir = crate::cosmetics::cosmetics_dir();
            match crate::account::with_db(&app.db, move |c| approve(c, &dir, id, &by)).await {
                Some(Ok((s, creator))) => {
                    tokio::spawn(notify_creator(app.clone(), creator, decision_text(&s)));
                    decided_message(message.as_ref(), &s, &reviewer_name)
                }
                Some(Err(e)) => ephemeral(&format!("Không duyệt được: {e}")),
                None => ephemeral("Lỗi máy chủ, thử lại."),
            }
        }
        (3, "no") => Json(json!({ "type": 9, "data": {
            "custom_id": format!("lsub:why:{id}"),
            "title": format!("Từ chối món #{id}"),
            "components": [{ "type": 1, "components": [{
                "type": 4, "custom_id": "reason", "style": 2, "label": "Lý do (người tạo sẽ thấy)",
                "min_length": 3, "max_length": 300, "required": true
            }]}]
        }}))
        .into_response(),
        (5, "why") => {
            let reason = i.pointer("/data/components/0/components/0/value").and_then(Value::as_str).unwrap_or("").to_owned();
            match crate::account::with_db(&app.db, move |c| reject(c, id, &by, &reason)).await {
                Some(Ok((s, creator))) => {
                    tokio::spawn(notify_creator(app.clone(), creator, decision_text(&s)));
                    decided_message(message.as_ref(), &s, &reviewer_name)
                }
                Some(Err(e)) => ephemeral(&format!("Không từ chối được: {e}")),
                None => ephemeral("Lỗi máy chủ, thử lại."),
            }
        }
        _ => ephemeral("Nút không còn dùng được."),
    }
}

// ------------------------------------------------------------------------------------------------ HTTP người chơi

#[derive(Deserialize)]
pub struct SubmitReq {
    name: String,
    kind: String,
    #[serde(default)]
    share: bool,
    /// Nội dung .bbmodel: đối tượng JSON hoặc chuỗi JSON.
    bbmodel: Value,
    /// Ảnh chụp PNG (base64, có hoặc không có tiền tố data:). Thiếu thì dùng texture.
    #[serde(default)]
    preview: Option<String>,
}

fn bad(msg: impl Into<String>) -> Response {
    (StatusCode::BAD_REQUEST, Json(json!({ "error": msg.into() }))).into_response()
}

/// `POST /v1/account/cosmetics/submit`
pub async fn submit_route(
    State(app): State<AppState>,
    ConnectInfo(peer): ConnectInfo<std::net::SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<SubmitReq>,
) -> Response {
    {
        let mut s = app.store.lock().expect("store");
        if !crate::allow_n(&mut s, format!("submit:{}", crate::client_ip(&headers, peer)), 10) {
            return StatusCode::TOO_MANY_REQUESTS.into_response();
        }
    }
    let Some(account) = crate::account::authed(&app, &headers).await else { return StatusCode::UNAUTHORIZED.into_response() };
    let Some(name) = clean_name(&req.name) else { return bad("Tên trống hoặc dài quá 48 ký tự") };
    if !PLAYER_KINDS.contains(&req.kind.as_str()) {
        return bad("Ô phải là Đầu, Lưng, Vai hoặc Hông");
    }
    let model = match req.bbmodel {
        Value::String(s) => match serde_json::from_str::<Value>(&s) {
            Ok(v) => v,
            Err(_) => return bad("Tệp .bbmodel hỏng"),
        },
        v @ Value::Object(_) => v,
        _ => return bad("Thiếu mô hình"),
    };
    let preview = match req.preview.as_deref().map(data_png) {
        None => None,
        Some(Some(p)) if p.len() <= MAX_PREVIEW && png_size(&p).is_some_and(|(w, h)| (1..=2048).contains(&w) && (1..=2048).contains(&h)) => Some(p),
        Some(_) => return bad("Ảnh chụp phải là PNG ≤ 1 MB, tối đa 2048×2048"),
    };
    let kind = req.kind;
    let share = req.share;
    let out = crate::account::with_db(&app.db, move |c| {
        let conv = convert_bbmodel(&model, &kind).map_err(SubmitError::Bad)?;
        let raw = serde_json::to_vec(&model).map_err(|_| SubmitError::Internal)?;
        let dir = crate::cosmetics::cosmetics_dir();
        let (s, used) = store_submission(c, &dir, account, &name, &kind, share, &conv, preview.as_deref(), &raw, now())?;
        let (discord, dname): (String, String) = c
            .query_row("SELECT discord_id, name FROM accounts WHERE id = ?1", [account], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|_| SubmitError::Internal)?;
        Ok::<_, SubmitError>((s, used, discord, dname))
    })
    .await;
    match out {
        Some(Ok((s, used, discord, dname))) => {
            let app2 = app.clone();
            let s2 = s.clone();
            tokio::spawn(async move {
                if let Some(mid) = post_review(&app2, &s2, &discord, &dname, used).await {
                    crate::account::with_db(&app2.db, move |c| {
                        c.execute("UPDATE submissions SET message_id = ?1 WHERE id = ?2", params![mid, s2.id]).ok()
                    })
                    .await;
                }
            });
            Json(json!({ "submission": s, "used": used, "limit": PER_MONTH })).into_response()
        }
        Some(Err(SubmitError::Bad(e))) => bad(e),
        Some(Err(SubmitError::Quota)) => (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "error": format!("Mỗi tháng tối đa {PER_MONTH} món (và {PER_MONTH_TOTAL} lần gửi kể cả bị từ chối)") })),
        )
            .into_response(),
        _ => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `GET /v1/account/cosmetics/submissions` — món mình đã gửi + hạn mức tháng này.
pub async fn mine_route(State(app): State<AppState>, headers: HeaderMap) -> Response {
    let Some(account) = crate::account::authed(&app, &headers).await else { return StatusCode::UNAUTHORIZED.into_response() };
    match crate::account::with_db(&app.db, move |c| my_submissions(c, account).ok()).await.flatten() {
        Some(m) => Json(m).into_response(),
        None => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

// ------------------------------------------------------------------------------------------------ Quản trị (CLI)

pub fn run_admin(c: &Connection, dir: &FsPath, a: &[&str]) -> Result<String, String> {
    match a {
        ["subs", rest @ ..] => {
            let all = rest.first() == Some(&"all");
            let mut st = c
                .prepare(&format!(
                    "SELECT s.id, s.status, s.kind, s.cubes, a.discord_id, a.name, s.name, COALESCE(s.reason, '') FROM submissions s
                     JOIN accounts a ON a.id = s.account_id {} ORDER BY s.id DESC LIMIT 50",
                    if all { "" } else { "WHERE s.status = 'pending'" }
                ))
                .map_err(|e| e.to_string())?;
            let rows: Vec<String> = st
                .query_map([], |r| {
                    Ok(format!(
                        "#{:<5} {:<9} {:<8} {:>3} khối  {} ({})  {}  {}",
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, i64>(3)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, String>(6)?,
                        r.get::<_, String>(7)?
                    ))
                })
                .map_err(|e| e.to_string())?
                .filter_map(Result::ok)
                .collect();
            Ok(if rows.is_empty() { "(không có món chờ duyệt)".into() } else { rows.join("\n") })
        }
        ["approve", id] => {
            let id: i64 = id.trim_start_matches('#').parse().map_err(|_| "id không hợp lệ".to_string())?;
            let (s, _) = approve(c, dir, id, "admin:cli")?;
            Ok(format!("Đã duyệt #{id} → {} ({})", s.cosmetic_id, if s.share { "free" } else { "grant" }))
        }
        ["reject", id, reason @ ..] => {
            let id: i64 = id.trim_start_matches('#').parse().map_err(|_| "id không hợp lệ".to_string())?;
            reject(c, id, "admin:cli", &reason.join(" "))?;
            Ok(format!("Đã từ chối #{id}"))
        }
        _ => Err("lệnh không hợp lệ".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        crate::account::init_schema(&c).unwrap();
        crate::cosmetics::init_schema(&c).unwrap();
        init_schema(&c).unwrap();
        c
    }

    /// PNG 1×1 hợp lệ (đủ cho kiểm IHDR + inspect_pack), giả kích thước bằng cách sửa IHDR.
    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        b.extend_from_slice(&w.to_be_bytes());
        b.extend_from_slice(&h.to_be_bytes());
        b.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
        b
    }

    fn bbmodel(tex: &[u8]) -> Value {
        let src = format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(tex));
        json!({
            "meta": { "box_uv": true },
            "resolution": { "width": 64, "height": 32 },
            "elements": [
                { "uuid": "a", "name": "mũ", "from": [-4, 32, -4], "to": [4, 36, 4], "uv_offset": [0, 0] },
                { "uuid": "b", "name": "chóp", "from": [-1, 36, -1], "to": [1, 40, 1], "origin": [0, 36, 0], "rotation": [0, 0, 10] }
            ],
            "outliner": [{ "name": "g", "origin": [0, 32, 0], "children": ["a", "b"] }],
            "textures": [{ "source": src }]
        })
    }

    #[test]
    fn converts_like_python() {
        let c = convert_bbmodel(&bbmodel(&png(64, 32)), "head").unwrap();
        assert_eq!(c.cubes, 2);
        let m: Value = serde_json::from_slice(&c.model_json).unwrap();
        assert_eq!(m["attach"], "head");
        let g = &m["root"]["children"][0];
        // Gốc nhóm (0,32,0) so với cổ (0,24,0): x/y đảo dấu.
        assert_eq!(g["pivot"], json!([-0.0, -8.0, 0.0]));
        // Khối thường: origin = (gốc - to) cho x/y, from - gốc cho z.
        assert_eq!(g["cubes"][0]["origin"], json!([-4.0, -4.0, -4.0]));
        assert_eq!(g["cubes"][0]["size"], json!([8.0, 4.0, 8.0]));
        // Khối xoay → phần con, xoay z giữ dấu.
        let r = &g["children"][0];
        assert!((r["rotation"][2].as_f64().unwrap() - 10f64.to_radians()).abs() < 1e-9);
        assert_eq!(r["pivot"], json!([-0.0, -4.0, 0.0]));
    }

    #[test]
    fn rejects_bad_models() {
        let mut m = bbmodel(&png(64, 32));
        m["meta"]["box_uv"] = json!(false);
        assert!(convert_bbmodel(&m, "head").unwrap_err().contains("Box UV"));
        assert!(convert_bbmodel(&bbmodel(&png(64, 64)), "head").unwrap_err().contains("tỉ lệ"));
        assert!(convert_bbmodel(&bbmodel(&png(2048, 1024)), "head").unwrap_err().contains("tối đa"));
        let mut m = bbmodel(&png(64, 32));
        m["elements"][0]["type"] = json!("mesh");
        assert!(convert_bbmodel(&m, "head").unwrap_err().contains("lập phương"));
        let mut m = bbmodel(&png(64, 32));
        m["textures"] = json!([]);
        assert!(convert_bbmodel(&m, "head").unwrap_err().contains("texture"));
        // Lồng nhóm quá sâu không làm tràn ngăn xếp.
        let mut deep = json!({ "name": "x", "children": ["a"] });
        for _ in 0..40 {
            deep = json!({ "name": "x", "children": [deep] });
        }
        let mut m = bbmodel(&png(64, 32));
        m["outliner"] = json!([deep]);
        assert!(convert_bbmodel(&m, "back").unwrap_err().contains("sâu"));
    }

    #[test]
    fn month_start_is_vietnam_time() {
        // 2026-12-01 00:30 giờ VN = 2026-11-30 17:30 UTC → đầu tháng 12 giờ VN.
        let t = days_from_civil(2026, 11, 30) * 86_400 + 17 * 3600 + 1800;
        assert_eq!(month_start(t), days_from_civil(2026, 12, 1) * 86_400 - 7 * 3600);
        // 2026-11-30 16:00 UTC = 23:00 giờ VN 30/11 → vẫn tháng 11.
        let t = days_from_civil(2026, 11, 30) * 86_400 + 16 * 3600;
        assert_eq!(month_start(t), days_from_civil(2026, 11, 1) * 86_400 - 7 * 3600);
        assert_eq!(civil(days_from_civil(2024, 2, 29)), (2024, 2));
    }

    fn account(c: &Connection) -> i64 {
        crate::account::upsert_account(c, "111", "Tester", None).unwrap()
    }

    #[test]
    fn quota_approve_reject_flow() {
        let c = db();
        let dir = std::env::temp_dir().join(format!("luna-subs-{}", std::process::id()));
        let acc = account(&c);
        let conv = convert_bbmodel(&bbmodel(&png(64, 32)), "head").unwrap();
        let t = now();
        let (a, used) = store_submission(&c, &dir, acc, "Mũ A", "head", false, &conv, None, b"{}", t).unwrap();
        assert_eq!((a.status.as_str(), used, a.cosmetic_id.clone()), ("pending", 1, format!("u{acc}_{}", a.id)));
        let (b, _) = store_submission(&c, &dir, acc, "Mũ B", "head", true, &conv, None, b"{}", t).unwrap();
        assert_eq!(store_submission(&c, &dir, acc, "Mũ C", "head", true, &conv, None, b"{}", t).unwrap_err(), SubmitError::Quota);

        // Từ chối B → trả lại một suất (còn hiệu lực = 1).
        assert!(reject(&c, b.id, "s:staff", "  ").is_err());
        let (rb, creator) = reject(&c, b.id, "s:staff", "Trùng ý tưởng").unwrap();
        assert_eq!((rb.status.as_str(), rb.reason.as_deref(), creator.as_str()), ("rejected", Some("Trùng ý tưởng"), "111"));
        assert!(reject(&c, b.id, "s:staff", "lần nữa").is_err());

        // Duyệt A (không chia sẻ) → access grant, người tạo sở hữu, người khác không.
        let (ra, _) = approve(&c, &dir, a.id, "s:staff").unwrap();
        assert_eq!(ra.status, "approved");
        assert!(approve(&c, &dir, a.id, "s:staff").is_err());
        assert!(crate::cosmetics::owns(&c, acc, &a.cosmetic_id));
        let other = crate::account::upsert_account(&c, "222", "Khác", None).unwrap();
        assert!(!crate::cosmetics::owns(&c, other, &a.cosmetic_id));
        let creator_acc: Option<i64> =
            c.query_row("SELECT creator_account FROM cosmetics WHERE id = ?1", [&a.cosmetic_id], |r| r.get(0)).unwrap();
        assert_eq!(creator_acc, Some(acc));

        // Gửi tiếp được một món nữa (A đã duyệt + B bị từ chối = 1 hiệu lực), rồi hết suất.
        store_submission(&c, &dir, acc, "Mũ D", "back", true, &conv, None, b"{}", t).unwrap();
        assert_eq!(store_submission(&c, &dir, acc, "Mũ E", "back", true, &conv, None, b"{}", t).unwrap_err(), SubmitError::Quota);
        let mine = my_submissions(&c, acc).unwrap();
        assert_eq!((mine.used, mine.limit, mine.items.len()), (2, 2, 3));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn signature_and_permissions() {
        let sk = ed25519_dalek::SigningKey::from_bytes(&[7u8; 32]);
        let body = br#"{"type":1}"#;
        let ts = "1700000000";
        let mut msg = ts.as_bytes().to_vec();
        msg.extend_from_slice(body);
        use ed25519_dalek::Signer;
        let sig: String = sk.sign(&msg).to_bytes().iter().map(|b| format!("{b:02x}")).collect();
        let mut h = HeaderMap::new();
        h.insert("x-signature-ed25519", sig.parse().unwrap());
        h.insert("x-signature-timestamp", ts.parse().unwrap());
        assert!(verify_discord(&sk.verifying_key(), &h, body));
        assert!(!verify_discord(&sk.verifying_key(), &h, br#"{"type":2}"#));

        let cfg = ReviewConfig { channel: Some("9".into()), ..Default::default() };
        let mk = |ch: &str, perms: &str| json!({ "channel_id": ch, "member": { "permissions": perms, "roles": ["5"] } });
        assert!(may_review(&cfg, &mk("9", &MANAGE_MESSAGES.to_string())));
        assert!(!may_review(&cfg, &mk("9", "0")));
        assert!(!may_review(&cfg, &mk("8", &MANAGE_MESSAGES.to_string())));
        let cfg = ReviewConfig { channel: Some("9".into()), reviewer_role: Some("5".into()), ..Default::default() };
        assert!(may_review(&cfg, &mk("9", "0")));
    }

    #[test]
    fn names_are_cleaned() {
        assert_eq!(clean_name("  Mũ \n  rồng\u{0007} ").as_deref(), Some("Mũ rồng"));
        assert!(clean_name("   ").is_none());
        assert!(clean_name(&"a".repeat(49)).is_none());
    }
}
