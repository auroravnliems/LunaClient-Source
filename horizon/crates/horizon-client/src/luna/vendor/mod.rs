//! Mod cộng đồng gộp vào fork Luna (giữ giấy phép gốc trong thư mục từng mod, ghi nguồn trong README fork).
pub mod sunset;

/// Rider HUD (maliferen/horizon-rider-hud 0.1.0, MIT, Copyright (c) 2026 maliferen — `rider_hud/LICENSE`): cưỡi thú vẫn
/// hiện thanh đói (vanilla thay nó bằng máu thú). Thẻ "Rider HUD" trong menu mod, mặc định bật.
pub fn rider_hud_on() -> bool {
    super::active().is_some_and(|c| !c.blocked("riderhud")) && super::mods::on("riderhud", true)
}

/// Status Effect Bars (A5b84, LGPL-3.0-or-later; bản Horizon của sparticle — `status_effect_bars/COPYING*`): thanh thời
/// gian còn lại dưới mỗi biểu tượng hiệu ứng trên HUD. Thẻ "Thanh hiệu ứng", mặc định bật.
pub fn effect_bars_on() -> bool {
    super::active().is_some_and(|c| !c.blocked("effectbars")) && super::mods::on("effectbars", true)
}

/// Thời gian dài nhất (tick) mỗi hiệu ứng đang có từng có kể từ lần được áp gần nhất: thay cho trường `maxDuration` mà
/// mixin `MobEffectInstanceMixin` của mod gốc gắn vào hiệu ứng. Thời gian tăng lên (uống lại, server làm mới) thì lấy
/// mốc mới; hiệu ứng hết thì quên mốc.
pub fn effect_max_durations(list: &[(&'static str, i32)]) -> Vec<(&'static str, i32)> {
    use std::sync::Mutex;
    static MAX: Mutex<Vec<(&'static str, i32)>> = Mutex::new(Vec::new());
    let mut max = MAX.lock().unwrap_or_else(|e| e.into_inner());
    let next: Vec<_> = list
        .iter()
        .map(|&(id, duration)| {
            let before = max.iter().find(|(m, _)| *m == id).map_or(0, |&(_, d)| d);
            (id, before.max(duration))
        })
        .collect();
    *max = next.clone();
    next
}

/// Bong bóng oxy dời lên bao nhiêu px để nằm trên các hàng máu thú (mỗi hàng 10 tim cao 10 px; như `air_bubbles_shift_y`
/// của Rider HUD).
pub fn rider_air_shift(vehicle_hearts: i32) -> i32 {
    if vehicle_hearts <= 0 { 0 } else { (vehicle_hearts + 9) / 10 * 10 }
}
