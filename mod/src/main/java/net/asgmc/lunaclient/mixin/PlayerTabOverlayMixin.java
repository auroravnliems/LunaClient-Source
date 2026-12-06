package net.asgmc.lunaclient.mixin;

import net.asgmc.lunaclient.compat.Profiles;
import net.asgmc.lunaclient.Badges;
import net.asgmc.lunaclient.compat.G;
import net.asgmc.lunaclient.features.Feature;
import net.asgmc.lunaclient.features.ModSettings;
import net.asgmc.lunaclient.features.Modules;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.components.PlayerTabOverlay;
import net.minecraft.client.multiplayer.PlayerInfo;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** Huy hiệu trong danh sách người chơi (phím Tab) + ping dạng số. */
@Mixin(PlayerTabOverlay.class)
public abstract class PlayerTabOverlayMixin {
    @Inject(method = "getNameForDisplay", at = @At("RETURN"), cancellable = true)
    private void lunaclient$badge(PlayerInfo info, CallbackInfoReturnable<Component> cir) {
        cir.setReturnValue(Badges.decorate(Profiles.id(info.getProfile()), Modules.hideNick(cir.getReturnValue())));
    }

    /** Ô ping rộng {@code width}, góc trái {@code x}; số căn phải đúng chỗ cột sóng gốc. */
    @Inject(method = "renderPingIcon", at = @At("HEAD"), cancellable = true)
    private void lunaclient$numericPing(GuiGraphics g, int width, int x, int y, PlayerInfo info, CallbackInfo ci) {
        if (!ModSettings.on(Feature.TAB_PING)) {
            return;
        }
        int ms = info.getLatency();
        String s = ms < 0 ? "?" : String.valueOf(Math.min(ms, 9999));
        int color = ms < 0 ? 0xFFAAAAAA : ms < 80 ? 0xFF55FF55 : ms < 160 ? 0xFFFFFF55 : ms < 300 ? 0xFFFFAA00 : 0xFFFF5555;
        var font = Minecraft.getInstance().font;
        new G(g).text(font, s, x + width - 1 - font.width(s), y, color, true);
        ci.cancel();
    }
}
