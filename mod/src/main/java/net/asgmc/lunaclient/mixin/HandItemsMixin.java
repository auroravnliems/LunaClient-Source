package net.asgmc.lunaclient.mixin;

import net.asgmc.lunaclient.features.Feature;
import net.asgmc.lunaclient.features.ModSettings;
import net.minecraft.client.Minecraft;
import net.minecraft.client.player.LocalPlayer;
//? if >=26.3 {
/*import net.minecraft.client.player.FirstPersonHandsAndItems;
*///?} else {
import net.minecraft.client.renderer.ItemInHandRenderer;
//?}
import net.minecraft.world.item.ItemStack;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * Hình ảnh 1.7: tay cầm đồ không hạ xuống khi đổi đồ / sau mỗi đòn (hồi đòn) — đổi đồ là hiện ngay, như 1.7–1.8.
 * 26.3 chuyển trạng thái tay sang FirstPersonHandsAndItems.
 */
//? if >=26.3 {
/*@Mixin(FirstPersonHandsAndItems.class)
*///?} else {
@Mixin(ItemInHandRenderer.class)
//?}
public abstract class HandItemsMixin {
    @Shadow private ItemStack mainHandItem;
    @Shadow private ItemStack offHandItem;
    @Shadow private float mainHandHeight;
    @Shadow private float oMainHandHeight;
    @Shadow private float offHandHeight;
    @Shadow private float oOffHandHeight;

    @Inject(method = "tick", at = @At("TAIL"))
    private void lunaclient$oldVisuals(CallbackInfo ci) {
        LocalPlayer p = Minecraft.getInstance().player;
        if (p == null || !ModSettings.on(Feature.ONE_SEVEN)) {
            return;
        }
        mainHandItem = p.getMainHandItem();
        offHandItem = p.getOffhandItem();
        mainHandHeight = oMainHandHeight = 1f;
        offHandHeight = oOffHandHeight = 1f;
    }
}
