package net.asgmc.lunaclient.hud;

import java.util.List;
import net.asgmc.lunaclient.compat.Mc;
import net.asgmc.lunaclient.LunaClientMod;
import net.asgmc.lunaclient.features.Feature;
import net.asgmc.lunaclient.features.ModSettings;
import net.asgmc.lunaclient.features.Waypoints;
import net.asgmc.lunaclient.screen.HudEditorScreen;
//? if >=1.21.6 {
import net.fabricmc.fabric.api.client.rendering.v1.hud.HudElementRegistry;
//?} else {
/*import net.fabricmc.fabric.api.client.rendering.v1.HudRenderCallback;
*///?}
import net.minecraft.client.Minecraft;
import net.asgmc.lunaclient.compat.G;
import net.minecraft.resources.Identifier;

/** Vẽ các ô HUD đang bật lên màn hình chơi (dưới lớp chat của game). */
public final class LunaHud {
    private LunaHud() {}

    public static void init() {
        Widgets.init();
        //? if >=1.21.6 {
        HudElementRegistry.addLast(Identifier.fromNamespaceAndPath(LunaClientMod.ID, "hud"), (g, delta) -> render(new G(g)));
        //?} else {
        /*HudRenderCallback.EVENT.register((g, delta) -> render(new G(g)));
        *///?}
    }

    /** Viền đỏ máu thấp: dưới nửa máu thì viền màn hình đỏ đậm dần (đậm nhất khi gần hết máu). */
    private static void damageTint(G g, Minecraft mc) {
        if (!ModSettings.on(Feature.DAMAGE_TINT) || mc.player.isCreative() || mc.player.isSpectator()) {
            return;
        }
        float frac = mc.player.getHealth() / Math.max(1f, mc.player.getMaxHealth());
        if (frac >= 0.5f) {
            return;
        }
        int alpha = Math.round((0.5f - frac) / 0.5f * 0xB0);
        int w = g.width(), h = g.height(), d = Math.max(16, Math.max(w, h) / 8);
        int red = alpha << 24 | 0xC00000, clear = 0x00C00000;
        g.gradient(0, 0, w, d, red, clear);
        g.gradient(0, h - d, w, h, clear, red);
        for (int i = 0; i < d; i += 2) {
            int c = Math.round(alpha * (1 - i / (float) d)) << 24 | 0xC00000;
            g.fill(i, 0, i + 2, h, c);
            g.fill(w - i - 2, 0, w - i, h, c);
        }
    }

    private static void render(G g) {
        Minecraft mc = Minecraft.getInstance();
        if (Mc.hudHidden() || ModSettings.get().hudHidden || Mc.debugOverlayOpen() || Mc.screen() instanceof HudEditorScreen || mc.player == null) {
            return;
        }
        damageTint(g, mc);
        Waypoints.render(g);
        int w = g.width();
        int h = g.height();
        List<HudWidget> all = Widgets.ALL;
        for (int i = 0, n = all.size(); i < n; i++) {
            HudWidget wd = all.get(i);
            // Cờ bật/tắt kiểm trước (rẻ nhất): ô tắt không tốn thêm gì.
            if (ModSettings.on(wd.feature) && wd.visible()) {
                wd.render(g, wd.x(w, false), wd.y(h, false), false);
            }
        }
    }
}
