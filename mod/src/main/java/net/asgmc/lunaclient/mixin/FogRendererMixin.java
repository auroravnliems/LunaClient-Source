package net.asgmc.lunaclient.mixin;

//? if <1.21.2 {
/*import com.mojang.blaze3d.systems.RenderSystem;
import net.asgmc.lunaclient.features.Feature;
import net.asgmc.lunaclient.features.ModSettings;
import net.minecraft.client.renderer.FogRenderer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/^* Tắt sương mù ở 1.21–1.21.1 (chưa có công tắc FogRenderer.toggleFog): đẩy điểm bắt đầu sương ra thật xa. ^/
@Mixin(FogRenderer.class)
public abstract class FogRendererMixin {
    @Inject(method = "setupFog", at = @At("TAIL"))
    private static void lunaclient$noFog(CallbackInfo ci) {
        if (ModSettings.on(Feature.FOG)) {
            RenderSystem.setShaderFogStart(1.0E7F);
            RenderSystem.setShaderFogEnd(1.0E7F + 1F);
        }
    }
}
*///?}
