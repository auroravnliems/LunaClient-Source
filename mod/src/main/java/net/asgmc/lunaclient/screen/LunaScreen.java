package net.asgmc.lunaclient.screen;

import net.asgmc.lunaclient.compat.G;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;
//? if >=1.21.9 {
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.client.input.MouseButtonInfo;
//?}

/**
 * Màn hình riêng của mod: dùng font của mod ({@link Ui#font()}), vẽ qua {@link G} và nhận chuột/phím dạng số
 * (x, y, nút, mã phím) — tên hàm vẽ (render / extractRenderState) và kiểu sự kiện input khác nhau giữa các bản game
 * chỉ nằm ở đây.
 */
public abstract class LunaScreen extends Screen {
    protected LunaScreen(Component title) {
        //? if >=1.21.11 {
        super(Minecraft.getInstance(), Ui.font(), title);
        //?} else {
        /*super(title);
        *///?}
    }

    //? if <1.21.11 {
    /*@Override
    protected void init() {
        this.font = Ui.font();
        initScreen();
    }
    *///?} else {
    @Override
    protected void init() {
        initScreen();
    }
    //?}

    /** Dựng widget (thay cho init()). */
    protected void initScreen() {}

    /** Vẽ nội dung; gọi {@link #drawChildren} để vẽ các widget đã thêm. */
    protected abstract void draw(G g, int mx, int my, float delta);

    /** Nền phía sau (mặc định: nền của game — mờ thế giới hoặc panorama). */
    protected void drawBackground(G g, int mx, int my, float delta) {
        vanillaBackground(g, mx, my, delta);
    }

    //? if >=26.1 {
    /*@Override
    public void extractRenderState(GuiGraphics g, int mx, int my, float delta) {
        draw(new G(g), mx, my, delta);
    }

    @Override
    public void extractBackground(GuiGraphics g, int mx, int my, float delta) {
        drawBackground(new G(g), mx, my, delta);
    }

    protected final void drawChildren(G g, int mx, int my, float delta) {
        super.extractRenderState(g.raw, mx, my, delta);
    }

    protected final void vanillaBackground(G g, int mx, int my, float delta) {
        super.extractBackground(g.raw, mx, my, delta);
    }

    protected final void panorama(G g, float delta) {
        extractPanorama(g.raw, delta);
    }
    *///?} else {
    @Override
    public void render(GuiGraphics g, int mx, int my, float delta) {
        draw(new G(g), mx, my, delta);
    }

    @Override
    public void renderBackground(GuiGraphics g, int mx, int my, float delta) {
        drawBackground(new G(g), mx, my, delta);
    }

    protected final void drawChildren(G g, int mx, int my, float delta) {
        super.render(g.raw, mx, my, delta);
    }

    protected final void vanillaBackground(G g, int mx, int my, float delta) {
        super.renderBackground(g.raw, mx, my, delta);
    }

    protected final void panorama(G g, float delta) {
        renderPanorama(g.raw, delta);
    }
    //?}

    // ------------------------------------------------------------------ Input

    /** Bấm chuột; mặc định chuyển cho widget con. */
    protected boolean onClick(double mx, double my, int button, boolean doubleClick) {
        return clickChildren(mx, my, button, doubleClick);
    }

    protected boolean onRelease(double mx, double my, int button) {
        return releaseChildren(mx, my, button);
    }

    protected boolean onDrag(double mx, double my, int button, double dx, double dy) {
        return dragChildren(mx, my, button, dx, dy);
    }

    /** Nhấn phím; mặc định chuyển cho widget con + Esc đóng màn hình. */
    protected boolean onKey(int key, int scancode, int modifiers) {
        return keyChildren(key, scancode, modifiers);
    }

    //? if >=1.21.9 {
    @Override
    public boolean mouseClicked(MouseButtonEvent e, boolean doubleClick) {
        return onClick(e.x(), e.y(), e.button(), doubleClick);
    }

    @Override
    public boolean mouseReleased(MouseButtonEvent e) {
        return onRelease(e.x(), e.y(), e.button());
    }

    @Override
    public boolean mouseDragged(MouseButtonEvent e, double dx, double dy) {
        return onDrag(e.x(), e.y(), e.button(), dx, dy);
    }

    @Override
    public boolean keyPressed(KeyEvent e) {
        //? if >=26.3 {
        /*return onKey(e.key(), e.keycode(), e.modifiers());
        *///?} else {
        return onKey(e.key(), e.scancode(), e.modifiers());
        //?}
    }

    protected final boolean clickChildren(double mx, double my, int button, boolean doubleClick) {
        return super.mouseClicked(new MouseButtonEvent(mx, my, new MouseButtonInfo(button, 0)), doubleClick);
    }

    protected final boolean releaseChildren(double mx, double my, int button) {
        return super.mouseReleased(new MouseButtonEvent(mx, my, new MouseButtonInfo(button, 0)));
    }

    protected final boolean dragChildren(double mx, double my, int button, double dx, double dy) {
        return super.mouseDragged(new MouseButtonEvent(mx, my, new MouseButtonInfo(button, 0)), dx, dy);
    }

    protected final boolean keyChildren(int key, int scancode, int modifiers) {
        return super.keyPressed(new KeyEvent(key, scancode, modifiers));
    }
    //?} else {
    /*@Override
    public boolean mouseClicked(double mx, double my, int button) {
        return onClick(mx, my, button, false);
    }

    @Override
    public boolean mouseReleased(double mx, double my, int button) {
        return onRelease(mx, my, button);
    }

    @Override
    public boolean mouseDragged(double mx, double my, int button, double dx, double dy) {
        return onDrag(mx, my, button, dx, dy);
    }

    @Override
    public boolean keyPressed(int key, int scancode, int modifiers) {
        return onKey(key, scancode, modifiers);
    }

    protected final boolean clickChildren(double mx, double my, int button, boolean doubleClick) {
        return super.mouseClicked(mx, my, button);
    }

    protected final boolean releaseChildren(double mx, double my, int button) {
        return super.mouseReleased(mx, my, button);
    }

    protected final boolean dragChildren(double mx, double my, int button, double dx, double dy) {
        return super.mouseDragged(mx, my, button, dx, dy);
    }

    protected final boolean keyChildren(int key, int scancode, int modifiers) {
        return super.keyPressed(key, scancode, modifiers);
    }
    *///?}
}
