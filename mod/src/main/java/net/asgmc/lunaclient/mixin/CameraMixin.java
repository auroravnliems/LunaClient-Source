package net.asgmc.lunaclient.mixin;

import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
import net.asgmc.lunaclient.features.Features;
import net.minecraft.client.Camera;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
//? if >=26.1 {
/*import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;
*///?}

/**
 * Freelook: camera dùng góc nhìn riêng, nhân vật vẫn giữ hướng cũ.
 * Dùng @WrapOperation (không dùng @Redirect): mod khác cùng sửa Camera.setup (Controlify, Zoomify… trong
 * Fabulously Optimized) nối chuỗi được, @Redirect từng làm MixinExtras crash lúc nạp lớp Camera.
 */
@Mixin(Camera.class)
public abstract class CameraMixin {
    // Hàm đặt góc camera theo thực thể: setup() đến 1.21.11, alignWithEntity() từ 26.1.
    //? if >=26.1 {
    /*private static final String ALIGN = "alignWithEntity";
    *///?} else {
    private static final String ALIGN = "setup";
    //?}

    //? if >=26.1 {
    /*/^* Zoom (26.1+: FOV tính trong Camera; bản cũ xem GameRendererMixin). FOV tay cầm (hudFov) giữ nguyên. ^/
    @Inject(method = "calculateFov", at = @At("RETURN"), cancellable = true)
    private void lunaclient$zoom(float partialTick, CallbackInfoReturnable<Float> cir) {
        float div = Features.zoomDivisor();
        if (div > 1.0001f) {
            cir.setReturnValue(cir.getReturnValue() / div);
        }
    }
    *///?}

    // Hai lần đặt góc đầu tiên: khi ngồi xe và khi bình thường
    // (không đụng phép lật góc ở chế độ nhìn trước mặt, vốn dựa trên góc đã đặt).
    @WrapOperation(method = ALIGN, at = @At(value = "INVOKE", target = "Lnet/minecraft/client/Camera;setRotation(FF)V", ordinal = 0))
    private void lunaclient$rotateRiding(Camera camera, float yaw, float pitch, Operation<Void> original) {
        lunaclient$rotate(camera, yaw, pitch, original);
    }

    @WrapOperation(method = ALIGN, at = @At(value = "INVOKE", target = "Lnet/minecraft/client/Camera;setRotation(FF)V", ordinal = 1))
    private void lunaclient$rotateNormal(Camera camera, float yaw, float pitch, Operation<Void> original) {
        lunaclient$rotate(camera, yaw, pitch, original);
    }

    private static void lunaclient$rotate(Camera camera, float yaw, float pitch, Operation<Void> original) {
        if (Features.freelooking()) {
            original.call(camera, Features.lookYaw, Features.lookPitch);
        } else {
            original.call(camera, yaw, pitch);
        }
    }
}
