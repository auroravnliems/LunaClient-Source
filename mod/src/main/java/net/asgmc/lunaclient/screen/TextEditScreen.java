package net.asgmc.lunaclient.screen;

import com.mojang.blaze3d.platform.InputConstants;
import java.util.function.Consumer;
import net.asgmc.lunaclient.compat.G;
import net.asgmc.lunaclient.compat.Mc;
import net.asgmc.lunaclient.compat.Nullable;
import net.minecraft.client.gui.components.EditBox;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;

/** Hộp nhập một dòng chữ (tin nhắn nhanh, tên khi ẩn tên): Enter lưu, Esc huỷ. */
public class TextEditScreen extends LunaScreen {
    private static final int PANEL_W = 240;

    private final @Nullable Screen parent;
    private final String label;
    private final String initial;
    private final int maxLength;
    private final Consumer<String> done;
    private EditBox box;

    public TextEditScreen(@Nullable Screen parent, String label, String initial, int maxLength, Consumer<String> done) {
        super(Component.literal(label));
        this.parent = parent;
        this.label = label;
        this.initial = initial == null ? "" : initial;
        this.maxLength = maxLength;
        this.done = done;
    }

    @Override
    protected void initScreen() {
        int px = this.width / 2 - PANEL_W / 2;
        String value = box == null ? initial : box.getValue(); // đổi cỡ cửa sổ thì giữ chữ đang gõ
        box = new EditBox(this.font, px + 12, this.height / 2 - 6, PANEL_W - 24, 16, Component.literal(label));
        box.setMaxLength(maxLength);
        box.setValue(value);
        addRenderableWidget(box);
        setFocused(box);
    }

    @Override
    protected void draw(G g, int mx, int my, float delta) {
        int px = this.width / 2 - PANEL_W / 2;
        int py = this.height / 2 - 30;
        Ui.panel(g, Skin.Part.WINDOW, px, py, PANEL_W, 62);
        Ui.spaced(g, label.toUpperCase(), px + 12, py + 10, Ui.text(), true);
        g.text(this.font, "Enter để lưu · Esc để huỷ", px + 12, py + 46, Ui.pal().disabled(), false);
        drawChildren(g, mx, my, delta);
    }

    @Override
    protected boolean onKey(int key, int scancode, int modifiers) {
        if (key == InputConstants.KEY_RETURN || key == InputConstants.KEY_NUMPADENTER) {
            done.accept(box.getValue().strip());
            onClose();
            return true;
        }
        return keyChildren(key, scancode, modifiers);
    }

    @Override
    public void onClose() {
        Mc.setScreen(parent);
    }
}
