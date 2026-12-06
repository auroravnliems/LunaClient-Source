//! Lựa chọn của người chơi cho tính năng RIÊNG của Luna (không có trong Horizon): `config/lunaclient-mods.json`,
//! CÙNG tệp + định dạng với mod Java (`features/ModSettings.java`: `enabled {id: bool}` + các khoá cài đặt) để sau
//! này đồng bộ được. Tính năng Horizon đã có (HUD, tâm ngắm, chat…) vẫn lưu ở `horizon-extras.txt` của Horizon —
//! menu mod Luna chỉ điều khiển chúng qua `Settings`.
//!
//! Đọc một lần khi dùng lần đầu; ghi lại toàn bộ tệp (giữ nguyên khoá lạ do mod Java ghi) mỗi khi đổi.

use std::path::PathBuf;
use std::sync::Mutex;

use serde_json::{Map, Value};

/// Độ đục mặc định của menu mod (%), giống mod Java.
pub const MENU_OPACITY: u8 = 70;
pub const MENU_OPACITIES: (u8, u8) = (30, 100);

/// Toàn bộ tệp; `None` = chưa đọc.
static STORE: Mutex<Option<Map<String, Value>>> = Mutex::new(None);

fn path() -> PathBuf {
    let cfg = super::config::path();
    cfg.parent().map(|d| d.join("lunaclient-mods.json")).unwrap_or_else(|| PathBuf::from("lunaclient-mods.json"))
}

fn with<R>(f: impl FnOnce(&mut Map<String, Value>) -> R) -> R {
    let mut g = STORE.lock().unwrap_or_else(|e| e.into_inner());
    let map = g.get_or_insert_with(|| {
        let p = path();
        match std::fs::read_to_string(&p) {
            Ok(s) => match serde_json::from_str::<Value>(&s) {
                Ok(Value::Object(m)) => m,
                _ => {
                    log::warn!("LunaClient: {} lỗi, dùng mặc định", p.display());
                    Map::new()
                }
            },
            Err(_) => Map::new(),
        }
    });
    f(map)
}

fn save(map: &Map<String, Value>) {
    let p = path();
    let Ok(text) = serde_json::to_string_pretty(map) else { return };
    // Ghi tệp tạm rồi đổi tên: tắt game giữa chừng không làm hỏng tệp.
    let tmp = p.with_extension("json.tmp");
    let ok = p.parent().is_none_or(|d| std::fs::create_dir_all(d).is_ok())
        && std::fs::write(&tmp, text).is_ok()
        && std::fs::rename(&tmp, &p).is_ok();
    if !ok {
        log::warn!("LunaClient: không lưu được {}", p.display());
    }
}

/// Tính năng Luna `id` đang bật không (`default` khi người chơi chưa chọn).
pub fn on(id: &str, default: bool) -> bool {
    with(|m| m.get("enabled").and_then(|e| e.get(id)).and_then(Value::as_bool).unwrap_or(default))
}

/// Bật/tắt tính năng Luna `id` và lưu.
pub fn set(id: &str, on: bool) {
    with(|m| {
        let e = m.entry("enabled").or_insert_with(|| Value::Object(Map::new()));
        if !e.is_object() {
            *e = Value::Object(Map::new());
        }
        if let Some(e) = e.as_object_mut() {
            e.insert(id.to_owned(), Value::Bool(on));
        }
        save(m);
    });
}

/// Số nguyên `key` (cài đặt kiểu `menuOpacity`), kẹp trong `[lo, hi]`.
pub fn int(key: &str, default: i64, (lo, hi): (i64, i64)) -> i64 {
    with(|m| m.get(key).and_then(Value::as_i64).unwrap_or(default)).clamp(lo, hi)
}

pub fn set_int(key: &str, v: i64) {
    with(|m| {
        m.insert(key.to_owned(), Value::from(v));
        save(m);
    });
}

/// Độ đục menu mod (%).
pub fn menu_opacity() -> u8 {
    let (lo, hi) = MENU_OPACITIES;
    int("menuOpacity", i64::from(MENU_OPACITY), (i64::from(lo), i64::from(hi))) as u8
}

/// Chuỗi `key` (vd. `cape`), không có = `None`.
pub fn string(key: &str) -> Option<String> {
    with(|m| m.get(key).and_then(Value::as_str).map(str::to_owned))
}

pub fn set_string(key: &str, v: &str) {
    with(|m| {
        m.insert(key.to_owned(), Value::String(v.to_owned()));
        save(m);
    });
}
