//! Màn hình chính Luna trên Horizon — chép bố cục của mod Java (`screen/DesignTitle.java`, đợt 19/11/2026) theo
//! ngôn ngữ launcher: thanh tiêu đề trên, hero trái (nhãn phụ, tên client cỡ lớn, nút lớn 2 tầng "Vào server" có ›››,
//! hàng nút, thẻ Discord), cột menu phải 204 px và thanh trạng thái dưới. Khung thiết kế 1280×720, phóng theo
//! `k = min(rộng/1280, cao/720)`.
//!
//! Chỉ thay phần VẼ và CÚ BẤM của `Mode::Main`: mỗi mục trả về mã nút gốc của `Title` (1 Chơi đơn, 2 Thoát,
//! 3 Tuỳ chọn, 4 Chơi mạng, 6 Ngôn ngữ, 7 Trợ năng, 9 Mod) để Horizon tự làm như khi bấm nút của nó; thêm
//! `Connect` (server ghim) và `OpenUri` (Discord).

use std::sync::Mutex;

use crate::hud::{HudAtlas, HudBatch};
use crate::lang;

use super::config::Config;
use super::cut::{self, Paint};
use super::theme::{self, Mode};
use super::ui::{self, Ctx, Hit};

const DW: f32 = 1280.0;
const DH: f32 = 720.0;
const TOP: f32 = 34.0;
const BOTTOM: f32 = 46.0;
const RAIL: f32 = 204.0;
/// Ảnh nền của pack luôn 1280×720.
const BG_ASPECT: f32 = 16.0 / 9.0;

/// Việc của một vùng bấm.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// Mã nút gốc của `Title::buttons` ở `Mode::Main`.
    Button(u8),
    /// Vào thẳng server.
    Join(String),
    /// Mở liên kết (Discord).
    Uri(String),
    /// Menu mod LunaClient (lớp phủ trên màn hình chính, `super::menu::open_over_title`).
    LunaMenu,
}

pub const SINGLEPLAYER: u8 = 1;
pub const QUIT: u8 = 2;
pub const OPTIONS: u8 = 3;
/// Nút "Multiplayer" gốc (`preset_buttons`: id 4). Id 5 là icon Bạn bè, không mở danh sách server.
pub const MULTIPLAYER: u8 = 4;
pub const LANGUAGE: u8 = 6;
pub const ACCESSIBILITY: u8 = 7;
pub const MODS: u8 = 9;

/// Vùng bấm của khung hình vừa vẽ (GUI px). Mutex chứ không thread_local: Horizon có thể vẽ và xử lý chuột ở
/// hai luồng khác nhau.
static HITS: Mutex<Vec<Hit<Act>>> = Mutex::new(Vec::new());

fn hits() -> std::sync::MutexGuard<'static, Vec<Hit<Act>>> {
    HITS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Cú bấm ở màn hình chính Luna (GUI px) → việc cần làm; `None` = bấm vào chỗ trống.
pub fn click(x: f32, y: f32) -> Option<Act> {
    hits()
        .iter()
        .rev()
        .find(|h| x >= h.rect[0] && x < h.rect[0] + h.rect[2] && y >= h.rect[1] && y < h.rect[1] + h.rect[3])
        .map(|h| h.act.clone())
}

struct Rail {
    label: String,
    sub: &'static str,
    glyph: &'static str,
    act: Act,
    quit: bool,
}

/// Chuỗi dịch của game, bỏ dấu "..." / "…" cuối (nút của Minecraft mở màn hình con, giao diện Luna thì không cần).
fn tr(key: &str, fallback: &str) -> String {
    let s = lang::get_or(key, fallback);
    s.trim_end().trim_end_matches("...").trim_end_matches('…').trim_end().to_owned()
}

fn rail_items() -> Vec<Rail> {
    let item = |label: String, sub, glyph, id| Rail { label, sub, glyph, act: Act::Button(id), quit: id == QUIT };
    vec![
        item("Vào nhanh".into(), "Danh sách server", "server", MULTIPLAYER),
        Rail { label: "Menu mod".into(), sub: "HUD, PvP, tiện ích Luna", glyph: "hud", act: Act::LunaMenu, quit: false },
        item("Mod".into(), "Mod Horizon đã cài", "mods", MODS),
        item(tr("options.language", "Language"), "Đổi ngôn ngữ game", "language", LANGUAGE),
        item("Trợ năng".into(), "Chữ, âm thanh, trợ năng", "accessibility", ACCESSIBILITY),
        item(tr("menu.options", "Options"), "Đồ hoạ, âm thanh, phím", "settings", OPTIONS),
        item("Thoát game".into(), "Hẹn gặp lại!", "logout", QUIT),
    ]
}

/// Vẽ màn hình chính Luna. `mouse` = chuột (GUI px); nền panorama (Simple) đã được game vẽ trước.
pub fn draw(cfg: &Config, atlas: &HudAtlas, batch: &mut HudBatch, mouse: (f32, f32)) {
    let (w, h) = (batch.width, batch.height);
    let k = (w / DW).min(h / DH).max(0.01);
    let t = theme::tokens(cfg.mode, cfg.dark);
    let mut c = Ctx::new(batch, atlas, k, t, mouse);
    let (vw, vh) = (w / k, h / k);

    background(&mut c, cfg, w, h);

    let hero_w = vw - RAIL;
    // Veil của hero: nền đậm ở mép trái mờ dần sang phải, giữ ảnh nền rõ phía phải.
    let bg = t.bg;
    c.paint(
        [0.0, TOP, hero_w * 0.38, vh - TOP - BOTTOM],
        0,
        0.0,
        Paint::Horizontal(theme::with_alpha(bg, 0xEB), theme::with_alpha(bg, 0xCF), theme::with_alpha(bg, 0xB3)),
    );
    c.paint(
        // Kéo dài tới 86 % và nhạt hẳn về 0: dừng ở alpha 5 % thì nền sáng hiện một vệt dọc ở mép dải.
        [hero_w * 0.38, TOP, hero_w * 0.48, vh - TOP - BOTTOM],
        0,
        0.0,
        Paint::Horizontal(theme::with_alpha(bg, 0xB3), theme::with_alpha(bg, 0x48), theme::with_alpha(bg, 0x00)),
    );
    // Lưới mảnh + chữ thập.
    let hair = c.hair();
    let mut gx = 96.0;
    while gx < hero_w * 0.62 {
        c.fill([gx, TOP, hair, vh - TOP - BOTTOM], 0, 0.0, theme::alpha(t.grid, 0.35));
        gx += 96.0;
    }
    c.cross(hero_w - 40.0, TOP + 40.0, theme::alpha(t.accent2, 0.7));
    c.cross(hero_w * 0.55, vh - BOTTOM - 36.0, theme::alpha(t.accent, 0.6));

    mascot(&mut c, cfg, hero_w, vh);
    hero(&mut c, cfg, hero_w, vh);
    top_bar(&mut c, cfg, vw);
    rail_column(&mut c, cfg, vw, vh);
    bottom_bar(&mut c, cfg, vw, vh);

    // Con trỏ hình bàn tay khi ở trên vùng bấm được.
    let (mx, my) = mouse;
    let hot = c.hits.iter().any(|h| mx >= h.rect[0] && mx < h.rect[0] + h.rect[2] && my >= h.rect[1] && my < h.rect[1] + h.rect[3]);
    crate::widgets::widget_cursor(hot, true);
    *hits() = std::mem::take(&mut c.hits);
}

/// Bỏ vùng bấm cũ (rời màn hình chính).
pub fn forget() {
    hits().clear();
}

fn background(c: &mut Ctx<'_, Act>, cfg: &Config, w: f32, h: f32) {
    let t = c.t;
    let full = [0.0, 0.0, w, h];
    let drawn = match cfg.mode {
        Mode::Simple => true, // panorama của game
        Mode::Synth80 => c.cover_picture("lunaclient:gui/title/synth_horizon", BG_ASPECT, full, 0xFFFF_FFFF),
        Mode::Cute => c.cover_picture("lunaclient:gui/title/night_pool", BG_ASPECT, full, 0xFFFF_FFFF),
        Mode::Arcana => c.cover_picture("lunaclient:gui/title/arcana_banner", BG_ASPECT, full, 0xFFFF_FFFF),
    };
    if !drawn {
        // Thiếu ảnh (chưa có resource pack): phủ màu nền lên panorama.
        c.batch.fill(c.atlas, 0.0, 0.0, w, h, theme::hud(theme::with_alpha(t.bg, 0xC8)));
    }
    if !t.dark {
        // Nền sáng: phủ nhẹ màu nền để ảnh tối không lấn chữ đậm.
        c.batch.fill(c.atlas, 0.0, 0.0, w, h, theme::hud(theme::with_alpha(t.bg, 0x40)));
    }
}

/// Aurora chibi (Cute) đứng phía phải hero, sau chữ.
fn mascot(c: &mut Ctx<'_, Act>, cfg: &Config, hero_w: f32, vh: f32) {
    if cfg.mode == Mode::Cute {
        let s = 330f32.min(vh - TOP - BOTTOM - 40.0);
        c.contain("lunaclient:gui/title/chibi_welcome", [hero_w - s - 30.0, vh - BOTTOM - s - 6.0, s, s]);
    }
}

fn eyebrow(c: &mut Ctx<'_, Act>, s: &str, x: f32, cy: f32, color: u32) -> f32 {
    let h = c.hair().max(1.0);
    c.fill([x, cy - 0.5, 18.0, h], 0, 0.0, color);
    26.0 + c.spaced(&s.to_uppercase(), x + 26.0, cy, 10.0, color, true, 2.2)
}

const BTN_GLYPH: f32 = 15.0;
const BTN_GAP: f32 = 8.0;
const BTN_PAD: f32 = 16.0;

/// Nút `.btn`: vát dưới-phải, viền mảnh; rê chuột → lớp màu trượt từ trái + viền cyan.
#[allow(clippy::too_many_arguments)]
fn btn(c: &mut Ctx<'_, Act>, id: &str, r: [f32; 4], label: &str, glyph: Option<&str>, size: f32, enabled: bool, act: Act) {
    let t = c.t;
    let hot = enabled && c.hit(r, label, act);
    let hv = ui::anim(&format!("title:{id}"), hot, 0.45);
    let cut = 7.0;
    let op = if enabled { 1.0 } else { 0.45 };
    c.fill(r, cut::BR, cut, theme::alpha(t.panel2, op * 0.92));
    c.reveal(r, cut::BR, cut, Paint::Solid(t.panel_hi), 0.0, hv);
    c.boxed(r, cut::BR, cut, Paint::Solid(0), theme::alpha(theme::mix(t.line, t.accent2, hv), op));
    let ink = theme::alpha(t.text, op);
    let [x, y, w, h] = r;
    let icon = if glyph.is_some() { BTN_GLYPH + BTN_GAP } else { 0.0 };
    // Không vừa thì thu nhỏ trước (font Unicode rộng hơn), vẫn không vừa mới cắt "…".
    let room = w - BTN_PAD - icon;
    let size = c.shrink(label, size, false, room, 10.0, 1.0);
    let label = c.fit(label, size, false, room);
    let tw = c.text_w(&label, size, false);
    let x0 = x + (w - (icon + tw)) / 2.0;
    if let Some(g) = glyph {
        c.glyph(g, x0, y + (h - BTN_GLYPH) / 2.0, BTN_GLYPH, ink);
    }
    c.text(&label, x0 + icon, y + h / 2.0, size, ink, false, -1);
}

/// Nút lớn 2 tầng `.jb`: dải CTA phủ kín, rê chuột thì CTA trượt sang phải lộ nền tối; dòng nhỏ in hoa trên,
/// chữ đậm dưới, ››› chạy vòng ở mép phải.
fn jb(c: &mut Ctx<'_, Act>, r: [f32; 4], small: &str, big: &str, act: Act) {
    let t = c.t;
    let hot = c.hit(r, big, act);
    let hv = ui::anim("title:jb", hot, 0.6);
    let cut = 12.0;
    c.boxed(r, cut::BR, cut, Paint::Solid(t.panel_hi), t.accent);
    if hv < 0.999 {
        c.reveal(r, cut::BR, cut, Paint::cta(t), hv, 1.0);
    }
    let ink = theme::mix(t.cta_ink, t.text, hv);
    let [x, y, w, h] = r;
    let mut sm = small.to_uppercase();
    let (mut sm_size, mut sm_sp) = (9.5f32, 2.4f32);
    while sm_size > 8.0 && c.spaced_w(&sm, sm_size, true, sm_sp) > w - 90.0 {
        sm_size -= 0.5;
        sm_sp = (sm_sp - 0.4).max(1.0);
    }
    while sm.chars().count() > 4 && c.spaced_w(&sm, sm_size, true, sm_sp) > w - 90.0 {
        let keep: String = sm.chars().take(sm.chars().count().saturating_sub(2)).collect();
        sm = format!("{}…", keep.trim_end().trim_end_matches('…'));
    }
    c.spaced(&sm, x + 22.0, y + h / 2.0 - 11.0, sm_size, theme::alpha(ink, 0.8), true, sm_sp);
    let big = c.fit(big, 19.0, true, w - 90.0);
    c.text(&big, x + 22.0, y + h / 2.0 + 8.0, 19.0, ink, true, -1);
    // ››› : ba mũi tên sáng lần lượt như sóng chạy sang phải.
    let clock = ui::clock();
    for i in 0..3 {
        let phase = (clock * 1.2 - i as f32 * 0.2).rem_euclid(1.0);
        let a = 0.25 + 0.75 * (phase * std::f32::consts::PI).sin().max(0.0);
        c.text("›", x + w - 50.0 + i as f32 * 9.0, y + h / 2.0, 24.0, theme::alpha(ink, a), true, -1);
    }
}

fn hero(c: &mut Ctx<'_, Act>, cfg: &Config, hero_w: f32, vh: f32) {
    let t = c.t;
    let x = (hero_w * 0.07).clamp(56.0, 96.0);
    let content_h = 22.0 + 74.0 + 30.0 + 26.0 + 62.0 + 12.0 + 40.0 + 14.0 + 66.0;
    let mut y = TOP + ((vh - TOP - BOTTOM - content_h) / 2.0).max(24.0);

    eyebrow(c, "A Minecraft Client", x, y + 6.0, t.accent2_ink);
    y += 22.0;
    // Tên client cỡ lớn + khối màu bên trái.
    let brand = cfg.brand_name.to_uppercase();
    c.fill([x, y + 8.0, 6.0, 52.0], 0, 0.0, t.accent);
    let bsize = c.fit_spaced(&brand, 54.0, true, 3.0, hero_w - x - 60.0);
    let bw = c.spaced(&brand, x + 20.0, y + 36.0, bsize, t.text, true, 3.0);
    y += 74.0;
    // Vạch nhấn đôi dưới tên.
    c.fill([x + 20.0, y - 4.0, 64.0, 3.0], 0, 0.0, t.accent);
    c.fill([x + 88.0, y - 4.0, 32.0, 3.0], 0, 0.0, t.accent2);
    c.rule(x + 126.0, (x + 160.0).max(x + 20.0 + bw), y - 3.0);
    y += 8.0;
    let tagline = c.fit("Dưới ánh trăng, mọi cuộc phiêu lưu đều bắt đầu…", 14.0, false, hero_w - x - 60.0);
    c.text(&tagline, x + 20.0, y + 8.0, 14.0, t.text2, false, -1);
    y += 30.0;

    let col_w = 420f32.min(hero_w - x - 40.0);
    let multiplayer = tr("menu.multiplayer", "Multiplayer");
    match cfg.main_server() {
        Some(sv) => {
            let name = if sv.name.trim().is_empty() { sv.address.clone() } else { sv.name.clone() };
            jb(c, [x, y, col_w, 62.0], &format!("Vào server · {}", sv.address), &name, Act::Join(sv.address.clone()));
        }
        None => jb(c, [x, y, col_w, 62.0], "Chơi mạng", &multiplayer, Act::Button(MULTIPLAYER)),
    }
    y += 62.0 + 12.0;

    let bw3 = (col_w - 12.0) / 3.0;
    let single = tr("menu.singleplayer", "Singleplayer");
    let options = tr("menu.options", "Options");
    // Cả hàng cùng một cỡ chữ: cỡ lớn nhất mà cả 3 nhãn đều vừa. Chữ phóng theo bội số điểm ảnh nên thiếu vài px là
    // rơi hẳn một bậc → nếu bỏ icon mà giữ được bậc chữ to hơn thì cả hàng bỏ icon.
    let labels = [&single, &multiplayer, &options];
    let row_size = |c: &Ctx<'_, Act>, room: f32| {
        labels.iter().map(|l| c.shrink(l, 14.0, false, room, 10.0, 1.0)).fold(14.0f32, f32::min)
    };
    let with_icon = row_size(c, bw3 - BTN_PAD - BTN_GLYPH - BTN_GAP);
    let bare = row_size(c, bw3 - BTN_PAD);
    let icons = c.unit(bare) <= c.unit(with_icon);
    let size = if icons { with_icon } else { bare };
    let g = |name| icons.then_some(name);
    btn(c, "single", [x, y, bw3, 40.0], &single, g("profile"), size, true, Act::Button(SINGLEPLAYER));
    btn(c, "multi", [x + bw3 + 6.0, y, bw3, 40.0], &multiplayer, g("friends"), size, true, Act::Button(MULTIPLAYER));
    let ox = x + (bw3 + 6.0) * 2.0;
    btn(c, "options", [ox, y, col_w - (bw3 + 6.0) * 2.0, 40.0], &options, g("settings"), size, true, Act::Button(OPTIONS));
    y += 40.0 + 14.0;

    // Thẻ Discord (chưa có link → danh sách server): .card vát trên-phải, ô icon, tiêu đề, mô tả, mũi tên.
    let discord = !cfg.discord_url.trim().is_empty();
    let act = if discord { Act::Uri(cfg.discord_url.clone()) } else { Act::Button(MULTIPLAYER) };
    let ch = 66.0;
    let card = [x, y, col_w, ch];
    let card_title = if discord { cfg.discord_label.as_str() } else { "Danh sách server" };
    let hot = c.hit(card, card_title, act);
    let hv = ui::anim("title:card", hot, 0.16);
    c.boxed(card, cut::TR, 12.0, Paint::Solid(theme::alpha(t.panel, 0.9)), theme::mix(t.line, t.accent2, hv * 0.7));
    c.fill([x, y, 22.0 + 18.0 * hv, 2.0], 0, 0.0, t.accent);
    c.boxed([x + 14.0, y + 13.0, 40.0, 40.0], cut::BR, 7.0, Paint::Solid(t.accent_soft), theme::alpha(t.accent, 0.5));
    c.glyph(if discord { "chat" } else { "server" }, x + 24.0, y + 23.0, 20.0, t.accent_ink);
    let room = col_w - 68.0 - 44.0;
    let title = c.fit(card_title, 15.0, true, room);
    c.text(&title, x + 68.0, y + 25.0, 15.0, t.text, true, -1);
    let sub = if discord { "Nhận thông báo · Kết bạn · Hỗ trợ" } else { "Chọn server rồi vào" };
    let sub = c.fit(sub, 12.0, false, room);
    c.text(&sub, x + 68.0, y + 45.0, 12.0, t.text2, false, -1);
    c.glyph("chevron_right", x + col_w - 32.0 + 4.0 * hv, y + ch / 2.0 - 7.0, 14.0, theme::mix(t.text3, t.accent2_ink, hv));
}

/// Thanh tiêu đề 34 px: logo + tên client / phiên bản game; bên phải: tên người chơi.
fn top_bar(c: &mut Ctx<'_, Act>, cfg: &Config, vw: f32) {
    let t = c.t;
    c.fill([0.0, 0.0, vw, TOP], 0, 0.0, theme::alpha(t.bg2, 0.86));
    let hair = c.hair();
    c.fill([0.0, TOP - hair, vw, hair], 0, 0.0, t.line);
    logo(c, cfg, [12.0, 7.0, 20.0, 20.0]);
    let x = 40.0 + c.spaced(&cfg.brand_name.to_uppercase(), 40.0, TOP / 2.0, 12.0, t.text, true, 1.6);
    c.fill([x + 12.0, 11.0, hair, 12.0], 0, 0.0, t.line2);
    c.text(&format!("Minecraft {} · Horizon", horizon_core::VANILLA_VERSION), x + 24.0, TOP / 2.0, 12.0, t.text2, false, -1);

    if !cfg.player_name.is_empty() {
        let name = c.fit(&cfg.player_name, 12.0, false, 150.0);
        let nw = c.text_w(&name, 12.0, false) + 46.0;
        let ax = vw - RAIL - 12.0 - nw;
        c.boxed([ax, 5.0, nw, 24.0], cut::BR, 6.0, Paint::Solid(t.panel2), t.line);
        c.fill([ax + 6.0, 10.0, 14.0, 14.0], 0, 0.0, t.accent_soft);
        c.glyph("profile", ax + 8.0, 12.0, 10.0, t.accent_ink);
        c.text(&name, ax + 28.0, TOP / 2.0, 12.0, t.text, false, -1);
    }
}

/// Logo client (`lunaclient:gui/title/logo`, Synth 80 dùng logo pha lê); thiếu pack → hình thoi màu nhấn.
fn logo(c: &mut Ctx<'_, Act>, cfg: &Config, r: [f32; 4]) {
    let name = if cfg.mode == Mode::Synth80 && c.has("lunaclient:gui/title/synth_crystal") {
        "lunaclient:gui/title/synth_crystal"
    } else {
        "lunaclient:gui/title/logo"
    };
    if !c.contain(name, r) {
        let accent = c.t.accent;
        c.diamond(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0, r[2] * 0.7, accent);
    }
}

/// Cột menu bên phải (rộng 204): logo + tên client + chủ đề, các mục có icon + dòng phụ.
fn rail_column(c: &mut Ctx<'_, Act>, cfg: &Config, vw: f32, vh: f32) {
    let t = c.t;
    let (rx, ry, rh) = (vw - RAIL, TOP, vh - TOP - BOTTOM);
    c.fill([rx, ry, RAIL, rh], 0, 0.0, theme::alpha(t.rail, 0.9));
    let hair = c.hair();
    c.fill([rx, ry, hair, rh], 0, 0.0, t.line);

    // Khối thương hiệu.
    let ly = ry + 18.0;
    logo(c, cfg, [rx + 18.0, ly, 44.0, 44.0]);
    let (a, b) = ui::brand_parts(&cfg.brand_name);
    let brand_max = RAIL - 72.0 - 10.0;
    let mut bs = 17.0f32;
    while bs > 10.0
        && c.text_w(&a, bs, true) + if b.is_empty() { 0.0 } else { 5.0 + c.text_w(&b, bs, false) } > brand_max
    {
        bs -= 1.0;
    }
    c.text(&a, rx + 72.0, ly + 16.0, bs, t.text, true, -1);
    if !b.is_empty() {
        let aw = c.text_w(&a, bs, true);
        c.text(&b, rx + 72.0 + aw + 5.0, ly + 16.0, bs, t.text2, false, -1);
    }
    let shade = if t.dark { " · tối" } else { " · sáng" };
    let theme_name = format!("{}{}", cfg.mode.label(), shade).to_uppercase();
    let room = RAIL - 72.0 - 8.0;
    let mut sp = 1.6f32;
    while sp > 0.4 && c.spaced_w(&theme_name, 10.5, true, sp) > room {
        sp -= 0.4;
    }
    let mut theme_name = theme_name;
    while theme_name.chars().count() > 3 && c.spaced_w(&theme_name, 10.5, true, sp) > room {
        let keep: String = theme_name.chars().take(theme_name.chars().count() - 2).collect();
        theme_name = format!("{}…", keep.trim_end().trim_end_matches('…'));
    }
    c.spaced(&theme_name, rx + 72.0, ly + 34.0, 10.5, t.accent2_ink, true, sp);
    c.rule(rx + 14.0, rx + RAIL - 14.0, ly + 58.0);

    // Các mục.
    let items = rail_items();
    let mut item_h = 40.0f32;
    let iy = ly + 70.0;
    let avail = ry + rh - 10.0 - iy;
    if items.len() as f32 * item_h > avail {
        item_h = (avail / items.len() as f32).max(30.0);
    }
    for (i, it) in items.into_iter().enumerate() {
        let y = iy + i as f32 * item_h;
        let row = [rx + 1.0, y, RAIL - 2.0, item_h - 2.0];
        let hot = c.hit(row, &it.label, it.act.clone());
        let hv = ui::anim(&format!("title:rail{i}"), hot, 0.45);
        c.reveal(row, 0, 0.0, Paint::Solid(t.panel_hi), 0.0, hv);
        if hv > 0.001 {
            c.fill([rx + 1.0, y + (item_h - 2.0) / 2.0 * (1.0 - hv), 2.0, (item_h - 2.0) * hv], 0, 0.0, t.accent);
        }
        let ink = if it.quit { theme::mix(t.text2, t.danger, hv) } else { theme::mix(t.text, t.accent_ink, hv) };
        let bx = 26.0;
        let by = y + (item_h - 2.0 - bx) / 2.0;
        let edge = theme::mix(t.line, if it.quit { t.danger } else { t.accent }, hv);
        c.boxed([rx + 16.0, by, bx, bx], cut::BR, 5.0, Paint::Solid(t.panel2), edge);
        c.glyph(it.glyph, rx + 22.0, by + 6.0, 14.0, ink);
        let two_lines = item_h >= 36.0;
        let lw = RAIL - 52.0 - 10.0;
        let label = c.fit(&it.label, 13.5, false, lw);
        let ly = if two_lines { y + item_h / 2.0 - 8.0 } else { y + (item_h - 2.0) / 2.0 };
        c.text(&label, rx + 52.0 + 3.0 * hv, ly, 13.5, ink, false, -1);
        if two_lines {
            let ss = c.shrink(it.sub, 10.5, false, lw, 10.0, 0.5);
            let sub = c.fit(it.sub, ss, false, lw);
            c.text(&sub, rx + 52.0 + 3.0 * hv, y + item_h / 2.0 + 7.0, ss, t.text3, false, -1);
        }
    }
}

/// Thanh trạng thái dưới 46 px: phiên bản (trái), dải chữ chạy ở giữa, ghi chú (phải).
fn bottom_bar(c: &mut Ctx<'_, Act>, cfg: &Config, vw: f32, vh: f32) {
    let t = c.t;
    let y = vh - BOTTOM;
    c.fill([0.0, y, vw, BOTTOM], 0, 0.0, theme::alpha(t.bg2, 0.9));
    let hair = c.hair();
    c.fill([0.0, y, vw, hair], 0, 0.0, t.line);
    let cy = y + BOTTOM / 2.0;
    c.diamond(20.0, cy, 6.0, t.success);
    let launcher = cfg.launcher_version.split('+').next().unwrap_or_default();
    let ver = format!("{} {}  ·  Horizon {}", cfg.brand_name, launcher, horizon_core::VANILLA_VERSION);
    let mut note = "Không liên kết với Mojang hay Microsoft";
    // Màn hình hẹp / font Unicode rộng: ghi chú bên phải nhường chỗ trước, rồi mới cắt dòng phiên bản.
    let mut nw = c.text_w(note, 11.0, false);
    if 32.0 + c.text_w(&ver, 12.0, false) + 30.0 + nw > vw - 16.0 {
        note = "";
        nw = 0.0;
    }
    let ver = c.fit(&ver, 12.0, false, vw - 48.0 - nw);
    let vw0 = c.text(&ver, 32.0, cy, 12.0, t.text2, false, -1);
    if !note.is_empty() {
        c.text(note, vw - 16.0, cy, 11.0, t.text3, false, 1);
    }

    // Dải chữ chạy (Marquee của launcher) giữa hai cụm chữ.
    let (m0, m1) = (32.0 + vw0 + 40.0, vw - 16.0 - nw - 40.0);
    if m1 - m0 > 120.0 {
        let server = cfg.main_server().map(|s| format!("{}  ✦", s.address.to_uppercase())).unwrap_or_default();
        let unit = format!("  {}  ✦  A MINECRAFT CLIENT  ✦  {server}", cfg.brand_name.to_uppercase());
        let uw = c.spaced_w(&unit, 10.0, true, 2.0);
        if uw > 0.0 {
            let off = (ui::clock() * 30.0).rem_euclid(uw);
            let start = c.batch.vertices.len();
            let mut mx0 = m0 - off;
            while mx0 < m1 {
                c.spaced(&unit, mx0, cy, 10.0, theme::alpha(t.text3, 0.55), true, 2.0);
                mx0 += uw;
            }
            let k = c.k;
            let bottom = c.batch.height;
            c.batch.clip_since(start, m0 * k, y * k, m1 * k, bottom);
        }
    }
}
