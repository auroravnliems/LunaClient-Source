//! Sunset 0.3.1 (https://github.com/WitherBlitz/Sunset, `mixins/sunset/runtime.rs`) — MIT, Copyright (c) 2026 WitherBlitz,
//! giấy phép đầy đủ ở `LICENSE` cạnh tệp này. Gộp vào fork Luna (không còn là mixin):
//! - bộ điều tiết số worker dựng chunk theo giật khung (`Governor`, nguyên thuật toán gốc),
//! - FPS nền / thu nhỏ (ý tưởng Dynamic FPS),
//! - luồng phụ ưu tiên thấp trên Windows (`horizon_threads::sunset_pool`, luôn bật).
//!
//! Khác bản gốc: mod tối ưu đi kèm Horizon bản Luna nên LUÔN chạy, không có thẻ bật/tắt trong menu mod (người dùng
//! chốt 29/11: mod tối ưu như bộ Fabulously Optimized bên Java, bật/tắt cần khởi động lại → không để người chơi tưởng
//! là tính năng LunaClient). Chủ server/brand vẫn tắt được bằng `disabledModules: ["sunset"]`. Cài đặt (nếu cần đổi)
//! ở `config/lunaclient-mods.json`; không có lệnh `/sunset`. Bỏ "cull lá qua section" (tác giả đo không nhanh hơn,
//! tán cây mỏng đi) và "cache block-entity" (tuỳ chọn sẵn của Horizon).
use std::cell::RefCell;
use std::time::Instant;

use super::super::mods;

/// Id trong `disabledModules` (chủ server/brand tắt bộ điều tiết + FPS nền; ưu tiên luồng phụ luôn chạy).
pub const ID: &str = "sunset";
const KEY_GOVERNOR: &str = "sunsetGovernor";
const KEY_BACKGROUND_FPS: &str = "sunsetBackgroundFps";
const KEY_MINIMIZED_FPS: &str = "sunsetMinimizedFps";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GovernorMode {
    Off,
    Auto,
    Fixed(usize),
}

impl GovernorMode {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "off" | "stock" => Some(Self::Off),
            "auto" | "adaptive" => Some(Self::Auto),
            n => n.parse::<usize>().ok().filter(|&n| n >= 1).map(Self::Fixed),
        }
    }
    pub fn as_setting(self) -> String {
        match self {
            Self::Off => "off".into(),
            Self::Auto => "auto".into(),
            Self::Fixed(n) => n.to_string(),
        }
    }
    pub fn label(self) -> String {
        match self {
            Self::Off => "Tắt (gốc)".into(),
            Self::Auto => "Tự động".into(),
            Self::Fixed(n) => format!("{n} worker"),
        }
    }
    /// Thứ tự nút ‹ ›: Tự động → Tắt → 2 → 4 → 6 → 8 → Tự động.
    pub fn next(self) -> Self {
        match self {
            Self::Auto => Self::Off,
            Self::Off => Self::Fixed(2),
            Self::Fixed(n) if n < 8 => Self::Fixed(n + 2),
            Self::Fixed(_) => Self::Auto,
        }
    }
    pub fn prev(self) -> Self {
        match self {
            Self::Auto => Self::Fixed(8),
            Self::Fixed(n) if n > 2 => Self::Fixed(n - 2),
            Self::Fixed(_) => Self::Off,
            Self::Off => Self::Auto,
        }
    }
}

/// Sunset có chạy không: luôn chạy, trừ khi chủ server/brand tắt.
pub fn on() -> bool {
    !super::super::active().is_some_and(|c| c.blocked(ID))
}

pub fn governor() -> GovernorMode {
    mods::string(KEY_GOVERNOR).and_then(|v| GovernorMode::parse(&v)).unwrap_or(GovernorMode::Auto)
}

pub fn set_governor(m: GovernorMode) {
    mods::set_string(KEY_GOVERNOR, &m.as_setting());
}

/// FPS khi cửa sổ không được chọn (có thế giới), 0 = tắt.
pub fn background_fps() -> u32 {
    mods::int(KEY_BACKGROUND_FPS, 30, (0, 260)) as u32
}

/// FPS khi thu nhỏ cửa sổ, 0 = tắt.
pub fn minimized_fps() -> u32 {
    mods::int(KEY_MINIMIZED_FPS, 5, (0, 260)) as u32
}

pub fn fps_label(fps: u32) -> String {
    if fps == 0 { "Tắt".into() } else { format!("{fps} FPS") }
}

/// Nút ‹ › FPS nền: 30 → 15 → 60 → Tắt → 30 (như bản gốc).
pub fn step_background_fps(forward: bool) {
    let order = [30, 15, 60, 0];
    mods::set_int(KEY_BACKGROUND_FPS, step(&order, background_fps(), forward) as i64);
}

/// Nút ‹ › FPS thu nhỏ: 5 → 1 → 10 → Tắt → 5.
pub fn step_minimized_fps(forward: bool) {
    let order = [5, 1, 10, 0];
    mods::set_int(KEY_MINIMIZED_FPS, step(&order, minimized_fps(), forward) as i64);
}

fn step(order: &[u32], now: u32, forward: bool) -> u32 {
    let i = order.iter().position(|&v| v == now).unwrap_or(0);
    let n = order.len();
    order[if forward { (i + 1) % n } else { (i + n - 1) % n }]
}

/// Trần FPS khi cửa sổ ở nền (`None` = không giới hạn thêm). Horizon giữ giới hạn thấp nhất.
pub fn background_cap(bg: u32, min: u32, focused: bool, minimized: bool, in_world: bool) -> Option<i32> {
    if minimized && min > 0 {
        return Some(min as i32);
    }
    if !focused && in_world && bg > 0 {
        return Some(bg as i32);
    }
    None
}

// ---------------------------------------------------------------------------------------------- bộ điều tiết (gốc)

// A frame is a stutter when it took at least twice the smoothed frame time, 8 ms more than it, and 20 ms in all.
const STUTTER_RATIO: f32 = 2.0;
const STUTTER_MARGIN_MS: f32 = 8.0;
const STUTTER_FLOOR_MS: f32 = 20.0;
// At most one cut per half second; one worker back after four seconds without a stutter.
const CUT_COOLDOWN_S: f64 = 0.5;
const RAISE_AFTER_S: f64 = 4.0;
const EMA_ALPHA: f32 = 0.05;

#[derive(Clone, Debug)]
pub struct Governor {
    pub cap: usize,
    pub ema_ms: f32,
    smooth_since: f64,
    last_cut: f64,
    pub cuts: u32,
    pub raises: u32,
    pub applied: usize,
}

impl Default for Governor {
    fn default() -> Self {
        Self::new()
    }
}

pub fn min_workers(workers: usize) -> usize {
    workers.clamp(1, 2)
}

pub fn start_workers(workers: usize) -> usize {
    (workers / 2).max(min_workers(workers))
}

impl Governor {
    pub fn new() -> Self {
        Self { cap: 0, ema_ms: 0.0, smooth_since: 0.0, last_cut: f64::NEG_INFINITY, cuts: 0, raises: 0, applied: 0 }
    }

    pub fn is_stutter(&self, frame_ms: f32) -> bool {
        self.ema_ms > 0.0
            && frame_ms >= STUTTER_FLOOR_MS
            && frame_ms > self.ema_ms * STUTTER_RATIO
            && frame_ms > self.ema_ms + STUTTER_MARGIN_MS
    }

    /// The cap for this frame (0: every worker may take jobs). Menus, loading and Off leave every worker.
    pub fn frame(&mut self, mode: GovernorMode, workers: usize, playing: bool, now: f64, frame_ms: f32) -> usize {
        let workers = workers.max(1);
        let cap = match mode {
            GovernorMode::Off => 0,
            _ if !playing => 0,
            GovernorMode::Fixed(n) => n.clamp(1, workers),
            GovernorMode::Auto => self.adapt(workers, now, frame_ms),
        };
        self.applied = if cap >= workers { 0 } else { cap };
        self.applied
    }

    fn adapt(&mut self, workers: usize, now: f64, frame_ms: f32) -> usize {
        let (min, max) = (min_workers(workers), workers);
        if self.cap == 0 {
            self.cap = start_workers(workers);
            self.smooth_since = now;
        }
        self.cap = self.cap.clamp(min, max);
        if !frame_ms.is_finite() || frame_ms <= 0.0 {
            return self.cap;
        }
        if self.is_stutter(frame_ms) {
            if now - self.last_cut >= CUT_COOLDOWN_S && self.cap > min {
                self.cap = (self.cap * 3 / 4).max(min);
                self.cuts += 1;
                self.last_cut = now;
            }
            self.smooth_since = now;
            return self.cap;
        }
        self.ema_ms = if self.ema_ms == 0.0 { frame_ms } else { self.ema_ms + (frame_ms - self.ema_ms) * EMA_ALPHA };
        if now - self.smooth_since >= RAISE_AFTER_S {
            if self.cap < max {
                self.cap += 1;
                self.raises += 1;
            }
            self.smooth_since = now;
        }
        self.cap
    }
}

struct State {
    governor: Governor,
    clock: Instant,
    last: Option<Instant>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State { governor: Governor::new(), clock: Instant::now(), last: None });
}

/// Mỗi khung hình trên luồng vẽ: đo thời gian khung, tính trần worker và đặt cho pool. `playing` = đang trong thế giới,
/// không mở màn hình nào.
pub fn frame(playing: bool) {
    let workers = horizon_threads::jobs::pool().threads();
    let mode = if on() { governor() } else { GovernorMode::Off };
    let cap = STATE.with(|s| {
        let mut s = s.borrow_mut();
        let now = Instant::now();
        let frame_ms = s.last.map_or(0.0, |t| now.duration_since(t).as_secs_f32() * 1000.0);
        s.last = Some(now);
        let t = s.clock.elapsed().as_secs_f64();
        s.governor.frame(mode, workers, playing, t, frame_ms)
    });
    horizon_threads::sunset_pool::set_cap(cap);
}

/// Dòng trạng thái cho thẻ menu: worker đang cho chạy / tổng, số lần cắt vì giật.
pub fn status() -> String {
    let workers = horizon_threads::jobs::pool().threads();
    let (applied, cuts) = STATE.with(|s| {
        let s = s.borrow();
        (s.governor.applied, s.governor.cuts)
    });
    let active = if applied == 0 { workers } else { applied };
    format!("{active}/{workers} worker · giữ lại {} · cắt {cuts} lần", horizon_threads::sunset_pool::waiting())
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 13;

    #[test]
    fn tu_dong_bat_dau_nua_pool_menu_khong_gioi_han() {
        let mut g = Governor::new();
        assert_eq!(g.frame(GovernorMode::Auto, W, true, 0.0, 7.0), 6);
        let mut g = Governor::new();
        assert_eq!(g.frame(GovernorMode::Auto, W, false, 0.0, 7.0), 0);
        assert_eq!(g.frame(GovernorMode::Off, W, true, 0.1, 7.0), 0);
        assert_eq!(g.frame(GovernorMode::Fixed(4), W, true, 0.2, 7.0), 4);
    }

    #[test]
    fn giat_thi_cat_muot_thi_tang() {
        let mut g = Governor::new();
        let mut t = 0.0;
        for _ in 0..200 {
            t += 0.007;
            g.frame(GovernorMode::Auto, W, true, t, 7.0);
        }
        let before = g.cap;
        t += 0.06;
        let after = g.frame(GovernorMode::Auto, W, true, t, 60.0);
        assert!(after < before, "khung 60 ms phải cắt worker ({before} → {after})");
        for _ in 0..1200 {
            t += 0.007;
            g.frame(GovernorMode::Auto, W, true, t, 7.0);
        }
        assert!(g.cap > after, "mượt lâu thì trả worker lại");
    }

    #[test]
    fn fps_nen_va_thu_nho() {
        assert_eq!(background_cap(30, 5, false, false, true), Some(30));
        assert_eq!(background_cap(30, 5, false, true, true), Some(5));
        assert_eq!(background_cap(30, 5, true, false, true), None);
        assert_eq!(background_cap(30, 5, false, false, false), None, "menu chính không giới hạn");
        assert_eq!(background_cap(0, 0, false, true, true), None);
        assert_eq!(step(&[30, 15, 60, 0], 30, true), 15);
        assert_eq!(step(&[30, 15, 60, 0], 30, false), 0);
        assert_eq!(GovernorMode::Auto.next().prev(), GovernorMode::Auto);
    }
}
