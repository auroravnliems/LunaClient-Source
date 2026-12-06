package net.asgmc.lunaclient.screen;

import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import net.asgmc.lunaclient.compat.G;
import net.minecraft.resources.Identifier;

/**
 * Lớp da giao diện từ bộ asset Luna/Tachyon (xem ASSET_KIT.md ở gốc repo): ảnh widget hai theme
 * {@code cute}/{@code simple} ở {@code assets/clientui/textures/ui/<theme>/<thành phần>/<trạng thái>.png}.
 *
 * <p>Ảnh xuất 4 pixel cho mỗi đơn vị thiết kế. Không đưa vào atlas GUI mà vẽ như texture riêng (có
 * {@code blur} trong .mcmeta để thu nhỏ mượt) và tự chia 9 vùng: giữ góc, giãn cạnh, giãn giữa.
 * Viền đích co theo kích thước thật của nút (nút cao 14 thì viền ~4 thay vì 6) để không bị "phồng".
 */
public final class Skin {
    private Skin() {}

    private static final int SRC_SCALE = 4;
    private static final Set<String> BUTTON = Set.of("default", "hover", "pressed", "selected", "disabled", "focus");

    /** Thành phần: đường dẫn, kích thước logic, viền nine-slice (0 = giãn nguyên ảnh), các trạng thái có ảnh. */
    public enum Part {
        PRIMARY("button/primary", 64, 24, 6, BUTTON),
        SECONDARY("button/secondary", 64, 24, 6, BUTTON),
        DANGER("button/danger", 64, 24, 6, BUTTON),
        GHOST("button/ghost", 64, 24, 6, BUTTON),
        ICON_BUTTON("icon_button", 28, 28, 7, BUTTON),
        TAB("tab", 64, 26, 7, BUTTON),
        CHIP("chip", 48, 20, 7, BUTTON),
        NAV_ROW("nav_row", 64, 28, 7, BUTTON),
        PROFILE_ROW("profile_row", 64, 24, 6, BUTTON),
        MOD_CARD("mod_card", 96, 80, 9, Set.of("default", "hover", "enabled", "disabled", "locked", "focus")),
        STATUS_BAR("status_bar", 64, 20, 6, Set.of("enabled", "disabled", "locked", "enabled_hover", "disabled_hover")),
        TEXT_FIELD("text_field", 96, 28, 7, Set.of("default", "hover", "focus", "disabled", "invalid")),
        TOGGLE("toggle", 40, 22, 0,
                Set.of("off", "on", "off_hover", "on_hover", "disabled_off", "disabled_on", "focus_off", "focus_on")),
        KEYCAP("keycap", 28, 22, 5, Set.of("default", "pressed")),
        FOCUS_RING("focus_ring", 64, 24, 8, Set.of("default")),
        WINDOW("panel/window", 64, 64, 10, Set.of("default")),
        MODAL("panel/modal", 64, 64, 10, Set.of("default")),
        SIDEBAR("panel/sidebar", 64, 64, 10, Set.of("default")),
        CARD("panel/card", 64, 64, 10, Set.of("default")),
        POPOVER("panel/popover", 64, 64, 10, Set.of("default")),
        TOOLTIP("panel/tooltip", 64, 64, 7, Set.of("default")),
        HUD("panel/hud", 64, 64, 7, Set.of("default")),
        SCROLL_TRACK("scrollbar/track", 8, 32, 2, Set.of("default")),
        SCROLL_THUMB("scrollbar/thumb", 8, 32, 3, Set.of("default", "hover", "pressed"));

        final String path;
        final int w, h, border;
        final Set<String> states;

        Part(String path, int w, int h, int border, Set<String> states) {
            this.path = path;
            this.w = w;
            this.h = h;
            this.border = border;
            this.states = states;
        }
    }

    private static final Map<String, Identifier> IDS = new ConcurrentHashMap<>();

    private static Identifier id(String path) {
        return IDS.computeIfAbsent(path, p -> Identifier.fromNamespaceAndPath("clientui", "textures/ui/" + p + ".png"));
    }

    private static Identifier artId(String name) {
        return IDS.computeIfAbsent("art:" + name, k -> Identifier.fromNamespaceAndPath("clientui", "textures/art/" + name + ".png"));
    }

    private static String theme() {
        return Ui.cute() ? "cute" : "simple";
    }

    /** Trạng thái không có ảnh riêng thì lùi về trạng thái gần nhất (vd. on_hover → on, selected → default). */
    private static String resolve(Part p, String state) {
        if (p.states.contains(state)) {
            return state;
        }
        int cut = state.lastIndexOf('_');
        if (cut > 0 && p.states.contains(state.substring(0, cut))) {
            return state.substring(0, cut);
        }
        return p.states.contains("default") ? "default" : p.states.iterator().next();
    }

    public static void draw(G g, Part p, String state, int x, int y, int w, int h) {
        draw(g, p, state, x, y, w, h, 0xFFFFFFFF);
    }

    /**
     * Độ đục (0–1) của khung nền lớn khi một màn hình bật chế độ kính trong suốt (menu mod, chỉnh HUD — xem
     * {@link #glass(float)}); nút, công tắc, ô nhập vẫn đặc để dễ đọc.
     */
    private static float glass = 1f;

    /** Bật kính trong suốt cho khung nền lớn (gọi lại với 1 để tắt). */
    public static void glass(float opacity) {
        glass = Math.max(0f, Math.min(1f, opacity));
    }

    private static boolean glassy(Part p) {
        return switch (p) {
            case WINDOW, SIDEBAR, CARD, MOD_CARD, NAV_ROW, PROFILE_ROW, TOOLTIP, POPOVER, MODAL -> true;
            default -> false;
        };
    }

    public static void draw(G g, Part p, String state, int x, int y, int w, int h, int color) {
        if (w <= 0 || h <= 0) {
            return;
        }
        float a = ((color >>> 24) & 0xFF) / 255f;
        if (glass < 1f && glassy(p)) {
            a *= glass;
        }
        Look.draw(g, p, state, x, y, w, h, a);
    }

    /** Hoa văn lặp nhẹ ({@code dots} hoặc {@code stars}) cho vùng trống, kèm độ mờ. */
    public static void pattern(G g, String name, int x, int y, int w, int h, int alpha) {
        Identifier tex = id(theme() + "/pattern/" + name);
        int tile = 64;
        int color = (alpha << 24) | 0xFFFFFF;
        g.scissor(x, y, x + w, y + h);
        for (int ty = y; ty < y + h; ty += tile) {
            for (int tx = x; tx < x + w; tx += tile) {
                g.blit(tex, tx, ty, 0f, 0f, tile, tile, 256, 256, 256, 256, color);
            }
        }
        g.noScissor();
    }

    /**
     * Minh hoạ của bộ asset ({@code textures/art/<tên>.png}: Aurora, icon màu, banner) vẽ trọn ảnh vào khung,
     * giữ tỉ lệ (contain) — không cắt tai/mũ của Aurora. {@code texW/texH} = kích thước thật của file.
     */
    public static void art(G g, String name, int x, int y, int w, int h, int texW, int texH) {
        float k = Math.min(w / (float) texW, h / (float) texH);
        int dw = Math.round(texW * k), dh = Math.round(texH * k);
        g.blit(artId(name), x + (w - dw) / 2, y + (h - dh) / 2, 0f, 0f, dw, dh,
                texW, texH, texW, texH);
    }

    /** Icon mod của kit ({@code textures/mod_icons/<tên>.png}, 128×128, đã chừa lề) vẽ vào khung vuông. */
    public static void modIcon(G g, String name, int x, int y, int size) {
        Identifier tex = IDS.computeIfAbsent("mod:" + name,
                k -> Identifier.fromNamespaceAndPath("clientui", "textures/mod_icons/" + name + ".png"));
        g.blit(tex, x, y, 0f, 0f, size, size, 128, 128, 128, 128);
    }

    /** Minh hoạ phủ kín khung (cover, cắt phần thừa) — cho banner nền. */
    public static void artCover(G g, String name, int x, int y, int w, int h, int texW, int texH) {
        float k = Math.max(w / (float) texW, h / (float) texH);
        float uw = w / k, vh = h / k;
        g.blit(artId(name), x, y, (texW - uw) / 2f, (texH - vh) / 2f, w, h,
                Math.round(uw), Math.round(vh), texW, texH);
    }

    /** Glyph trắng 77 biểu tượng (tint màu khi vẽ). */
    public static void glyph(G g, String name, int x, int y, int size, int color) {
        g.blit(id("glyph/" + name), x, y, 0f, 0f, size, size, 128, 128, 128, 128, color);
    }
}
