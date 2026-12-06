package net.asgmc.lunaclient.screen;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import net.asgmc.lunaclient.LunaClientMod;
import net.asgmc.lunaclient.LunaConfig;
import net.asgmc.lunaclient.LunaFont;
import net.minecraft.ChatFormatting;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.asgmc.lunaclient.compat.G;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;

/**
 * Vẽ dùng chung cho giao diện của mod: bảng màu theo theme (tokens.json của bộ asset), widget vẽ bằng
 * ảnh nine-slice ({@link Skin}), chữ in hoa giãn cách, glyph và vùng bấm tự quản lý (cho phần nội dung cuộn được).
 */
public final class Ui {
    private Ui() {}

    private static final Identifier ICONS = Identifier.fromNamespaceAndPath(LunaClientMod.ID, "textures/gui/icons.png");
    private static final Identifier LOGO = Identifier.fromNamespaceAndPath(LunaClientMod.ID, "textures/gui/logo.png");
    private static final Identifier LOGO_CUTE = Identifier.fromNamespaceAndPath(LunaClientMod.ID, "textures/gui/logo_cute.png");
    private static final int ICON_CELL = 64;
    private static final int ICON_COLS = 8;
    private static final int ICON_TEX_W = 512;
    private static final int ICON_TEX_H = 192;

    // Chỉ số icon trong icons.png (thứ tự do tools tạo ảnh quy định).
    public static final int I_FPS = 0, I_CPS = 1, I_COORDS = 2, I_KEYS = 3, I_ARMOR = 4, I_POTION = 5, I_PING = 6,
            I_CLOCK = 7, I_SPRINT = 8, I_ZOOM = 9, I_SUN = 10, I_EYE = 11, I_GEAR = 12, I_LAYOUT = 13, I_HELP = 14,
            I_EYE_OFF = 15, I_CLOSE = 16, I_SEARCH = 17, I_LOCK = 18, I_BACK = 19, I_SHIRT = 20,
            I_MODS = 21, I_CAMERA = 22, I_CHAT = 23, I_QUIT = 24, I_PROFILE = 25, I_FRIENDS = 26, I_PLAY = 27,
            I_SERVER = 28, I_MONITOR = 29, I_LIST = 30; // từ 21: chỉ có trong bộ glyph mới

    /** Glyph của bộ asset thay cho icon cũ; null = bộ asset không có, giữ ô trong icons.png. */
    private static final String[] GLYPHS = {
        "fps", "cps", "map", "key", "shield", null, null, "clock", "sprint", null, "sun", "eye", "settings", "hud",
        "help", null, "close", "search", "lock", "back", "shirt", "mods", "camera", "chat", "logout", "profile",
        "friends", "play", "server", "monitor", "list"
    };

    /**
     * Màu rút gọn cho nơi gọi cũ — lấy từ {@link Theme} (token của launcher): chữ chính / phụ (text-2) / mờ (text-3),
     * màu nhấn, viền, nền thấp, tiêu điểm, lớp phủ.
     */
    public record Palette(int text, int muted, int disabled, int accent, int border, int low, int focus, int scrim) {}

    private static Theme.Tokens palFor;
    private static Palette palCache;

    /** Theme cute. */
    public static boolean cute() {
        return Theme.mode() == Theme.Mode.CUTE;
    }

    public static boolean synth80() {
        return Theme.mode() == Theme.Mode.SYNTH80;
    }

    public static Palette pal() {
        Theme.Tokens t = Theme.t();
        if (t != palFor) {
            palCache = new Palette(t.text(), t.text2(), t.text3(), t.accent(), t.line(), t.panel2(), t.focus(), t.overlay());
            palFor = t;
        }
        return palCache;
    }

    public static int text() {
        return pal().text();
    }

    public static int muted() {
        return pal().muted();
    }

    /** Màu nhấn theo theme (RGB, không alpha): hồng (cute) hoặc xanh (simple). */
    public static int accent() {
        return pal().accent() & 0xFFFFFF;
    }

    public static Identifier logo() {
        return cute() ? LOGO_CUTE : LOGO;
    }

    public static void drawLogo(G g, int x, int y, int size) {
        g.blit(logo(), x, y, 0f, 0f, size, size, 256, 256, 256, 256);
    }

    public static void icon(G g, int index, int x, int y, int size, int color) {
        String glyph = index >= 0 && index < GLYPHS.length ? GLYPHS[index] : null;
        if (glyph != null) {
            Skin.glyph(g, glyph, x, y, size, color);
            return;
        }
        float u = (index % ICON_COLS) * ICON_CELL;
        float v = (index / ICON_COLS) * ICON_CELL;
        g.blit(ICONS, x, y, u, v, size, size, ICON_CELL, ICON_CELL, ICON_TEX_W, ICON_TEX_H, color);
    }

    /** Font của Minecraft (tự đổi theo "Ép dùng font Unicode") — xem {@link LunaFont}. */
    public static Font font() {
        return LunaFont.get();
    }

    /** Khoảng giãn giữa các chữ của nhãn in hoa (pixel GUI). */
    private static final float TRACKING = 0.6f;

    public static int spacedWidth(String s, boolean bold) {
        return spacedWidth(s, bold, false);
    }

    public static int spacedWidth(String s, boolean bold, boolean large) {
        if (s.isEmpty()) {
            return 0;
        }
        Font f = font();
        float w = 0;
        for (int i = 0; i < s.length(); i++) {
            w += advance(f, glyph(s.charAt(i), bold, large)) + TRACKING;
        }
        return Math.round(w - TRACKING);
    }

    private static float advance(Font f, Component c) {
        return f.getSplitter().stringWidth(c);
    }

    private static Component glyph(char c, boolean bold) {
        return glyph(c, bold, false);
    }

    private static Component glyph(char c, boolean bold, boolean large) {
        Component t = Component.literal(String.valueOf(c));
        return bold ? t.copy().withStyle(ChatFormatting.BOLD) : t;
    }

    /** Chữ giãn cách như nhãn nút của Lunar (không đổ bóng). Vị trí từng chữ làm tròn theo pixel thật của màn hình cho sắc nét. */
    public static void spaced(G g, String s, int x, int y, int color, boolean bold) {
        spaced(g, s, x, y, color, bold, false);
    }

    public static void spaced(G g, String s, int x, int y, int color, boolean bold, boolean large) {
        Font f = font();
        float px = Math.max(1, (float) Minecraft.getInstance().getWindow().getGuiScale());
        float cx = x;
        for (int i = 0; i < s.length(); i++) {
            Component c = glyph(s.charAt(i), bold, large);
            g.push();
            g.translate(Math.round(cx * px) / px, y);
            g.text(f, c, 0, 0, color, false);
            g.pop();
            cx += advance(f, c) + TRACKING;
        }
    }

    /**
     * Cắt nhãn in hoa giãn cách cho vừa {@code maxW} (thêm "…"). Bề rộng chữ đổi theo tuỳ chọn "Ép dùng font Unicode"
     * (font Unicode rộng hơn font thường) → mọi nhãn trong khung cố định phải đo lúc vẽ, không đoán trước.
     */
    public static String fitSpaced(String s, int maxW, boolean bold) {
        if (maxW <= 0) {
            return "";
        }
        if (spacedWidth(s, bold) <= maxW) {
            return s;
        }
        int n = s.length();
        while (n > 1 && spacedWidth(s.substring(0, n).stripTrailing() + "…", bold) > maxW) {
            n--;
        }
        return s.substring(0, n).stripTrailing() + "…";
    }

    public static void spacedCentered(G g, String s, int cx, int y, int color, boolean bold) {
        spaced(g, s, cx - spacedWidth(s, bold) / 2, y, color, bold);
    }

    public static String caps(String s) {
        return s.toUpperCase(Locale.ROOT);
    }

    /** "LunaClient" → ["LUNA", "CLIENT"] để vẽ hai độ đậm giống chữ "LUNAR CLIENT". */
    public static String[] brandParts(String name) {
        for (int i = name.length() - 1; i > 0; i--) {
            if (Character.isUpperCase(name.charAt(i)) && Character.isLowerCase(name.charAt(i - 1))) {
                return new String[] {caps(name.substring(0, i)), caps(name.substring(i))};
            }
        }
        return new String[] {caps(name), ""};
    }

    public static int brandWidth(String name) {
        return brandWidth(name, false);
    }

    public static int brandWidth(String name, boolean large) {
        String[] p = brandParts(name);
        int gap = large ? 5 : 4;
        return spacedWidth(p[0], true, large) + (p[1].isEmpty() ? 0 : gap + spacedWidth(p[1], false, large));
    }

    public static void brand(G g, String name, int x, int y, int color) {
        brand(g, name, x, y, color, false);
    }

    public static void brand(G g, String name, int x, int y, int color, boolean large) {
        String[] p = brandParts(name);
        int gap = large ? 5 : 4;
        spaced(g, p[0], x, y, color, true, large);
        if (!p[1].isEmpty()) {
            spaced(g, p[1], x + spacedWidth(p[0], true, large) + gap, y, (color & 0xFFFFFF) | 0xD0000000, false, large);
        }
    }

    /** Chữ "cỡ lớn" của nơi gọi cũ: font của game chỉ có một cỡ → chữ thường (đậm nếu cần). */
    public static Component large(String s, boolean bold) {
        return bold ? Component.literal(s).withStyle(ChatFormatting.BOLD) : Component.literal(s);
    }

    /** Cắt chữ vừa chiều rộng, thêm "…" nếu bị cắt. */
    public static String ellipsize(String s, int maxW) {
        Font font = font();
        if (font.width(s) <= maxW) {
            return s;
        }
        return font.plainSubstrByWidth(s, Math.max(0, maxW - font.width("…"))).stripTrailing() + "…";
    }

    /** Trộn hai màu ARGB theo tỉ lệ {@code t} (0 = a, 1 = b). */
    public static int mix(int a, int b, float t) {
        int r = 0;
        for (int shift = 0; shift < 32; shift += 8) {
            int ca = (a >>> shift) & 0xFF, cb = (b >>> shift) & 0xFF;
            r |= Math.round(ca + (cb - ca) * t) << shift;
        }
        return r;
    }

    public static boolean inside(double mx, double my, int x, int y, int w, int h) {
        return mx >= x && my >= y && mx < x + w && my < y + h;
    }

    /** Danh sách vùng bấm dựng lại mỗi khung hình (vẽ ở đâu thì bấm được ở đó). */
    public static final class Hits {
        private record Hit(int x, int y, int w, int h, Runnable action) {}

        private final List<Hit> hits = new ArrayList<>();
        /** Vùng cắt hiện tại (nội dung cuộn): ngoài vùng này không nhận bấm. */
        private int cx0 = Integer.MIN_VALUE, cy0 = Integer.MIN_VALUE, cx1 = Integer.MAX_VALUE, cy1 = Integer.MAX_VALUE;

        public void clear() {
            hits.clear();
            unclip();
        }

        public void clip(int x0, int y0, int x1, int y1) {
            cx0 = x0;
            cy0 = y0;
            cx1 = x1;
            cy1 = y1;
        }

        public void unclip() {
            cx0 = cy0 = Integer.MIN_VALUE;
            cx1 = cy1 = Integer.MAX_VALUE;
        }

        /** Đăng ký vùng bấm, trả về true nếu chuột đang ở trên nó. */
        public boolean add(int x, int y, int w, int h, int mx, int my, Runnable action) {
            int x0 = Math.max(x, cx0), y0 = Math.max(y, cy0);
            int x1 = Math.min(x + w, cx1), y1 = Math.min(y + h, cy1);
            if (x1 <= x0 || y1 <= y0) {
                return false;
            }
            hits.add(new Hit(x0, y0, x1 - x0, y1 - y0, action));
            return inside(mx, my, x0, y0, x1 - x0, y1 - y0);
        }

        public boolean click(double mx, double my) {
            // Vẽ sau = nằm trên → duyệt ngược.
            for (int i = hits.size() - 1; i >= 0; i--) {
                Hit h = hits.get(i);
                if (inside(mx, my, h.x, h.y, h.w, h.h)) {
                    h.action.run();
                    return true;
                }
            }
            return false;
        }
    }

    private static String state(boolean hot, boolean selected) {
        return selected ? "selected" : hot ? "hover" : "default";
    }

    /** Nút chữ in hoa giãn cách (kiểu secondary), trả về true nếu đang hover. */
    public static boolean button(G g, Hits hits, int x, int y, int w, int h, String label, int mx, int my, Runnable action) {
        return button(g, hits, Skin.Part.SECONDARY, false, x, y, w, h, label, mx, my, action);
    }

    public static boolean button(G g, Hits hits, Skin.Part part, boolean selected, int x, int y, int w, int h,
                                 String label, int mx, int my, Runnable action) {
        boolean hot = hits.add(x, y, w, h, mx, my, action);
        Skin.draw(g, part, state(hot, selected), x, y, w, h);
        boolean bold = part == Skin.Part.PRIMARY || selected;
        spacedCentered(g, fitSpaced(label, w - 8, bold), x + w / 2, y + (h - 8) / 2 + 1, ink(part, selected), bold);
        return hot;
    }

    /** Màu chữ trên nút theo loại nút (nút chính: chữ trên dải màu CTA; nút đỏ: chữ đỏ). */
    public static int ink(Skin.Part part, boolean selected) {
        Theme.Tokens t = Theme.t();
        return switch (part) {
            case PRIMARY -> t.ctaInk();
            case DANGER -> t.danger();
            default -> selected ? t.accentInk() : t.text();
        };
    }

    /** Nút có glyph bên trái nhãn (nút MOD của menu nhanh, CHỈNH HUD…). */
    public static boolean button(G g, Hits hits, Skin.Part part, int icon, int x, int y, int w, int h,
                                 String label, int mx, int my, Runnable action) {
        boolean hot = hits.add(x, y, w, h, mx, my, action);
        Skin.draw(g, part, state(hot, false), x, y, w, h);
        boolean bold = part == Skin.Part.PRIMARY;
        int is = Math.min(10, h - 6);
        label = fitSpaced(label, w - is - 4 - 8, bold);
        int tw = spacedWidth(label, bold);
        int x0 = x + (w - (is + 4 + tw)) / 2;
        int ink = ink(part, false);
        icon(g, icon, x0, y + (h - is) / 2, is, ink);
        spaced(g, label, x0 + is + 4, y + (h - 8) / 2 + 1, ink, bold);
        return hot;
    }

    /** Nút vuông chỉ có glyph. */
    public static boolean iconButton(G g, Hits hits, int x, int y, int size, int icon, int mx, int my, Runnable action) {
        boolean hot = hits.add(x, y, size, size, mx, my, action);
        Skin.draw(g, Skin.Part.ICON_BUTTON, state(hot, false), x, y, size, size);
        int pad = Math.max(3, size / 4);
        icon(g, icon, x + pad, y + pad, size - pad * 2, text());
        return hot;
    }

    /** Chip lọc / tab: trạng thái chọn giữ nguyên khi rê chuột sang chỗ khác. */
    public static boolean chip(G g, Hits hits, Skin.Part part, int x, int y, int w, int h, String label, boolean selected,
                               int mx, int my, Runnable action) {
        boolean hot = hits.add(x, y, w, h, mx, my, action);
        Skin.draw(g, part, state(hot, selected), x, y, w, h);
        spacedCentered(g, fitSpaced(label, w - 4, selected), x + w / 2, y + (h - 8) / 2 + 1,
                selected ? Theme.t().accentInk() : hot ? text() : muted(), selected);
        return hot;
    }

    public enum Status { ON, OFF, LOCKED }

    /** Thanh trạng thái của thẻ mod (BẬT / TẮT / SERVER KHOÁ) — có glyph để không chỉ dựa vào màu. */
    public static boolean status(G g, Hits hits, int x, int y, int w, int h, Status st, String label,
                                 int mx, int my, Runnable action) {
        boolean hot = st != Status.LOCKED && action != null && hits.add(x, y, w, h, mx, my, action);
        String base = switch (st) {
            case ON -> "enabled";
            case OFF -> "disabled";
            case LOCKED -> "locked";
        };
        Skin.draw(g, Skin.Part.STATUS_BAR, hot ? base + "_hover" : base, x, y, w, h);
        String glyph = switch (st) {
            case ON -> "check";
            case OFF -> "minus";
            case LOCKED -> "lock";
        };
        Theme.Tokens t = Theme.t();
        int color = switch (st) {
            case ON -> t.accentInk();
            case OFF -> t.text2();
            case LOCKED -> t.text3();
        };
        int is = Math.min(8, h - 6);
        label = fitSpaced(label, w - is - 3 - 8, true);
        int tw = spacedWidth(label, true);
        int x0 = x + (w - (is + 3 + tw)) / 2;
        Skin.glyph(g, glyph, x0, y + (h - is) / 2, is, color);
        spaced(g, label, x0 + is + 3, y + (h - 8) / 2 + 1, color, true);
        return hot;
    }

    public static int toggleWidth(int h) {
        return Math.round(h * 40f / 22f);
    }

    /** Công tắc bật/tắt (giữ tỉ lệ 40:22 của ảnh); vị trí núm khác nhau nên không chỉ dựa vào màu. Không có action = khoá. */
    public static boolean toggle(G g, Hits hits, int x, int y, int h, boolean on, int mx, int my, Runnable action) {
        int w = toggleWidth(h);
        boolean hot = action != null && hits.add(x, y, w, h, mx, my, action);
        String st = action == null ? (on ? "disabled_on" : "disabled_off") : (on ? "on" : "off") + (hot ? "_hover" : "");
        Skin.draw(g, Skin.Part.TOGGLE, st, x, y, w, h);
        return hot;
    }

    // ------------------------------------------------ thành phần ngôn ngữ launcher (18/11/2026)

    /** Hình thoi đặc cạnh {@code s} (dấu đầu tiêu đề .section-title, chấm trạng thái). */
    public static void diamond(G g, float cx, float cy, float s, int color) {
        Cut.fill(g, cx - s / 2, cy - s / 2, s, s, Cut.TL | Cut.TR | Cut.BR | Cut.BL, s / 2, color);
    }

    /** Tiêu đề khối: hình thoi màu nhấn + chữ in hoa đậm; trả về x ngay sau chữ. */
    public static int sectionTitle(G g, String title, int x, int y) {
        Theme.Tokens t = Theme.t();
        diamond(g, x + 2.5f, y + 4f, 5f, t.accent());
        spaced(g, caps(title), x + 9, y, t.text(), true);
        return x + 9 + spacedWidth(caps(title), true);
    }

    /** Vạch kẻ chạy dài mờ dần sang phải (.sec-head::after). */
    public static void rule(G g, int x0, int x1, int y) {
        if (x1 <= x0) {
            return;
        }
        Theme.Tokens t = Theme.t();
        float hair = Cut.hair();
        Cut.fill(g, x0, y, x1 - x0, hair, 0, 0, Cut.Paint.horizontal(t.line(), Theme.alpha(t.line(), 0.5f), t.line() & 0xFFFFFF));
    }

    /** Nhãn phụ nhỏ in hoa có vạch dẫn (.eyebrow); trả về bề rộng. */
    public static int eyebrow(G g, String s, int x, int y, int color) {
        float hair = Cut.hair();
        Cut.fill(g, x, y + 3.5f, 7, hair, 0, 0, color);
        spaced(g, caps(s), x + 10, y, color, true);
        return 10 + spacedWidth(caps(s), true);
    }

    /**
     * Mục của cột menu (như cột menu phải của launcher): glyph + nhãn; đang chọn = nền nhấn nhạt + vạch nhấn bên trái +
     * chữ màu nhấn; rê chuột = lớp màu trượt vào từ trái.
     */
    public static boolean navItem(G g, Hits hits, int x, int y, int w, int h, int icon, String label, boolean active,
                                  int mx, int my, Runnable action) {
        Theme.Tokens t = Theme.t();
        boolean hot = hits.add(x, y, w, h, mx, my, action);
        float hv = Anim.to("nav:" + label + ":" + x + ":" + y, hot && !active, 0.45f);
        float s = Anim.to("nav:" + label + ":" + x + ":sel", active, 0.3f, true);
        if (s > 0.001f) {
            g.fill(x, y, x + w, y + h, Theme.alpha(t.accentSoft(), s));
            Cut.fill(g, x, y + h / 2f - h / 2f * s, 2, h * s, 0, 0, t.accent());
        }
        if (hv > 0.001f) {
            Cut.draw(g, x, y, w, h, 0, 0, Cut.Paint.solid(t.panelHi()), 0, 0, hv);
        }
        int ink = active ? t.accentInk() : hot ? t.text() : t.text2();
        int is = Math.min(10, h - 6);
        icon(g, icon, x + 7, y + (h - is) / 2, is, ink);
        g.text(font(), ellipsize(label, w - is - 14), x + 7 + is + 5, y + (h - 8) / 2 + 1, ink, false);
        return hot;
    }

    /**
     * Nút lớn 2 tầng chữ kiểu "join" của launcher (.jb): dòng nhỏ in hoa phía trên, chữ đậm phía dưới, ››› chạy ở mép phải.
     * Nền là dải CTA; rê chuột thì lớp CTA trượt sang phải lộ nền tối, chữ đổi sang màu chữ thường.
     */
    public static boolean joinButton(G g, Hits hits, int x, int y, int w, int h, String small, String big, int mx, int my,
                                     Runnable action) {
        Theme.Tokens t = Theme.t();
        boolean hot = hits.add(x, y, w, h, mx, my, action);
        float hv = Anim.to("jb:" + x + ":" + y + ":" + w, hot, 0.6f);
        float c = Math.min(8f, h * 0.24f);
        Cut.box(g, x, y, w, h, Cut.BR, c, Cut.Paint.solid(t.panelHi()), t.accent(), Cut.hair());
        if (hv < 0.999f) {
            // Lớp CTA trượt sang phải: chỉ vẽ phần cột [hv, 1] của dải màu.
            Cut.draw(g, x, y, w, h, Cut.BR, c, Cut.Paint.cta(t), 0, 0, hv, 1f);
        }
        int ink = Ui.mix(t.ctaInk(), t.text(), hv);
        int tx = x + 10;
        int textW = w - 10 - 34;
        spaced(g, fitSpaced(caps(small), textW, false), tx, y + h / 2 - 9, Theme.alpha(ink, 0.8f), false);
        g.text(font(), large(ellipsize(big, textW - 2), true), tx, y + h / 2 + 1, ink, false);
        // ››› : ba mũi tên sáng lần lượt (sóng chạy sang phải).
        double clock = Anim.clock();
        int ax = x + w - 26, ay = y + (h - 8) / 2 + 1;
        for (int i = 0; i < 3; i++) {
            float phase = (float) ((clock * 1.4 - i * 0.22) % 1.0);
            float a = 0.35f + 0.65f * (float) Math.max(0, Math.sin(phase * Math.PI));
            g.text(font(), "›", ax + i * 5, ay, Theme.alpha(ink, a), false);
        }
        return hot;
    }

    /** Khung panel của bộ asset (window, sidebar, card, tooltip…). */
    public static void panel(G g, Skin.Part part, int x, int y, int w, int h) {
        Skin.draw(g, part, "default", x, y, w, h);
    }

    /** Chú thích nổi cạnh chuột, không tràn khỏi màn hình. */
    public static void tooltip(G g, String text, int mx, int my, int screenW) {
        Font f = font();
        int w = f.width(text) + 12;
        int x = Math.max(2, Math.min(mx + 8, screenW - w - 2));
        int y = Math.max(2, my - 18);
        panel(g, Skin.Part.TOOLTIP, x, y, w, 15);
        g.text(f, text, x + 6, y + 4, text(), false);
    }

    /** Thanh cuộn (track + thumb) theo tỉ lệ nội dung/khung nhìn. */
    public static void scrollbar(G g, int x, int viewY, int viewH, int contentH, double scroll) {
        if (contentH <= viewH) {
            return;
        }
        Skin.draw(g, Skin.Part.SCROLL_TRACK, "default", x, viewY, 4, viewH);
        int thumb = Math.max(16, viewH * viewH / contentH);
        int ty = viewY + (int) ((viewH - thumb) * scroll / (contentH - viewH));
        Skin.draw(g, Skin.Part.SCROLL_THUMB, "default", x, ty, 4, thumb);
    }
}
