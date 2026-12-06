//! Cape + huy hiệu LunaClient trên Horizon, cùng máy chủ luna-badge với mod Java (`Badges.java`, `Capes.java`,
//! `RemoteCosmetics.java`):
//! - `POST /v1/heartbeat {uuid, name, brand, cape}` mỗi 30 giây: báo mình đang dùng LunaClient + cape miễn phí đang chọn;
//! - `POST /v1/lookup {uuids}` mỗi 15 giây và ngay khi có người mới trong Tab → `{users: [{uuid, cape?, cosmetics?: {ô: "id@version"}}]}`: ai dùng LunaClient
//!   (huy hiệu ☾ trong Tab), cape miễn phí của họ, cosmetics tài khoản (máy chủ đã kiểm quyền sở hữu).
//!
//! Cape tài khoản (`cosmetics.cape`) THẮNG cape miễn phí; gói tải từ `/v1/cosmetics/file/<id>-<version>.zip`, lưu đệm ở
//! `<thư mục game>/lunaclient/cosmetics/` (như mod Java), lấy `cape.png` hoặc khung đầu của `frames/` (Horizon vẽ cape
//! tĩnh). Cape miễn phí (moon, aurora) đọc từ pack ảnh của launcher (`resourcepacks/lunaclient-horizon.zip`, thư mục
//! `assets/lunaclient/capes/`). Ảnh giữ ở 512×256 (`hud::LUNA_CAPE_W/H`, ô atlas HD riêng — `game/interface/luna_capes.rs`;
//! hết ô thì thu về ô skin 64×64 như cape Mojang), game vẽ bằng `CapeLayer`
//! gốc (`game/network/remote/mod.rs`, `// LUNA:`). Mọi gọi mạng ở một luồng riêng; game chỉ đọc kết quả đã có.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, Once};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::mods;

/// Huy hiệu LunaClient trong bảng Tab: khoá atlas GUI của đúng ảnh glyph huy hiệu mod Java (`textures/font/badge.png`,
/// logo hồng 32 px — `scripts/make-horizon-pack.py` chép vào pack Luna ở `textures/gui/badge.png`).
pub const BADGE_SPRITE: &str = "lunaclient:gui/badge";

/// Cape miễn phí ai cũng chọn được (id giống mod Java).
pub const FREE: [(&str, &str); 2] = [("moon", "Crystal Moon"), ("aurora", "Aurora")];

#[derive(Default)]
struct Shared {
    /// Mình (uuid, tên) và những người chơi đang thấy — game ghi, luồng mạng đọc.
    me: Option<(u128, String)>,
    around: Vec<u128>,
    /// Kết quả tra cứu: người dùng LunaClient và khoá cape của họ (`capes/luna/...`).
    users: HashSet<u128>,
    capes: HashMap<u128, String>,
    /// Ảnh cape HD (512×256 RGBA) theo khoá.
    images: HashMap<String, Arc<Vec<u8>>>,
    /// Đổi cape miễn phí → gửi heartbeat ngay.
    cape_changed: bool,
    /// Có người mới trong danh sách → tra cứu ngay (không đợi lượt 15 giây).
    around_changed: bool,
}

static SHARED: Mutex<Option<Shared>> = Mutex::new(None);
static START: Once = Once::new();

fn shared() -> MutexGuard<'static, Option<Shared>> {
    SHARED.lock().unwrap_or_else(|e| e.into_inner())
}

fn with<R>(f: impl FnOnce(&mut Shared) -> R) -> R {
    f(shared().get_or_insert_with(Shared::default))
}

/// Cape miễn phí đang chọn (`cape` trong lunaclient-mods.json, như mod Java); trống = không đeo.
pub fn selected() -> String {
    mods::string("cape").filter(|id| FREE.iter().any(|(f, _)| f == id)).unwrap_or_default()
}

pub fn select(id: &str) {
    mods::set_string("cape", id);
    with(|s| s.cape_changed = true);
}

/// Khoá ô skin của cape miễn phí `id`.
fn free_key(id: &str) -> String {
    format!("capes/luna/free_{id}")
}

/// Game báo mình là ai và đang thấy ai (gọi khi cập nhật skin). Khởi động luồng mạng lần đầu.
pub fn observe(me: u128, name: &str, around: impl IntoIterator<Item = u128>) {
    let Some(cfg) = super::active() else { return };
    if cfg.badge_api.trim().is_empty() {
        return;
    }
    with(|s| {
        s.me = Some((me, name.to_owned()));
        let before: HashSet<u128> = s.around.iter().copied().collect();
        s.around.clear();
        s.around.extend(around);
        if !s.around.contains(&me) {
            s.around.push(me);
        }
        if s.around.iter().any(|u| !before.contains(u)) {
            s.around_changed = true;
        }
    });
    START.call_once(|| {
        let api = cfg.badge_api.trim().trim_end_matches('/').to_owned();
        let brand = cfg.brand_id.clone();
        let _ = std::thread::Builder::new().name("luna-capes".into()).spawn(move || run(api, brand));
    });
}

/// Người chơi có dùng LunaClient không (huy hiệu trong Tab).
pub fn is_user(uuid: u128) -> bool {
    with(|s| s.users.contains(&uuid))
}

/// Cape cần vẽ cho từng người: (uuid, khoá, ảnh HD `LUNA_CAPE_W`×`LUNA_CAPE_H`). Của mình: cape tài khoản nếu có, không thì cape miễn phí đang chọn
/// (thấy ngay cả khi máy chủ chưa trả lời).
pub fn assigned(me: u128) -> Vec<(u128, String, Arc<Vec<u8>>)> {
    let mine = selected();
    if !mine.is_empty() {
        ensure_free(&mine);
    }
    with(|s| {
        let mut out: Vec<(u128, String, Arc<Vec<u8>>)> = s
            .capes
            .iter()
            .filter_map(|(u, k)| s.images.get(k).filter(|img| !img.is_empty()).map(|img| (*u, k.clone(), img.clone())))
            .collect();
        if !mine.is_empty() && !s.capes.contains_key(&me) {
            let key = free_key(&mine);
            if let Some(img) = s.images.get(&key).filter(|img| !img.is_empty()) {
                out.retain(|(u, _, _)| *u != me);
                out.push((me, key, img.clone()));
            }
        }
        out
    })
}

// ---------------------------------------------------------------------------------------------- luồng mạng

fn run(api: String, brand: String) {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(8))
        .user_agent(&format!("LunaClient-Horizon/{}", env!("CARGO_PKG_VERSION")))
        .build();
    let mut last_heartbeat: Option<Instant> = None;
    loop {
        let (me, around, changed) = with(|s| {
            s.around_changed = false;
            (s.me.clone(), s.around.clone(), std::mem::take(&mut s.cape_changed))
        });
        if let Some((uuid, name)) = &me
            && (changed || last_heartbeat.is_none_or(|t| t.elapsed() >= Duration::from_secs(30)))
        {
            let body = json!({"uuid": hyphenated(*uuid), "name": name, "brand": brand, "cape": selected()});
            if post(&agent, &format!("{api}/v1/heartbeat"), &body).is_some() {
                last_heartbeat = Some(Instant::now());
            }
        }
        if !around.is_empty() {
            let ids: Vec<String> = around.iter().take(500).map(|u| hyphenated(*u)).collect();
            match post(&agent, &format!("{api}/v1/lookup"), &json!({ "uuids": ids })) {
                Some(text) => {
                    if let Ok(body) = serde_json::from_str::<Value>(&text) {
                        apply_lookup(&agent, &api, &body);
                    }
                }
                None => log::debug!("LunaClient: tra cứu cape lỗi"),
            }
        }
        // 15 giây một lần; đổi cape hoặc có người mới trong Tab thì làm ngay (cách lần trước ≥ 1 giây để không dội
        // máy chủ khi nhiều người vào cùng lúc). Máy chủ đẩy heartbeat của mình tới client đang nghe kênh trực tiếp.
        let since = Instant::now();
        while since.elapsed() < Duration::from_secs(15) {
            std::thread::sleep(Duration::from_millis(100));
            let (cape, more) = with(|s| (s.cape_changed, s.around_changed));
            if cape || (more && since.elapsed() >= Duration::from_secs(1)) {
                break;
            }
        }
    }
}

/// POST JSON, trả thân trả lời (2xx) — ureq của Horizon không bật tính năng `json`.
fn post(agent: &ureq::Agent, url: &str, body: &Value) -> Option<String> {
    let res = agent.post(url).set("Content-Type", "application/json").send_string(&body.to_string()).ok()?;
    let mut text = String::new();
    res.into_reader().take(4 << 20).read_to_string(&mut text).ok()?;
    Some(text)
}

fn apply_lookup(agent: &ureq::Agent, api: &str, body: &Value) {
    let mut users = HashSet::new();
    let mut capes = HashMap::new();
    let mut worn: HashMap<u128, Vec<String>> = HashMap::new();
    for u in body.get("users").and_then(Value::as_array).into_iter().flatten() {
        let Some(id) = u.get("uuid").and_then(Value::as_str).and_then(parse_uuid) else { continue };
        users.insert(id);
        // Cosmetics mô hình (đầu / lưng / vai / hông) → luna::worn (vẽ ở game/interface/luna_cosmetics.rs).
        let models: Vec<String> = u
            .get("cosmetics")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter(|(slot, _)| slot.as_str() != "cape")
            .filter_map(|(_, v)| v.as_str())
            .filter(|k| split_pack(k).is_some())
            .map(str::to_owned)
            .collect();
        worn.insert(id, models);
        let account = u.pointer("/cosmetics/cape").and_then(Value::as_str).and_then(split_pack);
        let key = match account {
            Some((pack, ver)) => {
                let key = format!("capes/luna/{pack}-{ver}");
                if !with(|s| s.images.contains_key(&key))
                    && let Some(img) = fetch_pack_cape(agent, api, &pack, &ver)
                {
                    with(|s| s.images.insert(key.clone(), Arc::new(img)));
                }
                Some(key)
            }
            None => u.get("cape").and_then(Value::as_str).filter(|c| FREE.iter().any(|(f, _)| f == c)).map(|c| {
                ensure_free(c);
                free_key(c)
            }),
        };
        if let Some(key) = key {
            capes.insert(id, key);
        }
    }
    with(|s| {
        s.users = users;
        s.capes = capes;
    });
    super::worn::set_worn(true, worn);
    for key in super::worn::missing() {
        let Some((pack, ver)) = split_pack(&key) else { continue };
        match fetch_pack(agent, api, &pack, &ver) {
            Some(bytes) => super::worn::install(&key, &bytes),
            None => super::worn::failed(&key),
        }
    }
}

/// `"id@version"` → (id, version); chỉ chữ thường, số, `_`, `-` (giống kiểm của mod Java + máy chủ).
fn split_pack(s: &str) -> Option<(String, String)> {
    let (id, ver) = s.split_once('@')?;
    let ok = |p: &str, max: usize| {
        !p.is_empty() && p.len() <= max && p.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
    };
    (ok(id, 64) && ok(ver, 12)).then(|| (id.to_owned(), ver.to_owned()))
}

fn game_dir() -> PathBuf {
    let cfg = super::config::path();
    cfg.parent().and_then(|d| d.parent()).map(PathBuf::from).unwrap_or_default()
}

/// Tải (hoặc đọc lưu đệm) gói `pack-ver.zip`, lấy ảnh cape.
fn fetch_pack_cape(agent: &ureq::Agent, api: &str, pack: &str, ver: &str) -> Option<Vec<u8>> {
    cape_from_zip(&fetch_pack(agent, api, pack, ver)?, "")
}

/// Tải (hoặc đọc lưu đệm `<game>/lunaclient/cosmetics/`) gói `pack-ver.zip`.
fn fetch_pack(agent: &ureq::Agent, api: &str, pack: &str, ver: &str) -> Option<Vec<u8>> {
    let dir = game_dir().join("lunaclient").join("cosmetics");
    let file = dir.join(format!("{pack}-{ver}.zip"));
    let bytes = match std::fs::read(&file) {
        Ok(b) => b,
        Err(_) => {
            let res = agent.get(&format!("{api}/v1/cosmetics/file/{pack}-{ver}.zip")).call().ok()?;
            let mut b = Vec::new();
            res.into_reader().take(8 << 20).read_to_end(&mut b).ok()?;
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(&file, &b);
            b
        }
    };
    Some(bytes)
}

/// Ảnh cape trong một zip: `<prefix>cape.png`, không thì khung đầu (theo tên) trong `<prefix>frames/`. Mỗi tệp ≤ 4 MB.
fn cape_from_zip(bytes: &[u8], prefix: &str) -> Option<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).ok()?;
    let name = {
        let names: Vec<String> = zip.file_names().filter_map(|n| n.ok()).map(|n| n.into_owned()).collect();
        let direct = format!("{prefix}cape.png");
        if names.contains(&direct) {
            direct
        } else {
            let frames = format!("{prefix}frames/");
            names.into_iter().filter(|n| n.starts_with(&frames) && n.ends_with(".png")).min()?
        }
    };
    let mut f = zip.by_name(&name).ok()?;
    if f.size() > 4 << 20 {
        return None;
    }
    let mut png = Vec::new();
    f.read_to_end(&mut png).ok()?;
    let (w, h, rgba) = crate::hud::decode_bytes(&png).ok()?;
    // Cape luôn 2:1 (mod Java + máy chủ đã kiểm); lệch thì bỏ.
    if w != h * 2 || rgba.len() < (w * h * 4) as usize {
        return None;
    }
    Some(resample(&rgba, w, h, crate::hud::LUNA_CAPE_W, crate::hud::LUNA_CAPE_H))
}

/// Ảnh cape HD → ô skin 64×64 (cape 64×32 ở nửa trên) khi hết ô HD.
pub fn low(hd: &[u8]) -> Vec<u8> {
    let (w, h) = (crate::hud::LUNA_CAPE_W, crate::hud::LUNA_CAPE_H);
    let small = resample(hd, w, h, 64, 32);
    crate::skins::process_cape(64, 32, &small).unwrap_or_else(|| vec![0; 64 * 64 * 4])
}

/// Đổi cỡ ảnh RGBA: thu nhỏ = trung bình vùng (trọng số alpha, viền không bị đen), phóng to = điểm gần nhất (cape pixel
/// art 64×32 giữ nét khối).
pub(crate) fn resample(src: &[u8], w: u32, h: u32, dw: u32, dh: u32) -> Vec<u8> {
    let (w, h, dw, dh) = (w as usize, h as usize, dw as usize, dh as usize);
    let mut out = vec![0u8; dw * dh * 4];
    for y in 0..dh {
        let (y0, y1) = (y * h / dh, ((y + 1) * h).div_ceil(dh).max(y * h / dh + 1).min(h));
        for x in 0..dw {
            let (x0, x1) = (x * w / dw, ((x + 1) * w).div_ceil(dw).max(x * w / dw + 1).min(w));
            let (mut r, mut g, mut b, mut a, mut n) = (0u64, 0u64, 0u64, 0u64, 0u64);
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let i = (sy * w + sx) * 4;
                    let pa = u64::from(src[i + 3]);
                    r += u64::from(src[i]) * pa;
                    g += u64::from(src[i + 1]) * pa;
                    b += u64::from(src[i + 2]) * pa;
                    a += pa;
                    n += 1;
                }
            }
            let d = (y * dw + x) * 4;
            if a > 0 {
                out[d] = (r / a) as u8;
                out[d + 1] = (g / a) as u8;
                out[d + 2] = (b / a) as u8;
                out[d + 3] = (a / n) as u8;
            }
        }
    }
    out
}

/// Nạp cape miễn phí `id` từ pack ảnh của launcher (một lần).
fn ensure_free(id: &str) {
    let key = free_key(id);
    if with(|s| s.images.contains_key(&key)) {
        return;
    }
    let pack = game_dir().join("resourcepacks").join("lunaclient-horizon.zip");
    let img = std::fs::read(&pack).ok().and_then(|b| cape_from_zip(&b, &format!("assets/lunaclient/capes/{id}/")));
    match img {
        Some(img) => with(|s| s.images.insert(key, Arc::new(img))),
        // Không có pack: nhớ ảnh trống để khỏi đọc lại mỗi khung (cape không hiện).
        None => with(|s| s.images.insert(key, Arc::new(Vec::new()))),
    };
}

fn hyphenated(u: u128) -> String {
    let h = format!("{u:032x}");
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

fn parse_uuid(s: &str) -> Option<u128> {
    let h: String = s.chars().filter(|c| *c != '-').collect();
    (h.len() == 32).then(|| u128::from_str_radix(&h, 16).ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid_hai_chieu() {
        let u = 0xd3e32cd990bc40b5a8b80f487416cf50u128;
        assert_eq!(hyphenated(u), "d3e32cd9-90bc-40b5-a8b8-0f487416cf50");
        assert_eq!(parse_uuid("d3e32cd9-90bc-40b5-a8b8-0f487416cf50"), Some(u));
        assert_eq!(parse_uuid("d3e32cd990bc40b5a8b80f487416cf50"), Some(u));
        assert_eq!(parse_uuid("abc"), None);
    }

    #[test]
    fn doi_co_cape() {
        // 2×1 đỏ | xanh trong suốt một nửa → phóng ×2 giữ khối, thu về 1×1 trung bình theo alpha (không xỉn màu).
        let src = [255, 0, 0, 255, 0, 0, 255, 0];
        let big = resample(&src, 2, 1, 4, 2);
        assert_eq!(&big[0..4], &[255, 0, 0, 255]);
        assert_eq!(&big[4..8], &[255, 0, 0, 255]);
        assert_eq!(&big[8..12], &[0, 0, 0, 0]);
        let one = resample(&src, 2, 1, 1, 1);
        assert_eq!(one, vec![255, 0, 0, 127]);
        let hd = vec![200u8; (crate::hud::LUNA_CAPE_W * crate::hud::LUNA_CAPE_H * 4) as usize];
        assert_eq!(low(&hd).len(), 64 * 64 * 4);
    }

    #[test]
    fn tach_goi() {
        assert_eq!(split_pack("neon_horizon@1764300000"), Some(("neon_horizon".into(), "1764300000".into())));
        assert_eq!(split_pack("../x@1"), None);
        assert_eq!(split_pack("x"), None);
    }
}
