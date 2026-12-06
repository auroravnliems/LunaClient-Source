//! Menu mod LunaClient trên Horizon (Right Shift trong thế giới) — chép bố cục `screen/ModMenuScreen.java` của mod
//! Java theo ngôn ngữ launcher: thanh tiêu đề, lưới thẻ (icon, tên, TUỲ CHỈNH, BẬT/TẮT) có chip lọc + tìm kiếm, trang
//! tuỳ chỉnh từng mục, cột menu phải (Mod / Cài đặt, CHỈNH HUD) và thanh trạng thái dưới. Khung thiết kế 1280×720.
//!
//! Phần lớn tính năng là của Horizon (`crate::pvp::Opt`, `extras`, cài đặt gốc): menu chỉ đọc/ghi `Settings` rồi để
//! game lưu `horizon-extras.txt` như trang PvP & HUD của Horizon. Tính năng riêng Luna lưu ở [`super::mods`].
//! Mục bị chủ server/brand tắt (`disabledModules`) hiện "SERVER KHOÁ" và bị ép tắt ([`enforce`]).

use std::sync::{LazyLock, Mutex, MutexGuard};

use crate::hud::{HudAtlas, HudBatch};
use crate::lang;
use crate::pvp::{Colour, Opt};
use crate::settings::Settings;

use super::config::Config;
use super::cut::{self, Paint};
use super::mods;
use super::theme::{self, Mode};
use super::ui::{self, Ctx, Hit};

const DW: f32 = 1280.0;
const DH: f32 = 720.0;
const TITLE_H: f32 = 40.0;
const FOOT_H: f32 = 32.0;
const RAIL: f32 = 216.0;
const CARD_H: f32 = 150.0;
const CARD_MIN_W: f32 = 196.0;
const GAP: f32 = 12.0;
const ROW_H: f32 = 44.0;
/// Cỡ chữ thường / nhỏ (px thiết kế; chữ phóng theo bội số điểm ảnh, xem `Ctx::unit`).
const FS: f32 = 13.0;
const FS_SMALL: f32 = 12.0;
const SEARCH_MAX: usize = 32;

// ---------------------------------------------------------------------------------------------- danh mục

/// Một dòng trong trang tuỳ chỉnh.
#[derive(Clone, Copy)]
enum Row {
    /// Tuỳ chọn của Horizon: công tắc nếu `Opt::switch` có giá trị, không thì nút ‹ giá trị ›.
    Opt(Opt),
    /// Công tắc tuỳ ý.
    Switch(&'static str, fn(&Settings) -> bool, fn(&mut Settings)),
    /// Nút ‹ giá trị ›: nhãn, giá trị, lùi, tiến.
    Stepper(&'static str, fn(&Settings) -> String, fn(&mut Settings), fn(&mut Settings)),
    /// Nút làm một việc.
    Action(&'static str, &'static str, Act),
    /// Nhãn + giá trị chỉ đọc.
    Info(&'static str, fn(&Settings) -> String),
    /// Dòng ghi chú.
    Note(&'static str),
    /// Góc màn hình của ô HUD Luna `id` ([`super::widgets`]).
    Corner(&'static str),
    /// Chỗ đặt danh sách đài Radio (lúc vẽ thành các dòng [`Row::Station`] hoặc dòng trạng thái tải).
    Stations,
    /// Đài thứ `i` của nhóm đang xem ([`super::media`]): bấm để phát.
    Station(usize),
}

/// Bật/tắt của một mục đọc ghi ở đâu.
enum Backing {
    /// Công tắc chính là một `Opt` của Horizon.
    Opt(Opt),
    Fn(fn(&Settings) -> bool, fn(&mut Settings)),
    /// Tính năng riêng Luna `id` (cờ trong `lunaclient-mods.json`) + giá trị khi người chơi chưa chọn.
    Luna(&'static str, bool),
}

/// Một thẻ trong lưới.
pub struct Item {
    /// Id giống mod Java (`features/Feature.java`) khi là cùng tính năng — `disabledModules` dùng chung.
    pub id: &'static str,
    pub title: &'static str,
    pub desc: &'static str,
    glyph: &'static str,
    /// Icon mod của bộ asset (`lunaclient:gui/mod/<tên>`, chủ đề Cute); trống = dùng glyph.
    kit: &'static str,
    pub hud: bool,
    pub pvp: bool,
    backing: Backing,
    rows: Vec<Row>,
}

impl Item {
    pub fn on(&self, s: &Settings) -> bool {
        match &self.backing {
            Backing::Opt(o) => o.switch(&s.extras.pvp).unwrap_or(false),
            Backing::Fn(get, _) => get(s),
            Backing::Luna(id, default) => mods::on(id, *default),
        }
    }

    fn flip(&self, s: &mut Settings) {
        match &self.backing {
            Backing::Opt(o) => o.cycle(&mut s.extras.pvp, false),
            Backing::Fn(_, flip) => flip(s),
            Backing::Luna(id, default) => mods::set(id, !mods::on(id, *default)),
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn opt(id: &'static str, title: &'static str, desc: &'static str, glyph: &'static str, kit: &'static str, hud: bool,
    pvp: bool, main: Opt, rows: &[Opt]) -> Item {
    Item { id, title, desc, glyph, kit, hud, pvp, backing: Backing::Opt(main), rows: rows.iter().map(|&o| Row::Opt(o)).collect() }
}

#[allow(clippy::too_many_arguments)]
fn func(id: &'static str, title: &'static str, desc: &'static str, glyph: &'static str, kit: &'static str, hud: bool,
    pvp: bool, get: fn(&Settings) -> bool, flip: fn(&mut Settings), rows: Vec<Row>) -> Item {
    Item { id, title, desc, glyph, kit, hud, pvp, backing: Backing::Fn(get, flip), rows }
}

/// Ô HUD riêng của Luna: bật/tắt + chọn góc (kéo vị trí bằng CHỈNH HUD).
fn luna_widget(id: &'static str, title: &'static str, desc: &'static str, glyph: &'static str, kit: &'static str,
    pvp: bool) -> Item {
    Item { id, title, desc, glyph, kit, hud: true, pvp, backing: Backing::Luna(id, false), rows: vec![Row::Corner(id)] }
}

/// Tắt thẻ Radio (hoặc server khoá) thì tắt luôn đài đang phát.
fn radio_flip(_: &mut Settings) {
    let on = !mods::on("radio", false);
    mods::set("radio", on);
    if !on {
        super::media::stop();
    }
}

/// Danh sách đài lúc vẽ: các dòng đài, hoặc dòng trạng thái (+ TẢI LẠI khi lỗi).
fn station_rows() -> Vec<Row> {
    use super::media;
    media::ensure_list();
    if media::list_status().is_some() {
        let mut rows = vec![Row::Info("Danh sách đài", |_| media::list_status().unwrap_or_default())];
        if media::list_failed() {
            rows.push(Row::Action("Tải lại danh sách đài", "TẢI LẠI", Act::Do(|_| media::reload_list())));
        }
        return rows;
    }
    (0..media::station_count()).map(Row::Station).collect()
}

fn luna_loading(_: &Settings) -> bool {
    mods::on("loadingscreen", true)
}

static ITEMS: LazyLock<Vec<Item>> = LazyLock::new(|| {
    use Opt::*;
    vec![
        // --- Ô HUD (kéo vị trí bằng CHỈNH HUD)
        opt("fps", "FPS", "Số khung hình mỗi giây", "fps", "fps", true, false, HudFps, &[HudFpsCorner]),
        opt("cps", "CPS", "Số lần click mỗi giây (trái | phải)", "cps", "cps", true, false, HudCps, &[HudCpsCorner]),
        opt("coords", "Toạ độ", "Vị trí khối và hướng đang nhìn, như F3", "map", "coordinates", true, false, HudCoords,
            &[HudCoordsCorner]),
        opt("keystrokes", "Keystrokes", "Hiện phím W A S D, chuột, Space (kèm CPS)", "gamepad", "keystrokes", true, false,
            HudKeys, &[HudKeysCorner]),
        opt("armor", "Giáp", "Giáp đang mặc và độ bền từng món", "shield", "armorstatus", true, false, HudArmour,
            &[HudArmourCorner, HudArmourPercent]),
        opt("potions", "Hiệu ứng", "Hiệu ứng thuốc, cấp và thời gian còn lại", "bolt", "potion_effects", true, false,
            HudEffects, &[HudEffectsCorner]),
        opt("ping", "Ping", "Độ trễ tới server (chỉ khi chơi mạng)", "server", "ping", true, false, HudPing,
            &[HudPingCorner]),
        opt("clock", "Đồng hồ", "Giờ thực trên máy", "clock", "clock", true, false, HudClock, &[HudClockCorner]),
        opt("serverip", "Địa chỉ server", "Server đang chơi (chỉ khi chơi mạng)", "server", "", true, false, HudServer,
            &[HudServerCorner]),
        opt("speed", "Tốc độ", "Tốc độ di chuyển trên mặt đất (khối/giây)", "sprint", "", true, false, HudSpeed,
            &[HudSpeedCorner]),
        opt("combo", "Combo", "Số đòn trúng liên tiếp mà chưa bị đánh lại", "sword", "combo", true, true, HudCombo,
            &[HudComboCorner]),
        opt("reach", "Khoảng cách đánh", "Khoảng cách tới đối thủ ở đòn vừa trúng (chỉ đo, không đổi tầm đánh)",
            "view_angles", "reach_display", true, true, HudReach, &[HudReachCorner]),
        opt("pvpitems", "Đếm vật phẩm", "Món đang cầm còn bao nhiêu trong túi (cầm cung/nỏ thì đếm tên)", "list",
            "inventory_mod", true, true, HudHeld, &[HudHeldCorner]),
        luna_widget("direction", "La bàn", "Hướng đang nhìn (Bắc, Đông, Nam, Tây) và số độ", "map", "direction_hud",
            false),
        luna_widget("memory", "RAM", "Bộ nhớ game đang dùng", "monitor", "memory", false),
        luna_widget("daycounter", "Đếm ngày", "Ngày thứ bao nhiêu trong thế giới", "calendar", "", false),
        luna_widget("packdisplay", "Resource pack", "Resource pack đang dùng", "image", "pack_organizer", false),
        luna_widget("food", "Độ no", "Độ no và độ bão hoà (game gốc giấu số bão hoà)", "heart", "saturation", true),
        luna_widget("sprint", "Trạng thái chạy", "Hiện khi đang chạy / ngồi / bay (kèm \"bật sẵn\")", "sprint",
            "toggle_sneak", false),
        Item {
            id: "totempops",
            title: "Đếm Totem",
            desc: "Đối thủ đã nổ bao nhiêu Totem (ô HUD, báo trong chat)",
            glyph: "star",
            kit: "totem_counter",
            hud: true,
            pvp: true,
            backing: Backing::Luna("totempops", true),
            rows: vec![
                Row::Corner("totempops"),
                Row::Switch("Báo trong chat", |_| super::extras::totem_chat(), |_| {
                    mods::set("totemChat", !super::extras::totem_chat())
                }),
            ],
        },
        Item {
            id: "stopwatch",
            title: "Bấm giờ",
            desc: "Đồng hồ bấm giờ: J bắt đầu / dừng, K đặt lại",
            glyph: "clock",
            kit: "clock",
            hud: true,
            pvp: false,
            backing: Backing::Luna("stopwatch", false),
            rows: vec![
                Row::Corner("stopwatch"),
                Row::Info("Phím bắt đầu / dừng", |_| "J".to_owned()),
                Row::Info("Phím đặt lại", |_| "K".to_owned()),
            ],
        },
        // --- Camera
        Item {
            id: "zoom",
            title: "Zoom",
            desc: "Giữ C để phóng to, cuộn chuột khi đang giữ để chỉnh mức",
            glyph: "search",
            kit: "zoom",
            hud: false,
            pvp: false,
            backing: Backing::Luna("zoom", true),
            rows: vec![
                Row::Stepper(
                    "Mức phóng",
                    |_| format!("{}x", super::camera::zoom_factor()).replace('.', ","),
                    |_| super::camera::set_zoom_factor(super::camera::zoom_step(super::camera::zoom_factor(), false)),
                    |_| super::camera::set_zoom_factor(super::camera::zoom_step(super::camera::zoom_factor(), true)),
                ),
                Row::Switch("Phóng mượt", |_| super::camera::smooth_zoom(), |_| {
                    mods::set("smoothZoom", !super::camera::smooth_zoom())
                }),
                Row::Info("Phím giữ", |_| "C".to_owned()),
            ],
        },
        Item {
            id: "freelook",
            title: "Freelook",
            desc: "Giữ Alt trái để xoay camera nhìn quanh nhân vật mà người không xoay",
            glyph: "eye",
            kit: "freelook",
            hud: false,
            pvp: false,
            backing: Backing::Luna("freelook", true),
            rows: vec![
                Row::Info("Phím giữ", |_| "Alt trái".to_owned()),
                Row::Note("Một số server cấm freelook — chủ server có thể khoá mục này."),
            ],
        },
        Item {
            id: "rewind",
            title: "Rewind",
            desc: "Luôn giữ 30 giây vừa chơi; bấm F7 để lưu lại, xem lại trong Replay Studio",
            glyph: "refresh",
            kit: "rewind",
            hud: false,
            pvp: false,
            backing: Backing::Luna("rewind", false),
            rows: vec![
                Row::Info("Phím lưu", |_| "F7".to_owned()),
                Row::Note("Bản ghi lưu ở thư mục recordings/ (Rewind_<giờ>.mcpr). Đang tự ghi bằng Replay Studio thì Rewind tạm nghỉ."),
            ],
        },
        // --- Âm nhạc (launcher phát / điều khiển qua cầu nối, `luna::media`)
        Item {
            id: "radio",
            title: "Radio",
            desc: "Nghe đài online khi chơi: Việt Nam, Lofi, Pop… (launcher phát, chỉ Windows)",
            glyph: "music",
            kit: "radio",
            hud: true,
            pvp: false,
            backing: Backing::Fn(|_| mods::on("radio", false), radio_flip),
            rows: vec![
                Row::Info("Trạng thái", |_| super::media::radio_status_text(&super::media::radio())),
                Row::Stepper(
                    "Âm lượng",
                    |_| format!("{}%", (super::media::radio().volume * 100.0).round() as i64),
                    |_| super::media::volume_step(false),
                    |_| super::media::volume_step(true),
                ),
                Row::Action("Tắt đài", "TẮT ĐÀI", Act::Do(|_| super::media::stop())),
                Row::Corner("radio"),
                Row::Stepper(
                    "Nhóm đài",
                    |_| super::media::group_name().to_owned(),
                    |_| super::media::cycle_group(true),
                    |_| super::media::cycle_group(false),
                ),
                Row::Stations,
            ],
        },
        Item {
            id: "mediaplayer",
            title: "Media player",
            desc: "Bài đang phát trên máy (Spotify, trình duyệt…) + nút phát / chuyển bài (chỉ Windows)",
            glyph: "headphones",
            kit: "media_player",
            hud: true,
            pvp: false,
            backing: Backing::Luna("mediaplayer", false),
            rows: vec![
                Row::Info("Đang phát", |_| super::media::track_status_text(&super::media::track())),
                Row::Corner("mediaplayer"),
                Row::Action("Phát / tạm dừng", "PHÁT / DỪNG", Act::Do(|_| super::media::command("toggle"))),
                Row::Action("Bài trước", "BÀI TRƯỚC", Act::Do(|_| super::media::command("prev"))),
                Row::Action("Bài sau", "BÀI SAU", Act::Do(|_| super::media::command("next"))),
                Row::Note("Phím media trên bàn phím (phát, chuyển bài) vẫn dùng được như thường."),
            ],
        },
        // --- Hình ảnh
        Item {
            id: "lunasky",
            title: "Bầu trời Luna",
            desc: "Mặt trời hồng và mặt trăng pha lê Luna trên bầu trời",
            glyph: "moon",
            kit: "custom_skies",
            hud: false,
            pvp: false,
            backing: Backing::Luna("lunasky", false),
            rows: Vec::new(),
        },
        Item {
            id: "motionblur",
            title: "Motion blur",
            desc: "Làm mờ theo chuyển động khi quay camera",
            glyph: "eye",
            kit: "motion_blur",
            hud: false,
            pvp: false,
            backing: Backing::Luna("motionblur", false),
            rows: vec![Row::Stepper(
                "Độ mạnh",
                |_| format!("{} / 5", super::extras::blur_strength()),
                |_| super::extras::set_blur_strength(super::extras::blur_strength() - 1),
                |_| super::extras::set_blur_strength(super::extras::blur_strength() + 1),
            )],
        },
        Item {
            id: "riderhud",
            title: "Rider HUD",
            desc: "Cưỡi ngựa, lợn… vẫn thấy thanh đói; máu thú dời lên một hàng (mod Rider HUD của maliferen)",
            glyph: "heart",
            kit: "",
            hud: true,
            pvp: false,
            backing: Backing::Luna("riderhud", true),
            rows: Vec::new(),
        },
        Item {
            id: "effectbars",
            title: "Thanh hiệu ứng",
            desc: "Thanh thời gian còn lại dưới mỗi biểu tượng hiệu ứng (mod Status Effect Bars của A5b84)",
            glyph: "star",
            kit: "",
            hud: true,
            pvp: false,
            backing: Backing::Luna("effectbars", true),
            rows: Vec::new(),
        },
        opt("crosshair", "Tâm ngắm", "Tâm ngắm tự chỉnh kiểu, màu, cỡ, độ dày", "plus", "", false, false, Crosshair,
            &[CrosshairShape, CrosshairSize, CrosshairGap, CrosshairThickness, CrosshairColour, CrosshairOutline,
                CrosshairDot, CrosshairHover]),
        opt("blockoutline", "Viền khối", "Màu, độ đậm và độ dày viền khối đang nhìn", "grid", "block_outline", false,
            false, Outline, &[OutlineColour, OutlineOpacity, OutlineThickness, OutlineFill]),
        opt("hitcolor", "Màu trúng đòn", "Đổi màu nhấp nháy khi thực thể bị đánh", "heart", "hit_color", false, false,
            Opt::Hit, &[HitColour, HitOpacity]),
        func("glintcolor", "Màu ánh phù phép", "Đổi màu ánh lấp lánh của đồ phù phép", "star", "glint_colorizer", false,
            false, |s| s.extras.pvp.tweaks.glint.is_some(),
            |s| {
                let g = &mut s.extras.pvp.tweaks.glint;
                *g = if g.is_some() { None } else { Some(Colour::Cyan) };
            },
            vec![Row::Opt(GlintColour)]),
        func("lowfire", "Lửa thấp", "Hạ lửa trên màn hình khi bị cháy để dễ nhìn", "sun", "", false, true,
            |s| s.extras.pvp.tweaks.fire_lower > 0,
            |s| {
                let f = &mut s.extras.pvp.tweaks.fire_lower;
                *f = if *f > 0 { 0 } else { 40 };
            },
            vec![Row::Opt(FireLower)]),
        func("smalltotem", "Totem nhỏ", "Thu nhỏ hiệu ứng Totem giữa màn hình", "star", "totem_counter", false, true,
            |s| s.extras.pvp.tweaks.totem_size < 100,
            |s| {
                let t = &mut s.extras.pvp.tweaks.totem_size;
                *t = if *t < 100 { 100 } else { 50 };
            },
            vec![Row::Opt(TotemSize)]),
        func("smallshield", "Khiên nhỏ", "Thu nhỏ khiên trên tay ở góc nhìn thứ nhất", "shield", "", false, true,
            |s| s.extras.pvp.tweaks.shield_size < 100,
            |s| {
                let t = &mut s.extras.pvp.tweaks.shield_size;
                *t = if *t < 100 { 100 } else { 70 };
            },
            vec![Row::Opt(ShieldSize)]),
        func("timechanger", "Đổi giờ", "Đổi giờ trong ngày chỉ phía bạn thấy (không gửi lên server)", "moon",
            "time_changer", false, false, |s| s.extras.pvp.tweaks.time.is_some(),
            |s| {
                let t = &mut s.extras.pvp.tweaks.time;
                *t = if t.is_some() { None } else { Some(crate::pvp::ViewTime::Noon) };
            },
            vec![Row::Opt(ViewTime)]),
        func("weather", "Đổi thời tiết", "Trời quang / mưa / bão chỉ phía bạn thấy", "cloud", "weather_changer", false,
            false, |s| s.extras.pvp.tweaks.weather.is_some(),
            |s| {
                let w = &mut s.extras.pvp.tweaks.weather;
                *w = if w.is_some() { None } else { Some(crate::pvp::ViewWeather::Clear) };
            },
            vec![Row::Opt(ViewWeather)]),
        func("fullbright", "Fullbright", "Nhìn rõ trong bóng tối", "sun", "lighting", false, false,
            |s| s.extras.fullbright, |s| s.extras.fullbright = !s.extras.fullbright, Vec::new()),
        // Ba thẻ dưới nối thẳng tuỳ chọn gốc của Horizon (cùng giá trị với Cài đặt > Khả năng tiếp cận / Video).
        func("hurtcam", "Không rung khi bị đánh", "Màn hình không nghiêng khi bị đánh (Độ nghiêng khi bị thương = 0)",
            "heart", "", false, true,
            |s| s.file.double("damageTiltStrength") <= 0.0,
            |s| {
                let off = s.file.double("damageTiltStrength") <= 0.0;
                s.file.set("damageTiltStrength", crate::options_file::V::Double(if off { 1.0 } else { 0.0 }));
            },
            Vec::new()),
        func("menublur", "Không làm mờ menu", "Nền sau menu và túi đồ không bị làm mờ (nhẹ máy hơn)", "eye", "", false,
            false, |s| s.menu_blur == 0, |s| s.menu_blur = if s.menu_blur == 0 { 5 } else { 0 }, Vec::new()),
        func("particleopt", "Giảm hạt", "Bớt hạt (khói, bụi, phép…) cho nhẹ máy và dễ nhìn", "star", "", false, false,
            |s| s.particles > 0, |s| s.particles = if s.particles > 0 { 0 } else { 1 }, Vec::new()),
        func("clearfluids", "Nước trong", "Nhìn xa dưới nước và trong dung nham ngay từ đầu", "eye", "fog", false, false,
            |s| s.extras.pvp.tweaks.clear_water || s.extras.pvp.tweaks.clear_lava,
            |s| {
                let t = &mut s.extras.pvp.tweaks;
                let on = !(t.clear_water || t.clear_lava);
                (t.clear_water, t.clear_lava) = (on, on);
            },
            vec![Row::Opt(ClearWater), Row::Opt(ClearLava)]),
        func("dynamiclights", "Đèn động", "Đuốc cầm tay, đồ rơi và vật đang cháy toả sáng xung quanh", "bolt", "", false,
            false, |s| s.extras.dynamic_lights, |s| s.extras.dynamic_lights = !s.extras.dynamic_lights, Vec::new()),
        opt("numericenchants", "Cấp phù phép số", "Tooltip hiện Sắc bén 5 thay cho Sắc bén V", "book", "", false, false,
            NumericEnchants, &[]),
        func("ownnametag", "Tên của mình", "Thấy tên mình trên đầu khi ở góc nhìn thứ ba", "profile", "", false, false,
            |s| s.extras.own_name_tag, |s| s.extras.own_name_tag = !s.extras.own_name_tag, Vec::new()),
        // --- Chat
        opt("chattime", "Giờ trong chat", "Thêm giờ nhận trước mỗi tin nhắn", "chat", "chat", false, false,
            ChatTimestamps, &[]),
        opt("chatstack", "Gộp tin trùng", "Tin nhắn lặp lại gộp thành một dòng (x2, x3…)", "chat", "chat", false, false,
            ChatCompact, &[]),
        opt("chatcopy", "Bấm để copy", "Bấm vào tin nhắn trong khung chat để copy chữ", "chat", "chat", false, false,
            ChatCopy, &[]),
        opt("chatsearch", "Tìm trong chat", "Ctrl + F trong khung chat để lọc tin nhắn", "search", "chat", false, false,
            ChatSearch, &[]),
        // --- PvP
        func("oneseven", "Hình ảnh 1.8", "Tay, vung kiếm, ăn uống, cung, đỡ kiếm như 1.8.9 — chỉ hình ảnh, không đổi gì gửi lên server",
            "sword", "one_seven_visuals", false, true, |s| s.extras.pvp.combat.legacy,
            |s| Opt::CombatFeel.cycle(&mut s.extras.pvp, false),
            vec![Row::Opt(CombatIndicator), Row::Opt(CombatSounds)]),
        opt("combatrules", "Luật đánh 1.8", "Thế giới bạn mở (chơi đơn, LAN) đánh theo luật 1.8.9; server giữ luật của nó",
            "sword", "", false, true, CombatRules, &[]),
        // --- Tiện ích
        func("togglesprint", "Chạy bật sẵn", "Bấm phím chạy một lần để chạy, bấm lại để thôi", "sprint", "toggle_sneak",
            false, false, |s| s.toggle_sprint, |s| s.toggle_sprint = !s.toggle_sprint, Vec::new()),
        func("togglesneak", "Ngồi bật sẵn", "Bấm phím ngồi một lần để ngồi, bấm lại để đứng", "sprint", "toggle_sneak",
            false, false, |s| s.toggle_crouch, |s| s.toggle_crouch = !s.toggle_crouch, Vec::new()),
        func("autoreconnect", "Tự vào lại", "Mất kết nối thì tự vào lại server sau vài giây", "refresh", "", false, false,
            |s| s.extras.auto_reconnect, |s| s.extras.auto_reconnect = !s.extras.auto_reconnect, Vec::new()),
        func("mousetweaks", "Kéo chuột chia đồ", "Giữ chuột kéo qua các ô để chia / gom đồ (Mouse Tweaks)", "list", "",
            false, false, |s| s.extras.mouse_tweaks, |s| s.extras.mouse_tweaks = !s.extras.mouse_tweaks,
            vec![Row::Switch("Cuộn chuột chuyển đồ", |s| s.extras.mouse_tweaks_wheel,
                |s| s.extras.mouse_tweaks_wheel = !s.extras.mouse_tweaks_wheel)]),
        func("sort", "Xếp túi đồ", "Phím xếp gọn túi đồ / rương đang mở", "sort", "", false, false,
            |s| s.extras.sort, |s| s.extras.sort = !s.extras.sort,
            vec![Row::Info("Phím xếp", |s| crate::keybinds::display_name(&s.extras.sort_key).plain())]),
        func("loadingscreen", "Màn hình tải Luna", "Thay màn hình logo Mojang khi tải tài nguyên bằng giao diện Luna",
            "moon", "", false, false, luna_loading, |_| mods::set("loadingscreen", !mods::on("loadingscreen", true)),
            Vec::new()),
    ]
});

/// Danh mục thẻ (thứ tự hiện trong lưới).
pub fn items() -> &'static [Item] {
    &ITEMS
}

/// Ép tắt mục bị chủ server/brand khoá. Trả về true nếu đã đổi gì (nơi gọi lưu `Settings` nếu muốn).
pub fn enforce(cfg: &Config, s: &mut Settings) -> bool {
    if cfg.disabled_modules.is_empty() {
        return false;
    }
    let mut changed = false;
    for it in items() {
        if cfg.blocked(it.id) && it.on(s) {
            it.flip(s);
            changed = true;
        }
    }
    changed
}

/// Màn hình tải Luna có bật không (công tắc trong menu, mặc định bật).
pub fn loading_screen_on() -> bool {
    mods::on("loadingscreen", true) && !super::active().is_some_and(|c| c.blocked("loadingscreen"))
}

// ---------------------------------------------------------------------------------------------- trạng thái

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Mods,
    Settings,
    Cape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    All,
    Hud,
    Pvp,
    Util,
    On,
}

impl Filter {
    const ALL: [Filter; 5] = [Filter::All, Filter::Hud, Filter::Pvp, Filter::Util, Filter::On];

    fn label(self) -> &'static str {
        match self {
            Filter::All => "TẤT CẢ",
            Filter::Hud => "HUD",
            Filter::Pvp => "PVP",
            Filter::Util => "TIỆN ÍCH",
            Filter::On => "ĐÃ BẬT",
        }
    }

    fn accepts(self, it: &Item, s: &Settings) -> bool {
        match self {
            Filter::All => true,
            Filter::Hud => it.hud,
            Filter::Pvp => it.pvp,
            Filter::Util => !it.hud && !it.pvp,
            Filter::On => it.on(s),
        }
    }
}

/// Việc của một vùng bấm.
#[derive(Clone, Copy, Debug)]
pub enum Act {
    /// Vùng nền của khung (nuốt cú bấm, không làm gì).
    Panel,
    Close,
    Tab(Tab),
    Filter(Filter),
    Search,
    Toggle(usize),
    Edit(usize),
    Back,
    HudEditor,
    HorizonOptions,
    Preset,
    /// `Opt::cycle(back)`.
    Opt(Opt, bool),
    Do(fn(&mut Settings)),
    /// Đổi góc ô HUD Luna (`true` = góc trước).
    Corner(&'static str, bool),
    /// Chọn cape miễn phí (`""` = không đeo).
    Cape(&'static str),
    /// Phát đài thứ `i` (trang Radio).
    Station(usize),
}

/// Kết quả một cú bấm / phím cho game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    None,
    /// Chỉ phát tiếng bấm.
    Click,
    /// Đã đổi `Settings` → lưu.
    Saved,
    Close,
    /// Mở trình chỉnh HUD (đóng xong quay lại menu).
    HudEditor,
    /// Mở trang PvP & HUD của Horizon.
    HorizonOptions,
}

/// Phím menu nhận.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Escape,
    Backspace,
    Enter,
}

struct State {
    tab: Tab,
    filter: Filter,
    editing: Option<usize>,
    scroll: f32,
    max_scroll: f32,
    query: String,
    typing: bool,
    /// Trình chỉnh HUD mở từ menu: đóng nó thì mở lại menu.
    back_from_hud: bool,
    hits: Vec<Hit<Act>>,
}

static STATE: Mutex<State> = Mutex::new(State {
    tab: Tab::Mods,
    filter: Filter::All,
    editing: None,
    scroll: 0.0,
    max_scroll: 0.0,
    query: String::new(),
    typing: false,
    back_from_hud: false,
    hits: Vec::new(),
});

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Menu đang mở dạng lớp phủ trên màn hình chính (chưa vào thế giới → không có CHỈNH HUD).
static OVER_TITLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn over_title() -> bool {
    OVER_TITLE.load(std::sync::atomic::Ordering::Relaxed)
}

/// Mở menu trên màn hình chính (nút "Menu mod" ở cột phải).
pub fn open_over_title() {
    open();
    OVER_TITLE.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Đóng lớp phủ trên màn hình chính.
pub fn close_over_title() {
    forget();
    OVER_TITLE.store(false, std::sync::atomic::Ordering::Relaxed);
}

/// Mở menu: về lưới (giữ chip lọc + chữ tìm như mod Java giữ trong phiên).
pub fn open() {
    let mut st = state();
    st.editing = None;
    st.scroll = 0.0;
    st.typing = false;
    st.back_from_hud = false;
}

/// Bỏ vùng bấm cũ (đóng menu).
pub fn forget() {
    let mut st = state();
    st.hits.clear();
    st.typing = false;
}

/// Trình chỉnh HUD vừa đóng: có phải mở từ menu (thì mở lại menu) không.
pub fn take_back_from_hud() -> bool {
    std::mem::take(&mut state().back_from_hud)
}

/// Ô tìm kiếm đang nhận chữ.
pub fn typing() -> bool {
    state().typing
}

pub fn type_text(text: &str) {
    let mut st = state();
    if !st.typing {
        return;
    }
    for ch in text.chars().filter(|c| !c.is_control()) {
        if st.query.chars().count() >= SEARCH_MAX {
            break;
        }
        st.query.push(ch);
    }
    st.scroll = 0.0;
}

pub fn key(k: Key) -> Outcome {
    let mut st = state();
    match k {
        Key::Escape if st.typing => {
            st.typing = false;
            Outcome::None
        }
        Key::Escape if st.editing.is_some() => {
            st.editing = None;
            st.scroll = 0.0;
            Outcome::Click
        }
        Key::Escape => Outcome::Close,
        Key::Backspace if st.typing => {
            st.query.pop();
            st.scroll = 0.0;
            Outcome::None
        }
        Key::Enter => {
            st.typing = false;
            Outcome::None
        }
        Key::Backspace => Outcome::None,
    }
}

/// Bánh xe chuột (dương = cuộn lên).
pub fn scroll(d: f32) {
    let mut st = state();
    st.scroll = (st.scroll - d * 48.0).clamp(0.0, st.max_scroll.max(0.0));
}

/// Cú bấm (GUI px).
pub fn press(x: f32, y: f32, right: bool, s: &mut Settings) -> Outcome {
    let act = {
        let st = state();
        st.hits
            .iter()
            .rev()
            .find(|h| x >= h.rect[0] && x < h.rect[0] + h.rect[2] && y >= h.rect[1] && y < h.rect[1] + h.rect[3])
            .map(|h| h.act)
    };
    let mut st = state();
    if !matches!(act, Some(Act::Search)) {
        st.typing = false;
    }
    let Some(act) = act else { return Outcome::Close }; // bấm ra ngoài khung = đóng (như mod Java)
    let cfg = super::active();
    let blocked = |id: &str| cfg.as_ref().is_some_and(|c| c.blocked(id));
    match act {
        Act::Panel => Outcome::None,
        Act::Close => Outcome::Close,
        Act::Tab(t) => {
            st.tab = t;
            st.editing = None;
            st.scroll = 0.0;
            Outcome::Click
        }
        Act::Filter(f) => {
            st.filter = f;
            st.scroll = 0.0;
            Outcome::Click
        }
        Act::Search => {
            st.typing = true;
            Outcome::None
        }
        Act::Toggle(i) => match items().get(i) {
            Some(it) if !blocked(it.id) => {
                it.flip(s);
                Outcome::Saved
            }
            _ => Outcome::None,
        },
        Act::Edit(i) => {
            st.editing = Some(i);
            st.scroll = 0.0;
            Outcome::Click
        }
        Act::Back => {
            st.editing = None;
            st.scroll = 0.0;
            Outcome::Click
        }
        Act::HudEditor => {
            st.back_from_hud = true;
            Outcome::HudEditor
        }
        Act::HorizonOptions => Outcome::HorizonOptions,
        Act::Preset => {
            crate::pvp::apply_preset(s);
            Outcome::Saved
        }
        Act::Opt(o, back) => {
            if let Some(it) = st.editing.and_then(|i| items().get(i))
                && blocked(it.id)
            {
                return Outcome::None;
            }
            o.cycle(&mut s.extras.pvp, back != right);
            Outcome::Saved
        }
        Act::Cape(id) => {
            super::capes::select(id);
            Outcome::Click
        }
        Act::Corner(id, back) => {
            super::widgets::cycle_corner(id, back != right);
            Outcome::Saved
        }
        Act::Do(f) => {
            if let Some(it) = st.editing.and_then(|i| items().get(i))
                && blocked(it.id)
            {
                return Outcome::None;
            }
            f(s);
            Outcome::Saved
        }
        Act::Station(i) => {
            if blocked("radio") || !mods::on("radio", false) {
                return Outcome::None;
            }
            super::media::play(i);
            Outcome::Click
        }
    }
}

// ---------------------------------------------------------------------------------------------- tìm kiếm

/// Chữ thường, bỏ dấu tiếng Việt ("Toạ độ" → "toa do") để tìm không cần gõ dấu.
fn fold(s: &str) -> String {
    const GROUPS: [(&str, char); 12] = [
        ("àáảãạăằắẳẵặâầấẩẫậ", 'a'),
        ("èéẻẽẹêềếểễệ", 'e'),
        ("ìíỉĩị", 'i'),
        ("òóỏõọôồốổỗộơờớởỡợ", 'o'),
        ("ùúủũụưừứửữự", 'u'),
        ("ỳýỷỹỵ", 'y'),
        ("đ", 'd'),
        ("ÀÁẢÃẠĂẰẮẲẴẶÂẦẤẨẪẬ", 'a'),
        ("ÈÉẺẼẸÊỀẾỂỄỆ", 'e'),
        ("ÒÓỎÕỌÔỒỐỔỖỘƠỜỚỞỠỢ", 'o'),
        ("ÙÚỦŨỤƯỪỨỬỮỰ", 'u'),
        ("Đ", 'd'),
    ];
    s.chars()
        .map(|c| GROUPS.iter().find(|(g, _)| g.contains(c)).map_or(c, |&(_, b)| b))
        .flat_map(char::to_lowercase)
        .collect()
}

fn visible(filter: Filter, query: &str, s: &Settings) -> Vec<usize> {
    let q = fold(query.trim());
    items()
        .iter()
        .enumerate()
        .filter(|(_, it)| filter.accepts(it, s))
        .filter(|(_, it)| q.is_empty() || fold(it.title).contains(&q) || fold(it.desc).contains(&q) || it.id.contains(&q))
        .map(|(i, _)| i)
        .collect()
}

// ---------------------------------------------------------------------------------------------- vẽ

type C<'a> = Ctx<'a, Act>;

/// Vùng cuộn: chỉ ghi vùng bấm phần nằm trong `clip` (px thiết kế).
fn hit_in(c: &mut C<'_>, r: [f32; 4], clip: [f32; 4], label: &str, act: Act) -> bool {
    let x0 = r[0].max(clip[0]);
    let y0 = r[1].max(clip[1]);
    let x1 = (r[0] + r[2]).min(clip[0] + clip[2]);
    let y1 = (r[1] + r[3]).min(clip[1] + clip[3]);
    if x1 <= x0 || y1 <= y0 {
        return false;
    }
    c.hit([x0, y0, x1 - x0, y1 - y0], label, act)
}

/// Vẽ menu. `mouse` = chuột (GUI px).
pub fn draw(cfg: &Config, atlas: &HudAtlas, batch: &mut HudBatch, mouse: (f32, f32), s: &Settings) {
    let (w, h) = (batch.width, batch.height);
    let k = (w / DW).min(h / DH).max(0.01);
    let t = theme::tokens(cfg.mode, cfg.dark);
    let op = f32::from(mods::menu_opacity()) / 100.0;
    let mut st = state();
    let mut c = Ctx::new(batch, atlas, k, t, mouse);
    let (vw, vh) = (w / k, h / k);

    // Nền: trong thế giới chỉ phủ tối nhẹ để thấy game phía sau.
    c.batch.fill(c.atlas, 0.0, 0.0, w, h, theme::hud(0x4000_0000));

    let pw = 1120f32.min(vw - 40.0);
    let ph = 640f32.min(vh - 40.0);
    let (px, py) = ((vw - pw) / 2.0, (vh - ph) / 2.0);
    let panel = [px, py, pw, ph];
    // Nền khung nuốt cú bấm (không đăng ký nhãn với hệ widget).
    c.hits.push(Hit { rect: [px * k, py * k, pw * k, ph * k], act: Act::Panel });
    c.boxed(panel, cut::TL | cut::BR, 18.0, Paint::Solid(theme::alpha(t.bg, 0.35 + 0.6 * op)), t.line);

    let mut tip: Option<String> = None;
    header(&mut c, cfg, &st, panel);
    rail(&mut c, cfg, &st, panel, op);
    footer(&mut c, cfg, s, panel);

    let content = [px + 20.0, py + TITLE_H + 14.0, pw - RAIL - 36.0, ph - TITLE_H - FOOT_H - 26.0];
    match (st.tab, st.editing) {
        (Tab::Cape, _) => cape_page(&mut c, content),
        (Tab::Settings, _) => {
            let rows = settings_rows();
            rows_page(&mut c, cfg, &mut st, s, content, "CÀI ĐẶT CHUNG", None, &rows, &mut tip);
        }
        (Tab::Mods, Some(i)) if i < items().len() => {
            let it = &items()[i];
            let mut rows = Vec::new();
            if it.rows.is_empty() {
                rows.push(Row::Note("Mục này chỉ có bật / tắt."));
            }
            for &row in &it.rows {
                match row {
                    Row::Stations => rows.extend(station_rows()),
                    row => rows.push(row),
                }
            }
            if it.hud && !over_title() {
                rows.push(Row::Action("Vị trí trên màn hình", "CHỈNH HUD", Act::HudEditor));
            } else if it.hud {
                rows.push(Row::Note("Vào thế giới rồi bấm CHỈNH HUD để kéo vị trí."));
            }
            rows_page(&mut c, cfg, &mut st, s, content, &it.title.to_uppercase(), Some(it), &rows, &mut tip);
        }
        _ => grid(&mut c, cfg, &mut st, s, content, &mut tip),
    }

    if let Some(tip) = tip {
        tooltip(&mut c, &tip, vw, vh);
    }

    let (mx, my) = mouse;
    let hot = c.hits.iter().any(|h| {
        !matches!(h.act, Act::Panel) && mx >= h.rect[0] && mx < h.rect[0] + h.rect[2] && my >= h.rect[1] && my < h.rect[1] + h.rect[3]
    });
    crate::widgets::widget_cursor(hot, true);
    st.hits = std::mem::take(&mut c.hits);
}

fn logo(c: &mut C<'_>, cfg: &Config, r: [f32; 4]) {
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

/// Thanh tiêu đề: logo + tên client │ trang đang mở; nút đóng bên phải.
fn header(c: &mut C<'_>, cfg: &Config, st: &State, [px, py, pw, _]: [f32; 4]) {
    let t = c.t;
    let cy = py + TITLE_H / 2.0;
    logo(c, cfg, [px + 14.0, cy - 11.0, 22.0, 22.0]);
    let x = px + 44.0 + c.spaced(&cfg.brand_name.to_uppercase(), px + 44.0, cy, FS_SMALL, t.text, true, 1.6);
    let hair = c.hair();
    c.fill([x + 12.0, cy - 7.0, hair, 14.0], 0, 0.0, t.line2);
    let crumb = match (st.tab, st.editing.and_then(|i| items().get(i))) {
        (Tab::Settings, _) => "Cài đặt".to_owned(),
        (Tab::Cape, _) => "Cape".to_owned(),
        (Tab::Mods, Some(it)) => format!("Mod  ›  {}", it.title),
        (Tab::Mods, None) => "Mod".to_owned(),
    };
    let crumb = c.fit(&crumb, FS, false, px + pw - RAIL - x - 40.0);
    c.text(&crumb, x + 24.0, cy, FS, t.text2, false, -1);

    let r = [px + pw - 40.0, cy - 14.0, 28.0, 28.0];
    let hot = c.hit(r, "Đóng", Act::Close);
    let hv = ui::anim("menu:close", hot, 0.15);
    c.fill(r, cut::BR, 6.0, theme::alpha(t.danger, 0.85 * hv));
    c.glyph("close", r[0] + 7.0, r[1] + 7.0, 14.0, theme::mix(t.text2, 0xFFFF_FFFF, hv));
    c.rule(px + 1.0, px + pw - 1.0, py + TITLE_H);
}

/// Cột menu phải: Mod / Cài đặt, (Cute) Aurora, CHỈNH HUD + Tuỳ chọn Horizon.
fn rail(c: &mut C<'_>, cfg: &Config, st: &State, [px, py, pw, ph]: [f32; 4], op: f32) {
    let t = c.t;
    let (rx, ry, rh) = (px + pw - RAIL, py + TITLE_H, ph - TITLE_H - FOOT_H);
    c.fill([rx, ry, RAIL - 1.0, rh], cut::BR, 0.0, theme::alpha(t.rail, 0.3 + 0.55 * op));
    let hair = c.hair();
    c.fill([rx, ry, hair, rh], 0, 0.0, t.line);

    let mut y = ry + 12.0;
    for (tab, label, glyph) in [(Tab::Mods, "Mod", "mods"), (Tab::Settings, "Cài đặt", "settings"), (Tab::Cape, "Cape", "cape")] {
        let r = [rx + 8.0, y, RAIL - 16.0, 40.0];
        let sel = st.tab == tab;
        let hot = c.hit(r, label, Act::Tab(tab));
        let hv = ui::anim(&format!("menu:tab:{label}"), hot || sel, 0.18);
        c.fill(r, cut::BR, 8.0, theme::alpha(if sel { t.accent_soft } else { t.panel_hi }, if sel { 1.0 } else { 0.8 * hv }));
        if sel {
            c.fill([r[0], r[1] + 8.0, 3.0, 24.0], 0, 0.0, t.accent);
        }
        let ink = if sel { t.accent_ink } else { theme::mix(t.text2, t.text, hv) };
        c.glyph(glyph, r[0] + 16.0, r[1] + 12.0, 16.0, ink);
        c.text(label, r[0] + 44.0, r[1] + 20.0, FS, ink, sel, -1);
        y += 46.0;
    }

    let by = ry + rh - 96.0;
    // Aurora (Cute) ở khoảng trống của cột, chỉ khi đủ chỗ.
    let free = by - y - 12.0;
    if cfg.mode == Mode::Cute && free >= 90.0 {
        let size = free.min(RAIL - 40.0).min(170.0);
        c.contain("lunaclient:gui/mod/chibi_peace", [rx + (RAIL - size) / 2.0, by - size - 6.0, size, size]);
    }
    if over_title() {
        // Chưa vào thế giới: không có HUD để chỉnh.
        big_button(c, [rx + 12.0, by + 48.0, RAIL - 24.0, 36.0], "TUỲ CHỌN HORIZON", "settings", true, Act::HorizonOptions);
    } else {
        big_button(c, [rx + 12.0, by, RAIL - 24.0, 40.0], "CHỈNH HUD", "hud", true, Act::HudEditor);
        big_button(c, [rx + 12.0, by + 48.0, RAIL - 24.0, 36.0], "TUỲ CHỌN HORIZON", "settings", false, Act::HorizonOptions);
    }
}

/// Nút đầy (CTA) hoặc nút viền.
fn big_button(c: &mut C<'_>, r: [f32; 4], label: &str, glyph: &str, primary: bool, act: Act) {
    let t = c.t;
    let hot = c.hit(r, label, act);
    let hv = ui::anim(&format!("menu:btn:{label}"), hot, 0.3);
    if primary {
        c.paint(r, cut::BR, 8.0, Paint::cta(t));
        c.fill(r, cut::BR, 8.0, theme::alpha(0xFFFF_FFFF, 0.12 * hv));
    } else {
        c.fill(r, cut::BR, 8.0, theme::alpha(t.panel2, 0.9));
        c.reveal(r, cut::BR, 8.0, Paint::Solid(t.panel_hi), 0.0, hv);
        c.boxed(r, cut::BR, 8.0, Paint::Solid(0), theme::mix(t.line, t.accent2, hv));
    }
    let ink = if primary { t.cta_ink } else { t.text };
    let room = r[2] - 46.0;
    let size = c.shrink(label, FS_SMALL, true, room, 10.0, 1.0);
    let label = c.fit(label, size, true, room);
    let tw = c.text_w(&label, size, true);
    let x0 = r[0] + (r[2] - tw - 22.0) / 2.0;
    c.glyph(glyph, x0, r[1] + r[3] / 2.0 - 7.0, 14.0, ink);
    c.text(&label, x0 + 22.0, r[1] + r[3] / 2.0, size, ink, true, -1);
}

/// Thanh trạng thái dưới: phiên bản trái, số mục đang bật phải.
fn footer(c: &mut C<'_>, cfg: &Config, s: &Settings, [px, py, pw, ph]: [f32; 4]) {
    let t = c.t;
    let fy = py + ph - FOOT_H;
    c.rule(px + 1.0, px + pw - 1.0, fy);
    let cy = fy + FOOT_H / 2.0;
    let on = items().iter().filter(|it| it.on(s)).count();
    let right = format!("{on}/{} đang bật", items().len());
    let rw = c.text_w(&right, FS_SMALL, false);
    c.diamond(px + pw - 18.0 - rw - 10.0, cy, 6.0, t.success);
    c.text(&right, px + pw - 18.0, cy, FS_SMALL, t.text2, false, 1);
    let mut left = cfg.brand_name.clone();
    if !cfg.launcher_version.is_empty() {
        left = format!("{left} {}", cfg.launcher_version);
    }
    let left = format!("{left}  ·  Minecraft {}  ·  Horizon", horizon_core::VANILLA_VERSION);
    let left = c.fit(&left, FS_SMALL, false, pw - rw - 70.0);
    c.text(&left, px + 18.0, cy, FS_SMALL, t.text3, false, -1);
}

/// Lưới thẻ + chip lọc + ô tìm.
fn grid(c: &mut C<'_>, cfg: &Config, st: &mut State, s: &Settings, [cx, cy, cw, ch]: [f32; 4], tip: &mut Option<String>) {
    let t = c.t;
    // Ô tìm (phải) trước để biết chỗ cho chip.
    let sw = 220f32.min(cw * 0.34);
    let sr = [cx + cw - sw, cy, sw, 32.0];
    let hot = c.hit(sr, "Tìm mod", Act::Search);
    let border = if st.typing { t.accent } else if hot { t.accent2 } else { t.line };
    c.boxed(sr, cut::BR, 6.0, Paint::Solid(theme::alpha(t.field, 0.95)), border);
    c.glyph("search", sr[0] + 10.0, cy + 9.0, 14.0, t.text3);
    let room = sw - 44.0;
    if st.query.is_empty() && !st.typing {
        c.text("Tìm…", sr[0] + 32.0, cy + 16.0, FS_SMALL, t.text3, false, -1);
    } else {
        // Chữ dài: hiện phần cuối (đang gõ).
        let mut shown: String = st.query.clone();
        while c.text_w(&shown, FS_SMALL, false) > room - 8.0 && !shown.is_empty() {
            shown.remove(0);
        }
        let tw = c.text(&shown, sr[0] + 32.0, cy + 16.0, FS_SMALL, t.text, false, -1);
        if st.typing && (ui::clock() * 2.0).fract() < 0.5 {
            let hh = c.hair().max(1.0);
            c.fill([sr[0] + 33.0 + tw, cy + 9.0, hh, 14.0], 0, 0.0, t.text);
        }
    }

    // Chip lọc: một khối viền chung, mục chọn nền nhấn nhạt + gạch dưới.
    let seg_room = cw - sw - 14.0;
    let labels: Vec<f32> = Filter::ALL.iter().map(|f| c.spaced_w(f.label(), 10.0, true, 1.6)).collect();
    let pad = ((seg_room - 6.0 - labels.iter().sum::<f32>()) / Filter::ALL.len() as f32).clamp(10.0, 30.0);
    let mut x = cx + 3.0;
    let seg_w: f32 = labels.iter().map(|w| w + pad + 2.0).sum::<f32>() + 4.0;
    c.boxed([cx, cy, seg_w.min(seg_room), 32.0], 0, 0.0, Paint::Solid(theme::alpha(t.field, 0.8)), t.line);
    for (f, lw) in Filter::ALL.into_iter().zip(labels) {
        let w = lw + pad;
        if x + w > cx + seg_room {
            break;
        }
        let r = [x, cy + 3.0, w, 26.0];
        let sel = st.filter == f;
        let hot = c.hit(r, f.label(), Act::Filter(f));
        if sel {
            c.fill(r, 0, 0.0, t.accent_soft);
            c.fill([r[0], r[1] + r[3] - 2.0, r[2], 2.0], 0, 0.0, t.accent);
        } else if hot {
            c.fill(r, 0, 0.0, theme::alpha(t.panel_hi, 0.8));
        }
        let ink = if sel { t.accent_ink } else if hot { t.text } else { t.text2 };
        c.spaced(f.label(), x + pad / 2.0, cy + 16.0, 10.0, ink, true, 1.6);
        x += w + 2.0;
    }

    // Lưới.
    let view = [cx, cy + 44.0, cw, ch - 44.0];
    let list = visible(st.filter, &st.query, s);
    let usable = cw - 10.0;
    let cols = (((usable + GAP) / (CARD_MIN_W + GAP)).floor() as usize).max(2);
    let card_w = (usable - GAP * (cols as f32 - 1.0)) / cols as f32;
    let rows = list.len().div_ceil(cols);
    let content_h = (rows as f32 * (CARD_H + GAP) - GAP).max(0.0);
    st.max_scroll = (content_h - view[3]).max(0.0);
    st.scroll = st.scroll.clamp(0.0, st.max_scroll);

    let start = c.batch.vertices.len();
    for (n, &i) in list.iter().enumerate() {
        let x0 = cx + (n % cols) as f32 * (card_w + GAP);
        let y0 = view[1] + (n / cols) as f32 * (CARD_H + GAP) - st.scroll;
        if y0 + CARD_H < view[1] || y0 > view[1] + view[3] {
            continue;
        }
        card(c, cfg, s, i, [x0, y0, card_w, CARD_H], view, tip);
    }
    let k = c.k;
    c.batch.clip_since(start, view[0] * k, view[1] * k, (view[0] + view[2]) * k, (view[1] + view[3]) * k);

    if list.is_empty() {
        let mid = cx + cw / 2.0;
        if cfg.mode == Mode::Cute && c.has("lunaclient:gui/mod/chibi_confused") {
            c.contain("lunaclient:gui/mod/chibi_confused", [mid - 50.0, view[1] + 30.0, 100.0, 100.0]);
        } else {
            c.glyph("search", mid - 24.0, view[1] + 60.0, 48.0, t.text3);
        }
        c.text("Không tìm thấy mod nào", mid, view[1] + 150.0, FS, t.text3, false, 0);
    }
    scrollbar(c, view, content_h, st.scroll);
}

fn scrollbar(c: &mut C<'_>, [x, y, w, h]: [f32; 4], content_h: f32, scroll: f32) {
    if content_h <= h {
        return;
    }
    let t = c.t;
    let bh = (h * h / content_h).max(30.0);
    let by = y + (h - bh) * (scroll / (content_h - h)).clamp(0.0, 1.0);
    c.fill([x + w - 4.0, y, 4.0, h], 0, 0.0, theme::alpha(t.line, 0.5));
    c.fill([x + w - 4.0, by, 4.0, bh], 0, 0.0, t.accent2);
}

#[allow(clippy::too_many_arguments)]
fn card(c: &mut C<'_>, cfg: &Config, s: &Settings, i: usize, r: [f32; 4], view: [f32; 4], tip: &mut Option<String>) {
    let t = c.t;
    let it = &items()[i];
    let blocked = cfg.blocked(it.id);
    let on = it.on(s);
    let [x, y, w, h] = r;

    // Bấm vào thân thẻ cũng bật/tắt (nút con ghi sau nên được ưu tiên).
    let hot = hit_in(c, r, view, it.title, Act::Toggle(i));
    let hv = ui::anim(&format!("menu:card:{}", it.id), hot && !blocked, 0.16);
    c.boxed(
        r,
        cut::BR,
        12.0,
        Paint::Solid(theme::alpha(theme::mix(t.panel2, t.panel_hi, hv), if blocked { 0.6 } else { 0.92 })),
        theme::mix(t.line, t.accent2, hv * 0.8),
    );
    if on && !blocked {
        c.fill([x, y, 24.0 + 16.0 * hv, 2.0], 0, 0.0, t.accent);
    }

    // Icon: Cute = icon mod của bộ asset; còn lại glyph một màu.
    let kit = format!("lunaclient:gui/mod/{}", it.kit);
    if cfg.mode == Mode::Cute && !blocked && !it.kit.is_empty() && c.has(&kit) {
        c.contain(&kit, [x + w / 2.0 - 24.0, y + 12.0, 48.0, 48.0]);
    } else {
        let ink = if blocked { t.text3 } else if on { t.accent_ink } else { t.text2 };
        c.boxed([x + w / 2.0 - 22.0, y + 14.0, 44.0, 44.0], cut::BR, 8.0, Paint::Solid(if on { t.accent_soft } else {
            theme::alpha(t.field, 0.8)
        }), theme::alpha(if on { t.accent } else { t.line }, 0.6));
        c.glyph(it.glyph, x + w / 2.0 - 11.0, y + 25.0, 22.0, ink);
    }
    let size = c.shrink(it.title, FS, true, w - 16.0, 11.0, 1.0);
    let title = c.fit(it.title, size, true, w - 16.0);
    c.text(&title, x + w / 2.0, y + 76.0, size, if blocked { t.text3 } else { t.text }, true, 0);
    if hot {
        *tip = Some(if blocked { "Chủ server đã tắt tính năng này".to_owned() } else { it.desc.to_owned() });
    }

    // TUỲ CHỈNH (+ nút vị trí HUD).
    let by = y + 92.0;
    let gear = if it.hud && !over_title() { 34.0 } else { 0.0 };
    let br = [x + 8.0, by, w - 16.0 - gear, 24.0];
    let bhot = hit_in(c, br, view, &format!("Tuỳ chỉnh {}", it.title), Act::Edit(i));
    if bhot {
        *tip = None;
    }
    let bv = ui::anim(&format!("menu:edit:{}", it.id), bhot, 0.2);
    c.fill(br, cut::BR, 5.0, theme::alpha(t.panel, 0.9));
    c.reveal(br, cut::BR, 5.0, Paint::Solid(t.panel_hi), 0.0, bv);
    c.boxed(br, cut::BR, 5.0, Paint::Solid(0), theme::mix(t.line, t.accent2, bv));
    c.spaced("TUỲ CHỈNH", br[0] + br[2] / 2.0 - c.spaced_w("TUỲ CHỈNH", 10.0, true, 1.4) / 2.0, by + 12.0, 10.0,
        theme::mix(t.text2, t.text, bv), true, 1.4);
    if gear > 0.0 {
        let hr = [x + w - 8.0 - 28.0, by, 28.0, 24.0];
        let hhot = hit_in(c, hr, view, &format!("Vị trí {}", it.title), Act::HudEditor);
        c.boxed(hr, cut::BR, 5.0, Paint::Solid(theme::alpha(if hhot { t.panel_hi } else { t.panel }, 0.9)),
            if hhot { t.accent2 } else { t.line });
        c.glyph("hud", hr[0] + 7.0, by + 5.0, 14.0, if hhot { t.text } else { t.text2 });
        if hhot {
            *tip = Some("Kéo thả vị trí trên màn hình".to_owned());
        }
    }

    // Thanh trạng thái BẬT / TẮT / SERVER KHOÁ.
    let sr = [x + 8.0, y + h - 32.0, w - 16.0, 24.0];
    let (fill, ink, label) = if blocked {
        (theme::alpha(t.danger, 0.22), t.danger, "SERVER KHOÁ")
    } else if on {
        (t.accent_soft, t.accent_ink, "BẬT")
    } else {
        (theme::alpha(t.field, 0.85), t.text3, "TẮT")
    };
    c.fill(sr, cut::BR, 5.0, fill);
    let lw = c.spaced_w(label, 10.0, true, 1.6);
    let lx = sr[0] + sr[2] / 2.0 - (lw + 14.0) / 2.0;
    c.diamond(lx + 4.0, sr[1] + 12.0, 6.0, if blocked { t.danger } else if on { t.success } else { t.text3 });
    c.spaced(label, lx + 14.0, sr[1] + 12.0, 10.0, ink, true, 1.6);
}

/// Trang Cape: chọn cape miễn phí (ai dùng LunaClient cũng thấy của nhau); cape tài khoản (Tủ đồ launcher) thắng.
fn cape_page(c: &mut C<'_>, [cx, cy, cw, _]: [f32; 4]) {
    let t = c.t;
    let tw = c.spaced("CAPE MIỄN PHÍ", cx, cy + 16.0, 11.0, t.accent2_ink, true, 2.0);
    c.rule(cx + tw + 14.0, cx + cw - 6.0, cy + 16.0);
    let now = super::capes::selected();
    let choices: [(&'static str, &str, &str); 3] = [
        ("", "Không đeo", "Chỉ hiện cape Mojang hoặc cape tài khoản"),
        ("moon", "Crystal Moon", "Trăng pha lê xanh, khối lập phương và quỹ đạo"),
        ("aurora", "Aurora", "Aurora tai thỏ trên nền kem hồng"),
    ];
    let w = ((cw - 10.0 - GAP * 2.0) / 3.0).min(260.0);
    let y = cy + 44.0;
    for (i, (id, name, desc)) in choices.into_iter().enumerate() {
        let r = [cx + i as f32 * (w + GAP), y, w, 200.0];
        let sel = now == id;
        let hot = c.hit(r, name, Act::Cape(id));
        let hv = ui::anim(&format!("menu:cape:{id}"), hot || sel, 0.18);
        c.boxed(r, cut::BR, 12.0, Paint::Solid(theme::alpha(theme::mix(t.panel2, t.panel_hi, hv), 0.92)),
            if sel { t.accent } else { theme::mix(t.line, t.accent2, hv) });
        if sel {
            c.fill([r[0], r[1], 40.0, 2.0], 0, 0.0, t.accent);
        }
        // Hình cape cách điệu: khối dọc vát dưới, dải màu theo cape.
        let (top, bottom) = match id {
            "moon" => (0xFF6E_C8FF, 0xFF2B_3A8C),
            "aurora" => (0xFFFF_D6E8, 0xFFFF_8FC7),
            _ => (theme::alpha(t.line2, 0.6), theme::alpha(t.line, 0.6)),
        };
        let pr = [r[0] + w / 2.0 - 30.0, y + 18.0, 60.0, 96.0];
        c.paint(pr, cut::BL | cut::BR, 10.0, Paint::Vertical(top, bottom));
        if id.is_empty() {
            c.glyph("close", pr[0] + 18.0, pr[1] + 36.0, 24.0, t.text3);
        } else {
            c.glyph("cape", pr[0] + 18.0, pr[1] + 36.0, 24.0, 0xFFFF_FFFF);
        }
        let name = c.fit(name, FS, true, w - 20.0);
        c.text(&name, r[0] + w / 2.0, y + 134.0, FS, t.text, true, 0);
        let d = c.fit(desc, FS_SMALL, false, w - 20.0);
        c.text(&d, r[0] + w / 2.0, y + 156.0, FS_SMALL, t.text2, false, 0);
        let label = if sel { "ĐANG ĐEO" } else { "CHỌN" };
        let lw = c.spaced_w(label, 10.0, true, 1.6);
        c.fill([r[0] + 12.0, y + 170.0, w - 24.0, 22.0], cut::BR, 5.0, if sel { t.accent_soft } else { theme::alpha(t.field, 0.85) });
        c.spaced(label, r[0] + (w - lw) / 2.0, y + 181.0, 10.0, if sel { t.accent_ink } else { t.text2 }, true, 1.6);
    }
    let note = "Cape tài khoản (mua hoặc tự tạo trong Tủ đồ của launcher) sẽ thay cape miễn phí. Người dùng LunaClient thấy cape của nhau.";
    let note = c.fit(note, FS_SMALL, false, cw - 20.0);
    c.text(&note, cx, y + 226.0, FS_SMALL, t.text3, false, -1);
}

fn settings_rows() -> Vec<Row> {
    vec![
        Row::Stepper(
            "Độ đục menu",
            |_| format!("{}%", mods::menu_opacity()),
            |_| mods::set_int("menuOpacity", i64::from(mods::menu_opacity().saturating_sub(10).max(mods::MENU_OPACITIES.0))),
            |_| mods::set_int("menuOpacity", i64::from((mods::menu_opacity() + 10).min(mods::MENU_OPACITIES.1))),
        ),
        Row::Opt(Opt::HudBackground),
        Row::Opt(Opt::HudOpacity),
        Row::Opt(Opt::HudTextColour),
        Row::Opt(Opt::HudShadow),
        Row::Info("Phím mở menu mod", |_| "Right Shift".to_owned()),
        Row::Opt(Opt::HudEditorKey),
        Row::Action("Bộ PvP gợi ý (tâm ngắm, giáp, hiệu ứng, lửa thấp…)", "BẬT BỘ PVP", Act::Preset),
        Row::Action("Tuỳ chọn PvP & HUD đầy đủ của Horizon", "MỞ", Act::HorizonOptions),
        Row::Note("Chủ đề và màu của menu theo launcher (Cài đặt › Giao diện)."),
    ]
}

/// Tên một `Opt` theo ngôn ngữ game (Horizon có sẵn bản tiếng Việt).
fn opt_name(o: Opt) -> String {
    lang::get_or(o.caption_key(), o.caption())
}

/// Trang danh sách tuỳ chọn (tuỳ chỉnh một mục, hoặc Cài đặt).
#[allow(clippy::too_many_arguments)]
fn rows_page(c: &mut C<'_>, cfg: &Config, st: &mut State, s: &Settings, [cx, cy, cw, ch]: [f32; 4], title: &str,
    item: Option<&Item>, rows: &[Row], tip: &mut Option<String>) {
    let t = c.t;
    let mut x = cx;
    if item.is_some() {
        let r = [cx, cy, 104.0, 32.0];
        let hot = c.hit(r, "Quay lại", Act::Back);
        c.boxed(r, cut::BR, 6.0, Paint::Solid(theme::alpha(if hot { t.panel_hi } else { t.panel2 }, 0.9)),
            if hot { t.accent2 } else { t.line });
        c.glyph("chevron_left", r[0] + 10.0, cy + 9.0, 14.0, t.text);
        c.text("Quay lại", r[0] + 30.0, cy + 16.0, FS_SMALL, t.text, false, -1);
        x += 120.0;
    }
    let tw = c.spaced(title, x, cy + 16.0, 11.0, t.accent2_ink, true, 2.0);
    c.rule(x + tw + 14.0, cx + cw - 6.0, cy + 16.0);

    let blocked = item.is_some_and(|it| cfg.blocked(it.id));
    let item_on = item.is_none_or(|it| it.on(s));
    let mut y0 = cy + 44.0;
    if let Some(it) = item {
        // Công tắc chính của mục ở đầu trang.
        let r = [cx, y0, cw - 10.0, ROW_H + 6.0];
        c.boxed(r, cut::BR, 10.0, Paint::Solid(theme::alpha(t.panel2, 0.92)), theme::alpha(t.accent, 0.5));
        let desc = c.fit(it.desc, FS_SMALL, false, r[2] - 130.0);
        c.text(it.title, r[0] + 16.0, r[1] + 16.0, FS, t.text, true, -1);
        c.text(&desc, r[0] + 16.0, r[1] + 36.0, FS_SMALL, t.text2, false, -1);
        let i = items().iter().position(|x| std::ptr::eq(x, it)).unwrap_or(0);
        let sr = [r[0] + r[2] - 80.0, r[1] + (r[3] - 24.0) / 2.0, 64.0, 24.0];
        if blocked {
            c.text("SERVER KHOÁ", sr[0] + sr[2], sr[1] + 12.0, FS_SMALL, t.danger, true, 1);
        } else {
            let hot = c.hit(r, it.title, Act::Toggle(i));
            switch(c, sr, item_on, hot);
        }
        y0 += ROW_H + 16.0;
    }

    let view = [cx, y0, cw, cy + ch - y0];
    let content_h = rows.iter().map(|r| row_h(*r)).sum::<f32>();
    st.max_scroll = (content_h - view[3]).max(0.0);
    st.scroll = st.scroll.clamp(0.0, st.max_scroll);
    let start = c.batch.vertices.len();
    let mut y = view[1] - st.scroll;
    for &row in rows {
        let h = row_h(row);
        if y + h >= view[1] && y <= view[1] + view[3] {
            let dim = blocked
                || (item.is_some() && !item_on && matches!(row, Row::Opt(_) | Row::Switch(..) | Row::Stepper(..) | Row::Corner(_) | Row::Station(_)));
            one_row(c, s, row, [cx, y, cw - 10.0, h - 6.0], view, dim, tip);
        }
        y += h;
    }
    let k = c.k;
    c.batch.clip_since(start, view[0] * k, view[1] * k, (view[0] + view[2]) * k, (view[1] + view[3]) * k);
    scrollbar(c, view, content_h, st.scroll);
}

fn row_h(r: Row) -> f32 {
    match r {
        Row::Note(_) => 30.0,
        _ => ROW_H + 6.0,
    }
}

/// Công tắc trượt.
fn switch(c: &mut C<'_>, r: [f32; 4], on: bool, hot: bool) {
    let t = c.t;
    let f = ui::anim(&format!("menu:sw:{:.0}:{:.0}", r[0], r[1]), on, 0.15);
    c.fill(r, cut::BR, 6.0, theme::mix(theme::alpha(t.field, 0.95), t.accent, f));
    c.boxed(r, cut::BR, 6.0, Paint::Solid(0), if hot { t.accent2 } else { theme::alpha(t.line2, 0.8) });
    let kw = r[3] - 8.0;
    let kx = r[0] + 4.0 + (r[2] - kw - 8.0) * f;
    c.fill([kx, r[1] + 4.0, kw, kw], cut::BR, 3.0, theme::mix(t.text2, t.cta_ink, f));
}

#[allow(clippy::too_many_arguments)]
fn one_row(c: &mut C<'_>, s: &Settings, row: Row, r: [f32; 4], view: [f32; 4], dim: bool, tip: &mut Option<String>) {
    let t = c.t;
    let [x, y, w, h] = r;
    if let Row::Note(text) = row {
        let text = c.fit(text, FS_SMALL, false, w - 20.0);
        c.text(&text, x + 4.0, y + h / 2.0 + 3.0, FS_SMALL, t.text3, false, -1);
        return;
    }
    let op = if dim { 0.5 } else { 1.0 };
    c.boxed(r, cut::BR, 8.0, Paint::Solid(theme::alpha(t.panel2, 0.85 * op)), theme::alpha(t.line, op));
    let cyy = y + h / 2.0;

    // Nhãn + điều khiển của từng loại.
    let p = &s.extras.pvp;
    let (label, control): (String, Control) = match row {
        Row::Opt(o) => {
            // Mục con của công tắc đang tắt (vd. góc của ô HUD khi ô tắt) thì mờ, không bấm được.
            let parent_off = o.parent().and_then(|par| par.switch(p)) == Some(false);
            let desc = lang::get_or(o.description_key(), o.description());
            let ctl = match (o, o.switch(p)) {
                (Opt::HudEditorKey, _) => Control::Info(o.value(p).unwrap_or_default()),
                (_, Some(on)) => Control::Switch(on, Act::Opt(o, false)),
                (_, None) => Control::Stepper(o.value(p).unwrap_or_default(), Act::Opt(o, true), Act::Opt(o, false)),
            };
            if parent_off && !dim {
                return one_row(c, s, row, r, view, true, tip);
            }
            if c.mouse_in(r, view) {
                *tip = Some(desc);
            }
            (opt_name(o), ctl)
        }
        Row::Switch(label, get, flip) => (label.to_owned(), Control::Switch(get(s), Act::Do(flip))),
        Row::Stepper(label, value, minus, plus) => (label.to_owned(), Control::Stepper(value(s), Act::Do(minus), Act::Do(plus))),
        Row::Action(label, button, act) => (label.to_owned(), Control::Button(button, act)),
        Row::Info(label, value) => (label.to_owned(), Control::Info(value(s))),
        Row::Corner(id) => (
            "Góc màn hình".to_owned(),
            Control::Stepper(
                super::widgets::corner_name(super::widgets::corner(id)).to_owned(),
                Act::Corner(id, true),
                Act::Corner(id, false),
            ),
        ),
        Row::Station(i) => {
            let Some(st) = super::media::station(i) else { return };
            let info = super::media::station_info(&st);
            let label = if info.is_empty() { st.name } else { format!("{}  ·  {info}", st.name) };
            (label, Control::Button(if super::media::is_current(i) { "ĐANG PHÁT" } else { "PHÁT" }, Act::Station(i)))
        }
        Row::Note(_) | Row::Stations => unreachable!(),
    };
    let control_w = match &control {
        Control::Switch(..) => 64.0,
        Control::Stepper(..) => 200.0,
        Control::Button(b, _) => c.spaced_w(b, 10.0, true, 1.4) + 36.0,
        Control::Info(v) => c.text_w(v, FS_SMALL, false).min(w * 0.45),
    };
    let label = c.fit(&label, FS, false, w - control_w - 44.0);
    c.text(&label, x + 16.0, cyy, FS, theme::alpha(t.text, op), false, -1);
    let right = x + w - 16.0;
    match control {
        Control::Switch(on, act) => {
            let sr = [right - 64.0, cyy - 12.0, 64.0, 24.0];
            let hot = !dim && hit_in(c, r, view, &label, act);
            if dim {
                c.fill(sr, cut::BR, 6.0, theme::alpha(t.field, 0.5));
            } else {
                switch(c, sr, on, hot);
            }
        }
        Control::Stepper(value, back, fwd) => {
            let sr = [right - 200.0, cyy - 14.0, 200.0, 28.0];
            c.boxed(sr, cut::BR, 6.0, Paint::Solid(theme::alpha(t.field, 0.9 * op)), theme::alpha(t.line, op));
            let ink = theme::alpha(t.text, op);
            for (dx, glyph, act) in [(0.0, "chevron_left", back), (172.0, "chevron_right", fwd)] {
                let ar = [sr[0] + dx, sr[1], 28.0, 28.0];
                let hot = !dim && hit_in(c, ar, view, &format!("{label} {glyph}"), act);
                if hot {
                    c.fill(ar, 0, 0.0, t.panel_hi);
                }
                c.glyph(glyph, ar[0] + 7.0, ar[1] + 7.0, 14.0, if hot { t.accent2_ink } else { ink });
            }
            // Bấm vào giữa cũng tiến (chuột phải lùi).
            if !dim {
                hit_in(c, [sr[0] + 28.0, sr[1], 144.0, 28.0], view, &label, fwd);
            }
            let v = c.fit(&value, FS_SMALL, false, 136.0);
            c.text(&v, sr[0] + 100.0, cyy, FS_SMALL, ink, false, 0);
        }
        Control::Button(b, act) => {
            let bw = c.spaced_w(b, 10.0, true, 1.4) + 28.0;
            let br = [right - bw, cyy - 14.0, bw, 28.0];
            if dim {
                c.fill(br, cut::BR, 6.0, theme::alpha(t.field, 0.5));
                c.spaced(b, br[0] + 14.0, cyy, 10.0, theme::alpha(t.text3, op), true, 1.4);
                return;
            }
            // Nhãn dòng trong khoá: nhiều nút cùng chữ (PHÁT của từng đài) không sáng cùng lúc.
            let hot = hit_in(c, br, view, &format!("{label} {b}"), act);
            let hv = ui::anim(&format!("menu:rowbtn:{label}:{b}"), hot, 0.2);
            c.paint(br, cut::BR, 6.0, Paint::cta(t));
            c.fill(br, cut::BR, 6.0, theme::alpha(0xFFFF_FFFF, 0.14 * hv));
            c.spaced(b, br[0] + 14.0, cyy, 10.0, t.cta_ink, true, 1.4);
        }
        Control::Info(v) => {
            let v = c.fit(&v, FS_SMALL, false, w * 0.45);
            c.text(&v, right, cyy, FS_SMALL, t.text2, false, 1);
        }
    }
}

enum Control {
    Switch(bool, Act),
    Stepper(String, Act, Act),
    Button(&'static str, Act),
    Info(String),
}

/// Hộp mô tả cạnh chuột, xuống dòng theo bề rộng.
fn tooltip(c: &mut C<'_>, text: &str, vw: f32, vh: f32) {
    let t = c.t;
    let max = 320.0;
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let cand = if cur.is_empty() { word.to_owned() } else { format!("{cur} {word}") };
        if c.text_w(&cand, FS_SMALL, false) > max && !cur.is_empty() {
            lines.push(std::mem::take(&mut cur));
            cur = word.to_owned();
        } else {
            cur = cand;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    let lh = 18.0;
    let w = lines.iter().map(|l| c.text_w(l, FS_SMALL, false)).fold(0.0f32, f32::max) + 24.0;
    let h = lines.len() as f32 * lh + 14.0;
    let (mx, my) = (c.mouse.0 / c.k, c.mouse.1 / c.k);
    let x = (mx + 14.0).min(vw - w - 6.0).max(6.0);
    let y = if my + 18.0 + h > vh - 6.0 { (my - h - 8.0).max(6.0) } else { my + 18.0 };
    c.boxed([x, y, w, h], cut::BR, 6.0, Paint::Solid(theme::alpha(t.bg2, 0.97)), t.accent2);
    for (i, l) in lines.iter().enumerate() {
        c.text(l, x + 12.0, y + 7.0 + lh * (i as f32 + 0.5), FS_SMALL, t.text, false, -1);
    }
}

impl<A> Ctx<'_, A> {
    /// Chuột (px thiết kế) có nằm trong `r` và trong `clip` không.
    fn mouse_in(&self, r: [f32; 4], clip: [f32; 4]) -> bool {
        let (mx, my) = (self.mouse.0 / self.k, self.mouse.1 / self.k);
        let inside = |[x, y, w, h]: [f32; 4]| mx >= x && mx < x + w && my >= y && my < y + h;
        inside(r) && inside(clip)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bo_dau_de_tim() {
        assert_eq!(fold("Toạ độ"), "toa do");
        assert_eq!(fold("ĐÃ BẬT"), "da bat");
        assert_eq!(fold("Khoảng cách đánh"), "khoang cach danh");
    }

    #[test]
    fn id_khong_trung_va_trung_voi_mod_java_khi_cung_tinh_nang() {
        let mut ids: Vec<&str> = items().iter().map(|i| i.id).collect();
        let n = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), n, "id thẻ bị trùng");
        for id in ["fps", "cps", "coords", "keystrokes", "armor", "potions", "ping", "clock", "crosshair", "fullbright"] {
            assert!(items().iter().any(|i| i.id == id), "thiếu {id}");
        }
    }

    #[test]
    fn bat_tat_doi_dung_cai_dat() {
        let mut s = Settings::default();
        // Cờ Luna ghi tệp thật → không thử ở đây.
        // Radio cũng ghi cờ Luna (qua Backing::Fn để tắt đài khi tắt thẻ).
        for it in items().iter().filter(|it| !matches!(it.backing, Backing::Luna(..)) && !["loadingscreen", "radio"].contains(&it.id)) {
            let before = it.on(&s);
            it.flip(&mut s);
            assert_ne!(it.on(&s), before, "{} không đổi", it.id);
            it.flip(&mut s);
            assert_eq!(it.on(&s), before, "{} không về như cũ", it.id);
        }
    }

    #[test]
    fn loc_va_tim() {
        let s = Settings::default();
        let hud = visible(Filter::Hud, "", &s);
        assert!(hud.iter().all(|&i| items()[i].hud));
        let q = visible(Filter::All, "toa do", &s);
        assert!(q.iter().any(|&i| items()[i].id == "coords"));
        assert!(visible(Filter::All, "zzzz", &s).is_empty());
    }
}
