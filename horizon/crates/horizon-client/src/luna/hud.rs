//! Ô HUD (PvP & HUD của Horizon, `pvp_hud`) và trình chỉnh HUD vẽ theo chủ đề Luna khi chạy từ launcher LunaClient:
//! hộp vát góc dưới-phải nền màu chủ đề (độ đục vẫn theo "Độ đục nền" người chơi chọn), viền mảnh, vạch màu nhấn bên
//! trái; phím đang giữ của Keystrokes tô màu nhấn. Không chạy từ launcher → mọi hàm trả `None`/`false`, Horizon vẽ như gốc.

use crate::hud::{HudAtlas, HudBatch};

use super::cut::{self, Paint, Pen};
use super::theme::{self, Tokens};
use super::ui::Ctx;

fn tokens() -> Option<&'static Tokens> {
    super::active().map(|c| theme::tokens(c.mode, c.dark))
}

/// Nền một ô HUD `[x, y, w, h]` (GUI px). `background` = màu nền Horizon tính từ độ đục người chơi (ARGB, chỉ dùng
/// alpha). Trả về false khi không có giao diện Luna (nơi gọi vẽ nền gốc).
pub fn panel(batch: &mut HudBatch, atlas: &HudAtlas, r: [f32; 4], background: u32) -> bool {
    let Some(t) = tokens() else { return false };
    let a = (background >> 24) as u8;
    let mut pen = Pen::new(batch, atlas);
    let cut = cut::cut_for(r[3]).min(4.0);
    pen.boxed(r, cut::BR, cut, theme::with_alpha(t.bg, a), theme::with_alpha(t.line, a.saturating_add(40)));
    let hair = pen.hair().max(1.0);
    pen.rect([r[0], r[1] + 1.0, hair, (r[3] - 2.0).max(0.0)], theme::with_alpha(t.accent, a.saturating_add(90)));
    true
}

/// Màu (ARGB) của phím đang giữ trong Keystrokes: (nền, chữ).
pub fn key_held() -> Option<(u32, u32)> {
    tokens().map(|t| (theme::with_alpha(t.accent, 0xD0), t.cta_ink))
}

/// Màu khung của trình chỉnh HUD (ARGB): (khung thường, khung đang chọn, đường gióng).
pub fn editor_colours() -> Option<(u32, u32, u32)> {
    tokens().map(|t| (theme::with_alpha(t.line2, 0xC0), t.accent, t.accent2))
}

/// Nút của trình chỉnh HUD kiểu Luna (GUI px). False khi không có giao diện Luna.
#[allow(clippy::too_many_arguments)]
pub fn editor_button(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    [x, y, w, h]: [f32; 4],
    label: &str,
    active: bool,
    hover: bool,
    primary: bool,
) -> bool {
    let Some(t) = tokens() else { return false };
    let mut c: Ctx<'_, ()> = Ctx::new(batch, atlas, 1.0, t, (0.0, 0.0));
    let r = [x, y, w, h];
    let op = if active { 1.0 } else { 0.45 };
    if primary && active {
        c.paint(r, cut::BR, 4.0, Paint::cta(t));
        if hover {
            c.fill(r, cut::BR, 4.0, theme::alpha(0xFFFF_FFFF, 0.14));
        }
    } else {
        c.fill(r, cut::BR, 4.0, theme::alpha(if hover { t.panel_hi } else { t.panel2 }, 0.92 * op));
        c.boxed(r, cut::BR, 4.0, Paint::Solid(0), theme::alpha(if hover { t.accent2 } else { t.line }, op));
    }
    let ink = if primary && active { t.cta_ink } else { theme::alpha(t.text, op) };
    let label = c.fit(label, 10.0, false, w - 8.0);
    c.text(&label, x + w / 2.0, y + h / 2.0, 10.0, ink, false, 0);
    true
}
