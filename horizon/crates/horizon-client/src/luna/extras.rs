//! Tính năng nhỏ riêng Luna (phần D): Bầu trời Luna, Motion blur, Bấm giờ, Đếm Totem — cùng tính năng mod Java
//! (`features/Modules.java`, `features/Extras.java`, `features/Pvp.java`), cùng id + khoá cài đặt trong
//! `lunaclient-mods.json`. Tệp này giữ trạng thái + chữ (test được); game nối ở `game/interface/luna_extras.rs`.
//!
//! - Bầu trời Luna: mặt trời hồng + mặt trăng pha lê lấy từ pack ảnh của launcher (`lunaclient:gui/sky/...`, chép
//!   từ resource pack `luna_sky` của mod Java); thiếu ảnh thì giữ bầu trời gốc.
//! - Motion blur: hiệu ứng hậu kỳ `lunaclient:motion_blur_c<1..5>` (post_effect + shader GLSL của mod Java bản 26.3,
//!   nằm trong pack ảnh) thêm vào danh sách `requestedPostEffects` — Horizon tự chạy chuỗi post_effect gốc.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::mods;

fn feature(id: &str, default: bool) -> bool {
    super::active().is_some_and(|c| !c.blocked(id)) && mods::on(id, default)
}

// ---------------------------------------------------------------------------------------------- bầu trời

pub fn sky_on() -> bool {
    feature("lunasky", false)
}

/// Tên sprite Luna thay cho sprite bầu trời gốc (`environment/celestial/sun`, `.../moon/<pha>`).
pub fn sky_sprite(vanilla: &str) -> Option<String> {
    let rest = vanilla.strip_prefix("environment/celestial/")?;
    Some(format!("lunaclient:gui/sky/{rest}"))
}

// ---------------------------------------------------------------------------------------------- motion blur

pub const BLUR_LEVELS: (i64, i64) = (1, 5);

pub fn blur_on() -> bool {
    feature("motionblur", false)
}

/// Mức mạnh 1–5 (mặc định 3 như mod Java, khoá `motionBlurStrength`).
pub fn blur_strength() -> i64 {
    mods::int("motionBlurStrength", 3, BLUR_LEVELS)
}

pub fn set_blur_strength(v: i64) {
    mods::set_int("motionBlurStrength", v.clamp(BLUR_LEVELS.0, BLUR_LEVELS.1));
}

/// Id chuỗi post_effect đang cần (None = tắt).
pub fn blur_effect() -> Option<String> {
    blur_on().then(|| format!("lunaclient:motion_blur_c{}", blur_strength()))
}

// ---------------------------------------------------------------------------------------------- bấm giờ

#[derive(Clone, Copy)]
struct Stopwatch {
    start: Option<Instant>,
    accum: Duration,
}

static STOPWATCH: Mutex<Stopwatch> = Mutex::new(Stopwatch { start: None, accum: Duration::ZERO });

pub fn stopwatch_on() -> bool {
    feature("stopwatch", false)
}

/// Bắt đầu / dừng.
pub fn stopwatch_toggle() {
    let mut s = STOPWATCH.lock().unwrap_or_else(|e| e.into_inner());
    match s.start.take() {
        Some(t) => s.accum += t.elapsed(),
        None => s.start = Some(Instant::now()),
    }
}

pub fn stopwatch_reset() {
    *STOPWATCH.lock().unwrap_or_else(|e| e.into_inner()) = Stopwatch { start: None, accum: Duration::ZERO };
}

/// Chữ ô HUD: "Bấm giờ 1:05.42"; None khi đang dừng ở 0 (như mod Java: ô ẩn).
pub fn stopwatch_text() -> Option<String> {
    let s = *STOPWATCH.lock().unwrap_or_else(|e| e.into_inner());
    let total = s.accum + s.start.map_or(Duration::ZERO, |t| t.elapsed());
    if s.start.is_none() && total.is_zero() {
        return None;
    }
    Some(format!("Bấm giờ {}", clock(total)))
}

/// "%d:%02d.%02d" như mod Java.
fn clock(d: Duration) -> String {
    let ms = d.as_millis();
    format!("{}:{:02}.{:02}", ms / 60_000, (ms / 1000) % 60, (ms / 10) % 100)
}

// ---------------------------------------------------------------------------------------------- đếm totem

/// Một người chơi đã nổ Totem.
#[derive(Clone, Debug)]
struct Pops {
    uuid: u128,
    name: String,
    count: u32,
    at: Instant,
}

static POPS: Mutex<Vec<Pops>> = Mutex::new(Vec::new());
/// Ô HUD chỉ liệt kê người nổ trong 60 giây qua, tối đa 5 người (như mod Java).
const RECENT: Duration = Duration::from_secs(60);
const MAX_LINES: usize = 5;

pub fn totems_on() -> bool {
    feature("totempops", true)
}

/// Báo trong chat mỗi lần đối thủ nổ (khoá `totemChat`, mặc định bật).
pub fn totem_chat() -> bool {
    mods::on("totemChat", true)
}

/// Sự kiện thực thể của một người chơi: 35 = nổ Totem (trả về số lần đã nổ), 3 = chết (xoá đếm).
pub fn entity_event(uuid: u128, name: &str, event: i8) -> Option<u32> {
    let mut all = POPS.lock().unwrap_or_else(|e| e.into_inner());
    match event {
        3 => {
            all.retain(|p| p.uuid != uuid);
            None
        }
        35 => {
            let now = Instant::now();
            let p = match all.iter_mut().position(|p| p.uuid == uuid) {
                Some(i) => &mut all[i],
                None => {
                    all.push(Pops { uuid, name: name.to_owned(), count: 0, at: now });
                    all.last_mut()?
                }
            };
            p.count += 1;
            p.at = now;
            p.name = name.to_owned();
            Some(p.count)
        }
        _ => None,
    }
}

/// Đổi thế giới / server: quên hết.
pub fn totems_clear() {
    POPS.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// Số Totem `uuid` đã nổ (0 = chưa).
pub fn pops(uuid: u128) -> u32 {
    POPS.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|p| p.uuid == uuid).map_or(0, |p| p.count)
}

/// Dòng ô HUD "Tên  -2", người nổ gần nhất trước.
pub fn totem_lines() -> Vec<String> {
    let all = POPS.lock().unwrap_or_else(|e| e.into_inner());
    let mut recent: Vec<&Pops> = all.iter().filter(|p| p.at.elapsed() < RECENT).collect();
    recent.sort_by(|a, b| b.at.cmp(&a.at));
    recent.iter().take(MAX_LINES).map(|p| format!("{}  -{}", p.name, p.count)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dong_ho_bam_gio() {
        assert_eq!(clock(Duration::from_millis(0)), "0:00.00");
        assert_eq!(clock(Duration::from_millis(65_420)), "1:05.42");
        assert_eq!(clock(Duration::from_millis(600_009)), "10:00.00");
    }

    #[test]
    fn sprite_bau_troi() {
        assert_eq!(sky_sprite("environment/celestial/sun").as_deref(), Some("lunaclient:gui/sky/sun"));
        assert_eq!(
            sky_sprite("environment/celestial/moon/full_moon").as_deref(),
            Some("lunaclient:gui/sky/moon/full_moon")
        );
        assert_eq!(sky_sprite("environment/rain"), None);
    }

    #[test]
    fn dem_totem() {
        totems_clear();
        assert_eq!(entity_event(1, "Doi_Thu", 35), Some(1));
        assert_eq!(entity_event(1, "Doi_Thu", 35), Some(2));
        assert_eq!(entity_event(2, "Luna_2026", 35), Some(1));
        assert_eq!(entity_event(2, "Luna_2026", 20), None);
        assert_eq!(pops(1), 2);
        let lines = totem_lines();
        assert_eq!(lines.len(), 2);
        assert!(lines.contains(&"Doi_Thu  -2".to_owned()));
        assert_eq!(entity_event(1, "Doi_Thu", 3), None);
        assert_eq!(pops(1), 0);
        totems_clear();
    }
}
