package net.asgmc.lunaclient.mixin;

// 1.21.2 thêm tham số khoảng cách (bình phương) vào shouldShowName.
//? if >=1.21.2 <1.21.9 {
/*import net.asgmc.lunaclient.compat.Mc;
import net.asgmc.lunaclient.features.Feature;
import net.asgmc.lunaclient.features.ModSettings;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.entity.LivingEntityRenderer;
import net.minecraft.world.entity.LivingEntity;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/^* Thấy tên của mình trên đầu ở góc nhìn 3 (bản cũ; 1.21.9+ xem AvatarRendererMixin). *^/
@Mixin(LivingEntityRenderer.class)
public abstract class LivingEntityRendererMixin {
    @Inject(method = "shouldShowName(Lnet/minecraft/world/entity/LivingEntity;D)Z", at = @At("RETURN"), cancellable = true)
    private void lunaclient$ownName(LivingEntity entity, double distanceSq, CallbackInfoReturnable<Boolean> cir) {
        Minecraft mc = Minecraft.getInstance();
        if (!cir.getReturnValueZ() && entity == mc.player && ModSettings.on(Feature.OWN_NAMETAG)
                && !mc.options.getCameraType().isFirstPerson() && Mc.renderNames()) {
            cir.setReturnValue(true);
        }
    }
}
*///?} else if <1.21.2 {
/*import net.asgmc.lunaclient.compat.Mc;
import net.asgmc.lunaclient.features.Feature;
import net.asgmc.lunaclient.features.ModSettings;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.entity.LivingEntityRenderer;
import net.minecraft.world.entity.LivingEntity;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/^* Thấy tên của mình trên đầu ở góc nhìn 3 (bản cũ; 1.21.9+ xem AvatarRendererMixin). *^/
@Mixin(LivingEntityRenderer.class)
public abstract class LivingEntityRendererMixin {
    @Inject(method = "shouldShowName(Lnet/minecraft/world/entity/LivingEntity;)Z", at = @At("RETURN"), cancellable = true)
    private void lunaclient$ownName(LivingEntity entity, CallbackInfoReturnable<Boolean> cir) {
        Minecraft mc = Minecraft.getInstance();
        if (!cir.getReturnValueZ() && entity == mc.player && ModSettings.on(Feature.OWN_NAMETAG)
                && !mc.options.getCameraType().isFirstPerson() && Mc.renderNames()) {
            cir.setReturnValue(true);
        }
    }
}
*///?}
