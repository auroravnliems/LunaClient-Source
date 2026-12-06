package net.asgmc.lunaclient.mixin;

import net.asgmc.lunaclient.features.EntityOpt;
import net.minecraft.client.renderer.culling.Frustum;
import net.minecraft.client.renderer.entity.EntityRenderer;
import net.minecraft.world.entity.Entity;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/**
 * Tối ưu thực thể: bỏ vẽ vật trang trí (display của Nexo/CustomCrops/ItemsAdder, khung vật phẩm, giá giáp) khi ở sau lưng
 * hoặc xa hơn giới hạn. Chỉ trả về false (không vẽ) — không bao giờ ép vẽ thứ game định bỏ. 26.3 thêm tham số partialTick.
 */
@Mixin(EntityRenderer.class)
public abstract class EntityRendererMixin {
    //? if >=26.3 {
    /*@Inject(method = "shouldRender", at = @At("HEAD"), cancellable = true)
    private void lunaclient$entityOpt(Entity entity, Frustum frustum, double camX, double camY, double camZ, float partialTick,
            CallbackInfoReturnable<Boolean> cir) {
        if (EntityOpt.skip(entity, frustum, camX, camY, camZ)) {
            cir.setReturnValue(false);
        }
    }
    *///?} else {
    @Inject(method = "shouldRender", at = @At("HEAD"), cancellable = true)
    private void lunaclient$entityOpt(Entity entity, Frustum frustum, double camX, double camY, double camZ,
            CallbackInfoReturnable<Boolean> cir) {
        if (EntityOpt.skip(entity, frustum, camX, camY, camZ)) {
            cir.setReturnValue(false);
        }
    }
    //?}
}
