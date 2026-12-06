package net.asgmc.lunaclient.screen;

import java.util.Locale;
import net.asgmc.lunaclient.LunaConfig;

/**
 * Bảng màu giao diện trong game — chép đúng token của launcher ({@code src/app/globals.css}, đợt 18/11/2026):
 * 3 chủ đề ({@code simple} = ShunguangDecor, {@code synth80} = Synth 80 Crystal, {@code cute} = kit hồng–cyan)
 * × sáng/tối. Launcher ghi {@code uiMode} + {@code themeShade} vào
 * {@code config/lunaclient.json}; đổi màu ở launcher thì sửa cả ở đây cho khớp.
 *
 * <p>Màu ARGB. {@code cta0..2} = 3 điểm của dải màu nút chính (120° → vẽ theo chiều ngang).
 */
public final class Theme {
    private Theme() {}

    public enum Mode { SIMPLE, SYNTH80, CUTE }

    public record Tokens(
            int bg, int bg2, int panel, int panel2, int panelHi, int field, int line, int line2,
            int text, int text2, int text3,
            int accent, int accent2, int accent3, int accentInk, int accent2Ink, int accentSoft, int accent2Soft,
            int cta0, int cta1, int cta2, boolean ctaVertical, int ctaInk,
            int success, int warning, int danger, int focus, int overlay, int grid, int sheen, int rail,
            boolean dark) {}

    // ---- Synth 80 (gốc của launcher là nền tối = :root) ----
    private static final Tokens SYNTH80_DARK = new Tokens(
            0xFF090713, 0xFF06040E, 0xFF171125, 0xFF1D1530, 0xFF261C3D, 0xFF110B1D, 0xC7514166, 0xFF6C5790,
            0xFFF6F2FF, 0xFFB9B0CD, 0xFF857A9E,
            0xFFEF48E8, 0xFF55EDFF, 0xFF8654DE, 0xFFFF8BF7, 0xFF55EDFF, 0x24EF48E8, 0x1F55EDFF,
            0xFFFFD0FC, 0xFFED72E8, 0xFFA13CBB, false, 0xFF220B30,
            0xFF3FE2A8, 0xFFFFC46B, 0xFFFF5D8A, 0xFF55EDFF, 0xBD05030C, 0x298654DE, 0x09FFFFFF, 0xFF0D0919,
            true);
    private static final Tokens SYNTH80_LIGHT = new Tokens(
            0xFFF8F3FD, 0xFFEFE5F9, 0xFFFFFFFF, 0xFFF7F0FD, 0xFFF0E4FB, 0xFFFFFFFF, 0xFFE4D6F1, 0xFFC9B1E2,
            0xFF24173A, 0xFF5C4C78, 0xFF8B7EA6,
            0xFFD235CC, 0xFF12B3CA, 0xFF8654DE, 0xFFB21FAC, 0xFF0A8A9D, 0x1AD235CC, 0x1A12B3CA,
            0xFFFFB8FB, 0xFFED72E8, 0xFFA13CBB, false, 0xFF220B30,
            0xFF15A273, 0xFFC27C12, 0xFFDD2E66, 0xFF12B3CA, 0x5724173A, 0x248654DE, 0x00FFFFFF, 0xFFFFFFFF,
            false);

    // ---- Simple = bảng màu ShunguangDecor ----
    private static final Tokens SIMPLE_LIGHT = new Tokens(
            0xFFF4F6F9, 0xFFECEFF4, 0xFFFFFFFF, 0xFFF7F9FC, 0xFFEEF4FF, 0xFFFFFFFF, 0xFFE3E7EE, 0xFFC8CFDA,
            0xFF22262F, 0xFF4A5160, 0xFF8B94A3,
            0xFF3B7BE9, 0xFF5BC8EF, 0xFFE889C1, 0xFF2F66CC, 0xFF1D86AD, 0x1A3B7BE9, 0x245BC8EF,
            0xFF5B93F0, 0xFF3B7BE9, 0xFF2F66CC, false, 0xFFFFFFFF,
            0xFF1FA56C, 0xFFC98318, 0xFFE5484D, 0xFF3B7BE9, 0x5722262F, 0x143B7BE9, 0x00FFFFFF, 0xFFFFFFFF,
            false);
    private static final Tokens SIMPLE_DARK = new Tokens(
            0xFF1B1E24, 0xFF15171C, 0xFF23272F, 0xFF2B2F37, 0xFF333946, 0xFF1F2329, 0xFF373D49, 0xFF4D5565,
            0xFFEEF1F6, 0xFFB3BAC6, 0xFF8B94A3,
            0xFF4D8CF0, 0xFF5BC8EF, 0xFFE889C1, 0xFF84B2FF, 0xFF6FD2F3, 0x294D8CF0, 0x215BC8EF,
            0xFF6AA2FF, 0xFF3B7BE9, 0xFF2F66CC, false, 0xFFFFFFFF,
            0xFF29C483, 0xFFE8A23B, 0xFFFF6B70, 0xFF5BC8EF, 0xA80A0C10, 0x125BC8EF, 0x06FFFFFF, 0xFF1F2329,
            true);

    // ---- Cute = kit Luna/Tachyon ----
    private static final Tokens CUTE_LIGHT = new Tokens(
            0xFFFFF8FC, 0xFFFDEEF6, 0xFFFFFFFF, 0xFFFDF3F9, 0xFFFBEAF4, 0xFFFFFFFF, 0xFFECDBE7, 0xFFDFB9D1,
            0xFF382A4D, 0xFF756780, 0xFF9A8CA2,
            0xFFDF4D94, 0xFF56C6E4, 0xFF8554C5, 0xFFC23A7E, 0xFF1F8FB0, 0x1ADF4D94, 0x2456C6E4,
            0xFFFFB3D6, 0xFFEF6AA9, 0xFFD4458C, false, 0xFFFFFFFF,
            0xFF2F9A75, 0xFFC98A1B, 0xFFD0577A, 0xFF8554C5, 0x5C382A4D, 0x1ADF4D94, 0x00FFFFFF, 0xFFFFFFFF,
            false);
    private static final Tokens CUTE_DARK = new Tokens(
            0xFF1D1524, 0xFF160F1C, 0xFF281D31, 0xFF31253C, 0xFF3B2D48, 0xFF21182A, 0xFF45344F, 0xFF694F78,
            0xFFFDF0F7, 0xFFD8BFD0, 0xFFA68EA2,
            0xFFFF6FB0, 0xFF6FD6EF, 0xFFB48CF0, 0xFFFF92C6, 0xFF86DEF3, 0x26FF6FB0, 0x1F6FD6EF,
            0xFFFFB3D6, 0xFFFF6FB0, 0xFFD4458C, false, 0xFF2A1024,
            0xFF4FD3A0, 0xFFF0B955, 0xFFFF7A9A, 0xFFB48CF0, 0xA80C0610, 0x14FF6FB0, 0x08FFFFFF, 0xFF21182A,
            true);


    /** Chủ đề đang dùng. */
    public static Mode mode() {
        String m = LunaConfig.get().uiMode == null ? "" : LunaConfig.get().uiMode.toLowerCase(Locale.ROOT);
        return switch (m) {
            // "arcana": chế độ riêng của chủ client đã gỡ 28/11/2026 — cấu hình cũ hiện như cute.
            case "cute", "arcana" -> Mode.CUTE;
            case "synth80" -> Mode.SYNTH80;
            default -> Mode.SIMPLE;
        };
    }

    /** Nền tối (mặc định) hay sáng — {@code themeShade} launcher ghi ra. */
    public static boolean dark() {
        return !"light".equalsIgnoreCase(LunaConfig.get().themeShade);
    }

    public static Tokens t() {
        boolean d = dark();
        return switch (mode()) {
            case SIMPLE -> d ? SIMPLE_DARK : SIMPLE_LIGHT;
            case SYNTH80 -> d ? SYNTH80_DARK : SYNTH80_LIGHT;
            case CUTE -> d ? CUTE_DARK : CUTE_LIGHT;
        };
    }

    /** Đổi độ đục của màu ARGB (nhân với alpha sẵn có). */
    public static int alpha(int argb, float a) {
        int al = Math.max(0, Math.min(255, Math.round(((argb >>> 24) & 0xFF) * a)));
        return (al << 24) | (argb & 0xFFFFFF);
    }

    /** Màu ARGB với alpha tuyệt đối {@code a} (0–255). */
    public static int withAlpha(int argb, int a) {
        return (Math.max(0, Math.min(255, a)) << 24) | (argb & 0xFFFFFF);
    }

    /** Màu của dải CTA tại vị trí {@code f} (0–1). */
    public static int cta(Tokens t, float f) {
        f = Math.max(0f, Math.min(1f, f));
        // Điểm giữa của launcher ở 45–55 % → dùng 0,5.
        return f < 0.5f ? Ui.mix(t.cta0(), t.cta1(), f / 0.5f) : Ui.mix(t.cta1(), t.cta2(), (f - 0.5f) / 0.5f);
    }
}
