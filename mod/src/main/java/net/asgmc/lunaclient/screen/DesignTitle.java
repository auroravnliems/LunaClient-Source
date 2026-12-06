package net.asgmc.lunaclient.screen;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import net.asgmc.lunaclient.DevShot;
import net.asgmc.lunaclient.LunaClientMod;
import net.asgmc.lunaclient.LunaConfig;
import net.asgmc.lunaclient.UpdateNotice;
import net.asgmc.lunaclient.compat.G;
import net.asgmc.lunaclient.compat.Mc;
import net.asgmc.lunaclient.compat.ModMenuCompat;
import net.asgmc.lunaclient.compat.Open;
import net.asgmc.lunaclient.compat.Screens;
import net.minecraft.ChatFormatting;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.screens.worldselection.SelectWorldScreen;
import net.minecraft.network.chat.Component;

/**
 * Màn hình chính trong game theo ngôn ngữ thiết kế của launcher (đợt 18–19/11/2026, kiểu web miHoYo): thanh tiêu đề trên,
 * vùng hero bên trái (nhãn phụ, tên client cỡ lớn, nút lớn 2 tầng "vào server" với ›››, hàng nút, thẻ Discord / Vào nhanh),
 * cột menu bên phải (logo + tên client + các mục có icon) và thanh trạng thái dưới. Ba chủ đề dùng chung bố cục, khác ảnh nền
 * + bảng màu ({@link Theme}): simple = panorama của game, synth80 = chân trời synth, cute = hồ bơi đêm + Aurora chibi.
 *
 * <p>Toạ độ là px thiết kế ở khung 1280×720; mỗi nhóm neo vào cạnh màn hình của nó rồi phóng theo
 * {@code k = min(rộng/1280, cao/720)}. Chữ = font pixel của Minecraft phóng theo BỘI SỐ NGUYÊN điểm ảnh thật và canh vào
 * lưới điểm ảnh ({@link #unit}) nên luôn nét, kể cả cửa sổ nhỏ.
 */
final class DesignTitle {
    private static final float DW = 1280f, DH = 720f;
    private static final float TOP = 34, BOTTOM = 46, RAIL = 204;
    private static final String JAR = "/assets/lunaclient/title/";

    /** Nhóm phần tử: gốc toạ độ thiết kế (0,0) nằm ở đâu trên màn hình (GUI px). */
    private record Grp(float ox, float oy) {}

    private record RailItem(String label, String sub, String glyph, Runnable action) {}

    private final LunaTitleScreen screen;
    private final Theme.Mode mode;
    private final Ui.Hits hits;
    private final List<RailItem> rail = new ArrayList<>();

    private float k;
    private int width, height;
    /** Bề rộng / cao màn hình tính bằng px thiết kế. */
    private float vw, vh;

    DesignTitle(LunaTitleScreen screen, Theme.Mode mode, Ui.Hits hits) {
        this.screen = screen;
        this.mode = mode;
        this.hits = hits;
        Minecraft mc = Minecraft.getInstance();
        rail.add(new RailItem("Vào nhanh", "Chọn server, vào thẳng", "server", () -> Mc.setScreen(new QuickplayScreen(screen))));
        rail.add(new RailItem("Menu mod", "Bật / tắt tính năng", "mods", () -> Mc.setScreen(new ModMenuScreen(screen))));
        rail.add(new RailItem("Chỉnh HUD", "Kéo thả ô thông tin", "hud", () -> Mc.setScreen(new HudEditorScreen(screen))));
        rail.add(new RailItem("Cape", "Cape Luna / Aurora", "cape",
                () -> Mc.setScreen(new ModMenuScreen(screen, ModMenuScreen.Tab.CAPE))));
        rail.add(new RailItem("Ảnh chụp", "Thư mục ảnh (F2)", "image", screen::openScreenshots));
        if (ModMenuCompat.available()) {
            rail.add(new RailItem("Mod Menu", "Mọi mod đã cài", "list", () -> ModMenuCompat.open(screen)));
        }
        rail.add(new RailItem(Component.translatable("menu.options").getString(), "Đồ hoạ, âm thanh, phím", "settings",
                () -> Mc.setScreen(Screens.options(screen, false))));
        rail.add(new RailItem("Thoát game", "Hẹn gặp lại!", "logout", mc::stop));
    }

    Theme.Mode mode() {
        return mode;
    }

    // ------------------------------------------------------------------ khung toạ độ

    private Grp cur = new Grp(0, 0);

    private void begin(G g, Grp p) {
        cur = p;
        g.push();
        g.translate(p.ox, p.oy);
        g.scale(k, k);
        Shapes.zoom = k;
    }

    private void end(G g) {
        g.pop();
        Shapes.zoom = 1f;
    }

    /** Đăng ký vùng bấm (toạ độ thiết kế của nhóm) — trả về true nếu chuột đang ở trên. */
    private boolean hit(float x, float y, float w, float h, int mx, int my, Runnable action) {
        int x0 = Math.round(cur.ox + x * k), y0 = Math.round(cur.oy + y * k);
        int x1 = Math.round(cur.ox + (x + w) * k), y1 = Math.round(cur.oy + (y + h) * k);
        return hits.add(x0, y0, x1 - x0, y1 - y0, mx, my, action);
    }

    // ------------------------------------------------------------------ chữ

    private Component label(String s, float size, boolean bold, boolean italic) {
        Component c = bold ? Component.literal(s).withStyle(ChatFormatting.BOLD) : Component.literal(s);
        return italic ? c.copy().withStyle(ChatFormatting.ITALIC) : c;
    }

    private static float guiScale() {
        return Math.max(1f, (float) Minecraft.getInstance().getWindow().getGuiScale());
    }

    /**
     * Hệ số từ một điểm ảnh của font tới px thiết kế. Cỡ mong muốn: chữ hoa ≈ 0,7 × {@code size} (font cao 9, chữ hoa 7) →
     * đổi ra số điểm ảnh màn hình cho mỗi điểm ảnh font, làm tròn thành số nguyên ≥ 1 → không có điểm ảnh font nào bị
     * kéo lệch (lý do chữ vỡ nét khi phóng theo tỉ lệ lẻ).
     */
    private float unit(float size) {
        float wanted = size * 0.7f / 7f;               // px thiết kế mỗi điểm ảnh font
        float real = wanted * k * guiScale();           // điểm ảnh màn hình mỗi điểm ảnh font
        // Làm tròn nghiêng lên (≥ 1,25 → 2): chữ 13–15px thiết kế ở khung 720p ra 2 điểm ảnh, không bé tí như làm tròn thường.
        float snapped = Math.max(1f, (float) Math.floor(real + 0.75f));
        return snapped / (k * guiScale());
    }

    private float textW(String s, float size, boolean bold) {
        return Ui.font().width(label(s, size, bold, false)) * unit(size);
    }

    /** Cắt chữ cho vừa {@code maxW} px thiết kế (đo bằng font đang dùng — bật Unicode chữ rộng hơn). */
    private String fit(String s, float size, boolean bold, float maxW) {
        if (textW(s, size, bold) <= maxW) {
            return s;
        }
        int n = s.length();
        while (n > 1 && textW(s.substring(0, n).stripTrailing() + "…", size, bold) > maxW) {
            n--;
        }
        return s.substring(0, n).stripTrailing() + "…";
    }

    /** Cỡ chữ lớn nhất ≤ {@code size} để chữ giãn cách vừa {@code maxW} (tên client cỡ lớn). */
    private float fitSize(String s, float size, boolean bold, float spacing, float maxW) {
        while (size > 12 && spacedW(s, size, bold, spacing) > maxW) {
            size -= 2;
        }
        return size;
    }

    /**
     * Chữ cỡ {@code size} px thiết kế, canh {@code align} (-1 trái, 0 giữa, 1 phải) quanh {@code x}, giữa dòng ở {@code cy}.
     * Glyph vẽ ở tỉ lệ 1, góc chữ canh vào điểm ảnh màn hình (không phóng ảnh chữ → không nhoè).
     */
    private float text(G g, String s, float x, float cy, float size, int color, boolean bold, int align) {
        return drawText(g, label(s, size, bold, false), x, cy, size, color, align);
    }

    private float drawText(G g, Component c, float x, float cy, float size, int color, int align) {
        Font f = Ui.font();
        float u = unit(size);
        float w = f.width(c) * u;
        float x0 = align < 0 ? x : align == 0 ? x - w / 2 : x - w;
        // Chữ hoa (7 điểm ảnh font, đỉnh ở hàng 1) nằm giữa dòng ở cy.
        float y0 = cy - 4.5f * u;
        // Góc chữ canh vào lưới điểm ảnh màn hình.
        float gs = guiScale();
        float ax = Math.round((cur.ox() + x0 * k) * gs) / gs, ay = Math.round((cur.oy() + y0 * k) * gs) / gs;
        g.push();
        g.translate((ax - cur.ox()) / k, (ay - cur.oy()) / k);
        g.scale(u, u);
        g.text(f, c, 0, 0, color, false);
        g.pop();
        return w;
    }

    /** Chữ in hoa giãn {@code spacing} px thiết kế giữa các ký tự (nhãn phụ, wordmark). */
    private float spaced(G g, String s, float x, float cy, float size, int color, boolean bold, float spacing) {
        float cx = x;
        for (int i = 0; i < s.length(); i++) {
            String ch = String.valueOf(s.charAt(i));
            text(g, ch, cx, cy, size, color, bold, -1);
            cx += textW(ch, size, bold) + spacing;
        }
        return cx - x - spacing;
    }

    private float spacedW(String s, float size, boolean bold, float spacing) {
        float w = 0;
        for (int i = 0; i < s.length(); i++) {
            w += textW(String.valueOf(s.charAt(i)), size, bold) + (i > 0 ? spacing : 0);
        }
        return w;
    }

    // ------------------------------------------------------------------ thành phần (px thiết kế)

    private static ExtTex.Src jar(String name) {
        return ExtTex.Src.jar(JAR + name);
    }

    /** Glyph trắng của bộ asset tô màu (ảnh chừa lề ~15 % → vẽ to hơn 1,25 lần quanh tâm cho cân với chữ). */
    private static void glyph(G g, String name, float x, float y, float size, int color) {
        float big = size * 1.25f;
        g.push();
        g.translate(x - (big - size) / 2, y - (big - size) / 2);
        g.scale(big / 16f, big / 16f);
        Skin.glyph(g, name, 0, 0, 16, color);
        g.pop();
    }

    /** Nhãn phụ in hoa có vạch dẫn (.eyebrow). */
    private float eyebrow(G g, String s, float x, float cy, int color) {
        Cut.fill(g, x, cy - 0.5f, 18, Math.max(1f / k, 1f), 0, 0, color);
        return 26 + spaced(g, s.toUpperCase(Locale.ROOT), x + 26, cy, 10, color, true, 2.2f);
    }

    /** Nút .btn: vát dưới-phải, viền mảnh, rê chuột thì lớp màu trượt vào từ trái + viền cyan. */
    /** Cỡ chữ chung của hàng nút (cả hàng cùng cỡ — không để nút này to nút kia nhỏ khi một nhãn dài hơn). */
    private float btnSize = 14;

    private boolean btn(G g, String id, float x, float y, float w, float h, String label, String glyph, boolean primary, boolean enabled,
                        int mx, int my, Runnable action) {
        Theme.Tokens t = Theme.t();
        boolean hot = enabled && hit(x, y, w, h, mx, my, action);
        float hv = Anim.to("title:" + id, hot, 0.45f);
        float c = 7;
        float hair = 1f / k;
        float op = enabled ? 1f : 0.45f;
        if (primary) {
            Cut.draw(g, x, y, w, h, Cut.BR, c, Cut.Paint.cta(t).fade(op), 0, 0, 1f);
            Cut.draw(g, x, y, w, h, Cut.BR, c, Cut.Paint.solid(0x2EFFFFFF), 0, 0, hv);
        } else {
            Cut.fill(g, x, y, w, h, Cut.BR, c, Theme.alpha(t.panel2(), op * 0.92f));
            Cut.draw(g, x, y, w, h, Cut.BR, c, Cut.Paint.solid(t.panelHi()), 0, 0, hv);
            Cut.box(g, x, y, w, h, Cut.BR, c, Cut.Paint.solid(0), Theme.alpha(Ui.mix(t.line(), t.accent2(), hv), op), hair);
        }
        int ink = Theme.alpha(primary ? t.ctaInk() : t.text(), op);
        float size = btnSize;
        float gs = 15;
        if (label == null) {
            glyph(g, glyph, x + (w - gs) / 2, y + (h - gs) / 2, gs, ink);
            return hot;
        }
        // Không vừa thì thu nhỏ chữ trước (font Unicode rộng hơn), vẫn không vừa mới cắt "…".
        float room = w - 16 - (glyph == null ? 0 : gs + 8);
        while (size > 10 && textW(label, size, primary) > room) {
            size -= 1;
        }
        label = fit(label, size, primary, room);
        float tw = textW(label, size, primary);
        float x0 = x + (w - (glyph == null ? tw : gs + 8 + tw)) / 2;
        if (glyph != null) {
            glyph(g, glyph, x0, y + (h - gs) / 2, gs, ink);
            x0 += gs + 8;
        }
        text(g, label, x0, y + h / 2, size, ink, primary, -1);
        return hot;
    }

    /**
     * Nút lớn 2 tầng "join" (.jb): dải CTA phủ kín, rê chuột thì CTA trượt sang phải lộ nền tối; dòng nhỏ in hoa trên,
     * chữ đậm dưới, ››› chạy vòng ở mép phải.
     */
    private boolean jb(G g, float x, float y, float w, float h, String small, String big, boolean enabled, int mx, int my,
                       Runnable action) {
        Theme.Tokens t = Theme.t();
        boolean hot = enabled && hit(x, y, w, h, mx, my, action);
        float hv = Anim.to("title:jb", hot, 0.6f);
        float c = 12;
        Cut.box(g, x, y, w, h, Cut.BR, c, Cut.Paint.solid(t.panelHi()), t.accent(), 1f / k);
        if (hv < 0.999f) {
            // Lớp CTA trượt sang phải: chỉ vẽ phần cột [hv, 1] của dải màu, góc vát vẫn đúng chỗ.
            Cut.draw(g, x, y, w, h, Cut.BR, c, Cut.Paint.cta(t), 0, 0, hv, 1f);
        }
        int ink = Theme.alpha(Ui.mix(t.ctaInk(), t.text(), hv), enabled ? 1f : 0.5f);
        String sm = small.toUpperCase(Locale.ROOT);
        float smSize = 9.5f, smSp = 2.4f;
        while (smSize > 8 && spacedW(sm, smSize, true, smSp) > w - 90) {
            smSize -= 0.5f;
            smSp = Math.max(1f, smSp - 0.4f);
        }
        while (sm.length() > 4 && spacedW(sm, smSize, true, smSp) > w - 90) {
            sm = sm.substring(0, sm.length() - 2).stripTrailing() + "…";
            sm = sm.replace("……", "…");
        }
        spaced(g, sm, x + 22, y + h / 2 - 11, smSize, Theme.alpha(ink, 0.8f), true, smSp);
        text(g, fit(big, 19, true, w - 90), x + 22, y + h / 2 + 8, 19, ink, true, -1);
        // ››› : ba mũi tên sáng lần lượt như sóng chạy sang phải.
        double clock = Anim.clock();
        for (int i = 0; i < 3; i++) {
            float phase = (float) ((clock * 1.2 - i * 0.2) % 1.0);
            float a = 0.25f + 0.75f * (float) Math.max(0, Math.sin(phase * Math.PI));
            text(g, "›", x + w - 50 + i * 9, y + h / 2, 24, Theme.alpha(ink, a), true, -1);
        }
        return hot;
    }

    /** Dải ngang mờ dần (veil của hero, vạch kẻ). */
    private static void hgrad(G g, float x0, float x1, float y0, float y1, int c0, int c1) {
        float step = 4;
        for (float x = x0; x < x1; x += step) {
            float f = (x - x0 + step / 2) / (x1 - x0);
            Cut.fill(g, x, y0, Math.min(step, x1 - x), y1 - y0, 0, 0, Ui.mix(c0, c1, f));
        }
    }

    /** Dấu chữ thập trang trí (như launcher). */
    private void cross(G g, float x, float y, int color) {
        float h = 1f / k;
        Cut.fill(g, x - 5, y - h / 2, 10, h, 0, 0, color);
        Cut.fill(g, x - h / 2, y - 5, h, 10, 0, 0, color);
    }

    // ------------------------------------------------------------------ vẽ

    void draw(G g, int width, int height, int mx, int my, float delta) {
        this.width = width;
        this.height = height;
        this.k = Math.min(width / DW, height / DH);
        this.vw = width / k;
        this.vh = height / k;
        Theme.Tokens t = Theme.t();
        LunaConfig cfg = LunaConfig.get();

        background(g, t, delta);

        begin(g, new Grp(0, 0));
        float heroW = vw - RAIL;
        // Veil của hero: nền đậm ở mép trái mờ dần sang phải (--hero-veil), giữ ảnh nền rõ phía phải.
        int bg = t.bg();
        hgrad(g, 0, heroW * 0.38f, TOP, vh - BOTTOM, Theme.withAlpha(bg, 0xEB), Theme.withAlpha(bg, 0xB3));
        hgrad(g, heroW * 0.38f, heroW * 0.72f, TOP, vh - BOTTOM, Theme.withAlpha(bg, 0xB3), Theme.withAlpha(bg, 0x0D));
        // Lưới mảnh + chữ thập.
        int grid = t.grid();
        for (float gx = 96; gx < heroW * 0.62f; gx += 96) {
            Cut.fill(g, gx, TOP, 1f / k, vh - TOP - BOTTOM, 0, 0, Theme.alpha(grid, 0.35f));
        }
        cross(g, heroW - 40, TOP + 40, Theme.alpha(t.accent2(), 0.7f));
        cross(g, heroW * 0.55f, vh - BOTTOM - 36, Theme.alpha(t.accent(), 0.6f));

        mascot(g, heroW);
        hero(g, t, cfg, heroW, mx, my);
        topBar(g, t, cfg, mx, my);
        railColumn(g, t, cfg, mx, my);
        bottomBar(g, t, cfg);
        end(g);
    }

    private void background(G g, Theme.Tokens t, float delta) {
        switch (mode) {
            case SIMPLE -> screen.panorama(g, delta);
            case SYNTH80 -> ExtTex.cover(g, jar("synth_horizon.jpg"), 0, 0, width, height);
            case CUTE -> ExtTex.cover(g, jar("beach_bg_12_night_pool.jpg"), 0, 0, width, height);
        }
        if (!t.dark()) {
            // Nền sáng: phủ nhẹ màu nền để ảnh tối không lấn chữ đậm.
            g.fill(0, 0, width, height, Theme.withAlpha(t.bg(), 0x40));
        }
    }

    /** Aurora (cute: chibi chào) đứng ở phía phải của hero, sau chữ. */
    private void mascot(G g, float heroW) {
        if (mode == Theme.Mode.CUTE) {
            float s = Math.min(330, vh - TOP - BOTTOM - 40);
            g.push();
            g.translate(heroW - s - 30, vh - BOTTOM - s - 6);
            g.scale(s / 256f, s / 256f);
            Skin.art(g, "chibi_46_welcome", 0, 0, 256, 256, 256, 256);
            g.pop();
        }
    }

    private void hero(G g, Theme.Tokens t, LunaConfig cfg, float heroW, int mx, int my) {
        Minecraft mc = Minecraft.getInstance();
        float x = Math.max(56, Math.min(96, heroW * 0.07f));
        float contentH = 22 + 74 + 30 + 26 + 62 + 12 + 40 + 14 + 66;
        float y = TOP + Math.max(24, (vh - TOP - BOTTOM - contentH) / 2);

        eyebrow(g, "A Minecraft Client", x, y + 6, t.accent2Ink());
        y += 22;
        // Tên client cỡ lớn + khối màu quét bên trái.
        String brand = cfg.brandName.toUpperCase(Locale.ROOT);
        Cut.fill(g, x, y + 8, 6, 52, 0, 0, t.accent());
        float bsize = fitSize(brand, 54, true, 3, heroW - x - 60);
        float bw = spaced(g, brand, x + 20, y + 36, bsize, t.text(), true, 3);
        y += 74;
        // Vạch nhấn đôi dưới tên.
        Cut.fill(g, x + 20, y - 4, 64, 3, 0, 0, t.accent());
        Cut.fill(g, x + 88, y - 4, 32, 3, 0, 0, t.accent2());
        Ui.rule(g, Math.round(x + 126), Math.round(Math.max(x + 160, x + 20 + bw)), Math.round(y - 3));
        y += 8;
        text(g, fit("Dưới ánh trăng, mọi cuộc phiêu lưu đều bắt đầu…", 14, false, heroW - x - 60), x + 20, y + 8, 14,
                t.text2(), false, -1);
        y += 30;

        float colW = Math.min(420, heroW - x - 40);
        boolean mp = mc.allowsMultiplayer();
        if (!cfg.servers.isEmpty()) {
            LunaConfig.Server sv = cfg.servers.get(0);
            ServerPing.Status s = ServerPing.get(sv.address);
            String small = s == null || s.online() < 0 ? "Vào server · " + sv.address
                    : "Vào server · " + s.online() + "/" + s.max() + " đang chơi";
            jb(g, x, y, colW, 62, small, sv.name, mp, mx, my, screen::joinPinned);
        } else {
            jb(g, x, y, colW, 62, "Chơi mạng", Component.translatable("menu.multiplayer").getString(), mp, mx, my,
                    () -> Mc.setScreen(screen.multiplayer()));
        }
        y += 62 + 12;

        float bw3 = (colW - 12) / 3;
        String[] row = {Component.translatable("menu.singleplayer").getString(), Component.translatable("menu.multiplayer").getString(),
                Component.translatable("menu.options").getString()};
        btnSize = 14;
        for (String l : row) {
            while (btnSize > 10 && textW(l, btnSize, false) > bw3 - 16 - 23) {
                btnSize -= 1;
            }
        }
        btn(g, "single", x, y, bw3, 40, Component.translatable("menu.singleplayer").getString(), "profile", false, true, mx, my,
                () -> Mc.setScreen(new SelectWorldScreen(screen)));
        btn(g, "multi", x + bw3 + 6, y, bw3, 40, Component.translatable("menu.multiplayer").getString(), "friends", false, mp, mx, my,
                () -> Mc.setScreen(screen.multiplayer()));
        btn(g, "options", x + (bw3 + 6) * 2, y, colW - (bw3 + 6) * 2, 40, Component.translatable("menu.options").getString(),
                "settings", false, true, mx, my, () -> Mc.setScreen(Screens.options(screen, false)));
        y += 40 + 14;

        // Thẻ Discord (chưa có link → Vào nhanh server): .card vát trên-phải, ô icon, tiêu đề, mô tả, mũi tên.
        boolean discord = !cfg.discordUrl.isBlank();
        Runnable act = discord ? () -> Open.uri(cfg.discordUrl) : () -> Mc.setScreen(new QuickplayScreen(screen));
        float ch = 66;
        boolean hot = hit(x, y, colW, ch, mx, my, act);
        float hv = Anim.to("title:card", hot, 0.16f);
        Cut.box(g, x, y, colW, ch, Cut.TR, 12, Cut.Paint.solid(Theme.alpha(t.panel(), 0.9f)),
                Ui.mix(t.line(), t.accent2(), hv * 0.7f), 1f / k);
        Cut.fill(g, x, y, 22 + 18 * hv, 2, 0, 0, t.accent());
        Cut.box(g, x + 14, y + 13, 40, 40, Cut.BR, 7, Cut.Paint.solid(t.accentSoft()), Theme.alpha(t.accent(), 0.5f), 1f / k);
        glyph(g, discord ? "chat" : "server", x + 24, y + 23, 20, t.accentInk());
        float cardText = colW - 68 - 44;
        text(g, fit(discord ? cfg.discordLabel : "Vào nhanh server", 15, true, cardText), x + 68, y + 25, 15, t.text(), true, -1);
        text(g, fit(discord ? "Nhận thông báo · Kết bạn · Hỗ trợ" : "Chọn server rồi vào thẳng, khỏi gõ địa chỉ", 12, false, cardText),
                x + 68, y + 45, 12, t.text2(), false, -1);
        glyph(g, "chevron_right", x + colW - 32 + 4 * hv, y + ch / 2 - 7, 14, Ui.mix(t.text3(), t.accent2Ink(), hv));
    }

    /** Thanh tiêu đề 34px: logo + tên client / phiên bản; bên phải: tài khoản (→ Cape) + chuông thông báo. */
    private void topBar(G g, Theme.Tokens t, LunaConfig cfg, int mx, int my) {
        float w = vw;
        Cut.fill(g, 0, 0, w, TOP, 0, 0, Theme.alpha(t.bg2(), 0.86f));
        Cut.fill(g, 0, TOP - 1f / k, w, 1f / k, 0, 0, t.line());
        Ui.drawLogo(g, 12, 7, 20);
        float x = 40 + spaced(g, cfg.brandName.toUpperCase(Locale.ROOT), 40, TOP / 2, 12, t.text(), true, 1.6f);
        Cut.fill(g, x + 12, 11, 1f / k, 12, 0, 0, t.line2());
        text(g, "Minecraft " + Screens.gameVersion(), x + 24, TOP / 2, 12, t.text2(), false, -1);

        // Bên phải (trước cột menu): chuông + tài khoản.
        float right = vw - 12;
        String name = fit(Minecraft.getInstance().getUser().getName(), 12, false, 150);
        float nw = textW(name, 12, false) + 46;
        float ax = right - nw;
        boolean accHot = hit(ax, 5, nw, 24, mx, my, () -> Mc.setScreen(new ModMenuScreen(screen, ModMenuScreen.Tab.CAPE)));
        float hv = Anim.to("title:acc", accHot, 0.45f);
        Cut.box(g, ax, 5, nw, 24, Cut.BR, 6, Cut.Paint.solid(t.panel2()), Ui.mix(t.line(), t.accent2(), hv), 1f / k);
        Cut.draw(g, ax, 5, nw, 24, Cut.BR, 6, Cut.Paint.solid(t.panelHi()), 0, 0, hv);
        Cut.fill(g, ax + 6, 10, 14, 14, 0, 0, t.accentSoft());
        glyph(g, "profile", ax + 8, 12, 10, t.accentInk());
        text(g, name, ax + 28, TOP / 2, 12, t.text(), false, -1);

        float bx = ax - 30;
        boolean bellHot = hit(bx, 5, 24, 24, mx, my, UpdateNotice::bell);
        float bv = Anim.to("title:bell", bellHot, 0.45f);
        Cut.box(g, bx, 5, 24, 24, Cut.BR, 6, Cut.Paint.solid(t.panel2()), Ui.mix(t.line(), t.accent2(), bv), 1f / k);
        glyph(g, "bell", bx + 6, 11, 12, t.text());
        if (UpdateNotice.unseen()) {
            Ui.diamond(g, bx + 21, 8, 7, t.danger());
        }
        if (accHot) {
            tip = "Cape & hồ sơ";
        } else if (bellHot) {
            tip = UpdateNotice.unseen() ? "Có bản cập nhật mới" : "Thông báo";
        }
    }

    private String tip;

    /** Cột menu bên phải (rộng 204): logo pha lê + tên client + chủ đề, các mục có icon + dòng phụ. */
    private void railColumn(G g, Theme.Tokens t, LunaConfig cfg, int mx, int my) {
        float rx = vw - RAIL, ry = TOP, rh = vh - TOP - BOTTOM;
        Cut.fill(g, rx, ry, RAIL, rh, 0, 0, Theme.alpha(t.rail(), 0.9f));
        Cut.fill(g, rx, ry, 1f / k, rh, 0, 0, t.line());

        // Khối thương hiệu.
        float ly = ry + 18;
        if (mode == Theme.Mode.SYNTH80) {
            ExtTex.contain(g, jar("synth_crystal.png"), Math.round(rx + 18), Math.round(ly), 44, 44);
        } else {
            Ui.drawLogo(g, Math.round(rx + 18), Math.round(ly), 44);
        }
        String[] parts = Ui.brandParts(cfg.brandName);
        float brandMax = RAIL - 72 - 10;
        float bs = 17;
        while (bs > 10 && textW(parts[0], bs, true) + (parts[1].isEmpty() ? 0 : 5 + textW(parts[1], bs, false)) > brandMax) {
            bs -= 1;
        }
        text(g, parts[0], rx + 72, ly + 16, bs, t.text(), true, -1);
        if (!parts[1].isEmpty()) {
            text(g, parts[1], rx + 72 + textW(parts[0], bs, true) + 5, ly + 16, bs, t.text2(), false, -1);
        }
        String themeName = switch (mode) {
            case SIMPLE -> "Simple";
            case SYNTH80 -> "Synth 80";
            case CUTE -> "Cute";
        };
        spaced(g, (themeName + (t.dark() ? " · tối" : " · sáng")).toUpperCase(Locale.ROOT), rx + 72, ly + 34, 10.5f,
                t.accent2Ink(), true, 1.6f);
        Ui.rule(g, Math.round(rx + 14), Math.round(rx + RAIL - 14), Math.round(ly + 58));

        // Các mục.
        float itemH = 40;
        float iy = ly + 70;
        float avail = ry + rh - 10 - iy;
        if (rail.size() * itemH > avail) {
            itemH = Math.max(30, avail / rail.size());
        }
        int forced = DevShot.titleHover();
        for (int i = 0; i < rail.size(); i++) {
            RailItem it = rail.get(i);
            float y = iy + i * itemH;
            boolean hot = hit(rx + 1, y, RAIL - 2, itemH - 2, mx, my, it.action()) || forced == i;
            float hv = Anim.to("title:rail" + i, hot, 0.45f);
            Cut.draw(g, rx + 1, y, RAIL - 2, itemH - 2, 0, 0, Cut.Paint.solid(t.panelHi()), 0, 0, hv);
            if (hv > 0.001f) {
                Cut.fill(g, rx + 1, y + (itemH - 2) / 2 * (1 - hv), 2, (itemH - 2) * hv, 0, 0, t.accent());
            }
            boolean quit = i == rail.size() - 1;
            int ink = quit ? Ui.mix(t.text2(), t.danger(), hv) : Ui.mix(t.text(), t.accentInk(), hv);
            float box = 26;
            float by = y + (itemH - 2 - box) / 2;
            Cut.box(g, rx + 16, by, box, box, Cut.BR, 5, Cut.Paint.solid(Ui.mix(t.panel2(), t.accentSoft() | 0xFF000000, 0f)),
                    Ui.mix(t.line(), quit ? t.danger() : t.accent(), hv), 1f / k);
            glyph(g, it.glyph(), rx + 16 + 6, by + 6, 14, ink);
            boolean twoLines = itemH >= 36;
            float lw = RAIL - 52 - 10;
            text(g, fit(it.label(), 13.5f, false, lw), rx + 52 + 3 * hv, twoLines ? y + itemH / 2 - 8 : y + (itemH - 2) / 2, 13.5f,
                    ink, false, -1);
            if (twoLines) {
                float ss = 10.5f;
                while (ss > 8 && textW(it.sub(), ss, false) > lw) {
                    ss -= 0.5f;
                }
                text(g, fit(it.sub(), ss, false, lw), rx + 52 + 3 * hv, y + itemH / 2 + 7, ss, t.text3(), false, -1);
            }
        }
    }

    /** Thanh trạng thái dưới 46px: phiên bản + máy chủ (trái), dải chữ chạy ở giữa, ghi chú (phải). */
    private void bottomBar(G g, Theme.Tokens t, LunaConfig cfg) {
        float y = vh - BOTTOM;
        Cut.fill(g, 0, y, vw, BOTTOM, 0, 0, Theme.alpha(t.bg2(), 0.9f));
        Cut.fill(g, 0, y, vw, 1f / k, 0, 0, t.line());
        float cy = y + BOTTOM / 2;
        Ui.diamond(g, 20, cy, 6, t.success());
        String ver = cfg.brandName + " " + LunaClientMod.VERSION.split("[+]")[0] + "  ·  Minecraft " + Screens.gameVersion();
        String note = "Không liên kết với Mojang hay Microsoft";
        // Màn hình hẹp / font Unicode rộng: ghi chú bên phải nhường chỗ trước, rồi mới cắt dòng phiên bản.
        float nw = textW(note, 11, false);
        if (32 + textW(ver, 12, false) + 30 + nw > vw - 16) {
            note = "";
            nw = 0;
        }
        float vw0 = text(g, fit(ver, 12, false, vw - 48 - nw), 32, cy, 12, t.text2(), false, -1);
        if (!note.isEmpty()) {
            text(g, note, vw - 16, cy, 11, t.text3(), false, 1);
        }

        // Dải chữ chạy (Marquee của launcher) giữa hai cụm chữ.
        float m0 = 32 + vw0 + 40, m1 = vw - 16 - nw - 40;
        if (m1 - m0 > 120) {
            String unit = "  " + cfg.brandName.toUpperCase(Locale.ROOT) + "  ✦  A MINECRAFT CLIENT  ✦  "
                    + (cfg.servers.isEmpty() ? "" : cfg.servers.get(0).address.toUpperCase(Locale.ROOT) + "  ✦");
            float uw = spacedW(unit, 10, true, 2f);
            float off = (float) ((Anim.clock() * 30) % uw);
            // Scissor đặt ở pose gốc (chưa phóng): bản game mới nhân scissor với pose, bản cũ thì không.
            end(g);
            g.scissor(Math.round(m0 * k), Math.round(y * k), Math.round(m1 * k), height);
            begin(g, new Grp(0, 0));
            for (float mx0 = m0 - off; mx0 < m1; mx0 += uw) {
                spaced(g, unit, mx0, cy, 10, Theme.alpha(t.text3(), 0.55f), true, 2f);
            }
            end(g);
            g.noScissor();
            begin(g, new Grp(0, 0));
        }
        if (tip != null) {
            String s = tip;
            tip = null;
            end(g);
            int mxs = Math.round((vw - 12) * k);
            Ui.tooltip(g, s, mxs - Ui.font().width(s) - 16, Math.round((TOP + 18) * k), width);
            begin(g, new Grp(0, 0));
        }
    }
}
