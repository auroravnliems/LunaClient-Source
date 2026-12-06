package net.asgmc.lunaclient.screen;

import com.mojang.blaze3d.platform.InputConstants;
import net.asgmc.lunaclient.compat.Mc;
import net.asgmc.lunaclient.compat.ModMenuCompat;
import net.asgmc.lunaclient.compat.Keys;
import net.asgmc.lunaclient.LunaConfig;
import net.asgmc.lunaclient.features.Feature;
import net.asgmc.lunaclient.features.Features;
import net.asgmc.lunaclient.features.Modules;
import net.asgmc.lunaclient.features.ModSettings;
import net.minecraft.client.Minecraft;
import net.minecraft.client.KeyMapping;
import net.asgmc.lunaclient.compat.G;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;

/**
 * Màn hình Right Shift khi đang chơi (bố cục previews/quick_menu_themes.png của bộ asset): thế giới làm mờ phía sau,
 * panel giữa có logo + tên client, nút MOD lớn kẹp giữa hai nút vuông (chỉnh HUD / cape), hàng dưới CÀI ĐẶT và VỀ GAME.
 * Góc trái dưới có nút trợ giúp và ẩn/hiện HUD.
 */
public class LunaOverlayScreen extends LunaScreen {
    private static final int LOGO = 38;
    private static final int PANEL_W = 214;
    private static final int PAD = 12;
    private static final int JB_H = 32;
    private static final int ROW_H = 17;
    private static final int SMALL = 18;

    private final Ui.Hits hits = new Ui.Hits();
    private boolean help;

    public LunaOverlayScreen() {
        super(Component.literal("Menu " + LunaConfig.get().brandName));
    }

    @Override
    protected void draw(G g, int mx, int my, float delta) {
        hits.clear();
        Theme.Tokens t = Theme.t();
        String brand = LunaConfig.get().brandName;
        int panelH = PAD + LOGO + 8 + JB_H + 6 + ROW_H + 4 + ROW_H + PAD;
        int px = this.width / 2 - PANEL_W / 2;
        int py = Math.max(4, this.height / 2 - panelH / 2);
        int inner = PANEL_W - PAD * 2;
        int x0 = px + PAD;

        Ui.panel(g, Skin.Part.WINDOW, px, py, PANEL_W, panelH);
        // Đầu: logo + tên client + nhãn phụ (như khối thương hiệu ở cột menu của launcher).
        int top = py + PAD;
        Ui.drawLogo(g, x0, top, LOGO);
        Ui.eyebrow(g, "Menu nhanh", x0 + LOGO + 8, top + 2, t.accent2Ink());
        Ui.brand(g, brand, x0 + LOGO + 8, top + 14, t.text(), true);
        String hint = "Bấm " + key(Features.menuKey) + " lần nữa để đóng";
        g.text(this.font, Ui.ellipsize(hint, inner - LOGO - 8), x0 + LOGO + 8, top + 29, t.text3(), false);

        int by = top + LOGO + 8;
        Ui.joinButton(g, hits, x0, by, inner, JB_H, "Mods · " + Feature.values().length + " tính năng", "Menu mod", mx, my,
                () -> Mc.setScreen(new ModMenuScreen(this, ModMenuScreen.Tab.MODS)));

        int ry = by + JB_H + 6;
        int third = (inner - 8) / 3;
        Ui.button(g, hits, Skin.Part.SECONDARY, Ui.I_LAYOUT, x0, ry, third, ROW_H, "HUD", mx, my,
                () -> Mc.setScreen(new HudEditorScreen(this)));
        Ui.button(g, hits, Skin.Part.SECONDARY, Ui.I_SHIRT, x0 + third + 4, ry, third, ROW_H, "CAPE", mx, my,
                () -> Mc.setScreen(new ModMenuScreen(this, ModMenuScreen.Tab.CAPE)));
        Ui.button(g, hits, Skin.Part.SECONDARY, Ui.I_GEAR, x0 + (third + 4) * 2, ry, inner - (third + 4) * 2, ROW_H, "CÀI ĐẶT",
                mx, my, () -> Mc.setScreen(new ModMenuScreen(this, ModMenuScreen.Tab.SETTINGS)));
        Ui.button(g, hits, Skin.Part.GHOST, Ui.I_BACK, x0, ry + ROW_H + 4, inner, ROW_H, "VỀ GAME", mx, my, this::onClose);
        boolean hudHot = false, capeHot = false;

        // Góc trái dưới: trợ giúp phím tắt + ẩn/hiện toàn bộ HUD.
        int y = this.height - SMALL - 6;
        boolean helpHot = Ui.iconButton(g, hits, 6, y, SMALL, Ui.I_HELP, mx, my, () -> help = !help);
        ModSettings s = ModSettings.get();
        boolean eyeHot = Ui.iconButton(g, hits, 6 + SMALL + 4, y, SMALL, s.hudHidden ? Ui.I_EYE_OFF : Ui.I_EYE, mx, my, () -> {
            s.hudHidden = !s.hudHidden;
            s.save();
        });

        boolean quickHot = ModSettings.on(Feature.QUICKPLAY) && Ui.iconButton(g, hits, 6 + (SMALL + 4) * 2, y, SMALL, Ui.I_SERVER,
                mx, my, () -> Mc.setScreen(new QuickplayScreen(this)));

        int mmX = 6 + (SMALL + 4) * (ModSettings.on(Feature.QUICKPLAY) ? 3 : 2);
        boolean modListHot = ModMenuCompat.available() && Ui.iconButton(g, hits, mmX, y, SMALL, Ui.I_LIST, mx, my,
                () -> ModMenuCompat.open(this));

        drawChildren(g, mx, my, delta);

        if (help) {
            drawHelp(g, 6, y - 6);
        } else if (helpHot) {
            Ui.tooltip(g, "Phím tắt", mx, my, this.width);
        }
        if (eyeHot) {
            Ui.tooltip(g, s.hudHidden ? "HUD đang ẩn — bấm để hiện" : "Ẩn toàn bộ HUD", mx, my, this.width);
        }
        if (quickHot) {
            Ui.tooltip(g, "Vào nhanh server", mx, my, this.width);
        }
        if (hudHot) {
            Ui.tooltip(g, "Chỉnh vị trí HUD", mx, my, this.width);
        }
        if (capeHot) {
            Ui.tooltip(g, "Cape", mx, my, this.width);
        }
        if (modListHot) {
            Ui.tooltip(g, "Mod Menu — danh sách mod đã cài", mx, my, this.width);
        }
    }

    private static String key(KeyMapping k) {
        return k == null || k.isUnbound() ? "chưa gán" : k.getTranslatedKeyMessage().getString();
    }

    /** Bảng phím tắt mở lên từ nút "?" (đáy bảng nằm tại {@code bottom}). */
    private void drawHelp(G g, int x, int bottom) {
        String[][] rows = {
            {"Mở menu này", key(Features.menuKey)},
            {"Zoom (cuộn để chỉnh)", key(Features.zoomKey)},
            {"Freelook", key(Features.freelookKey)},
            {"Fullbright", key(Features.fullbrightKey)},
            {"Vào nhanh server", key(Modules.quickplayKey)},
        };
        int labelW = 0, keyW = 0;
        for (String[] r : rows) {
            labelW = Math.max(labelW, this.font.width(r[0]));
            keyW = Math.max(keyW, this.font.width(r[1]) + 8);
        }
        int w = labelW + keyW + 26;
        int h = 22 + rows.length * 13 + 14;
        int y = bottom - h;
        Ui.panel(g, Skin.Part.POPOVER, x, y, w, h);
        Ui.spaced(g, "PHÍM TẮT", x + 8, y + 8, Ui.text(), true);
        for (int i = 0; i < rows.length; i++) {
            int ry = y + 21 + i * 13;
            g.text(this.font, rows[i][0], x + 8, ry + 2, Ui.muted(), false);
            int kw = this.font.width(rows[i][1]) + 8;
            int kx = x + w - 8 - kw;
            Skin.draw(g, Skin.Part.KEYCAP, "default", kx, ry, kw, 12);
            g.text(this.font, rows[i][1], kx + 4, ry + 2, Ui.text(), false);
        }
        g.text(this.font, "Đổi phím: Tuỳ chọn → Điều khiển", x + 8, y + h - 12, Ui.pal().disabled(), false);
    }

    @Override
    protected boolean onClick(double mouseX, double mouseY, int button, boolean doubleClick) {
        if (button == InputConstants.MOUSE_BUTTON_LEFT && hits.click(mouseX, mouseY)) {
            return true;
        }
        if (help) {
            help = false;
            return true;
        }
        return clickChildren(mouseX, mouseY, button, doubleClick);
    }

    @Override
    protected boolean onKey(int key, int scancode, int modifiers) {
        // Bấm Right Shift lần nữa để đóng, giống Lunar.
        if (Features.menuKey != null && Keys.matches(Features.menuKey, key, scancode)) {
            this.onClose();
            return true;
        }
        return keyChildren(key, scancode, modifiers);
    }

    @Override
    public boolean isPauseScreen() {
        return false;
    }
}
