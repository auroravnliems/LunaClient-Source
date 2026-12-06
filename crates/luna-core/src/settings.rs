use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{Result, paths::write_atomic};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum UiMode {
    /// Tối giản, tinh tế (phong cách giống Lunar Client).
    #[default]
    Simple,
    /// Dùng texture + animation do chủ server thiết kế. `arcana` (chế độ riêng của chủ client, đã gỡ 28/11/2026)
    /// trong settings.json cũ được đọc thành Cute.
    #[serde(alias = "arcana")]
    Cute,
    /// Synth 80 Crystal (bộ `Assets\LunaClient-Synth80-V2`), tách khỏi Simple từ 18/11/2026.
    Synth80,
}

/// Cài đặt người dùng, lưu ở `settings.json`. Trường mới luôn có giá trị mặc định để file cũ vẫn đọc được.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Id thương hiệu hiển thị (`luna` hoặc `tachyon`, xem `branding/brands.json`).
    pub brand: String,
    pub ui_mode: UiMode,
    pub language: String,
    /// RAM tối đa cấp cho game (MB), instance có thể ghi đè.
    pub memory_mb: u32,
    /// Đường dẫn Java tự chọn; để trống thì dùng Java của Mojang.
    pub java_path: Option<String>,
    pub jvm_args: String,
    pub game_width: Option<u32>,
    pub game_height: Option<u32>,
    /// Ẩn launcher khi game mở, hiện lại khi game tắt.
    pub hide_on_launch: bool,
    pub curseforge_key: Option<String>,
    pub selected_instance: Option<String>,
    /// Quét mod/resource pack trước khi cài và trước mỗi lần chơi.
    pub scan_mods: bool,
    /// Tự tắt mod đã biết gây treo/chậm game trước mỗi lần chơi (`modguard.rs`).
    pub mod_guard: bool,
    pub auto_update: bool,
    /// Hiện hoạt động (Rich Presence) trên Discord.
    pub discord_presence: bool,
    pub first_run_done: bool,
    /// Bản launcher đã cho người chơi xem "Có gì mới" (khác bản đang chạy = vừa cập nhật).
    pub last_seen_version: Option<String>,
    /// Nền banner trang chủ (id ảnh trong `public/ui/bg/`, chọn ở tab Giao diện).
    pub hero_art: String,
    /// Logo mặt trăng: `""` = theo chế độ giao diện, `crystal` hoặc `cute_pink_cyan`.
    pub moon: String,
    /// Giảm chuyển động của launcher (ngoài thiết lập của Windows).
    pub reduce_motion: bool,
    /// Giao diện nhẹ cho máy yếu: bỏ lớp trang trí, bóng đổ và animation (ngầm bật giảm chuyển động).
    pub ui_lite: bool,
    /// Đã gợi ý giao diện nhẹ (launcher đo thấy vẽ chậm lúc mở) — chỉ hỏi một lần.
    pub ui_lite_offered: bool,
    /// Đã hỏi người chơi có muốn mang mod + cài đặt từ launcher khác sang chưa (đồng ý hay bỏ qua đều là `true`).
    pub import_offered: bool,
    /// Sáng/tối của chủ đề đang chọn (mọi chủ đề đều có cả hai): `dark` | `light`.
    pub theme_shade: ThemeShade,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeShade {
    #[default]
    Dark,
    Light,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            brand: "luna".into(),
            ui_mode: UiMode::Simple,
            language: "vi".into(),
            memory_mb: 4096,
            java_path: None,
            jvm_args: String::new(),
            game_width: None,
            game_height: None,
            hide_on_launch: true,
            curseforge_key: None,
            selected_instance: None,
            scan_mods: true,
            mod_guard: true,
            auto_update: true,
            discord_presence: true,
            first_run_done: false,
            last_seen_version: None,
            hero_art: "bg_18_moon_gate".into(),
            moon: String::new(),
            reduce_motion: false,
            ui_lite: false,
            ui_lite_offered: false,
            import_offered: false,
            theme_shade: ThemeShade::Dark,
        }
    }
}

impl Settings {
    pub async fn load(path: &Path) -> Self {
        match tokio::fs::read(path).await {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|e| {
                log::warn!("settings.json lỗi, dùng mặc định: {e}");
                Self::default()
            }),
            Err(_) => Self::default(),
        }
    }

    pub async fn save(&self, path: &Path) -> Result<()> {
        write_atomic(path, &serde_json::to_vec_pretty(self)?).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chế độ Arcana đã gỡ (28/11/2026): settings.json cũ ghi "arcana" phải đọc được (thành Cute), không mất cài đặt khác.
    #[test]
    fn legacy_arcana_mode_reads_as_cute() {
        let s: Settings = serde_json::from_str(r#"{"uiMode":"arcana","arcanaMascot":"x","reduceMotion":true}"#).unwrap();
        assert_eq!(s.ui_mode, UiMode::Cute);
        assert!(s.reduce_motion);
        assert!(!s.ui_lite);
    }
}
