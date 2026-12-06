package net.asgmc.lunaclient.mixin;

//? if >=1.21.6 {
import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
//?}
import com.mojang.blaze3d.vertex.PoseStack;
import net.asgmc.lunaclient.features.Feature;
import net.asgmc.lunaclient.features.ModSettings;
//? if <1.21.4
/*import net.minecraft.client.Minecraft;*/
//? if <26.2
import net.minecraft.client.renderer.MultiBufferSource;
import net.minecraft.client.renderer.ScreenEffectRenderer;
//? if >=1.21.9 {
import net.minecraft.client.renderer.SubmitNodeCollector;
import net.minecraft.client.renderer.texture.TextureAtlasSprite;
//?}
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Lửa thấp + Totem nhỏ (Totem ở ≤1.21.5 nằm trong GameRenderer, xem GameRendererMixin). */
@Mixin(ScreenEffectRenderer.class)
public abstract class ScreenEffectRendererMixin {
    //? if >=26.2 {
    /*@Inject(method = "submitFire", at = @At("HEAD"))
    private static void lunaclient$lowFire(PoseStack pose, SubmitNodeCollector collector, TextureAtlasSprite sprite, CallbackInfo ci) {
    *///?} else if >=1.21.9 {
    @Inject(method = "renderFire", at = @At("HEAD"))
    private static void lunaclient$lowFire(PoseStack pose, MultiBufferSource buffers, TextureAtlasSprite sprite, CallbackInfo ci) {
    //?} else if >=1.21.4 {
    /*@Inject(method = "renderFire", at = @At("HEAD"))
    private static void lunaclient$lowFire(PoseStack pose, MultiBufferSource buffers, CallbackInfo ci) {
    *///?} else {
    /*@Inject(method = "renderFire", at = @At("HEAD"))
    private static void lunaclient$lowFire(Minecraft mc, PoseStack pose, CallbackInfo ci) {
    *///?}
        if (ModSettings.on(Feature.LOW_FIRE)) {
            pose.translate(0.0F, -ModSettings.get().fireOffset, 0.0F);
        }
    }

    // Chữ ký renderItemActivationAnimation đổi theo bản (26.3 thêm PlayerRenderState) → không lấy tham số.
    //? if >=1.21.6 {
    @Inject(method = "renderItemActivationAnimation", at = @At("HEAD"), cancellable = true)
    private void lunaclient$hideTotem(CallbackInfo ci) {
        if (ModSettings.on(Feature.SMALL_TOTEM) && ModSettings.get().totemScale == 0) {
            ci.cancel();
        }
    }

    @WrapOperation(
            method = "renderItemActivationAnimation",
            at = @At(value = "INVOKE", target = "Lcom/mojang/blaze3d/vertex/PoseStack;scale(FFF)V"))
    private void lunaclient$smallTotem(PoseStack pose, float x, float y, float z, Operation<Void> original) {
        float s = ModSettings.on(Feature.SMALL_TOTEM) ? ModSettings.get().totemScale / 100f : 1f;
        original.call(pose, x * s, y * s, z * s);
    }
    //?}
}
