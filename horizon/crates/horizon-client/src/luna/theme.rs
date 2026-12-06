//! Bảng màu giao diện Luna — chép đúng token của launcher LunaClient (`src/app/globals.css`) và của mod Java
//! (`mod/src/main/java/net/asgmc/lunaclient/screen/Theme.java`): 4 chủ đề × sáng/tối.
//!
//! Hằng số giữ dạng ARGB (`0xAARRGGBB`) y như bản Java để đối chiếu từng dòng; Horizon vẽ bằng `0xAABBGGRR`
//! (`horizon_client_render::hud::rgba`), nên mọi màu đi qua [`hud`] trước khi đưa vào `HudBatch`.
//! Đổi màu ở launcher thì sửa cả ba nơi.

/// Chủ đề của launcher (`settings.uiMode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Simple,
    Synth80,
    Cute,
    Arcana,
}

impl Mode {
    /// Đọc giá trị `uiMode` launcher ghi. Lạ hoặc trống → Simple. `arcana` khi không phải chủ client → Cute
    /// (giống launcher); việc kiểm chủ do [`super::config`] quyết.
    pub fn parse(raw: &str, arcana_allowed: bool) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "arcana" if arcana_allowed => Self::Arcana,
            "arcana" | "cute" => Self::Cute,
            "synth80" => Self::Synth80,
            _ => Self::Simple,
        }
    }

    /// Tên hiện trên giao diện ("CHỦ ĐỀ · …").
    pub fn label(self) -> &'static str {
        match self {
            Self::Simple => "Simple",
            Self::Synth80 => "Synth 80",
            Self::Cute => "Cute",
            Self::Arcana => "Arcana",
        }
    }
}

/// Bộ token màu (ARGB). `cta0..2` = 3 điểm của dải màu nút chính; `cta_vertical` = Arcana vẽ dải dọc.
#[derive(Clone, Copy, Debug)]
pub struct Tokens {
    pub bg: u32,
    pub bg2: u32,
    pub panel: u32,
    pub panel2: u32,
    pub panel_hi: u32,
    pub field: u32,
    pub line: u32,
    pub line2: u32,
    pub text: u32,
    pub text2: u32,
    pub text3: u32,
    pub accent: u32,
    pub accent2: u32,
    pub accent3: u32,
    pub accent_ink: u32,
    pub accent2_ink: u32,
    pub accent_soft: u32,
    pub accent2_soft: u32,
    pub cta0: u32,
    pub cta1: u32,
    pub cta2: u32,
    pub cta_vertical: bool,
    pub cta_ink: u32,
    pub success: u32,
    pub warning: u32,
    pub danger: u32,
    pub focus: u32,
    pub overlay: u32,
    pub grid: u32,
    pub sheen: u32,
    pub rail: u32,
    pub dark: bool,
}

// Thứ tự trường giống hệt record `Theme.Tokens` của Java để chép số liệu nguyên khối.
macro_rules! tokens {
    ($bg:expr, $bg2:expr, $panel:expr, $panel2:expr, $panel_hi:expr, $field:expr, $line:expr, $line2:expr,
     $text:expr, $text2:expr, $text3:expr,
     $accent:expr, $accent2:expr, $accent3:expr, $accent_ink:expr, $accent2_ink:expr, $accent_soft:expr, $accent2_soft:expr,
     $cta0:expr, $cta1:expr, $cta2:expr, $cta_vertical:expr, $cta_ink:expr,
     $success:expr, $warning:expr, $danger:expr, $focus:expr, $overlay:expr, $grid:expr, $sheen:expr, $rail:expr,
     $dark:expr) => {
        Tokens {
            bg: $bg, bg2: $bg2, panel: $panel, panel2: $panel2, panel_hi: $panel_hi, field: $field,
            line: $line, line2: $line2, text: $text, text2: $text2, text3: $text3,
            accent: $accent, accent2: $accent2, accent3: $accent3, accent_ink: $accent_ink,
            accent2_ink: $accent2_ink, accent_soft: $accent_soft, accent2_soft: $accent2_soft,
            cta0: $cta0, cta1: $cta1, cta2: $cta2, cta_vertical: $cta_vertical, cta_ink: $cta_ink,
            success: $success, warning: $warning, danger: $danger, focus: $focus, overlay: $overlay,
            grid: $grid, sheen: $sheen, rail: $rail, dark: $dark,
        }
    };
}

#[rustfmt::skip]
const SYNTH80_DARK: Tokens = tokens!(
    0xFF090713, 0xFF06040E, 0xFF171125, 0xFF1D1530, 0xFF261C3D, 0xFF110B1D, 0xC7514166, 0xFF6C5790,
    0xFFF6F2FF, 0xFFB9B0CD, 0xFF857A9E,
    0xFFEF48E8, 0xFF55EDFF, 0xFF8654DE, 0xFFFF8BF7, 0xFF55EDFF, 0x24EF48E8, 0x1F55EDFF,
    0xFFFFD0FC, 0xFFED72E8, 0xFFA13CBB, false, 0xFF220B30,
    0xFF3FE2A8, 0xFFFFC46B, 0xFFFF5D8A, 0xFF55EDFF, 0xBD05030C, 0x298654DE, 0x09FFFFFF, 0xFF0D0919,
    true);
#[rustfmt::skip]
const SYNTH80_LIGHT: Tokens = tokens!(
    0xFFF8F3FD, 0xFFEFE5F9, 0xFFFFFFFF, 0xFFF7F0FD, 0xFFF0E4FB, 0xFFFFFFFF, 0xFFE4D6F1, 0xFFC9B1E2,
    0xFF24173A, 0xFF5C4C78, 0xFF8B7EA6,
    0xFFD235CC, 0xFF12B3CA, 0xFF8654DE, 0xFFB21FAC, 0xFF0A8A9D, 0x1AD235CC, 0x1A12B3CA,
    0xFFFFB8FB, 0xFFED72E8, 0xFFA13CBB, false, 0xFF220B30,
    0xFF15A273, 0xFFC27C12, 0xFFDD2E66, 0xFF12B3CA, 0x5724173A, 0x248654DE, 0x00FFFFFF, 0xFFFFFFFF,
    false);
#[rustfmt::skip]
const SIMPLE_LIGHT: Tokens = tokens!(
    0xFFF4F6F9, 0xFFECEFF4, 0xFFFFFFFF, 0xFFF7F9FC, 0xFFEEF4FF, 0xFFFFFFFF, 0xFFE3E7EE, 0xFFC8CFDA,
    0xFF22262F, 0xFF4A5160, 0xFF8B94A3,
    0xFF3B7BE9, 0xFF5BC8EF, 0xFFE889C1, 0xFF2F66CC, 0xFF1D86AD, 0x1A3B7BE9, 0x245BC8EF,
    0xFF5B93F0, 0xFF3B7BE9, 0xFF2F66CC, false, 0xFFFFFFFF,
    0xFF1FA56C, 0xFFC98318, 0xFFE5484D, 0xFF3B7BE9, 0x5722262F, 0x143B7BE9, 0x00FFFFFF, 0xFFFFFFFF,
    false);
#[rustfmt::skip]
const SIMPLE_DARK: Tokens = tokens!(
    0xFF1B1E24, 0xFF15171C, 0xFF23272F, 0xFF2B2F37, 0xFF333946, 0xFF1F2329, 0xFF373D49, 0xFF4D5565,
    0xFFEEF1F6, 0xFFB3BAC6, 0xFF8B94A3,
    0xFF4D8CF0, 0xFF5BC8EF, 0xFFE889C1, 0xFF84B2FF, 0xFF6FD2F3, 0x294D8CF0, 0x215BC8EF,
    0xFF6AA2FF, 0xFF3B7BE9, 0xFF2F66CC, false, 0xFFFFFFFF,
    0xFF29C483, 0xFFE8A23B, 0xFFFF6B70, 0xFF5BC8EF, 0xA80A0C10, 0x125BC8EF, 0x06FFFFFF, 0xFF1F2329,
    true);
#[rustfmt::skip]
const CUTE_LIGHT: Tokens = tokens!(
    0xFFFFF8FC, 0xFFFDEEF6, 0xFFFFFFFF, 0xFFFDF3F9, 0xFFFBEAF4, 0xFFFFFFFF, 0xFFECDBE7, 0xFFDFB9D1,
    0xFF382A4D, 0xFF756780, 0xFF9A8CA2,
    0xFFDF4D94, 0xFF56C6E4, 0xFF8554C5, 0xFFC23A7E, 0xFF1F8FB0, 0x1ADF4D94, 0x2456C6E4,
    0xFFFFB3D6, 0xFFEF6AA9, 0xFFD4458C, false, 0xFFFFFFFF,
    0xFF2F9A75, 0xFFC98A1B, 0xFFD0577A, 0xFF8554C5, 0x5C382A4D, 0x1ADF4D94, 0x00FFFFFF, 0xFFFFFFFF,
    false);
#[rustfmt::skip]
const CUTE_DARK: Tokens = tokens!(
    0xFF1D1524, 0xFF160F1C, 0xFF281D31, 0xFF31253C, 0xFF3B2D48, 0xFF21182A, 0xFF45344F, 0xFF694F78,
    0xFFFDF0F7, 0xFFD8BFD0, 0xFFA68EA2,
    0xFFFF6FB0, 0xFF6FD6EF, 0xFFB48CF0, 0xFFFF92C6, 0xFF86DEF3, 0x26FF6FB0, 0x1F6FD6EF,
    0xFFFFB3D6, 0xFFFF6FB0, 0xFFD4458C, false, 0xFF2A1024,
    0xFF4FD3A0, 0xFFF0B955, 0xFFFF7A9A, 0xFFB48CF0, 0xA80C0610, 0x14FF6FB0, 0x08FFFFFF, 0xFF21182A,
    true);
#[rustfmt::skip]
const ARCANA_DARK: Tokens = tokens!(
    0xFF0F1226, 0xFF0A0C1C, 0xE612152C, 0xEB20244A, 0xF22B2F5C, 0xF0101328, 0xE63A3F74, 0xFFB58A3A,
    0xFFFFF3F6, 0xFFD6C4D4, 0xFF9D8FAC,
    0xFFE8325A, 0xFFE8B64C, 0xFFF53C84, 0xFFFF7E9C, 0xFFFFD98A, 0x29E8325A, 0x24E8B64C,
    0xFFF0436B, 0xFFC8193C, 0xFF9C0F2D, true, 0xFFFFF3F6,
    0xFF35C486, 0xFFE8B64C, 0xFFFF5470, 0xFFE8B64C, 0xB3050610, 0x1AE8B64C, 0x08FFFFFF, 0xE60C0E20,
    true);
#[rustfmt::skip]
const ARCANA_LIGHT: Tokens = tokens!(
    0xFFFBF4EF, 0xFFF4E8DF, 0xE6FFFFFF, 0xF0FDF5F0, 0xF5FAEAE2, 0xF2FFFFFF, 0xFFECD8C8, 0xFFC9A25A,
    0xFF2A1420, 0xFF694755, 0xFF9A7D89,
    0xFFC8193C, 0xFFB8862B, 0xFFE8325A, 0xFFB0142F, 0xFF95661A, 0x17C8193C, 0x1FB8862B,
    0xFFF0436B, 0xFFC8193C, 0xFF9C0F2D, true, 0xFFFFF3F6,
    0xFF1F9A68, 0xFFB07A12, 0xFFD0203F, 0xFFB8862B, 0x572A1420, 0x1FB8862B, 0x00FFFFFF, 0xEBFFFAF6,
    false);

/// Bộ token cho chủ đề + sáng/tối.
pub fn tokens(mode: Mode, dark: bool) -> &'static Tokens {
    match (mode, dark) {
        (Mode::Simple, true) => &SIMPLE_DARK,
        (Mode::Simple, false) => &SIMPLE_LIGHT,
        (Mode::Synth80, true) => &SYNTH80_DARK,
        (Mode::Synth80, false) => &SYNTH80_LIGHT,
        (Mode::Cute, true) => &CUTE_DARK,
        (Mode::Cute, false) => &CUTE_LIGHT,
        (Mode::Arcana, true) => &ARCANA_DARK,
        (Mode::Arcana, false) => &ARCANA_LIGHT,
    }
}

/// ARGB (`0xAARRGGBB`) → màu của `HudBatch` (`0xAABBGGRR`): đổi chỗ R và B.
pub const fn hud(argb: u32) -> u32 {
    (argb & 0xFF00_FF00) | ((argb >> 16) & 0xFF) | ((argb & 0xFF) << 16)
}

/// Nhân độ đục sẵn có của màu ARGB với `a` (0–1).
pub fn alpha(argb: u32, a: f32) -> u32 {
    let al = ((((argb >> 24) & 0xFF) as f32) * a).round().clamp(0.0, 255.0) as u32;
    (al << 24) | (argb & 0x00FF_FFFF)
}

/// Màu ARGB với alpha tuyệt đối `a` (0–255).
pub const fn with_alpha(argb: u32, a: u8) -> u32 {
    ((a as u32) << 24) | (argb & 0x00FF_FFFF)
}

/// Trộn hai màu ARGB theo `f` (0 = `a`, 1 = `b`), cả kênh alpha.
pub fn mix(a: u32, b: u32, f: f32) -> u32 {
    let f = f.clamp(0.0, 1.0);
    let ch = |shift: u32| {
        let x = ((a >> shift) & 0xFF) as f32;
        let y = ((b >> shift) & 0xFF) as f32;
        ((x + (y - x) * f).round() as u32) << shift
    };
    ch(24) | ch(16) | ch(8) | ch(0)
}

/// Màu của dải CTA tại `f` (0–1); điểm giữa của launcher ở 45–55 % → 0,5.
pub fn cta(t: &Tokens, f: f32) -> u32 {
    let f = f.clamp(0.0, 1.0);
    if f < 0.5 {
        mix(t.cta0, t.cta1, f / 0.5)
    } else {
        mix(t.cta1, t.cta2, (f - 0.5) / 0.5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hud_doi_cho_do_xanh() {
        assert_eq!(hud(0xFF11_2233), 0xFF33_2211);
        assert_eq!(hud(0x8000_00FF), 0x80FF_0000);
        // Khớp với rgba() của Horizon.
        assert_eq!(hud(0xFFFF_FF00), crate::hud::rgba(255, 255, 0, 255));
    }

    #[test]
    fn arcana_khong_phai_chu_thanh_cute() {
        assert_eq!(Mode::parse("arcana", false), Mode::Cute);
        assert_eq!(Mode::parse("ARCANA", true), Mode::Arcana);
        assert_eq!(Mode::parse("synth80", false), Mode::Synth80);
        assert_eq!(Mode::parse("la", false), Mode::Simple);
    }

    #[test]
    fn mix_hai_dau() {
        assert_eq!(mix(0xFF000000, 0xFFFFFFFF, 0.0), 0xFF000000);
        assert_eq!(mix(0xFF000000, 0xFFFFFFFF, 1.0), 0xFFFFFFFF);
        assert_eq!(cta(&SIMPLE_DARK, 0.5), SIMPLE_DARK.cta1);
    }
}
