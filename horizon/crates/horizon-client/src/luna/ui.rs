//! Công cụ vẽ chung của giao diện Luna trên Horizon: chữ phóng theo bội số nguyên điểm ảnh, đo + cắt "…",
//! chuyển động khi rê chuột, vùng bấm, icon và ảnh từ resource pack của launcher (`lunaclient:gui/…`).
//!
//! Toạ độ "thiết kế" (khung 1280×720 của launcher) → GUI px của batch bằng hệ số `k`. Chữ là font của Minecraft
//! (theo "Ép dùng font Unicode") nên bề rộng thay đổi → mọi chữ trong khung cố định đều đo lúc vẽ.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Instant;

use crate::hud::{HudAtlas, HudBatch};

use super::cut::{self, Paint, Pen};
use super::theme::{self, Tokens};

/// Một vùng bấm đã vẽ (GUI px) và việc của nó.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit<A> {
    pub rect: [f32; 4],
    pub act: A,
}

thread_local! {
    /// Giá trị chuyển động theo khoá + thời điểm cập nhật cuối (giây kể từ [`clock`] bắt đầu).
    static ANIM: RefCell<HashMap<String, (f32, f32)>> = RefCell::new(HashMap::new());
    static START: Instant = Instant::now();
}

/// Đồng hồ giao diện (giây).
pub fn clock() -> f32 {
    START.with(|s| s.elapsed().as_secs_f32())
}

/// Tiến tới 1 khi `on`, về 0 khi không, hết `secs` giây cho cả quãng (như transition của launcher).
pub fn anim(key: &str, on: bool, secs: f32) -> f32 {
    let now = clock();
    ANIM.with(|a| {
        let mut a = a.borrow_mut();
        let e = a.entry(key.to_owned()).or_insert((if on { 1.0 } else { 0.0 }, now));
        let dt = (now - e.1).clamp(0.0, 0.1);
        let step = if secs <= 0.0 { 1.0 } else { dt / secs };
        e.0 = if on { (e.0 + step).min(1.0) } else { (e.0 - step).max(0.0) };
        e.1 = now;
        // Đường cong ease-out giống `cubic-bezier(.2,.8,.2,1)` đủ gần.
        1.0 - (1.0 - e.0).powi(3)
    })
}

/// Tách tên client thành phần đậm + phần thường ("LunaClient" → "LUNA" + "CLIENT").
pub fn brand_parts(name: &str) -> (String, String) {
    let ch: Vec<char> = name.chars().collect();
    for i in (1..ch.len()).rev() {
        if ch[i].is_uppercase() && ch[i - 1].is_lowercase() {
            let a: String = ch[..i].iter().collect();
            let b: String = ch[i..].iter().collect();
            return (a.to_uppercase(), b.to_uppercase());
        }
    }
    (name.to_uppercase(), String::new())
}

/// Ngữ cảnh vẽ một khung hình.
pub struct Ctx<'a, A> {
    pub batch: &'a mut HudBatch,
    pub atlas: &'a HudAtlas,
    /// GUI px trên một px thiết kế.
    pub k: f32,
    pub t: &'static Tokens,
    /// Chuột (GUI px).
    pub mouse: (f32, f32),
    pub hits: Vec<Hit<A>>,
}

impl<'a, A> Ctx<'a, A> {
    pub fn new(batch: &'a mut HudBatch, atlas: &'a HudAtlas, k: f32, t: &'static Tokens, mouse: (f32, f32)) -> Self {
        Self { batch, atlas, k, t, mouse, hits: Vec::new() }
    }

    /// Điểm ảnh màn hình trên một GUI px.
    pub fn gs(&self) -> f32 {
        self.batch.scale.max(1.0)
    }

    pub fn pen(&mut self) -> Pen<'_> {
        Pen { batch: &mut *self.batch, atlas: self.atlas, zoom: self.k }
    }

    /// Đường mảnh 1 điểm ảnh (px thiết kế).
    pub fn hair(&mut self) -> f32 {
        self.pen().hair()
    }

    // ------------------------------------------------------------------ hình

    pub fn fill(&mut self, r: [f32; 4], corners: u8, cut: f32, color: u32) {
        self.pen().fill(r, corners, cut, Paint::Solid(color));
    }

    pub fn paint(&mut self, r: [f32; 4], corners: u8, cut: f32, paint: Paint) {
        self.pen().fill(r, corners, cut, paint);
    }

    /// Nền + viền mảnh.
    pub fn boxed(&mut self, r: [f32; 4], corners: u8, cut: f32, fill: Paint, border: u32) {
        let hair = self.hair();
        self.pen().draw(r, corners, cut, Some(fill), border, hair, 0.0, 1.0);
    }

    /// Chỉ phần cột `[from, to]` của khối (lớp màu trượt).
    pub fn reveal(&mut self, r: [f32; 4], corners: u8, cut: f32, paint: Paint, from: f32, to: f32) {
        self.pen().draw(r, corners, cut, Some(paint), 0, 0.0, from, to);
    }

    /// Hình thoi.
    pub fn diamond(&mut self, cx: f32, cy: f32, s: f32, color: u32) {
        self.fill([cx - s / 2.0, cy - s / 2.0, s, s], cut::ALL, s / 2.0, color);
    }

    /// Dấu chữ thập trang trí.
    pub fn cross(&mut self, x: f32, y: f32, color: u32) {
        let h = self.hair();
        self.fill([x - 5.0, y - h / 2.0, 10.0, h], 0, 0.0, color);
        self.fill([x - h / 2.0, y - 5.0, h, 10.0], 0, 0.0, color);
    }

    /// Vạch kẻ mờ dần sang phải.
    pub fn rule(&mut self, x0: f32, x1: f32, y: f32) {
        if x1 <= x0 {
            return;
        }
        let (line, h) = (self.t.line, self.hair());
        self.paint([x0, y, x1 - x0, h], 0, 0.0, Paint::Horizontal(line, theme::alpha(line, 0.5), line & 0x00FF_FFFF));
    }

    // ------------------------------------------------------------------ vùng bấm

    /// Ghi vùng bấm (px thiết kế) có nhãn `label`; trả về true nếu chuột đang ở trên. Nhãn đăng ký với hệ widget của
    /// Horizon → trình đọc màn hình đọc được, `horizon-ctl click-button "<nhãn>"` bấm được.
    pub fn hit(&mut self, [x, y, w, h]: [f32; 4], label: &str, act: A) -> bool {
        let k = self.k;
        let rect = [x * k, y * k, w * k, h * k];
        crate::widgets::record(label, rect, true);
        let (mx, my) = self.mouse;
        let hot = mx >= rect[0] && mx < rect[0] + rect[2] && my >= rect[1] && my < rect[1] + rect[3];
        self.hits.push(Hit { rect, act });
        hot
    }

    // ------------------------------------------------------------------ chữ

    /// Px thiết kế cho một điểm ảnh font ở cỡ `size`: chữ hoa ≈ 0,7 × size, làm tròn thành số NGUYÊN điểm ảnh màn hình
    /// (nghiêng lên từ 1,25) → không điểm ảnh font nào bị kéo lệch, chữ luôn nét kể cả cửa sổ nhỏ.
    pub fn unit(&self, size: f32) -> f32 {
        let real = size * 0.7 / 7.0 * self.k * self.gs();
        let snapped = (real + 0.75).floor().max(1.0);
        snapped / (self.k * self.gs())
    }

    fn styled(s: &str, bold: bool) -> String {
        if bold { format!("§l{s}") } else { s.to_owned() }
    }

    /// Bề rộng chữ (px thiết kế).
    pub fn text_w(&self, s: &str, size: f32, bold: bool) -> f32 {
        if s.is_empty() {
            return 0.0;
        }
        self.atlas.font.width(&Self::styled(s, bold)) * self.unit(size)
    }

    /// Vẽ chữ canh `align` (-1 trái, 0 giữa, 1 phải) quanh `x`, giữa dòng ở `cy`; trả về bề rộng.
    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, s: &str, x: f32, cy: f32, size: f32, color: u32, bold: bool, align: i8) -> f32 {
        if s.is_empty() || (color >> 24) == 0 {
            return self.text_w(s, size, bold);
        }
        let u = self.unit(size);
        let w = self.text_w(s, size, bold);
        let x0 = match align {
            a if a < 0 => x,
            0 => x - w / 2.0,
            _ => x - w,
        };
        // Chữ hoa (7 điểm ảnh font, đỉnh ở hàng 1) nằm giữa dòng ở cy; góc chữ canh vào lưới điểm ảnh màn hình.
        let y0 = cy - 4.5 * u;
        let gs = self.gs();
        let (ax, ay) = ((x0 * self.k * gs).round() / gs, (y0 * self.k * gs).round() / gs);
        let start = self.batch.vertices.len();
        let styled = Self::styled(s, bold);
        self.batch.text(self.atlas, &styled, ax, ay, theme::hud(color), false);
        let scale = u * self.k;
        self.batch.scale_since(start, ax, ay, scale, scale);
        w
    }

    /// Cắt chữ cho vừa `max` px thiết kế, thêm "…".
    pub fn fit(&self, s: &str, size: f32, bold: bool, max: f32) -> String {
        if self.text_w(s, size, bold) <= max {
            return s.to_owned();
        }
        let ch: Vec<char> = s.chars().collect();
        let mut n = ch.len();
        while n > 1 {
            n -= 1;
            let cand = format!("{}…", ch[..n].iter().collect::<String>().trim_end());
            if self.text_w(&cand, size, bold) <= max {
                return cand;
            }
        }
        "…".to_owned()
    }

    /// Cỡ lớn nhất ≤ `size` (bước `step`, không dưới `min`) để chữ vừa `max`.
    pub fn shrink(&self, s: &str, mut size: f32, bold: bool, max: f32, min: f32, step: f32) -> f32 {
        while size > min && self.text_w(s, size, bold) > max {
            size -= step;
        }
        size.max(min)
    }

    /// Chữ giãn `spacing` px thiết kế giữa các ký tự (nhãn phụ in hoa, wordmark); trả về bề rộng.
    #[allow(clippy::too_many_arguments)]
    pub fn spaced(&mut self, s: &str, x: f32, cy: f32, size: f32, color: u32, bold: bool, spacing: f32) -> f32 {
        let mut cx = x;
        let mut buf = [0u8; 4];
        for c in s.chars() {
            let ch = c.encode_utf8(&mut buf);
            self.text(ch, cx, cy, size, color, bold, -1);
            cx += self.text_w(ch, size, bold) + spacing;
        }
        (cx - x - spacing).max(0.0)
    }

    pub fn spaced_w(&self, s: &str, size: f32, bold: bool, spacing: f32) -> f32 {
        let mut buf = [0u8; 4];
        let n = s.chars().count();
        s.chars().map(|c| self.text_w(c.encode_utf8(&mut buf), size, bold)).sum::<f32>()
            + spacing * n.saturating_sub(1) as f32
    }

    /// Cỡ lớn nhất ≤ `size` (bước 2, không dưới 12) để chữ giãn vừa `max` (tên client cỡ lớn).
    pub fn fit_spaced(&self, s: &str, mut size: f32, bold: bool, spacing: f32, max: f32) -> f32 {
        while size > 12.0 && self.spaced_w(s, size, bold, spacing) > max {
            size -= 2.0;
        }
        size
    }

    // ------------------------------------------------------------------ ảnh

    /// Sprite có trong atlas không (resource pack của launcher đã nạp).
    pub fn has(&self, name: &str) -> bool {
        self.atlas.sprites.contains_key(name)
    }

    /// Icon glyph trắng tô màu (`lunaclient:gui/glyph/<name>`), ô `size` px thiết kế; ảnh chừa lề ~15 % → vẽ to
    /// hơn 1,25 lần quanh tâm. Thiếu pack → hình thoi nhỏ thay chỗ.
    pub fn glyph(&mut self, name: &str, x: f32, y: f32, size: f32, color: u32) {
        let key = format!("lunaclient:gui/glyph/{name}");
        match self.atlas.sprites.get(&key).copied() {
            Some(r) => {
                let big = size * 1.25;
                let (gx, gy) = ((x - (big - size) / 2.0) * self.k, (y - (big - size) / 2.0) * self.k);
                self.batch.rect_uv(gx, gy, big * self.k, big * self.k, r, theme::hud(color));
            }
            None => self.diamond(x + size / 2.0, y + size / 2.0, size * 0.4, color),
        }
    }

    /// Ảnh lớn (nền) phủ kín `[x, y, w, h]` GUI px, cắt phần thừa (`object-fit: cover`). Không qua atlas (atlas giao
    /// diện chỉ nhận ảnh ≤ 1024×512) mà qua `HudBatch::picture` — texture riêng, rời màn hình là giải phóng. `aspect`
    /// = rộng/cao của ảnh (ảnh nền do `scripts/make-horizon-pack.py` dựng luôn 16:9). Trả về false nếu thiếu ảnh.
    pub fn cover_picture(&mut self, name: &str, aspect: f32, [x, y, w, h]: [f32; 4], tint: u32) -> bool {
        if w <= 0.0 || h <= 0.0 || aspect <= 0.0 {
            return false;
        }
        let (dw, dh) = if w / h > aspect { (w, w / aspect) } else { (h * aspect, h) };
        let (dx, dy) = (x + (w - dw) / 2.0, y + (h - dh) / 2.0);
        let start = self.batch.vertices.len();
        self.batch.picture(self.atlas, name, dx, dy, dw, dh, theme::hud(tint));
        if self.batch.vertices.len() == start {
            return false;
        }
        self.batch.clip_since(start, x, y, x + w, y + h);
        true
    }

    /// Ảnh vừa khít trong ô vuông `[x, y, s, s]` px thiết kế, giữ tỉ lệ (`object-fit: contain`).
    pub fn contain(&mut self, name: &str, [x, y, w, h]: [f32; 4]) -> bool {
        let Some(r) = self.atlas.sprites.get(name).copied() else { return false };
        if r.w == 0 || r.h == 0 {
            return false;
        }
        let s = (w / r.w as f32).min(h / r.h as f32);
        let (dw, dh) = (r.w as f32 * s, r.h as f32 * s);
        let (dx, dy) = (x + (w - dw) / 2.0, y + (h - dh) / 2.0);
        let k = self.k;
        self.batch.rect_uv(dx * k, dy * k, dw * k, dh * k, r, u32::MAX);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tach_ten_client() {
        assert_eq!(brand_parts("LunaClient"), ("LUNA".into(), "CLIENT".into()));
        assert_eq!(brand_parts("TachyonClient"), ("TACHYON".into(), "CLIENT".into()));
        assert_eq!(brand_parts("Luna"), ("LUNA".into(), String::new()));
    }
}
