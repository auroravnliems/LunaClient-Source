package net.asgmc.lunaclient.mixin;

import net.asgmc.lunaclient.features.HitColor;
import net.minecraft.client.renderer.texture.DynamicTexture;
import net.minecraft.client.renderer.texture.OverlayTexture;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Màu trúng đòn: giữ tham chiếu texture phủ màu (nửa trên = màu đỏ khi bị đánh) để HitColor tô lại. */
@Mixin(OverlayTexture.class)
public abstract class OverlayTextureMixin {
    @Shadow @Final private DynamicTexture texture;

    @Inject(method = "<init>", at = @At("TAIL"))
    private void lunaclient$register(CallbackInfo ci) {
        HitColor.register(this.texture);
    }
}
