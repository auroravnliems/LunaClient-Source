//! Cấu hình launcher LunaClient ghi cho game: `<thư mục game>/config/lunaclient.json` (cùng tệp mod Java đọc,
//! `crates/luna-core/src/ingame.rs` `write_config`). Thiếu tệp → giao diện Luna TẮT, game giữ màn hình gốc của
//! Horizon (chạy fork không qua launcher vẫn như bản thường).
//!
//! Đọc lại khi tệp đổi (kiểm thời gian sửa tối đa 2 giây một lần) để đổi chủ đề ở launcher thấy ngay.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use serde::Deserialize;

use super::theme::Mode;

/// Server ghim đầu danh sách (`servers` của brands.json).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Server {
    pub name: String,
    pub address: String,
    pub description: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Raw {
    brand_id: String,
    brand_name: String,
    launcher_version: String,
    player_name: String,
    ui_mode: String,
    theme_shade: String,
    arcana_dir: String,
    servers: Vec<Server>,
    discord_url: String,
    discord_label: String,
    disabled_modules: Vec<String>,
    badge_api: String,
}

impl Default for Raw {
    fn default() -> Self {
        Self {
            brand_id: "luna".into(),
            brand_name: "LunaClient".into(),
            launcher_version: String::new(),
            player_name: String::new(),
            ui_mode: "simple".into(),
            theme_shade: "dark".into(),
            arcana_dir: String::new(),
            servers: Vec::new(),
            discord_url: String::new(),
            discord_label: "Tham gia Discord".into(),
            disabled_modules: Vec::new(),
            badge_api: String::new(),
        }
    }
}

/// Cấu hình đã hiểu.
#[derive(Clone, Debug)]
pub struct Config {
    pub brand_id: String,
    pub brand_name: String,
    pub launcher_version: String,
    /// Tên tài khoản đang chơi (launcher ghi `playerName`; trống = không hiện).
    pub player_name: String,
    pub mode: Mode,
    pub dark: bool,
    pub servers: Vec<Server>,
    pub discord_url: String,
    pub discord_label: String,
    /// Tính năng chủ server/brand tắt (`ingame.disabledModules` của brands.json): menu mod khoá + ép tắt.
    pub disabled_modules: Vec<String>,
    /// Máy chủ huy hiệu / cape / cosmetics (`https://luna-badge.asgmc.net`); trống = tắt.
    pub badge_api: String,
}

impl Config {
    fn from_raw(raw: Raw) -> Self {
        // Launcher chỉ ghi arcanaDir khi tài khoản là chủ VÀ đã tải gói; thiếu thì hiện như Cute.
        let arcana_ok = !raw.arcana_dir.trim().is_empty();
        let brand_name = if raw.brand_name.trim().is_empty() { "LunaClient".into() } else { raw.brand_name };
        Self {
            brand_id: raw.brand_id,
            brand_name,
            launcher_version: raw.launcher_version,
            player_name: raw.player_name.trim().to_owned(),
            mode: Mode::parse(&raw.ui_mode, arcana_ok),
            dark: !raw.theme_shade.trim().eq_ignore_ascii_case("light"),
            servers: raw.servers.into_iter().filter(|s| !s.address.trim().is_empty()).collect(),
            discord_url: raw.discord_url,
            discord_label: raw.discord_label,
            disabled_modules: raw.disabled_modules.into_iter().map(|m| m.trim().to_ascii_lowercase()).collect(),
            badge_api: raw.badge_api,
        }
    }

    /// Đọc từ chuỗi JSON; JSON hỏng → `None` (ghi log một lần ở nơi gọi).
    pub fn parse(json: &str) -> Option<Self> {
        serde_json::from_str::<Raw>(json).ok().map(Self::from_raw)
    }

    /// Tính năng `id` có bị khoá không.
    pub fn blocked(&self, id: &str) -> bool {
        self.disabled_modules.iter().any(|m| m == id)
    }

    /// Server ghim đầu tiên (nút lớn "Vào server").
    pub fn main_server(&self) -> Option<&Server> {
        self.servers.first()
    }
}

/// Đường dẫn tệp cấu hình: `LUNA_CONFIG` (để chạy thử), không thì `<thư mục làm việc>/config/lunaclient.json`.
pub fn path() -> PathBuf {
    if let Some(p) = std::env::var_os("LUNA_CONFIG").filter(|p| !p.is_empty()) {
        return PathBuf::from(p);
    }
    std::env::current_dir().unwrap_or_default().join("config").join("lunaclient.json")
}

struct Cache {
    checked: Option<Instant>,
    modified: Option<SystemTime>,
    value: Option<Arc<Config>>,
    warned: bool,
}

static CACHE: Mutex<Cache> = Mutex::new(Cache { checked: None, modified: None, value: None, warned: false });

/// Cấu hình hiện tại; `None` = không chạy từ launcher LunaClient → giao diện gốc.
pub fn get() -> Option<Arc<Config>> {
    let mut c = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let due = c.checked.is_none_or(|t| t.elapsed() >= Duration::from_secs(2));
    if !due {
        return c.value.clone();
    }
    c.checked = Some(Instant::now());
    let p = path();
    let modified = std::fs::metadata(&p).and_then(|m| m.modified()).ok();
    if modified.is_none() {
        c.modified = None;
        c.value = None;
        return None;
    }
    if modified == c.modified && c.value.is_some() {
        return c.value.clone();
    }
    c.modified = modified;
    match std::fs::read_to_string(&p).ok().as_deref().and_then(Config::parse) {
        Some(cfg) => {
            c.value = Some(Arc::new(cfg));
            c.warned = false;
        }
        None => {
            if !c.warned {
                log::warn!("LunaClient: không đọc được {} — giữ giao diện gốc", p.display());
                c.warned = true;
            }
            c.value = None;
        }
    }
    c.value.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_cau_hinh_launcher() {
        let c = Config::parse(
            r#"{"brandName":"TachyonClient","uiMode":"synth80","themeShade":"light",
                "servers":[{"name":"Luna Network","address":"lunanw.online"},{"name":"x","address":" "}]}"#,
        )
        .unwrap();
        assert_eq!(c.brand_name, "TachyonClient");
        assert_eq!(c.mode, Mode::Synth80);
        assert!(!c.dark);
        assert_eq!(c.servers.len(), 1);
        assert_eq!(c.main_server().unwrap().address, "lunanw.online");
    }

    #[test]
    fn arcana_can_goi() {
        assert_eq!(Config::parse(r#"{"uiMode":"arcana"}"#).unwrap().mode, Mode::Cute);
        assert_eq!(Config::parse(r#"{"uiMode":"arcana","arcanaDir":"C:/a"}"#).unwrap().mode, Mode::Arcana);
        assert!(Config::parse("{hỏng").is_none());
        assert!(Config::parse("{}").unwrap().dark);
        let c = Config::parse(r#"{"disabledModules":[" Zoom ","fps"]}"#).unwrap();
        assert!(c.blocked("zoom") && c.blocked("fps") && !c.blocked("cps"));
    }
}
