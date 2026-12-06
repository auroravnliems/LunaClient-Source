//! Zoom (giữ C, cuộn chuột chỉnh mức) và Freelook (giữ Alt trái: camera xoay quanh nhân vật, người không xoay) — cùng
//! tính năng mod Java (`features/Modules.java`). Horizon đã bỏ zoom ra mod native (không còn tải được) và cố ý không có
//! freelook, nên Luna tự làm: zoom đi qua đường `native_zoom_now` sẵn có của engine (FOV, mượt, giảm độ nhạy chuột),
//! freelook cộng độ lệch vào góc của thực thể camera trong `camera_view`. Tệp này giữ cài đặt + phép tính (test được);
//! game nối ở `game/interface/luna_camera.rs`.

use super::mods;

/// Mức phóng (lần), bước 0,5.
pub const ZOOM_RANGE: (f32, f32) = (1.5, 10.0);
const ZOOM_DEFAULT: f32 = 4.0;

/// Zoom có bật không (mặc định bật như mod Java) và không bị chủ server khoá.
pub fn zoom_on() -> bool {
    feature("zoom")
}

/// Freelook có bật không (mặc định bật như mod Java) và không bị chủ server khoá.
pub fn freelook_on() -> bool {
    feature("freelook")
}

fn feature(id: &str) -> bool {
    super::active().is_some_and(|c| !c.blocked(id)) && mods::on(id, true)
}

/// Mức phóng người chơi chọn (lưu ×10 dưới khoá `zoomFactor10`).
pub fn zoom_factor() -> f32 {
    let (lo, hi) = ZOOM_RANGE;
    mods::int("zoomFactor10", (ZOOM_DEFAULT * 10.0) as i64, ((lo * 10.0) as i64, (hi * 10.0) as i64)) as f32 / 10.0
}

pub fn set_zoom_factor(f: f32) {
    let (lo, hi) = ZOOM_RANGE;
    mods::set_int("zoomFactor10", (f.clamp(lo, hi) * 10.0).round() as i64);
}

/// Bánh xe khi đang zoom: lên = phóng thêm 0,5 lần.
pub fn zoom_step(f: f32, up: bool) -> f32 {
    let (lo, hi) = ZOOM_RANGE;
    (f + if up { 0.5 } else { -0.5 }).clamp(lo, hi)
}

pub fn smooth_zoom() -> bool {
    mods::on("smoothZoom", true)
}

/// Độ nhạy chuột khi zoom: chia theo mức phóng (như kính viễn vọng), không dưới 0,05.
pub fn zoom_turn(factor: f32) -> f32 {
    (1.0 / factor).clamp(0.05, 1.0)
}

/// Cộng một lần xoay chuột (đơn vị `Entity.turn`) vào độ lệch freelook `(yaw, pitch)`; pitch tổng (gốc + lệch) giữ
/// trong [-90, 90] như game gốc.
pub fn freelook_turn(offset: (f32, f32), base_pitch: f32, x: f64, y: f64) -> (f32, f32) {
    let yaw = offset.0 + (x * 0.15) as f32;
    let pitch = (base_pitch + offset.1 + (y * 0.15) as f32).clamp(-90.0, 90.0) - base_pitch;
    (yaw, pitch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buoc_zoom_va_do_nhay() {
        assert_eq!(zoom_step(4.0, true), 4.5);
        assert_eq!(zoom_step(10.0, true), 10.0);
        assert_eq!(zoom_step(1.5, false), 1.5);
        assert_eq!(zoom_turn(4.0), 0.25);
        assert_eq!(zoom_turn(100.0), 0.05);
    }

    #[test]
    fn freelook_giu_pitch_trong_gioi_han() {
        let (yaw, pitch) = freelook_turn((0.0, 0.0), 80.0, 100.0, 1000.0);
        assert_eq!(yaw, 15.0);
        assert_eq!(80.0 + pitch, 90.0);
        let (_, pitch) = freelook_turn((0.0, 0.0), -80.0, 0.0, -1000.0);
        assert_eq!(-80.0 + pitch, -90.0);
    }
}
