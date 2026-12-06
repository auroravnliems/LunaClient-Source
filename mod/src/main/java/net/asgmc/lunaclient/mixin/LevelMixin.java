package net.asgmc.lunaclient.mixin;

import net.asgmc.lunaclient.features.Feature;
import net.asgmc.lunaclient.features.ModSettings;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.world.level.Level;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** Đổi giờ + trời quang, CHỈ thế giới phía máy khách (ClientLevel); server (kể cả chơi đơn) không bị ảnh hưởng. */
@Mixin(Level.class)
public abstract class LevelMixin {
    @Inject(method = "getRainLevel", at = @At("HEAD"), cancellable = true)
    private void lunaclient$clearRain(float partialTick, CallbackInfoReturnable<Float> cir) {
        if ((Object) this instanceof ClientLevel && ModSettings.on(Feature.WEATHER)) {
            cir.setReturnValue(0f);
        }
    }

    @Inject(method = "getThunderLevel", at = @At("HEAD"), cancellable = true)
    private void lunaclient$clearThunder(float partialTick, CallbackInfoReturnable<Float> cir) {
        if ((Object) this instanceof ClientLevel && ModSettings.on(Feature.WEATHER)) {
            cir.setReturnValue(0f);
        }
    }

    //? if <26.1 {
    /** Giữ số ngày (pha mặt trăng, Đếm ngày) và chỉ thay giờ trong ngày. 26.1+: xem ClientClockMixin. */
    @Inject(method = "getDayTime", at = @At("RETURN"), cancellable = true)
    private void lunaclient$timeChanger(CallbackInfoReturnable<Long> cir) {
        if ((Object) this instanceof ClientLevel && ModSettings.on(Feature.TIME_CHANGER)) {
            long day = Math.floorDiv(cir.getReturnValue(), 24000L);
            cir.setReturnValue(day * 24000L + ModSettings.get().timeOfDay);
        }
    }
    //?}
}
