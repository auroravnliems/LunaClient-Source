package net.asgmc.lunaclient.mixin;

import net.asgmc.lunaclient.features.Feature;
import net.asgmc.lunaclient.features.ModSettings;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
//? if >=26.1 {
/*import net.minecraft.client.renderer.LightmapRenderStateExtractor;
import net.minecraft.client.renderer.state.LightmapRenderState;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;
*///?} else {
import com.llamalad7.mixinextras.injector.ModifyExpressionValue;
import net.minecraft.client.renderer.LightTexture;
//?}

/** Fullbright: đẩy độ sáng (gamma) lên cao khi bật, không đổi tuỳ chọn độ sáng của người chơi. */
//? if >=26.1 {
/*@Mixin(LightmapRenderStateExtractor.class)
public abstract class LightTextureMixin {
    // 26.1: lightmap tính từ LightmapRenderState; gamma của người chơi nằm ở trường brightness.
    @Inject(method = "extract", at = @At("TAIL"))
    private void lunaclient$fullbright(LightmapRenderState state, float partialTick, CallbackInfo ci) {
        if (ModSettings.on(Feature.FULLBRIGHT)) {
            state.brightness = 15.0f;
        }
    }
}
*///?} else {
@Mixin(LightTexture.class)
public abstract class LightTextureMixin {
    // Lần gọi Double.floatValue() thứ hai trong updateLightTexture là options.gamma()
    // (lần đầu là darknessEffectScale).
    @ModifyExpressionValue(
            method = "updateLightTexture",
            at = @At(value = "INVOKE", target = "Ljava/lang/Double;floatValue()F", ordinal = 1))
    private float lunaclient$fullbright(float gamma) {
        return ModSettings.on(Feature.FULLBRIGHT) ? 15.0f : gamma;
    }
}
//?}
