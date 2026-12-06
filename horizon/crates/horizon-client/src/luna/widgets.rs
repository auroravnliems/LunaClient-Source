//! Ô HUD riêng của Luna (Horizon không có): la bàn, RAM, đếm ngày, resource pack, độ no, trạng thái chạy — cùng
//! tính năng mod Java (`features/Feature.java`). Bật/tắt + góc lưu ở `lunaclient-mods.json` ([`super::mods`]), vị
//! trí kéo thả + cỡ dùng chung `Layout` của Horizon (`hudPlace:` trong horizon-extras.txt) nên trình chỉnh HUD gốc
//! kéo được. Tệp này chỉ dựng chữ (test được); game đọc số liệu và vẽ (`game/entities/pvp.rs`, `// LUNA:`).

use crate::extras::Corner;
use crate::pvp_hud::WidgetId;

use super::mods;

/// Một ô HUD Luna.
#[derive(Clone, Copy, Debug)]
pub struct Def {
    pub id: &'static str,
    pub widget: WidgetId,
    pub corner: Corner,
    /// Bật sẵn khi người chơi chưa chọn (như mod Java).
    pub default: bool,
}

pub const ALL: [Def; 10] = [
    Def { id: "direction", widget: WidgetId::LunaDirection, corner: Corner::TopLeft, default: false },
    Def { id: "memory", widget: WidgetId::LunaMemory, corner: Corner::TopRight, default: false },
    Def { id: "daycounter", widget: WidgetId::LunaDay, corner: Corner::TopRight, default: false },
    Def { id: "packdisplay", widget: WidgetId::LunaPack, corner: Corner::BottomLeft, default: false },
    Def { id: "food", widget: WidgetId::LunaFood, corner: Corner::BottomRight, default: false },
    Def { id: "sprint", widget: WidgetId::LunaSprint, corner: Corner::BottomLeft, default: false },
    Def { id: "totempops", widget: WidgetId::LunaTotems, corner: Corner::TopRight, default: true },
    Def { id: "stopwatch", widget: WidgetId::LunaStopwatch, corner: Corner::TopLeft, default: false },
    Def { id: "mediaplayer", widget: WidgetId::LunaMedia, corner: Corner::BottomLeft, default: false },
    Def { id: "radio", widget: WidgetId::LunaRadio, corner: Corner::BottomLeft, default: false },
];

pub fn def(id: &str) -> Option<&'static Def> {
    ALL.iter().find(|d| d.id == id)
}

/// Ô `id` đang bật (và không bị chủ server khoá).
pub fn on(id: &str) -> bool {
    mods::on(id, def(id).is_some_and(|d| d.default)) && !super::active().is_some_and(|c| c.blocked(id))
}

/// Có ô Luna nào bật không (không thì HUD khỏi đọc gì).
pub fn any() -> bool {
    super::active().is_some() && ALL.iter().any(|d| on(d.id))
}

/// Góc người chơi chọn cho ô `id` (mặc định theo [`ALL`]).
pub fn corner(id: &str) -> Corner {
    let fallback = def(id).map_or(Corner::TopLeft, |d| d.corner);
    let default = Corner::ALL.iter().position(|&c| c == fallback).unwrap_or(0) as i64;
    let i = mods::int(&format!("hudCorner.{id}"), default, (0, Corner::ALL.len() as i64 - 1));
    Corner::ALL[i as usize]
}

/// Đổi góc sang góc kế tiếp (`back` = góc trước).
pub fn cycle_corner(id: &str, back: bool) {
    let now = Corner::ALL.iter().position(|&c| c == corner(id)).unwrap_or(0);
    let n = Corner::ALL.len();
    let next = if back { (now + n - 1) % n } else { (now + 1) % n };
    mods::set_int(&format!("hudCorner.{id}"), next as i64);
}

pub fn corner_name(c: Corner) -> &'static str {
    match c {
        Corner::TopLeft => "Trên trái",
        Corner::TopRight => "Trên phải",
        Corner::BottomLeft => "Dưới trái",
        Corner::BottomRight => "Dưới phải",
    }
}

/// Tên ô hiện trong trình chỉnh HUD khi chưa có gì để hiện.
pub fn stand_in(id: &str) -> &'static str {
    match id {
        "direction" => "La bàn",
        "memory" => "RAM",
        "daycounter" => "Đếm ngày",
        "packdisplay" => "Resource pack",
        "food" => "Độ no",
        "sprint" => "Trạng thái chạy",
        "totempops" => "Đếm Totem",
        "stopwatch" => "Bấm giờ",
        "mediaplayer" => "Media player",
        "radio" => "Radio",
        _ => "Luna",
    }
}

// ---------------------------------------------------------------------------------------------- chữ

/// `yaw` của Minecraft (0 = Nam, 90 = Tây) → "Đông Bắc · 45°" (độ tính từ Bắc theo chiều kim đồng hồ).
pub fn direction(yaw: f32) -> String {
    const NAMES: [&str; 8] = ["Bắc", "Đông Bắc", "Đông", "Đông Nam", "Nam", "Tây Nam", "Tây", "Tây Bắc"];
    let deg = (yaw + 180.0).rem_euclid(360.0);
    let i = ((deg + 22.5) / 45.0).floor() as usize % 8;
    format!("{} · {}°", NAMES[i], deg.round() as i32 % 360)
}

/// Bộ nhớ tiến trình → "RAM 812 MB" / "RAM 1,2 GB".
pub fn memory(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb >= 1024.0 {
        format!("RAM {} GB", comma(mb / 1024.0, 1))
    } else {
        format!("RAM {} MB", mb.round() as u64)
    }
}

/// Giờ trong ngày của thế giới (tick, cộng dồn) → "Ngày 12".
pub fn day(day_time: i64) -> String {
    format!("Ngày {}", day_time.div_euclid(24000) + 1)
}

/// Độ no + bão hoà → "Độ no 18 · Bão hoà 5,2".
pub fn food(food: i32, saturation: f32) -> String {
    format!("Độ no {food} · Bão hoà {}", comma(f64::from(saturation.max(0.0)), 1))
}

/// Trạng thái di chuyển; `None` khi chỉ đang đi bộ.
pub fn movement(sprinting: bool, crouching: bool, flying: bool, toggle_sprint: bool, toggle_crouch: bool) -> Option<String> {
    let s = if flying {
        "Đang bay"
    } else if crouching {
        if toggle_crouch { "Đang ngồi (bật sẵn)" } else { "Đang ngồi" }
    } else if sprinting {
        if toggle_sprint { "Đang chạy (bật sẵn)" } else { "Đang chạy" }
    } else {
        return None;
    };
    Some(s.to_owned())
}

/// Resource pack trên cùng người chơi bật (bỏ pack gốc + pack giao diện Luna) → tên gọn; không có = "Mặc định".
pub fn pack(enabled: &[String]) -> String {
    enabled
        .iter()
        .rev()
        .map(|p| p.trim())
        .find(|p| !matches!(*p, "vanilla" | "fabric" | "high_contrast" | "programmer_art") && !p.contains("lunaclient"))
        .map(|p| {
            let p = p.strip_prefix("file/").unwrap_or(p);
            let p = p.strip_suffix(".zip").unwrap_or(p);
            format!("Pack: {p}")
        })
        .unwrap_or_else(|| "Pack: Mặc định".to_owned())
}

/// Số thập phân kiểu Việt Nam (dấu phẩy).
fn comma(v: f64, decimals: usize) -> String {
    format!("{v:.decimals$}").replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_ban() {
        assert_eq!(direction(180.0), "Bắc · 0°");
        assert_eq!(direction(-90.0), "Đông · 90°");
        assert_eq!(direction(0.0), "Nam · 180°");
        assert_eq!(direction(90.0), "Tây · 270°");
        assert_eq!(direction(225.0), "Đông Bắc · 45°");
    }

    #[test]
    fn chu_cac_o() {
        assert_eq!(memory(812 * 1024 * 1024), "RAM 812 MB");
        assert_eq!(memory(1288 * 1024 * 1024), "RAM 1,3 GB");
        assert_eq!(day(0), "Ngày 1");
        assert_eq!(day(24000 * 11 + 5), "Ngày 12");
        assert_eq!(food(18, 5.2), "Độ no 18 · Bão hoà 5,2");
        assert_eq!(movement(true, false, false, true, false).as_deref(), Some("Đang chạy (bật sẵn)"));
        assert_eq!(movement(false, false, false, true, true), None);
        let packs = ["vanilla".to_owned(), "file/Faithful 32x.zip".to_owned(), "file/lunaclient-horizon.zip".to_owned()];
        assert_eq!(pack(&packs), "Pack: Faithful 32x");
        assert_eq!(pack(&["vanilla".to_owned()]), "Pack: Mặc định");
    }
}
