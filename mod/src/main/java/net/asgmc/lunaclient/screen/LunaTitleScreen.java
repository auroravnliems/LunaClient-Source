package net.asgmc.lunaclient.screen;

import net.asgmc.lunaclient.compat.Open;
import com.mojang.blaze3d.platform.InputConstants;
import java.io.File;
import net.asgmc.lunaclient.DevShot;
import net.asgmc.lunaclient.LunaConfig;
import net.asgmc.lunaclient.Pins;
import net.asgmc.lunaclient.compat.G;
import net.minecraft.client.gui.screens.ConnectScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.multiplayer.JoinMultiplayerScreen;
import net.minecraft.client.gui.screens.multiplayer.SafetyScreen;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.multiplayer.resolver.ServerAddress;
import net.minecraft.network.chat.Component;

/**
 * Màn hình chính thay cho TitleScreen của Minecraft. Bố cục mọi chế độ vẽ theo bản xuất Luna UI Studio ở {@link DesignTitle}
 * (simple/cute: bản "Lunanw" 30–31/10/2026); lớp này giữ phần chức năng (vào server, chuyển màn hình).
 */
public class LunaTitleScreen extends LunaScreen {
    /**
     * Thay màn hình chính gốc bằng màn hình LunaClient (gọi từ mixin setScreen). setScreen(null) khi chưa vào thế giới cũng
     * phải thay: game tự tạo TitleScreen gốc BÊN TRONG hàm (sau điểm HEAD), vd. thoát màn "Tạo thế giới mới" mở thẳng từ
     * Chơi đơn khi chưa có thế giới nào.
     */
    public static Screen swap(Screen screen) {
        if (screen instanceof net.minecraft.client.gui.screens.TitleScreen) {
            return new LunaTitleScreen();
        }
        if (screen == null && net.minecraft.client.Minecraft.getInstance().level == null) {
            return new LunaTitleScreen();
        }
        return screen;
    }

    private final LunaConfig cfg = LunaConfig.get();
    private final Ui.Hits hits = new Ui.Hits();
    /** Bố cục theo bản xuất Luna UI Studio cho chế độ đang dùng (simple / synth80 / cute). */
    private DesignTitle design;

    public LunaTitleScreen() {
        super(Component.translatable("narrator.screen.title"));
    }

    Screen multiplayer() {
        return this.minecraft.options.skipMultiplayerWarning ? new JoinMultiplayerScreen(this) : new SafetyScreen(this);
    }

    /** Vào thẳng server ghim đầu danh sách (thẻ server của màn hình chính). */
    void joinPinned() {
        if (cfg.servers.isEmpty() || !this.minecraft.allowsMultiplayer()) {
            return;
        }
        LunaConfig.Server main = cfg.servers.get(0);
        ServerData data = Pins.saved(main.name, main.address);
        ConnectScreen.startConnecting(this, this.minecraft, ServerAddress.parseString(data.ip), data, false, null);
    }

    @Override
    protected void initScreen() {
        Theme.Mode mode = Theme.mode();
        if (design == null || design.mode() != mode) {
            design = new DesignTitle(this, mode, hits);
        }
    }

    void openScreenshots() {
        File dir = new File(this.minecraft.gameDirectory, "screenshots");
        dir.mkdirs();
        Open.path(dir.toPath());
    }

    @Override
    public void tick() {
        DevShot.onTitleTick(this);
    }

    @Override
    protected void drawBackground(G g, int mouseX, int mouseY, float delta) {
        // Tự vẽ nền trong render() (panorama + phủ theo theme), không dùng nền mặc định.
    }

    @Override
    protected void draw(G g, int mouseX, int mouseY, float delta) {
        hits.clear();
        design.draw(g, this.width, this.height, mouseX, mouseY, delta);
        drawChildren(g, mouseX, mouseY, delta);
    }

    @Override
    protected boolean onClick(double mouseX, double mouseY, int button, boolean doubleClick) {
        if (button == InputConstants.MOUSE_BUTTON_LEFT && hits.click(mouseX, mouseY)) {
            return true;
        }
        return clickChildren(mouseX, mouseY, button, doubleClick);
    }

    @Override
    public boolean isPauseScreen() {
        return false;
    }

    @Override
    public boolean shouldCloseOnEsc() {
        return false;
    }
}
