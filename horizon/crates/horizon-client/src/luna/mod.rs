//! Giao diện LunaClient trên Horizon (fork `luna`).
//!
//! Chỉ bật khi game chạy từ launcher LunaClient (có `config/lunaclient.json`, xem [`config`]); không thì mọi thứ
//! giữ nguyên Horizon. Mã của fork nằm hết trong thư mục này; chỗ chạm vào mã gốc của Horizon được đánh dấu
//! `// LUNA:` để rebase lên nightly mới dễ (`git grep "LUNA:"`).
//!
//! Ảnh (logo, nền, icon, Aurora) KHÔNG nằm trong repo: launcher cài resource pack riêng, game đọc qua atlas với khoá
//! `lunaclient:gui/…`. Thiếu pack → vẽ thay bằng hình khối, vẫn dùng được.

pub mod camera;
pub mod capes;
pub mod config;
pub mod cut;
pub mod extras;
pub mod hello;
pub mod hud;
pub mod loading;
pub mod media;
pub mod menu;
pub mod mods;
pub mod rewind;
pub mod theme;
pub mod title;
pub mod ui;
pub mod vendor;
pub mod widgets;
pub mod worn;

use std::sync::Arc;

/// Cấu hình Luna nếu giao diện Luna đang bật.
pub fn active() -> Option<Arc<config::Config>> {
    config::get()
}

/// Cấu hình Luna nếu màn hình tải Luna đang bật (công tắc "Màn hình tải Luna" của menu mod, mặc định bật).
pub fn loading_active() -> Option<Arc<config::Config>> {
    active().filter(|_| menu::loading_screen_on())
}
