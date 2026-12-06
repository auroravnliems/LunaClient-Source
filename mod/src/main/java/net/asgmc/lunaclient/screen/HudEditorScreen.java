package net.asgmc.lunaclient.screen;

import net.asgmc.lunaclient.compat.Mc;
import net.asgmc.lunaclient.features.ModSettings;
import net.asgmc.lunaclient.hud.HudWidget;
import net.asgmc.lunaclient.hud.Widgets;
import net.minecraft.client.Minecraft;
import net.asgmc.lunaclient.compat.G;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;
import net.asgmc.lunaclient.compat.Nullable;

/** Kéo thả các ô HUD đang bật để đổi vị trí. Esc hoặc "Xong" để lưu. */
public class HudEditorScreen extends LunaScreen {
    private final @Nullable Screen parent;
    private @Nullable HudWidget dragging;
    private int offX;
    private int offY;

    public HudEditorScreen(@Nullable Screen parent) {
        super(Component.literal("Chỉnh vị trí HUD"));
        this.parent = parent;
    }

    @Override
    protected void initScreen() {
        int accent = Ui.accent();
        int cx = this.width / 2;
        int y = this.height / 2 + 14;
        addRenderableWidget(new LunaButton(cx - 102, y, 100, 20, Component.literal("Đặt lại vị trí"),
                LunaButton.Style.DARK, accent, () -> ModSettings.get().positions.clear()));
        addRenderableWidget(new LunaButton(cx + 2, y, 100, 20, Component.literal("Xong"),
                LunaButton.Style.ACCENT, accent, this::onClose));
    }

    private boolean inside(HudWidget w, double mx, double my) {
        int x = w.x(this.width, true), y = w.y(this.height, true);
        return mx >= x && my >= y && mx < x + w.width(true) && my < y + w.height(true);
    }

    @Override
    protected boolean onClick(double mouseX, double mouseY, int button, boolean doubleClick) {
        if (clickChildren(mouseX, mouseY, button, doubleClick)) {
            return true;
        }
        // Ô vẽ sau nằm trên → tìm từ cuối danh sách.
        for (int i = Widgets.ALL.size() - 1; i >= 0; i--) {
            HudWidget w = Widgets.ALL.get(i);
            if (ModSettings.on(w.feature) && inside(w, mouseX, mouseY)) {
                dragging = w;
                offX = (int) mouseX - w.x(this.width, true);
                offY = (int) mouseY - w.y(this.height, true);
                return true;
            }
        }
        return false;
    }

    @Override
    protected boolean onDrag(double mouseX, double mouseY, int button, double dx, double dy) {
        if (dragging != null) {
            int x = (int) mouseX - offX;
            int y = (int) mouseY - offY;
            // Hút về mép màn hình khi kéo gần (≤ 6 px).
            int w = dragging.width(true), h = dragging.height(true);
            if (x < 6) x = 0;
            if (y < 6) y = 0;
            if (x + w > this.width - 6) x = this.width - w;
            if (y + h > this.height - 6) y = this.height - h;
            dragging.moveTo(x, y, this.width, this.height, true);
            return true;
        }
        return dragChildren(mouseX, mouseY, button, dx, dy);
    }

    @Override
    protected boolean onRelease(double mouseX, double mouseY, int button) {
        if (dragging != null) {
            dragging = null;
            ModSettings.get().save();
            return true;
        }
        return releaseChildren(mouseX, mouseY, button);
    }

    @Override
    protected void drawBackground(G g, int mouseX, int mouseY, float delta) {
        // Trong suốt: chỉ phủ tối rất nhẹ (theo "Độ trong suốt menu mod & HUD"), không làm mờ — thấy rõ màn hình chơi.
        int a = Math.round(0x40 * ModSettings.get().menuOpacity / 100f);
        if (this.minecraft.level == null) {
            vanillaBackground(g, mouseX, mouseY, delta);
        }
        g.fill(0, 0, this.width, this.height, a << 24);
    }

    @Override
    protected void draw(G g, int mouseX, int mouseY, float delta) {
        drawChildren(g, mouseX, mouseY, delta);
        int accent = 0xFF000000 | Ui.accent();
        for (HudWidget w : Widgets.ALL) {
            if (!ModSettings.on(w.feature)) {
                continue;
            }
            int x = w.x(this.width, true), y = w.y(this.height, true);
            int ww = w.width(true), hh = w.height(true);
            w.render(g, x, y, true);
            int c = w == dragging || inside(w, mouseX, mouseY) ? accent : 0x80FFFFFF;
            g.fill(x - 1, y - 1, x + ww + 1, y, c);
            g.fill(x - 1, y + hh, x + ww + 1, y + hh + 1, c);
            g.fill(x - 1, y, x, y + hh, c);
            g.fill(x + ww, y, x + ww + 1, y + hh, c);
        }
        String hint = "Kéo các ô để đổi vị trí";
        int hw = this.font.width(hint) + 16;
        Skin.glass(ModSettings.get().menuOpacity / 100f);
        Ui.panel(g, Skin.Part.TOOLTIP, this.width / 2 - hw / 2, this.height / 2 - 10, hw, 16);
        Skin.glass(1f);
        g.text(this.font, hint, this.width / 2 - this.font.width(hint) / 2, this.height / 2 - 6, Ui.text(), false);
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
