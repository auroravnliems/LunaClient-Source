package net.asgmc.lunaclient.mixin;

import net.asgmc.lunaclient.features.Feature;
import net.asgmc.lunaclient.features.ModSettings;
import net.minecraft.client.gui.components.BossHealthOverlay;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Ẩn thanh máu boss / sự kiện trên đầu màn hình (render → extractRenderState từ 26.1). */
@Mixin(BossHealthOverlay.class)
public abstract class BossHealthOverlayMixin {
    //? if >=26.1 {
    /*private static final String RENDER = "extractRenderState";
    *///?} else {
    private static final String RENDER = "render";
    //?}

    @Inject(method = RENDER, at = @At("HEAD"), cancellable = true)
    private void lunaclient$hideBossBar(CallbackInfo ci) {
        if (ModSettings.on(Feature.BOSS_BAR)) {
            ci.cancel();
        }
    }
}
