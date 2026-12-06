package net.asgmc.lunaclient.screen;

import net.asgmc.lunaclient.compat.ModMenuCompat;
import com.mojang.blaze3d.platform.InputConstants;
import net.asgmc.lunaclient.compat.Mc;
import net.asgmc.lunaclient.compat.Open;
import net.asgmc.lunaclient.compat.Keys;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.function.BooleanSupplier;
import java.util.function.Supplier;
import net.asgmc.lunaclient.Capes;
import net.asgmc.lunaclient.LunaClientMod;
import net.asgmc.lunaclient.LunaConfig;
import net.asgmc.lunaclient.features.Extras;
import net.asgmc.lunaclient.features.Feature;
import net.asgmc.lunaclient.features.Features;
import net.asgmc.lunaclient.features.Media;
import net.asgmc.lunaclient.features.ModSettings;
import net.asgmc.lunaclient.features.Rewind;
import net.asgmc.lunaclient.features.Modules;
import net.asgmc.lunaclient.features.Waypoints;
import net.minecraft.client.Minecraft;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.OptionInstance;
import net.asgmc.lunaclient.compat.G;
import net.minecraft.client.gui.components.EditBox;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;
import net.minecraft.util.Mth;
import net.asgmc.lunaclient.compat.Nullable;

/**
 * Menu mod kiểu Lunar: thanh trên (logo, tab MOD / CÀI ĐẶT / CAPE, nút đóng), cột hồ sơ bên trái
 * (mỗi hồ sơ nhớ bật/tắt + vị trí HUD riêng), chip lọc + ô tìm kiếm, lưới thẻ có icon,
 * nút TUỲ CHỈNH và thanh BẬT / TẮT. Nội dung tự vẽ để cuộn được (vùng bấm: {@link Ui.Hits}).
 * Lớp da theo bộ asset (previews/cute_mods.png): {@link Skin}.
 */
public class ModMenuScreen extends LunaScreen {
    public enum Tab { MODS, SETTINGS, CAPE }

    private static final String[] BLUR_NAMES = {"Rất nhẹ", "Nhẹ", "Vừa", "Mạnh", "Rất mạnh"};

    private enum Filter {
        ALL("TẤT CẢ"), HUD("HUD"), PVP("PVP"), UTIL("TIỆN ÍCH"), ON("ĐÃ BẬT");

        final String label;

        Filter(String label) {
            this.label = label;
        }

        boolean accepts(Feature f) {
            return switch (this) {
                case ALL -> true;
                case HUD -> f.hud;
                case PVP -> f.pvp;
                case UTIL -> !f.hud && !f.pvp;
                case ON -> ModSettings.on(f);
            };
        }
    }

    /** Cột menu bên phải (như launcher: nội dung trái, cột menu phải). */
    private static final int RAIL = 96;
    /** Thanh tiêu đề trên + thanh trạng thái dưới. */
    private static final int TITLE_H = 20;
    private static final int FOOT_H = 13;
    private static final int CARD_H = 78;
    private static final int GAP = 5;
    private static final int ROW_H = 20;

    private final @Nullable Screen parent;
    private final Ui.Hits hits = new Ui.Hits();
    private Tab tab;
    private Filter filter = Filter.ALL;
    private @Nullable Feature editing;
    private double scroll;
    private String query = "";
    private EditBox search;
    private @Nullable String hoverTip;

    private int px, py, pw, ph;
    private int cx, cy, cw, ch;

    public ModMenuScreen(@Nullable Screen parent) {
        this(parent, Tab.MODS);
    }

    public ModMenuScreen(@Nullable Screen parent, Tab tab) {
        super(Component.literal("Mod " + LunaConfig.get().brandName));
        this.parent = parent;
        this.tab = tab;
    }

    @Override
    protected void initScreen() {
        pw = Math.min(470, this.width - 16);
        ph = Math.min(268, this.height - 16);
        px = (this.width - pw) / 2;
        py = (this.height - ph) / 2;
        cx = px + 10;
        cy = py + TITLE_H + 8;
        cw = px + pw - RAIL - 8 - cx;
        ch = py + ph - FOOT_H - 5 - cy;

        search = new EditBox(this.font, cx + cw - 58, cy + 3, 54, 10, Component.literal("Tìm mod"));
        search.setBordered(false);
        search.setMaxLength(32);
        search.setTextColor(Ui.text());
        //? if >=1.21.6
        search.setTextShadow(false);
        // Chữ gợi ý tự vẽ trong renderGrid (gợi ý của EditBox luôn đổ bóng, lem trên nền sáng của theme cute).
        search.setValue(query);
        search.setResponder(v -> {
            query = v;
            scroll = 0;
        });
        addRenderableWidget(search);
    }

    /** Mở sẵn chip PVP (DevShot chụp kiểm tra). */
    public ModMenuScreen pvpFilter() {
        filter = Filter.PVP;
        return this;
    }

    /** Mở sẵn trang tuỳ chỉnh của một tính năng (DevShot chụp kiểm tra). */
    public ModMenuScreen editing(Feature f) {
        show(Tab.MODS, f);
        return this;
    }

    private void show(Tab t, @Nullable Feature f) {
        tab = t;
        editing = f;
        scroll = 0;
        setFocused(null);
    }

    // ------------------------------------------------------------------ vẽ

    @Override
    protected void draw(G g, int mx, int my, float delta) {
        Skin.glass(ModSettings.get().menuOpacity / 100f);
        try {
            drawMenu(g, mx, my, delta);
        } finally {
            Skin.glass(1f);
        }
    }

    /**
     * Nền trong suốt: đang trong thế giới thì chỉ phủ tối rất nhẹ (không làm mờ) để thấy game phía sau; ở màn hình chính
     * giữ nền của game (panorama). Đặt độ trong suốt 0% thì trả lại nền mờ như cũ.
     */
    @Override
    protected void drawBackground(G g, int mx, int my, float delta) {
        if (this.minecraft.level != null && ModSettings.get().menuOpacity < 100) {
            g.fill(0, 0, this.width, this.height, 0x30000000);
        } else {
            vanillaBackground(g, mx, my, delta);
        }
    }

    private void drawMenu(G g, int mx, int my, float delta) {
        hits.clear();
        hoverTip = null;
        search.visible = tab == Tab.MODS && editing == null;

        Ui.panel(g, Skin.Part.WINDOW, px, py, pw, ph);
        renderHeader(g, mx, my);
        renderRail(g, mx, my);
        renderFooter(g);
        if (tab == Tab.CAPE) {
            renderCapes(g, mx, my);
        } else if (tab == Tab.SETTINGS) {
            renderRows(g, mx, my, "CÀI ĐẶT CHUNG", null, settingsRows());
        } else if (editing != null) {
            renderRows(g, mx, my, Ui.caps(editing.title), () -> show(Tab.MODS, null), featureRows(editing));
        } else {
            renderGrid(g, mx, my);
        }

        drawChildren(g, mx, my, delta);

        if (hoverTip != null) {
            Ui.tooltip(g, hoverTip, mx, my, this.width);
        }
    }

    private String tabName(Tab t) {
        return switch (t) {
            case MODS -> "Mod";
            case SETTINGS -> "Cài đặt";
            case CAPE -> "Cape";
        };
    }

    /** Thanh tiêu đề (như thanh 34px của launcher): logo + tên client / trang đang mở, nút Mod Menu + đóng bên phải. */
    private void renderHeader(G g, int mx, int my) {
        Theme.Tokens t = Theme.t();
        String brand = LunaConfig.get().brandName;
        Ui.drawLogo(g, px + 7, py + 4, 12);
        Ui.brand(g, brand, px + 23, py + 7, t.text());
        int x = px + 23 + Ui.brandWidth(brand) + 8;
        g.fill(x, py + 6, x + 1, py + 14, Theme.alpha(t.line2(), 0.8f));
        String crumb = editing != null ? tabName(Tab.MODS) + "  ›  " + editing.title : tabName(tab);
        g.text(this.font, Ui.ellipsize(crumb, px + pw - RAIL - x - 16), x + 8, py + 7, t.text2(), false);

        Ui.iconButton(g, hits, px + pw - 18, py + 3, 14, Ui.I_CLOSE, mx, my, this::closeAll);
        if (ModMenuCompat.available() && Ui.iconButton(g, hits, px + pw - 35, py + 3, 14, Ui.I_LIST, mx, my,
                () -> ModMenuCompat.open(this))) {
            hoverTip = "Mod Menu — danh sách mod đã cài";
        }
        Ui.rule(g, px + 1, px + pw - 1, py + TITLE_H);
    }

    /** Cột menu bên phải: các trang (Mod / Cài đặt / Cape), hồ sơ (mỗi hồ sơ nhớ bật/tắt + vị trí HUD), nút chỉnh HUD. */
    private void renderRail(G g, int mx, int my) {
        Theme.Tokens t = Theme.t();
        int rx = px + pw - RAIL, ry = py + TITLE_H, rh = ph - TITLE_H - FOOT_H;
        g.fill(rx, ry + 1, rx + RAIL - 1, ry + rh, Theme.alpha(t.rail(), 0.55f * ModSettings.get().menuOpacity / 100f + 0.3f));
        Cut.fill(g, rx, ry, Cut.hair(), rh, 0, 0, t.line());

        int y = ry + 6;
        int[] icons = {Ui.I_MODS, Ui.I_GEAR, Ui.I_SHIRT};
        Tab[] tabs = Tab.values();
        for (int i = 0; i < tabs.length; i++) {
            Tab tb = tabs[i];
            Ui.navItem(g, hits, rx + 1, y, RAIL - 2, 16, icons[i], tabName(tb), tab == tb, mx, my, () -> show(tb, null));
            y += 17;
        }

        y += 6;
        Ui.eyebrow(g, "Hồ sơ", rx + 7, y, t.accent2Ink());
        y += 12;
        ModSettings s = ModSettings.get();
        List<String> names = s.profileNames();
        int by = ry + rh - 38;
        int maxRows = Math.max(1, (by - 4 - y) / 15);
        for (int i = 0; i < Math.min(names.size(), maxRows); i++) {
            String name = names.get(i);
            boolean active = name.equals(s.profile);
            int x0 = rx + 1, w = RAIL - 2;
            boolean hot = hits.add(x0, y, w, 14, mx, my, () -> s.switchProfile(name));
            Skin.draw(g, Skin.Part.PROFILE_ROW, active ? "selected" : hot ? "hover" : "default", x0, y, w, 14);
            boolean deletable = !name.equals(ModSettings.DEFAULT_PROFILE);
            Ui.diamond(g, x0 + 9, y + 7, 3, active ? t.accent() : t.line2());
            g.text(this.font, Ui.ellipsize(name, w - (deletable ? 30 : 18)), x0 + 15, y + 3,
                    active ? t.accentInk() : hot ? t.text() : t.text2(), false);
            if (deletable) {
                int bx = x0 + w - 13;
                boolean del = hits.add(bx, y + 2, 10, 10, mx, my, () -> s.deleteProfile(name));
                Ui.icon(g, Ui.I_CLOSE, bx + 2, y + 4, 6, del ? t.danger() : t.text3());
                if (del) {
                    hoverTip = "Xoá hồ sơ";
                }
            }
            y += 15;
        }

        // Aurora đứng ở khoảng trống của cột (cute), chỉ khi đủ chỗ.
        int free = by - y - 6;
        if (Ui.cute() && free >= 40) {
            int size = Math.min(free, Math.min(RAIL - 16, 72));
            Skin.art(g, "chibi_19_peace", rx + (RAIL - size) / 2, by - size - 3, size, size, 256, 256);
        }
        Ui.button(g, hits, Skin.Part.GHOST, false, rx + 5, by, RAIL - 10, 15, "+ HỒ SƠ MỚI", mx, my, s::newProfile);
        Ui.button(g, hits, Skin.Part.PRIMARY, Ui.I_LAYOUT, rx + 5, by + 19, RAIL - 10, 15, "CHỈNH HUD", mx, my,
                () -> Mc.setScreen(new HudEditorScreen(this)));
    }

    /** Thanh trạng thái dưới (như thanh 46px của launcher): phiên bản bên trái, hồ sơ + số tính năng đang bật bên phải. */
    private void renderFooter(G g) {
        Theme.Tokens t = Theme.t();
        int fy = py + ph - FOOT_H;
        Ui.rule(g, px + 1, px + pw - 1, fy);
        int ty = fy + (FOOT_H - 8) / 2 + 1;
        String left = LunaConfig.get().brandName + " " + LunaClientMod.VERSION.split("[+]")[0] + "  ·  Minecraft "
                + net.asgmc.lunaclient.compat.Screens.gameVersion();
        int on = 0;
        for (Feature f : Feature.values()) {
            if (ModSettings.on(f)) {
                on++;
            }
        }
        String right = Ui.ellipsize(ModSettings.get().profile, 70) + "  ·  " + on + "/" + Feature.values().length + " đang bật";
        int rw = this.font.width(right);
        Ui.diamond(g, px + pw - 8 - rw - 6, ty + 3.5f, 4, t.success());
        g.text(this.font, right, px + pw - 8 - rw, ty, t.text2(), false);
        g.text(this.font, Ui.ellipsize(left, pw - 16 - rw - 20), px + 8, ty, t.text3(), false);
    }

    private List<Feature> visibleFeatures() {
        String q = query.trim().toLowerCase(Locale.ROOT);
        List<Feature> out = new ArrayList<>();
        for (Feature f : Feature.values()) {
            if (filter.accepts(f) && (q.isEmpty() || f.title.toLowerCase(Locale.ROOT).contains(q)
                    || f.description.toLowerCase(Locale.ROOT).contains(q))) {
                out.add(f);
            }
        }
        return out;
    }

    private void renderGrid(G g, int mx, int my) {
        // Chip lọc + ô tìm kiếm.
        int x = cx;
        // Khung hẹp (GUI scale lớn): thu lề chip để đủ chỗ cho cả 5 chip.
        int pad = 10, total = 0;
        for (Filter f : Filter.values()) {
            total += Ui.spacedWidth(f.label, true) + 13;
        }
        if (total > cw - 78) {
            pad = Math.max(4, 10 - (total - (cw - 78) + Filter.values().length - 1) / Filter.values().length);
        }
        // Nhóm chọn một (.seg): khung chung viền mảnh, mục đang chọn nền nhấn nhạt + gạch dưới màu nhấn.
        int segW = 0;
        for (Filter f : Filter.values()) {
            int w = Ui.spacedWidth(f.label, true) + pad;
            if (cx + 2 + segW + w > cx + cw - 78) {
                break;
            }
            segW += w + 1;
        }
        Cut.box(g, cx, cy, segW + 3, 14, 0, 0, Theme.alpha(Theme.t().field(), ModSettings.get().menuOpacity / 100f), Theme.t().line());
        x = cx + 2;
        for (Filter f : Filter.values()) {
            int w = Ui.spacedWidth(f.label, true) + pad;
            if (x + w > cx + cw - 78) {
                break;
            }
            Ui.chip(g, hits, Skin.Part.TAB, x, cy + 1, w, 12, f.label, filter == f, mx, my, () -> {
                filter = f;
                scroll = 0;
            });
            x += w + 1;
        }
        int sx = cx + cw - 74;
        Skin.draw(g, Skin.Part.TEXT_FIELD, search.isFocused() ? "focus" : Ui.inside(mx, my, sx, cy, 74, 14) ? "hover" : "default",
                sx, cy, 74, 14);
        Ui.icon(g, Ui.I_SEARCH, sx + 5, cy + 3, 8, Ui.muted());
        if (search.getValue().isEmpty() && !search.isFocused()) {
            g.text(this.font, "Tìm…", search.getX(), search.getY() + 1, Ui.muted(), false);
        }

        int viewY = cy + 20, viewH = ch - 20;
        List<Feature> list = visibleFeatures();
        int cols = cw >= 300 ? 3 : 2;
        int cardW = (cw - 6 - GAP * (cols - 1)) / cols;
        int rows = (list.size() + cols - 1) / cols;
        int contentH = Math.max(0, rows * CARD_H + (rows - 1) * GAP);
        scroll = Mth.clamp(scroll, 0, Math.max(0, contentH - viewH));

        g.scissor(cx, viewY, cx + cw, viewY + viewH);
        hits.clip(cx, viewY, cx + cw, viewY + viewH);
        for (int i = 0; i < list.size(); i++) {
            int x0 = cx + (i % cols) * (cardW + GAP);
            int y0 = viewY + (i / cols) * (CARD_H + GAP) - (int) scroll;
            if (y0 + CARD_H >= viewY && y0 <= viewY + viewH) {
                renderCard(g, list.get(i), x0, y0, cardW, mx, my);
            }
        }
        g.noScissor();
        hits.unclip();

        if (list.isEmpty()) {
            String none = "Không tìm thấy mod nào";
            if (Ui.cute()) {
                Skin.art(g, "chibi_10_confused", cx + cw / 2 - 28, viewY + 14, 56, 56, 256, 256);
            } else {
                Ui.icon(g, Ui.I_SEARCH, cx + cw / 2 - 14, viewY + 34, 28, Theme.t().text3());
            }
            g.text(this.font, none, cx + (cw - this.font.width(none)) / 2, viewY + 74, Ui.muted(), false);
        }
        scrollbar(g, viewY, viewH, contentH);
    }

    private void scrollbar(G g, int viewY, int viewH, int contentH) {
        if (contentH <= viewH) {
            return;
        }
        Ui.scrollbar(g, cx + cw - 4, viewY, viewH, contentH, scroll);
    }

    private void renderCard(G g, Feature f, int x, int y, int w, int mx, int my) {
        boolean blocked = ModSettings.blockedByServer(f);
        boolean on = ModSettings.on(f);
        ModSettings s = ModSettings.get();

        // Bấm vào thân thẻ cũng bật/tắt (nút con vẽ sau nên được ưu tiên).
        boolean hot = hits.add(x, y, w, CARD_H, mx, my, blocked ? () -> {} : () -> s.toggle(f));
        Skin.draw(g, Skin.Part.MOD_CARD, blocked ? "locked" : hot ? "hover" : "default", x, y, w, CARD_H);
        int muted = Ui.pal().disabled();
        if (Ui.cute() && !blocked) {
            // Theme cute: icon mod của bộ (cute không có thì minh hoạ màu của bộ asset); simple: glyph một màu.
            if (f.kit() != null) {
                Skin.modIcon(g, f.kit(), x + w / 2 - 15, y + 3, 30);
            } else {
                Skin.art(g, f.art, x + w / 2 - 13, y + 5, 26, 26, 128, 128);
            }
        } else {
            Ui.icon(g, f.icon, x + w / 2 - 11, y + 8, 22, blocked ? muted : on ? Ui.text() : Ui.muted());
        }
        String title = Ui.ellipsize(f.title, w - 10);
        g.text(this.font, title, x + (w - this.font.width(title)) / 2, y + 35, blocked ? muted : Ui.text(), false);
        if (hot) {
            hoverTip = f.description;
        }

        int oy = y + 47;
        int gear = f.hud ? 15 : 0;
        Ui.button(g, hits, Skin.Part.GHOST, false, x + 4, oy, w - 8 - gear, 13, "TUỲ CHỈNH", mx, my, () -> show(Tab.MODS, f));
        if (f.hud && Ui.iconButton(g, hits, x + w - 4 - 13, oy, 13, Ui.I_LAYOUT, mx, my,
                () -> Mc.setScreen(new HudEditorScreen(this)))) {
            hoverTip = "Kéo thả vị trí trên màn hình";
        }

        Ui.Status st = blocked ? Ui.Status.LOCKED : on ? Ui.Status.ON : Ui.Status.OFF;
        String label = blocked ? "SERVER KHOÁ" : on ? "BẬT" : "TẮT";
        if (Ui.status(g, hits, x + 4, y + CARD_H - 18, w - 8, 14, st, label, mx, my, blocked ? null : () -> s.toggle(f))) {
            hoverTip = null;
        }
        if (blocked && hot) {
            hoverTip = "Chủ server đã tắt tính năng này";
        }
    }

    // ------------------------------------------------------------------ cape

    private void renderCapes(G g, int mx, int my) {
        int tx = Ui.sectionTitle(g, "Cape", cx, cy + 3);
        Ui.rule(g, tx + 8, cx + cw - 6, cy + 7);
        Capes.Cape current = Capes.selected();

        int viewY = cy + 20;
        int notesH = 24;
        int cardH = Math.min(118, ch - 20 - notesH - 4);
        int cols = Capes.Cape.values().length + 1;
        int cardW = Math.min(100, (cw - 6 - GAP * (cols - 1)) / cols);
        int x0 = cx + (cw - 6 - (cardW * cols + GAP * (cols - 1))) / 2;

        Capes.Cape[] all = Capes.Cape.values();
        for (int i = 0; i <= all.length; i++) {
            Capes.Cape c = i == 0 ? null : all[i - 1];
            renderCapeCard(g, c, c == current, x0 + i * (cardW + GAP), viewY, cardW, cardH, mx, my);
        }

        int ny = viewY + cardH + 6;
        g.text(this.font, Ui.ellipsize("Người dùng " + LunaConfig.get().brandName + " khác trong cùng server sẽ thấy cape của bạn.", cw - 8),
                cx + 2, ny, Ui.muted(), false);
        g.text(this.font, Ui.ellipsize("Bấm F5 để ngắm. Ẩn cape: Tuỳ chọn → Tuỳ chỉnh skin → Cape.", cw - 8),
                cx + 2, ny + 11, Ui.muted(), false);
    }

    private void renderCapeCard(G g, Capes.@Nullable Cape c, boolean selected, int x, int y, int w, int h, int mx, int my) {
        Runnable pick = () -> Capes.select(c);
        boolean hot = hits.add(x, y, w, h, mx, my, pick);
        Skin.draw(g, Skin.Part.MOD_CARD, selected ? "enabled" : hot ? "hover" : "default", x, y, w, h);

        // Ảnh mặt ngoài cape (cắt từ atlas theo cape_uv.json), tỉ lệ 10:16.
        int ph = h - 46;
        int pw = ph * 10 / 16;
        int ix = x + (w - pw) / 2, iy = y + 7;
        if (c != null) {
            g.blit(c.texturePath, ix, iy, Capes.OUTER_X, Capes.OUTER_Y, pw, ph,
                    Capes.OUTER_W, Capes.OUTER_H, Capes.ATLAS_W, Capes.ATLAS_H);
        } else {
            Skin.draw(g, Skin.Part.CARD, "default", ix, iy, pw, ph);
            Ui.icon(g, Ui.I_CLOSE, ix + pw / 2 - 6, iy + ph / 2 - 6, 12, Ui.muted());
        }

        String title = Ui.ellipsize(c == null ? "Không dùng" : c.title, w - 8);
        g.text(this.font, title, x + (w - this.font.width(title)) / 2, y + h - 36, Ui.text(), false);
        if (selected) {
            Ui.status(g, hits, x + 4, y + h - 21, w - 8, 15, Ui.Status.ON, "ĐANG DÙNG", mx, my, null);
        } else {
            Ui.button(g, hits, Skin.Part.SECONDARY, false, x + 4, y + h - 21, w - 8, 15, "CHỌN", mx, my, pick);
        }
        if (hot && c != null) {
            hoverTip = c.description;
        }
    }

    // ------------------------------------------------------- danh sách tuỳ chọn

    private enum Kind { TOGGLE, STEPPER, ACTION, INFO, TEXT }

    private record Row(Kind kind, String label, @Nullable BooleanSupplier on, @Nullable Supplier<String> value,
                       @Nullable Runnable a, @Nullable Runnable b) {}

    private static Row toggle(String label, BooleanSupplier on, Runnable flip) {
        return new Row(Kind.TOGGLE, label, on, null, flip, null);
    }

    private static Row stepper(String label, Supplier<String> value, Runnable minus, Runnable plus) {
        return new Row(Kind.STEPPER, label, null, value, minus, plus);
    }

    private static Row action(String label, String button, Runnable run) {
        return new Row(Kind.ACTION, label, null, () -> button, run, null);
    }

    private static Row info(String label, String value) {
        return new Row(Kind.INFO, label, null, () -> value, null, null);
    }

    private static Row text(String s) {
        return new Row(Kind.TEXT, s, null, null, null, null);
    }

    private static String key(KeyMapping k) {
        return k == null || k.isUnbound() ? "Chưa gán" : k.getTranslatedKeyMessage().getString();
    }

    private Row vanilla(String label, OptionInstance<Boolean> opt) {
        return toggle(label, opt::get, () -> {
            opt.set(!opt.get());
            this.minecraft.options.save();
        });
    }

    private List<Row> featureRows(Feature f) {
        ModSettings s = ModSettings.get();
        List<Row> rows = new ArrayList<>();
        rows.add(text(f.description));
        if (ModSettings.blockedByServer(f)) {
            rows.add(info("Trạng thái", "Server đã tắt"));
        } else {
            rows.add(toggle("Bật tính năng", () -> ModSettings.on(f), () -> s.toggle(f)));
        }
        switch (f) {
            case ZOOM -> {
                rows.add(stepper("Mức zoom", () -> String.format(Locale.ROOT, "%.1fx", s.zoomFactor),
                        () -> setZoom(s.zoomFactor / 1.25f), () -> setZoom(s.zoomFactor * 1.25f)));
                rows.add(toggle("Zoom mượt", () -> s.smoothZoom, () -> {
                    s.smoothZoom = !s.smoothZoom;
                    s.save();
                }));
                rows.add(info("Phím giữ để zoom", key(Features.zoomKey)));
                if (Features.ZOOMIFY) {
                    rows.add(info("Zoomify", "Đang có, dùng phím C của Zoomify"));
                }
            }
            case COORDS -> rows.add(toggle("Hiện biome", () -> s.coordsBiome, () -> {
                s.coordsBiome = !s.coordsBiome;
                s.save();
            }));
            case KEYSTROKES -> rows.add(toggle("Hiện nút chuột", () -> s.keystrokesMouse, () -> {
                s.keystrokesMouse = !s.keystrokesMouse;
                s.save();
            }));
            case SPRINT -> rows.add(vanilla("Chạy bật sẵn (Toggle Sprint)", this.minecraft.options.toggleSprint()));
            case TOGGLE_SNEAK -> rows.add(info("Phím ngồi", key(this.minecraft.options.keyShift)));
            case AUTO_TEXT -> {
                for (int i = 0; i < Modules.autoTextKeys.length; i++) {
                    int n = i;
                    rows.add(action("Tin " + (n + 1) + ": " + Ui.ellipsize(s.autoText[n], 110), "Sửa",
                            () -> Mc.setScreen(new TextEditScreen(this, "Tin nhắn nhanh " + (n + 1), s.autoText[n], 256, v -> {
                                s.autoText[n] = v;
                                s.save();
                            }))));
                    rows.add(info("Phím gửi tin " + (n + 1), key(Modules.autoTextKeys[n])));
                }
                rows.add(text("Tin bắt đầu bằng / được gửi như lệnh (vd. /spawn)."));
            }
            case NICK_HIDER -> rows.add(action("Tên hiện: " + Ui.ellipsize(s.nickName, 110), "Sửa",
                    () -> Mc.setScreen(new TextEditScreen(this, "Tên hiện thay tên bạn", s.nickName, 32, v -> {
                        s.nickName = v.isBlank() ? "Ẩn danh" : v;
                        s.save();
                    }))));
            case RADIO -> {
                if (!Media.connected()) {
                    rows.add(text("Mở game từ launcher LunaClient để dùng Radio."));
                }
                rows.add(action("Danh sách đài", "Mở", () -> Mc.setScreen(new RadioScreen(this))));
                rows.add(info("Đang phát", "playing".equals(Media.radioStatus) ? Ui.ellipsize(Media.radioName, 110) : "Không"));
                rows.add(stepper("Âm lượng", () -> Math.round(Media.radioVolume * 100) + "%",
                        () -> Media.setVolume(Media.radioVolume - 0.1), () -> Media.setVolume(Media.radioVolume + 0.1)));
                rows.add(action("Tắt đài", "Tắt", Media::stopRadio));
                rows.add(info("Phím mở Radio", key(Media.radioKey)));
            }
            case MEDIA_PLAYER -> {
                if (!Media.connected()) {
                    rows.add(text("Mở game từ launcher LunaClient để dùng Media player."));
                } else if (!Media.mediaAvailable) {
                    rows.add(text("Media player hiện chỉ có trên Windows."));
                }
                rows.add(info("Đang phát", Media.mediaActive ? Ui.ellipsize(Media.title, 110) : "Không có"));
                rows.add(action("Phát / tạm dừng", "Bấm", () -> Media.command("toggle")));
                rows.add(action("Bài trước", "Bấm", () -> Media.command("prev")));
                rows.add(action("Bài sau", "Bấm", () -> Media.command("next")));
                rows.add(info("Phím phát / tạm dừng", key(Media.playPauseKey)));
                rows.add(info("Phím bài sau", key(Media.nextKey)));
                rows.add(info("Phím bài trước", key(Media.prevKey)));
            }
            case REWIND -> {
                rows.add(info("Phím lưu 30 giây vừa qua", key(Rewind.saveKey)));
                rows.add(info("Đang giữ", Rewind.bufferedSeconds() + " giây"));
                rows.add(action("Thư mục Rewind", "Mở", () -> {
                    java.nio.file.Path dir = this.minecraft.gameDirectory.toPath().resolve("rewind");
                    dir.toFile().mkdirs();
                    Open.path(dir);
                }));
                rows.add(text("Rewind chụp 4 khung hình mỗi giây ở cỡ nhỏ, tốn vài MB RAM, không ghi tiếng."));
            }
            case GLINT_COLOR -> rows.add(stepper("Màu", Modules::glintName, () -> {
                s.glintColor = Math.floorMod(s.glintColor - 1, Modules.GLINTS.length);
                s.save();
            }, () -> {
                s.glintColor = Math.floorMod(s.glintColor + 1, Modules.GLINTS.length);
                s.save();
            }));
            case MOTION_BLUR -> {
                if (!Modules.MOTION_BLUR_SUPPORTED) {
                    rows.add(text("Bản Minecraft này chưa hỗ trợ Motion blur (cần 1.21.6 trở lên)."));
                }
                rows.add(stepper("Độ mạnh", () -> BLUR_NAMES[s.motionBlurStrength - 1],
                        () -> set(() -> s.motionBlurStrength = Mth.clamp(s.motionBlurStrength - 1, 1, 5)),
                        () -> set(() -> s.motionBlurStrength = Mth.clamp(s.motionBlurStrength + 1, 1, 5))));
                rows.add(text("FPS càng thấp vệt mờ càng dài: máy yếu nên để Nhẹ. Motion blur gần như không tốn FPS."));
            }
            case ENTITY_OPT -> {
                rows.add(stepper("Khoảng cách vẽ vật trang trí", () -> s.decorDistance + " khối",
                        () -> set(() -> s.decorDistance = Mth.clamp(s.decorDistance - 8, 16, 256)),
                        () -> set(() -> s.decorDistance = Mth.clamp(s.decorDistance + 8, 16, 256))));
                rows.add(text("Cây trồng / nội thất của plugin (Nexo, CustomCrops, ItemsAdder) ở sau lưng không còn bị vẽ."));
                rows.add(text("Vật trang trí = display, khung vật phẩm, giá giáp. Người chơi, mob và vật phẩm rơi không bị ảnh hưởng."));
                lodRows(rows, s);
            }
            case PARTICLE_OPT -> {
                rows.add(stepper("Số hạt tối đa", () -> s.particleLimit + " hạt",
                        () -> set(() -> s.particleLimit = Mth.clamp(s.particleLimit - 250, 200, 8000)),
                        () -> set(() -> s.particleLimit = Mth.clamp(s.particleLimit + 250, 200, 8000))));
                rows.add(stepper("Hạt biến mất ở", () -> s.particleDistance + " khối",
                        () -> set(() -> s.particleDistance = Mth.clamp(s.particleDistance - 8, 16, 128)),
                        () -> set(() -> s.particleDistance = Mth.clamp(s.particleDistance + 8, 16, 128))));
                rows.add(text("Trong 12 khối luôn đủ hạt; xa hơn thưa dần rồi biến mất. Hạt sau lưng chỉ giữ 30%."));
                lodRows(rows, s);
            }
            case FPS_DIAG -> {
                rows.add(text("Hạt: số hạt đang có (bỏ/s = số hạt đã lược mỗi giây). Trang trí: display Nexo/CustomCrops,"));
                rows.add(text("khung vật phẩm, giá giáp vẽ / ẩn mỗi khung hình. LOD < 100%: đang tự giảm chi tiết vì tụt FPS."));
            }
            case SKIN_3D -> {
                if (!net.asgmc.lunaclient.features.Skin3D.available()) {
                    rows.add(text("Chưa có mod 3D Skin Layers: mở game từ launcher LunaClient, launcher sẽ tự cài."));
                }
                rows.add(text("Dùng mod 3D Skin Layers của tr7zw (tải từ Modrinth). Chỉnh từng phần trong cài đặt của mod đó."));
            }
            case QUICKPLAY -> {
                rows.add(info("Phím mở", key(Modules.quickplayKey)));
                rows.add(action("Danh sách server", "Mở", () -> Mc.setScreen(new QuickplayScreen(this))));
            }
            case FREELOOK -> rows.add(info("Phím giữ để nhìn quanh", key(Features.freelookKey)));
            case FULLBRIGHT -> rows.add(info("Phím bật/tắt nhanh", key(Features.fullbrightKey)));
            case HURT_CAM -> rows.add(stepper("Độ rung giữ lại", () -> s.hurtCamPercent + "%",
                    () -> setPercent(v -> s.hurtCamPercent = v, s.hurtCamPercent - 10),
                    () -> setPercent(v -> s.hurtCamPercent = v, s.hurtCamPercent + 10)));
            case SMALL_TOTEM -> rows.add(stepper("Kích thước", () -> s.totemScale == 0 ? "Ẩn" : s.totemScale + "%",
                    () -> setPercent(v -> s.totemScale = v, s.totemScale - 10),
                    () -> setPercent(v -> s.totemScale = v, s.totemScale + 10)));
            case LOW_FIRE -> rows.add(stepper("Độ hạ", () -> Math.round(s.fireOffset * 100) + "%",
                    () -> setFire(s.fireOffset - 0.05f), () -> setFire(s.fireOffset + 0.05f)));
            case TOTEM_POPS -> rows.add(toggle("Báo trong chat", () -> s.totemChat, () -> {
                s.totemChat = !s.totemChat;
                s.save();
            }));
            case CROSSHAIR -> {
                rows.add(stepper("Kiểu", () -> Extras.CROSSHAIR_STYLES[Math.floorMod(s.crosshairStyle, Extras.CROSSHAIR_STYLES.length)],
                        () -> set(() -> s.crosshairStyle--), () -> set(() -> s.crosshairStyle++)));
                rows.add(colorRow("Màu", () -> s.crosshairColor, v -> s.crosshairColor = v));
                rows.add(number("Cỡ", () -> s.crosshairSize, v -> s.crosshairSize = v, 1, 15));
                rows.add(number("Khoảng hở giữa", () -> s.crosshairGap, v -> s.crosshairGap = v, 0, 10));
                rows.add(number("Độ dày", () -> s.crosshairThickness, v -> s.crosshairThickness = v, 1, 4));
                rows.add(toggle("Viền đen", () -> s.crosshairOutline, () -> set(() -> s.crosshairOutline = !s.crosshairOutline)));
            }
            case HIT_COLOR -> rows.add(colorRow("Màu", () -> s.hitColor, v -> s.hitColor = v));
            case BLOCK_OUTLINE -> {
                rows.add(colorRow("Màu", () -> s.outlineColor, v -> s.outlineColor = v));
                rows.add(number("Độ dày", () -> s.outlineWidth, v -> s.outlineWidth = v, 1, 6));
            }
            case HITBOX -> {
                rows.add(colorRow("Màu", () -> s.hitboxColor, v -> s.hitboxColor = v));
                rows.add(info("Bật / tắt hitbox", "F3 + B"));
            }
            case TIME_CHANGER -> rows.add(stepper("Giờ", () -> timeName(s.timeOfDay),
                    () -> set(() -> s.timeOfDay = stepTime(s.timeOfDay, -1)), () -> set(() -> s.timeOfDay = stepTime(s.timeOfDay, 1))));
            case PARTICLES -> {
                rows.add(number("Số lần nhân hạt", () -> s.particleMultiplier, v -> s.particleMultiplier = v, 1, 5));
                rows.add(toggle("Luôn có hạt sắc bén", () -> s.alwaysSharpness, () -> set(() -> s.alwaysSharpness = !s.alwaysSharpness)));
            }
            case CHAT_TIMESTAMP -> rows.add(toggle("Hiện cả giây", () -> s.chatSeconds, () -> set(() -> s.chatSeconds = !s.chatSeconds)));
            case SCOREBOARD -> {
                rows.add(toggle("Hiện số đỏ", () -> s.scoreboardNumbers, () -> set(() -> s.scoreboardNumbers = !s.scoreboardNumbers)));
                rows.add(stepper("Cỡ", () -> s.scoreboardScale + "%",
                        () -> set(() -> s.scoreboardScale = Mth.clamp(s.scoreboardScale - 10, 50, 150)),
                        () -> set(() -> s.scoreboardScale = Mth.clamp(s.scoreboardScale + 10, 50, 150))));
            }
            case WAYPOINTS -> {
                rows.add(info("Phím thêm waypoint tại chỗ đứng", key(Extras.waypointKey)));
                if (this.minecraft.level == null) {
                    rows.add(text("Vào thế giới / server để xem và xoá waypoint của nơi đó."));
                } else {
                    var list = Waypoints.current();
                    if (list.isEmpty()) {
                        rows.add(text("Chưa có waypoint nào ở đây."));
                    }
                    for (var w : List.copyOf(list)) {
                        rows.add(action(w.name + "  (" + w.x + " " + w.y + " " + w.z + ")", "XOÁ", () -> Waypoints.remove(w)));
                    }
                }
            }
            case SNAPLOOK -> rows.add(info("Phím giữ để nhìn ra sau", key(Extras.snaplookKey)));
            case STOPWATCH -> {
                rows.add(info("Phím bắt đầu / dừng", key(Extras.stopwatchKey)));
                rows.add(info("Phím đặt lại", key(Extras.stopwatchResetKey)));
            }
            case SCREENSHOT_COPY -> rows.add(text("Windows dùng sẵn được; Linux cần xclip hoặc wl-copy."));
            default -> {}
        }
        if (f.hud) {
            rows.add(action("Vị trí trên màn hình", "CHỈNH HUD", () -> Mc.setScreen(new HudEditorScreen(this))));
            rows.add(action("Đưa ô này về chỗ cũ", "ĐẶT LẠI", () -> {
                s.positions.remove(f.id);
                s.save();
            }));
        }
        return rows;
    }

    /** Đổi một tuỳ chọn rồi lưu. */
    private static void set(Runnable change) {
        change.run();
        ModSettings.get().save();
    }

    /** Hàng chung của Tối ưu thực thể + Giảm hạt hiệu ứng: tự giảm chi tiết khi FPS thấp hơn mục tiêu (features/Lod). */
    private static void lodRows(List<Row> rows, ModSettings s) {
        rows.add(toggle("Tự giảm chi tiết khi tụt FPS", () -> s.adaptiveLod, () -> set(() -> s.adaptiveLod = !s.adaptiveLod)));
        rows.add(stepper("FPS mục tiêu", () -> s.lodTargetFps + " FPS",
                () -> set(() -> s.lodTargetFps = Mth.clamp(s.lodTargetFps - 10, 30, 240)),
                () -> set(() -> s.lodTargetFps = Mth.clamp(s.lodTargetFps + 10, 30, 240))));
        rows.add(text("Thấp hơn mục tiêu: vật trang trí xa và hạt hiệu ứng biến mất sớm hơn; FPS hồi lại thì hiện dần trở lại."));
    }

    private Row number(String label, java.util.function.IntSupplier get, java.util.function.IntConsumer put, int min, int max) {
        return stepper(label, () -> String.valueOf(get.getAsInt()),
                () -> set(() -> put.accept(Mth.clamp(get.getAsInt() - 1, min, max))),
                () -> set(() -> put.accept(Mth.clamp(get.getAsInt() + 1, min, max))));
    }

    private Row colorRow(String label, java.util.function.IntSupplier get, java.util.function.IntConsumer put) {
        return stepper(label, () -> Extras.colorName(get.getAsInt()),
                () -> set(() -> put.accept(Math.floorMod(get.getAsInt() - 1, Extras.COLORS.length))),
                () -> set(() -> put.accept(Math.floorMod(get.getAsInt() + 1, Extras.COLORS.length))));
    }

    private static String timeName(int tick) {
        int best = 0;
        for (int i = 1; i < Extras.TIMES.length; i++) {
            if (Math.abs(Extras.TIMES[i] - tick) < Math.abs(Extras.TIMES[best] - tick)) {
                best = i;
            }
        }
        return Extras.TIME_NAMES[best];
    }

    private static int stepTime(int tick, int dir) {
        int at = 0;
        for (int i = 0; i < Extras.TIMES.length; i++) {
            if (Extras.TIMES[i] == tick) {
                at = i;
            }
        }
        return Extras.TIMES[Math.floorMod(at + dir, Extras.TIMES.length)];
    }

    private static void setPercent(java.util.function.IntConsumer set, int v) {
        set.accept(Mth.clamp(v, 0, 100));
        ModSettings.get().save();
    }

    private static void setFire(float v) {
        ModSettings s = ModSettings.get();
        s.fireOffset = Mth.clamp(Math.round(v * 20) / 20f, 0.1f, 0.5f);
        s.save();
    }

    private static void setZoom(float v) {
        ModSettings s = ModSettings.get();
        s.zoomFactor = Mth.clamp(v, 1.5f, 50f);
        s.save();
    }

    private List<Row> settingsRows() {
        ModSettings s = ModSettings.get();
        var o = this.minecraft.options;
        List<Row> rows = new ArrayList<>();
        rows.add(toggle("Ẩn toàn bộ HUD của mod", () -> s.hudHidden, () -> {
            s.hudHidden = !s.hudHidden;
            s.save();
        }));
        rows.add(vanilla("Chạy bật sẵn (Toggle Sprint)", o.toggleSprint()));
        rows.add(vanilla("Ngồi bật sẵn (Toggle Sneak)", o.toggleCrouch()));
        rows.add(toggle("Zoom mượt", () -> s.smoothZoom, () -> {
            s.smoothZoom = !s.smoothZoom;
            s.save();
        }));
        rows.add(stepper("Độ trong suốt menu mod & HUD", () -> (100 - s.menuOpacity) + "%",
                () -> set(() -> s.menuOpacity = Mth.clamp(s.menuOpacity + 10, 30, 100)),
                () -> set(() -> s.menuOpacity = Mth.clamp(s.menuOpacity - 10, 30, 100))));
        rows.add(action("Vị trí HUD", "CHỈNH HUD", () -> Mc.setScreen(new HudEditorScreen(this))));
        rows.add(action("Đưa mọi ô HUD về chỗ cũ", "ĐẶT LẠI HẾT", () -> {
            s.positions.clear();
            s.save();
        }));
        rows.add(info("Phím mở menu", key(Features.menuKey)));
        rows.add(info("Phiên bản mod", LunaConfig.get().brandName + " " + LunaClientMod.VERSION));
        rows.add(text("Đổi phím tắt ở Tuỳ chọn → Điều khiển → mục " + LunaConfig.get().brandName + "."));
        return rows;
    }

    private void renderRows(G g, int mx, int my, String title, @Nullable Runnable back, List<Row> rows) {
        int tx = cx;
        if (back != null) {
            Ui.iconButton(g, hits, cx, cy, 14, Ui.I_BACK, mx, my, back);
            tx += 20;
        }
        int te = Ui.sectionTitle(g, title, tx, cy + 3);
        Ui.rule(g, te + 8, cx + cw - 6, cy + 7);

        int viewY = cy + 20, viewH = ch - 20;
        int contentH = rows.size() * (ROW_H + 2) - 2;
        scroll = Mth.clamp(scroll, 0, Math.max(0, contentH - viewH));
        int w = cw - 6;

        g.scissor(cx, viewY, cx + cw, viewY + viewH);
        hits.clip(cx, viewY, cx + cw, viewY + viewH);
        int y = viewY - (int) scroll;
        for (Row r : rows) {
            renderRow(g, r, cx, y, w, mx, my);
            y += ROW_H + 2;
        }
        g.noScissor();
        hits.unclip();
        scrollbar(g, viewY, viewH, contentH);
    }

    private void renderRow(G g, Row r, int x, int y, int w, int mx, int my) {
        if (r.kind == Kind.TEXT) {
            g.text(this.font, Ui.ellipsize(r.label, w - 4), x + 2, y + 6, Ui.muted(), false);
            return;
        }
        Skin.draw(g, Skin.Part.NAV_ROW, "default", x, y, w, ROW_H);
        // Phần bên phải đo theo chữ thật (font Unicode rộng hơn font thường) rồi nhãn lấy phần còn lại.
        int right = switch (r.kind) {
            case TOGGLE -> Ui.toggleWidth(14) + 10 + Math.max(this.font.width("BẬT"), this.font.width("TẮT"));
            case STEPPER -> 88;
            case ACTION -> Ui.spacedWidth(r.value.get(), false) + 18;
            case INFO -> Math.min(this.font.width(r.value.get()), w / 2) + 10;
            default -> 0;
        };
        g.text(this.font, Ui.ellipsize(r.label, w - 7 - right - 6), x + 7, y + 6, Ui.text(), false);
        int ry = y + 3;
        switch (r.kind) {
            case TOGGLE -> {
                boolean on = r.on.getAsBoolean();
                String st = on ? "BẬT" : "TẮT";
                int tw = Ui.toggleWidth(14);
                Ui.toggle(g, hits, x + w - 6 - tw, ry, 14, on, mx, my, r.a);
                g.text(this.font, st, x + w - 10 - tw - this.font.width(st), y + 6, Ui.muted(), false);
            }
            case STEPPER -> {
                int bx = x + w - 84;
                Ui.button(g, hits, bx, ry, 14, 14, "-", mx, my, r.a);
                String v = Ui.ellipsize(r.value.get(), 50);
                g.text(this.font, v, bx + 14 + (52 - this.font.width(v)) / 2, ry + 3, Ui.text(), false);
                Ui.button(g, hits, bx + 66, ry, 14, 14, "+", mx, my, r.b);
            }
            case ACTION -> {
                String label = r.value.get();
                int bw = Ui.spacedWidth(label, false) + 14;
                Ui.button(g, hits, x + w - bw - 4, ry, bw, 14, label, mx, my, r.a);
            }
            case INFO -> {
                String v = Ui.ellipsize(r.value.get(), w / 2);
                g.text(this.font, v, x + w - 7 - this.font.width(v), y + 6, Ui.muted(), false);
            }
            default -> {}
        }
    }

    // --------------------------------------------------------------- nhập liệu

    @Override
    protected boolean onClick(double mouseX, double mouseY, int button, boolean doubleClick) {
        if (button == InputConstants.MOUSE_BUTTON_LEFT && hits.click(mouseX, mouseY)) {
            if (getFocused() == search && !search.isMouseOver(mouseX, mouseY)) {
                setFocused(null);
            }
            return true;
        }
        return clickChildren(mouseX, mouseY, button, doubleClick);
    }

    @Override
    public boolean mouseScrolled(double mx, double my, double sx, double sy) {
        scroll -= sy * 24;
        return true;
    }

    @Override
    protected boolean onKey(int key, int scancode, int modifiers) {
        boolean typing = getFocused() == search && search.isFocused();
        if (key == InputConstants.KEY_ESCAPE && editing != null) {
            show(Tab.MODS, null);
            return true;
        }
        if (!typing && Features.menuKey != null && Keys.matches(Features.menuKey, key, scancode)) {
            closeAll();
            return true;
        }
        return keyChildren(key, scancode, modifiers);
    }

    /** Nút ✕: về thẳng game (hoặc màn hình chính nếu chưa vào thế giới). */
    private void closeAll() {
        ModSettings.get().save();
        Mc.setScreen(this.minecraft.level != null ? null : this.parent);
    }

    @Override
    public void onClose() {
        ModSettings.get().save();
        Mc.setScreen(this.parent);
    }

    @Override
    public boolean isPauseScreen() {
        return false;
    }
}
