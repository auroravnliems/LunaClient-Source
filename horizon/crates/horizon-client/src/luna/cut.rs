//! Khối góc vát của ngôn ngữ thiết kế launcher Luna (clip-path + viền inset 1px): khối vuông có một hoặc vài góc cắt
//! chéo 45°. Bản Java (`screen/Cut.java`) tô từng hàng điểm ảnh; ở Horizon `HudBatch` nhận đỉnh có màu riêng, nên
//! khối là một đa giác lồi (quạt tam giác), viền là vành giữa đa giác ngoài và đa giác thu vào, dải màu tô theo đỉnh
//! (GPU nội suy). Mọi toạ độ canh theo điểm ảnh thật (`HudBatch::scale` × `zoom`) để cạnh và đường chéo luôn sắc.

use crate::hud::{HudAtlas, HudBatch};

use super::theme::{self, Tokens};

pub const TL: u8 = 1;
pub const TR: u8 = 2;
pub const BR: u8 = 4;
pub const BL: u8 = 8;
pub const ALL: u8 = TL | TR | BR | BL;

/// Cách tô (màu ARGB): một màu, dải dọc (trên → dưới) hoặc dải ngang 3 điểm (trái → giữa → phải).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Paint {
    Solid(u32),
    Vertical(u32, u32),
    Horizontal(u32, u32, u32),
}

impl Paint {
    /// Dải màu của nút chính (Arcana dọc, còn lại ngang 3 điểm).
    pub fn cta(t: &Tokens) -> Self {
        if t.cta_vertical {
            Self::Vertical(t.cta0, t.cta2)
        } else {
            Self::Horizontal(t.cta0, t.cta1, t.cta2)
        }
    }

    fn visible(self) -> bool {
        let (a, b, c) = self.stops();
        ((a | b | c) >> 24) != 0
    }

    fn stops(self) -> (u32, u32, u32) {
        match self {
            Self::Solid(a) => (a, a, a),
            Self::Vertical(a, b) => (a, b, b),
            Self::Horizontal(a, b, c) => (a, b, c),
        }
    }

    /// Nhân độ đục cả dải với `k` (0–1).
    pub fn fade(self, k: f32) -> Self {
        match self {
            Self::Solid(a) => Self::Solid(theme::alpha(a, k)),
            Self::Vertical(a, b) => Self::Vertical(theme::alpha(a, k), theme::alpha(b, k)),
            Self::Horizontal(a, b, c) => {
                Self::Horizontal(theme::alpha(a, k), theme::alpha(b, k), theme::alpha(c, k))
            }
        }
    }

    /// Màu tại điểm `p` của khối `[x, y, w, h]`.
    fn at(self, p: [f32; 2], [x, y, w, h]: [f32; 4]) -> u32 {
        match self {
            Self::Solid(a) => a,
            Self::Vertical(a, b) => theme::mix(a, b, if h > 0.0 { (p[1] - y) / h } else { 0.0 }),
            Self::Horizontal(a, b, c) => {
                let f = if w > 0.0 { ((p[0] - x) / w).clamp(0.0, 1.0) } else { 0.0 };
                if f < 0.5 {
                    theme::mix(a, b, f / 0.5)
                } else {
                    theme::mix(b, c, (f - 0.5) / 0.5)
                }
            }
        }
    }
}

/// Cỡ góc vát hợp với khối cao `h` GUI px (launcher: nút 34px vát 7px ≈ 0,2).
pub fn cut_for(h: f32) -> f32 {
    (h * 0.22).round().clamp(2.0, 8.0)
}

/// Bút vẽ: batch + atlas + hệ số phóng nơi gọi đã áp (vd. màn hình chính phóng cả bố cục).
pub struct Pen<'a> {
    pub batch: &'a mut HudBatch,
    pub atlas: &'a HudAtlas,
    /// Toạ độ truyền vào sẽ được nhân `zoom` trước khi vẽ (1 = GUI px của batch).
    pub zoom: f32,
}

impl<'a> Pen<'a> {
    pub fn new(batch: &'a mut HudBatch, atlas: &'a HudAtlas) -> Self {
        Self { batch, atlas, zoom: 1.0 }
    }

    /// Số điểm ảnh thật trên một đơn vị toạ độ của bút.
    pub fn px(&self) -> f32 {
        self.batch.scale.max(1.0) * self.zoom
    }

    /// Độ dày viền mảnh (đơn vị bút) = đúng 1 điểm ảnh thật khi GUI scale ≤ 2, ~nửa đơn vị khi lớn hơn.
    pub fn hair(&self) -> f32 {
        let k = self.px();
        (k * 0.5).round().max(1.0) / k
    }

    /// Đơn vị bút → GUI px của batch, canh vào điểm ảnh thật.
    fn snap(&self, v: f32) -> f32 {
        (v * self.px()).round() / self.batch.scale.max(1.0)
    }

    /// Khối vát chỉ có nền.
    pub fn fill(&mut self, r: [f32; 4], corners: u8, cut: f32, paint: Paint) {
        self.draw(r, corners, cut, Some(paint), 0, 0.0, 0.0, 1.0);
    }

    /// Khối vát nền + viền mảnh.
    pub fn boxed(&mut self, r: [f32; 4], corners: u8, cut: f32, fill: u32, border: u32) {
        let bw = self.hair();
        self.draw(r, corners, cut, Some(Paint::Solid(fill)), border, bw, 0.0, 1.0);
    }

    /// Chỉ viền (nền trong suốt).
    pub fn outline(&mut self, r: [f32; 4], corners: u8, cut: f32, border: u32) {
        let bw = self.hair();
        self.draw(r, corners, cut, None, border, bw, 0.0, 1.0);
    }

    /// Hình chữ nhật thường (không vát), đã canh điểm ảnh.
    pub fn rect(&mut self, r: [f32; 4], color: u32) {
        self.draw(r, 0, 0.0, Some(Paint::Solid(color)), 0, 0.0, 0.0, 1.0);
    }

    /// Vẽ khối `r = [x, y, w, h]` (đơn vị bút): nền `paint`, viền `border` dày `bw` (0 = không viền). Chỉ vẽ dải cột
    /// `[from, reveal]` (tỉ lệ 0–1 bề rộng) — lớp màu trượt vào khi rê chuột, vẫn giữ đúng góc vát ở hai mép.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        [x, y, w, h]: [f32; 4],
        corners: u8,
        cut: f32,
        paint: Option<Paint>,
        border: u32,
        bw: f32,
        from: f32,
        reveal: f32,
    ) {
        if w <= 0.0 || h <= 0.0 || reveal <= from {
            return;
        }
        let has_border = bw > 0.0 && (border >> 24) != 0;
        let paint = paint.filter(|p| p.visible());
        if !has_border && paint.is_none() {
            return;
        }
        let (x0, y0, x1, y1) = (self.snap(x), self.snap(y), self.snap(x + w), self.snap(y + h));
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let k = self.batch.scale.max(1.0);
        let c = (self.snap(cut).min((x1 - x0).min(y1 - y0) / 2.0) * k).round() / k;
        let outer = shape([x0, y0, x1, y1], corners, c.max(0.0));
        let bounds = [x0, y0, x1 - x0, y1 - y0];
        let (cx0, cx1) = (
            x0 + ((x1 - x0) * from.clamp(0.0, 1.0) * k).round() / k,
            x0 + ((x1 - x0) * reveal.clamp(0.0, 1.0) * k).round() / k,
        );

        let mut inside = outer.clone();
        if has_border {
            let b = (bw * self.px()).round().max(1.0) / k;
            if (x1 - x0) > 2.0 * b && (y1 - y0) > 2.0 * b {
                let inner = inset(&outer, b);
                let n = outer.len();
                for i in 0..n {
                    let j = (i + 1) % n;
                    let ring = clip_x(&[outer[i], outer[j], inner[j], inner[i]], cx0, cx1);
                    self.fan(&ring, Paint::Solid(border), bounds);
                }
                inside = inner;
            } else {
                // Quá nhỏ để có phần trong: cả khối là viền.
                self.fan(&clip_x(&outer, cx0, cx1), Paint::Solid(border), bounds);
                return;
            }
        }
        let Some(paint) = paint else { return };
        let inside = clip_x(&inside, cx0, cx1);
        if let Paint::Horizontal(..) = paint {
            // Nội suy tuyến tính chỉ đúng trong từng nửa của dải 3 điểm → tách ở giữa.
            let mid = x0 + (x1 - x0) / 2.0;
            self.fan(&clip_x(&inside, f32::NEG_INFINITY, mid), paint, bounds);
            self.fan(&clip_x(&inside, mid, f32::INFINITY), paint, bounds);
        } else {
            self.fan(&inside, paint, bounds);
        }
    }

    /// Quạt tam giác cho đa giác lồi, màu từng đỉnh lấy từ `paint` theo vị trí.
    fn fan(&mut self, poly: &[[f32; 2]], paint: Paint, bounds: [f32; 4]) {
        if poly.len() < 3 {
            return;
        }
        let n = poly.len() as f32;
        let centre = poly
            .iter()
            .fold([0.0, 0.0], |a, p| [a[0] + p[0] / n, a[1] + p[1] / n]);
        let mut rim = poly.to_vec();
        rim.push(poly[0]);
        let start = self.batch.vertices.len();
        self.batch.fill_fan(self.atlas, centre, &rim, 0);
        for v in &mut self.batch.vertices[start..] {
            v.color = theme::hud(paint.at(v.pos, bounds));
        }
    }
}

/// Đa giác lồi của khối `[x0, y0, x1, y1]` với các góc `corners` vát `c`, theo chiều kim đồng hồ trên màn hình
/// (y hướng xuống), bắt đầu từ góc trên-trái.
fn shape([x0, y0, x1, y1]: [f32; 4], corners: u8, c: f32) -> Vec<[f32; 2]> {
    let mut p = Vec::with_capacity(8);
    let cut = |bit: u8| c > 0.0 && corners & bit != 0;
    if cut(TL) {
        p.extend([[x0, y0 + c], [x0 + c, y0]]);
    } else {
        p.push([x0, y0]);
    }
    if cut(TR) {
        p.extend([[x1 - c, y0], [x1, y0 + c]]);
    } else {
        p.push([x1, y0]);
    }
    if cut(BR) {
        p.extend([[x1, y1 - c], [x1 - c, y1]]);
    } else {
        p.push([x1, y1]);
    }
    if cut(BL) {
        p.extend([[x0 + c, y1], [x0, y1 - c]]);
    } else {
        p.push([x0, y1]);
    }
    p
}

/// Thu đa giác lồi (chiều kim đồng hồ trên màn hình) vào trong một khoảng `d`: mỗi cạnh dời vào theo pháp tuyến,
/// đỉnh mới = giao của hai cạnh kề đã dời. Cạnh chéo 45° tự lùi đúng d·√2 theo phương ngang/dọc.
fn inset(poly: &[[f32; 2]], d: f32) -> Vec<[f32; 2]> {
    let n = poly.len();
    // Đường thẳng của cạnh i sau khi dời: điểm + hướng.
    let lines: Vec<([f32; 2], [f32; 2])> = (0..n)
        .map(|i| {
            let (p, q) = (poly[i], poly[(i + 1) % n]);
            let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
            let len = (dx * dx + dy * dy).sqrt().max(f32::EPSILON);
            let (ux, uy) = (dx / len, dy / len);
            // Pháp tuyến hướng vào trong với thứ tự chiều kim đồng hồ khi y hướng xuống.
            ([p[0] - uy * d, p[1] + ux * d], [ux, uy])
        })
        .collect();
    (0..n)
        .map(|i| {
            // Đỉnh i là giao của cạnh (i-1) và cạnh i.
            let (a, da) = lines[(i + n - 1) % n];
            let (b, db) = lines[i];
            let den = da[0] * db[1] - da[1] * db[0];
            if den.abs() < 1e-6 {
                return b;
            }
            let t = ((b[0] - a[0]) * db[1] - (b[1] - a[1]) * db[0]) / den;
            [a[0] + da[0] * t, a[1] + da[1] * t]
        })
        .collect()
}

/// Cắt đa giác lồi theo dải dọc `x0 ≤ x ≤ x1` (Sutherland–Hodgman, hai lần).
fn clip_x(poly: &[[f32; 2]], x0: f32, x1: f32) -> Vec<[f32; 2]> {
    let pass = |src: &[[f32; 2]], keep: &dyn Fn(f32) -> bool, edge: f32| {
        let mut out = Vec::with_capacity(src.len() + 2);
        for i in 0..src.len() {
            let (p, q) = (src[i], src[(i + 1) % src.len()]);
            let (pin, qin) = (keep(p[0]), keep(q[0]));
            if pin {
                out.push(p);
            }
            if pin != qin {
                let t = (edge - p[0]) / (q[0] - p[0]);
                out.push([edge, p[1] + (q[1] - p[1]) * t]);
            }
        }
        out
    };
    if poly.is_empty() {
        return Vec::new();
    }
    let a = if x0.is_finite() { pass(poly, &|x| x >= x0, x0) } else { poly.to_vec() };
    if a.is_empty() {
        return a;
    }
    if x1.is_finite() { pass(&a, &|x| x <= x1, x1) } else { a }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(p: &[[f32; 2]]) -> f32 {
        let n = p.len();
        (0..n)
            .map(|i| {
                let (a, b) = (p[i], p[(i + 1) % n]);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum::<f32>()
            .abs()
            / 2.0
    }

    #[test]
    fn hinh_vat_mat_dung_tam_giac_goc() {
        let s = shape([0.0, 0.0, 100.0, 20.0], TL | BR, 4.0);
        assert_eq!(s.len(), 6);
        assert!((area(&s) - (2000.0 - 2.0 * 8.0)).abs() < 1e-3);
        assert_eq!(shape([0.0, 0.0, 10.0, 10.0], 0, 4.0).len(), 4);
    }

    #[test]
    fn thu_vao_giu_khoang_cach_moi_canh() {
        let s = shape([0.0, 0.0, 100.0, 20.0], ALL, 5.0);
        let i = inset(&s, 1.0);
        assert_eq!(i.len(), s.len());
        // Cạnh trên của phần trong ở y = 1, cạnh trái ở x = 1.
        assert!(i.iter().all(|p| p[0] >= 1.0 - 1e-4 && p[0] <= 99.0 + 1e-4));
        assert!(i.iter().all(|p| p[1] >= 1.0 - 1e-4 && p[1] <= 19.0 + 1e-4));
        // Đường chéo trên-trái x + y = 5 dời vào 1 → x + y = 5 + √2; gặp cạnh trái dời (x = 1) ở y = 4 + √2.
        assert!((i[0][0] - 1.0).abs() < 1e-4);
        assert!((i[0][1] - (4.0 + 2f32.sqrt())).abs() < 1e-4);
    }

    #[test]
    fn cat_theo_x() {
        let s = shape([0.0, 0.0, 100.0, 20.0], 0, 0.0);
        let c = clip_x(&s, 25.0, 75.0);
        assert!((area(&c) - 1000.0).abs() < 1e-3);
        assert!(clip_x(&s, 120.0, 130.0).is_empty());
        assert!((area(&clip_x(&s, f32::NEG_INFINITY, 50.0)) - 1000.0).abs() < 1e-3);
    }

    #[test]
    fn dai_ngang_ba_diem() {
        let p = Paint::Horizontal(0xFF00_0000, 0xFF80_8080, 0xFFFF_FFFF);
        let b = [0.0, 0.0, 100.0, 10.0];
        assert_eq!(p.at([0.0, 0.0], b), 0xFF00_0000);
        assert_eq!(p.at([50.0, 0.0], b), 0xFF80_8080);
        assert_eq!(p.at([100.0, 0.0], b), 0xFFFF_FFFF);
    }
}
