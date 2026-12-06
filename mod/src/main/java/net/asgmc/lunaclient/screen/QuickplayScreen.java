package net.asgmc.lunaclient.screen;

import com.mojang.blaze3d.platform.InputConstants;
import java.util.ArrayList;
import java.util.List;
import net.asgmc.lunaclient.LunaConfig;
import net.asgmc.lunaclient.Pins;
import net.asgmc.lunaclient.compat.G;
import net.asgmc.lunaclient.compat.Keys;
import net.asgmc.lunaclient.compat.Nullable;
import net.asgmc.lunaclient.features.Modules;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.ConnectScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.gui.screens.multiplayer.JoinMultiplayerScreen;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.multiplayer.ServerList;
import net.minecraft.client.multiplayer.resolver.ServerAddress;
import net.minecraft.network.chat.Component;

/**
 * Vào nhanh (module QUICKPLAY): danh sách server ghim của client + server trong Multiplayer, bấm là vào thẳng —
 * đang ở server khác thì thoát ra trước, như nút Thoát của menu tạm dừng.
 */
public class QuickplayScreen extends LunaScreen {
    private static final int PANEL_W = 240;
    private static final int PAD = 10;
    private static final int ROW_H = 22;
    private static final int MAX_ROWS = 8;

    private final @Nullable Screen parent;
    private final Ui.Hits hits = new Ui.Hits();
    private final List<String[]> servers = new ArrayList<>();

    public QuickplayScreen(@Nullable Screen parent) {
        super(Component.literal("Vào nhanh"));
        this.parent = parent;
        List<String> seen = new ArrayList<>();
        for (LunaConfig.Server s : LunaConfig.get().servers) {
            add(seen, s.name, s.address);
        }
        ServerList list = new ServerList(Minecraft.getInstance());
        list.load();
        for (int i = 0; i < list.size(); i++) {
            add(seen, list.get(i).name, list.get(i).ip);
        }
    }

    private void add(List<String> seen, String name, String address) {
        String a = address == null ? "" : address.trim();
        if (a.isEmpty() || seen.contains(a.toLowerCase()) || servers.size() >= MAX_ROWS) {
            return;
        }
        seen.add(a.toLowerCase());
        servers.add(new String[] {name == null || name.isBlank() ? a : name, a});
    }

    @Override
    protected void draw(G g, int mx, int my, float delta) {
        hits.clear();
        int listH = Math.max(1, servers.size()) * (ROW_H + 3);
        int panelH = PAD + 12 + listH + 14 + PAD;
        int px = this.width / 2 - PANEL_W / 2;
        int py = Math.max(4, this.height / 2 - panelH / 2);
        Ui.panel(g, Skin.Part.WINDOW, px, py, PANEL_W, panelH);
        Ui.spaced(g, "VÀO NHANH", px + PAD, py + PAD, Ui.text(), true);

        int y = py + PAD + 14;
        int w = PANEL_W - PAD * 2;
        if (servers.isEmpty()) {
            g.text(this.font, "Chưa có server nào trong Multiplayer.", px + PAD, y + 7, Ui.muted(), false);
        }
        for (String[] s : servers) {
            boolean hot = hits.add(px + PAD, y, w, ROW_H, mx, my, () -> join(s[0], s[1]));
            Skin.draw(g, Skin.Part.NAV_ROW, hot ? "hover" : "default", px + PAD, y, w, ROW_H);
            Ui.icon(g, Ui.I_SERVER, px + PAD + 5, y + 6, 10, Ui.text());
            String addr = Ui.ellipsize(s[1], w / 2 - 10);
            int aw = this.font.width(addr);
            g.text(this.font, Ui.ellipsize(s[0], w - aw - 34), px + PAD + 20, y + 7, Ui.text(), false);
            g.text(this.font, addr, px + PAD + w - 6 - aw, y + 7, Ui.muted(), false);
            y += ROW_H + 3;
        }
        g.text(this.font, "Esc để đóng", px + PAD, py + panelH - PAD - 8, Ui.pal().disabled(), false);
        drawChildren(g, mx, my, delta);
    }

    private void join(String name, String address) {
        Minecraft mc = Minecraft.getInstance();
        Screen back = new JoinMultiplayerScreen(new TitleScreen());
        if (mc.level != null) {
            if (mc.getConnection() != null) {
                mc.getConnection().getConnection().disconnect(Component.translatable("multiplayer.status.quitting"));
            }
            mc.disconnect(back, false);
        }
        ServerData data = Pins.saved(name, address);
        ConnectScreen.startConnecting(back, mc, ServerAddress.parseString(address), data, false, null);
    }

    @Override
    protected boolean onClick(double mx, double my, int button, boolean doubleClick) {
        if (button == InputConstants.MOUSE_BUTTON_LEFT && hits.click(mx, my)) {
            return true;
        }
        return clickChildren(mx, my, button, doubleClick);
    }

    @Override
    protected boolean onKey(int key, int scancode, int modifiers) {
        if (Modules.quickplayKey != null && Keys.matches(Modules.quickplayKey, key, scancode)) {
            this.onClose();
            return true;
        }
        return keyChildren(key, scancode, modifiers);
    }

    @Override
    public void onClose() {
        net.asgmc.lunaclient.compat.Mc.setScreen(parent);
    }

    @Override
    public boolean isPauseScreen() {
        return false;
    }
}
