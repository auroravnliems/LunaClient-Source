package net.asgmc.lunaclient.mixin;

//? if <1.21.6 {
/*import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
import com.mojang.blaze3d.vertex.PoseStack;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;
*///?}
import net.asgmc.lunaclient.features.Feature;
import net.asgmc.lunaclient.features.Features;
import net.asgmc.lunaclient.features.ModSettings;
import net.minecraft.client.Camera;
import net.minecraft.client.renderer.GameRenderer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.ModifyArg;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** Zoom: chia FOV theo mức zoom (có làm mượt). Giảm rung khi trúng đòn. */
@Mixin(GameRenderer.class)
public abstract class GameRendererMixin {
    // Zoom: 26.1+ xem CameraMixin (FOV chuyển sang Camera); 1.21–1.21.1 getFov trả double.
    //? if >=1.21.2 <26.1 {
    @Inject(method = "getFov", at = @At("RETURN"), cancellable = true)
    private void lunaclient$zoom(Camera camera, float partialTick, boolean useFovSetting, CallbackInfoReturnable<Float> cir) {
        float div = Features.zoomDivisor();
        if (div > 1.0001f) {
            cir.setReturnValue(cir.getReturnValue() / div);
        }
    }
    //?} else if <1.21.2 {
    /*@Inject(method = "getFov", at = @At("RETURN"), cancellable = true)
    private void lunaclient$zoom(Camera camera, float partialTick, boolean useFovSetting, CallbackInfoReturnable<Double> cir) {
        float div = Features.zoomDivisor();
        if (div > 1.0001f) {
            cir.setReturnValue(cir.getReturnValue() / div);
        }
    }
    *///?}

    // bobHurt xoay 4 lần: [0] nghiêng khi chết, [1] xoay theo hướng đòn, [2] độ rung, [3] xoay lại.
    //? if >=26.3 {
    /*@ModifyArg(
            method = "bobHurt",
            at = @At(value = "INVOKE", target = "Lcom/mojang/blaze3d/vertex/PoseStack;rotateDegrees(Lcom/mojang/math/Axis;F)V", ordinal = 2),
            index = 1)
    *///?} else {
    @ModifyArg(
            method = "bobHurt",
            at = @At(value = "INVOKE", target = "Lcom/mojang/math/Axis;rotationDegrees(F)Lorg/joml/Quaternionf;", ordinal = 2))
    //?}
    private float lunaclient$hurtCam(float degrees) {
        return ModSettings.on(Feature.HURT_CAM) ? degrees * ModSettings.get().hurtCamPercent / 100f : degrees;
    }

    // Totem nhỏ ở ≤1.21.5 (từ 1.21.6 chuyển sang ScreenEffectRenderer, xem ScreenEffectRendererMixin).
    //? if <1.21.6 {
    /*@Inject(method = "renderItemActivationAnimation", at = @At("HEAD"), cancellable = true)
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
    *///?}
}
