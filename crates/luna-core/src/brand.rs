//! Cấu hình thương hiệu nhúng lúc build từ `branding/brands.json`:
//! tên hiển thị (LunaClient / TachyonClient), màu, server cài sẵn, mod/shader cài sẵn.

use serde::{Deserialize, Serialize};

use crate::{Error, Result};

const EMBEDDED: &str = include_str!("../../../branding/brands.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrandConfig {
    pub brands: Vec<Brand>,
    #[serde(default)]
    pub servers: Vec<PresetServer>,
    #[serde(default)]
    pub preset_content: PresetContent,
    /// Tin tức hiện ở tab "Tin tức" (mới nhất trước).
    #[serde(default)]
    pub news: Vec<NewsItem>,
    /// Bắt buộc từng đăng nhập Microsoft có bản quyền trước khi cho tạo tài khoản offline.
    #[serde(default = "yes")]
    pub offline_requires_premium: bool,
    #[serde(default)]
    pub discord: DiscordConfig,
    /// Bản Minecraft chọn sẵn khi tạo phiên bản (bản có mod giao diện LunaClient).
    #[serde(default)]
    pub recommended_version: String,
    /// Cấu hình mod giao diện trong game.
    #[serde(default)]
    pub ingame: InGameConfig,
    /// Tin tức + ghi chú phát hành trên máy chủ (`news::News`); trống = chỉ dùng `news` nhúng.
    #[serde(default)]
    pub news_url: String,
    /// Proxy CurseForge (services/badge-api, khoá nằm trên VPS): `<gốc>/v1/...` và `<gốc>/status`.
    /// Trống = chỉ dùng được CurseForge khi bản build/cài đặt có khoá riêng.
    #[serde(default)]
    pub curseforge_proxy: String,
    /// Client ID đăng nhập Microsoft: GUID ứng dụng Azure riêng, hoặc 16 ký tự hex của Client ID Live dùng chung
    /// (`auth::microsoft::is_live_client`). Ghi đè lúc build bằng `LUNA_MS_CLIENT_ID`.
    #[serde(default)]
    pub microsoft_client_id: String,
    /// Manifest ký Ed25519 của Horizon bản Luna (`horizon::luna`): ghim Nightly + exe có giao diện LunaClient.
    /// Trống = chạy Horizon chính thức (giao diện gốc).
    #[serde(default)]
    pub horizon_luna_url: String,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Brand {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub tagline: String,
    /// Màu chủ đạo và màu phụ (CSS hex), giao diện dùng làm biến `--accent`/`--accent-2`.
    pub accent: String,
    #[serde(default)]
    pub accent2: String,
    /// Application ID trên Discord Developer Portal cho hoạt động của launcher
    /// (tên ứng dụng Discord = chữ hiện sau "Đang chơi"). Trống = dùng `discord.launcherAppId`.
    #[serde(default)]
    pub discord_app_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LinkButton {
    pub label: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DiscordConfig {
    /// Application ID mặc định cho hoạt động launcher.
    pub launcher_app_id: String,
    /// Khoá ảnh lớn (Art Assets) của ứng dụng launcher.
    pub large_image: String,
    /// Nút trên hoạt động launcher (tối đa 2), ví dụ "Tải launcher".
    pub buttons: Vec<LinkButton>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct InGameConfig {
    /// Gốc dịch vụ huy hiệu (services/badge-api), ví dụ `https://luna-badge.asgmc.net`. Trống = tắt huy hiệu.
    pub badge_api: String,
    /// Link banner Discord ở màn hình chính trong game. Trống = ẩn banner.
    pub discord_url: String,
    pub discord_label: String,
    /// Tính năng trong game chủ server tắt hẳn (id: fps, cps, coords, keystrokes, armor, potions, ping,
    /// clock, sprint, zoom, fullbright, freelook) — ví dụ `["freelook"]` nếu coi là lợi thế PvP.
    pub disabled_modules: Vec<String>,
}

impl Default for InGameConfig {
    fn default() -> Self {
        Self {
            badge_api: String::new(),
            discord_url: String::new(),
            discord_label: "Tham gia Discord".into(),
            disabled_modules: Vec::new(),
        }
    }
}

impl Default for DiscordConfig {
    fn default() -> Self {
        Self { launcher_app_id: String::new(), large_image: "logo-cute".into(), buttons: Vec::new() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PresetServer {
    pub name: String,
    /// `host` hoặc `host:port`.
    pub address: String,
    #[serde(default)]
    pub description: String,
    /// Hiện ở trang chủ kèm nút "Vào thẳng".
    #[serde(default)]
    pub featured: bool,
    /// Application ID Discord riêng của server: có thì Discord hiện thêm một hoạt động
    /// "Đang chơi <tên ứng dụng>" khi người chơi ở trong server; trống thì gộp vào hoạt động launcher.
    #[serde(default)]
    pub discord_app_id: String,
    /// Khoá ảnh lớn của ứng dụng server (mặc định `logo`).
    #[serde(default)]
    pub discord_image: Option<String>,
    /// Nút trên hoạt động server, ví dụ "Vào Discord".
    #[serde(default)]
    pub buttons: Vec<LinkButton>,
}

impl BrandConfig {
    /// Application ID cho hoạt động launcher của thương hiệu đang chọn.
    pub fn launcher_discord_id(&self, brand_id: &str) -> String {
        let b = self.brand(brand_id);
        if b.discord_app_id.trim().is_empty() { self.discord.launcher_app_id.clone() } else { b.discord_app_id.clone() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewsItem {
    pub title: String,
    /// Ngày dạng `YYYY-MM-DD`.
    pub date: String,
    pub body: String,
    #[serde(default)]
    pub link: Option<String>,
}

/// Slug Modrinth của nội dung cài sẵn khi tạo instance mới.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct PresetContent {
    pub fabric: Vec<String>,
    pub quilt: Vec<String>,
    pub forge: Vec<String>,
    pub neoforge: Vec<String>,
    pub shaders: Vec<String>,
    pub resourcepacks: Vec<String>,
}

impl BrandConfig {
    pub fn embedded() -> Result<Self> {
        let mut cfg: Self =
            serde_json::from_str(EMBEDDED).map_err(|e| Error::msg(format!("branding/brands.json lỗi: {e}")))?;
        if let Some(id) = option_env!("LUNA_MS_CLIENT_ID").filter(|s| !s.is_empty()) {
            cfg.microsoft_client_id = id.to_owned();
        }
        if cfg.brands.is_empty() {
            return Err(Error::msg("branding/brands.json phải có ít nhất một thương hiệu"));
        }
        Ok(cfg)
    }

    pub fn brand(&self, id: &str) -> &Brand {
        self.brands.iter().find(|b| b.id == id).unwrap_or(&self.brands[0])
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn embedded_config_parses() {
        let cfg = super::BrandConfig::embedded().unwrap();
        assert!(cfg.brands.iter().any(|b| b.id == "luna"));
        assert!(cfg.brands.iter().any(|b| b.id == "tachyon"));
    }
}
