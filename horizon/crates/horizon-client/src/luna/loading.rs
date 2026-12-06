//! Màn hình tải Luna trên Horizon — cùng bố cục với mod Java (`screen/LunaLoading.java`, 28/11/2026):
//! nền màu chủ đề (Synth 80 / Cute có ảnh nền chìm), logo giữa màn hình, tên client, thanh tải khối vát chạy dải CTA,
//! dòng trạng thái của Horizon dưới thanh.
//!
//! Hai chỗ thay của Horizon (đánh dấu `// LUNA:`):
//! - [`draw_overlay`] thay `level_loading::draw_loading_overlay` (logo Mojang + thanh trắng): khi tải lại resource pack
//!   và khi người chơi đã bấm vào thế giới trước lúc tài nguyên nạp xong.
//! - [`draw_boot`] thay `ui_theme::draw_boot` (chữ "Horizon" trên nền đen) lúc mở game, khi atlas giao diện của pack
//!   chưa có: chỉ có font của atlas khởi động, không có ảnh của pack Luna → chỉ vẽ màu + chữ.

use crate::hud::{HudAtlas, HudBatch};

use super::config::Config;
use super::cut::{self, Paint};
use super::theme::{self, Mode};
use super::ui::Ctx;

const DW: f32 = 1280.0;
const DH: f32 = 720.0;
/// Ảnh nền của pack luôn 1280×720.
const BG_ASPECT: f32 = 16.0 / 9.0;

fn frame(batch: &HudBatch) -> (f32, f32, f32) {
    let (w, h) = (batch.width, batch.height);
    let k = (w / DW).min(h / DH).max(0.01);
    (k, w / k, h / k)
}

/// Lớp phủ tải tài nguyên (thay logo Mojang). `line` = dòng trạng thái Horizon, `progress` 0–1.
pub fn draw_overlay(cfg: &Config, atlas: &HudAtlas, batch: &mut HudBatch, line: &str, progress: f32) {
    let (w, h) = (batch.width, batch.height);
    let (k, vw, vh) = frame(batch);
    let t = theme::tokens(cfg.mode, cfg.dark);
    batch.fill(atlas, 0.0, 0.0, w, h, theme::hud(theme::with_alpha(t.bg, 0xFF)));
    let mut c: Ctx<'_, ()> = Ctx::new(batch, atlas, k, t, (-1.0, -1.0));

    // Ảnh nền chìm (cover_picture nhận GUI px).
    let tint = theme::with_alpha(0xFF_FF_FF, if t.dark { 0x6B } else { 0x48 });
    match cfg.mode {
        Mode::Synth80 => {
            c.cover_picture("lunaclient:gui/title/synth_horizon", BG_ASPECT, [0.0, 0.0, w, h], tint);
        }
        Mode::Cute | Mode::Arcana => {
            c.cover_picture("lunaclient:gui/title/night_pool", BG_ASPECT, [0.0, 0.0, w, h], tint);
        }
        Mode::Simple => {
            c.paint([0.0, 0.0, vw, vh / 2.0], 0, 0.0, Paint::Vertical(t.accent_soft, t.accent_soft & 0x00FF_FFFF));
        }
    }
    c.paint([0.0, vh / 2.0, vw, vh / 2.0], 0, 0.0, Paint::Vertical(t.bg & 0x00FF_FFFF, theme::with_alpha(t.bg, 0xDC)));

    // Logo giữa màn hình (px thiết kế).
    let logo = (vh * 0.2).clamp(72.0, 150.0);
    let (lx, ly) = ((vw - logo) / 2.0, vh * 0.42 - logo / 2.0);
    let name = match cfg.mode {
        Mode::Synth80 => "lunaclient:gui/title/synth_crystal",
        Mode::Cute | Mode::Arcana => "lunaclient:gui/title/logo_cute",
        Mode::Simple => "lunaclient:gui/title/logo",
    };
    if !c.contain(name, [lx, ly, logo, logo]) {
        // Thiếu pack: hình thoi màu chủ đạo thay logo.
        c.diamond(vw / 2.0, ly + logo / 2.0, logo * 0.5, t.accent);
    }
    let brand = cfg.brand_name.to_uppercase();
    let mut y = ly + logo + 26.0;
    c.spaced(&brand, (vw - c.spaced_w(&brand, 16.0, true, 2.0)) / 2.0, y, 16.0, t.text, true, 2.0);
    y += 30.0;

    bar(&mut c, vw, y, progress);
    // Dòng trạng thái của Horizon là tiếng Anh cố định ("Preparing resources"…) → hiện như bản Java; dòng gốc vẫn ở log.
    let _ = line;
    let label = format!("ĐANG TẢI TÀI NGUYÊN · {}%", (progress.clamp(0.0, 1.0) * 100.0).round() as u32);
    c.spaced(&label, (vw - c.spaced_w(&label, 12.0, false, 1.2)) / 2.0, y + 28.0, 12.0, t.text3, false, 1.2);
}

/// Màn hình lúc mở game, trước khi atlas giao diện của pack có (thay chữ "Horizon" trên nền đen).
pub fn draw_boot(cfg: &Config, atlas: &HudAtlas, batch: &mut HudBatch, logs: &[String]) {
    let (w, h) = (batch.width, batch.height);
    let (k, vw, vh) = frame(batch);
    let t = theme::tokens(cfg.mode, cfg.dark);
    batch.fill(atlas, 0.0, 0.0, w, h, theme::hud(theme::with_alpha(t.bg, 0xFF)));
    {
        let mut c: Ctx<'_, ()> = Ctx::new(batch, atlas, k, t, (-1.0, -1.0));
        c.paint([0.0, 0.0, vw, vh / 2.0], 0, 0.0, Paint::Vertical(t.accent_soft, t.accent_soft & 0x00FF_FFFF));
        let brand = cfg.brand_name.to_uppercase();
        let size = c.fit_spaced(&brand, 44.0, true, 4.0, vw * 0.8);
        let cy = vh * 0.44;
        c.spaced(&brand, (vw - c.spaced_w(&brand, size, true, 4.0)) / 2.0, cy, size, t.text, true, 4.0);
        // Vạch dải CTA dưới tên + dòng phụ.
        let rw = 120.0;
        c.paint([(vw - rw) / 2.0, cy + size * 0.6, rw, 3.0], 0, 0.0, Paint::cta(t));
        c.text("Đang khởi động Horizon…", vw / 2.0, cy + size * 0.6 + 24.0, 12.0, t.text3, false, 0);
    }
    crate::ui_theme::draw_boot_log(atlas, batch, logs);
}

/// Màu + chữ cho màn hình khởi động vẽ bằng GDI (`horizon_threads::boot_paint`, trước khung hình wgpu đầu tiên).
pub struct BootColors {
    pub background: u32,
    pub text: u32,
    pub muted: u32,
    pub accent: u32,
    pub wordmark: String,
}

/// `None` khi không chạy từ launcher LunaClient (giữ màn hình khởi động gốc của Horizon).
pub fn boot_colors() -> Option<BootColors> {
    let cfg = super::loading_active()?;
    let t = theme::tokens(cfg.mode, cfg.dark);
    Some(BootColors {
        background: t.bg,
        text: t.text,
        muted: t.text3,
        accent: t.accent,
        wordmark: cfg.brand_name.to_uppercase(),
    })
}

/// Thanh tải khối vát giữa màn hình ở `y` (px thiết kế), dải CTA theo tiến độ.
fn bar(c: &mut Ctx<'_, ()>, vw: f32, y: f32, progress: f32) {
    let t = c.t;
    let bw = (vw * 0.5).min(460.0);
    let (bh, bx) = (9.0, (vw - bw) / 2.0);
    let corners = cut::TL | cut::BR;
    c.boxed([bx, y, bw, bh], corners, 3.0, Paint::Solid(t.panel), t.line2);
    let p = progress.clamp(0.0, 1.0);
    if p > 0.01 {
        c.paint([bx, y, bw * p, bh], corners, 3.0, Paint::cta(t));
    }
}
