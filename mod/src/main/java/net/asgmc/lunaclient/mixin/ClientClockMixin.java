package net.asgmc.lunaclient.mixin;

//? if >=26.1 {
/*import net.asgmc.lunaclient.features.Feature;
import net.asgmc.lunaclient.features.ModSettings;
import net.minecraft.client.ClientClockManager;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;
*///?}

// Đổi giờ (26.1+): đồng hồ thế giới phía máy khách; giữ số ngày, chỉ thay giờ trong ngày. Bản cũ: LevelMixin.
//? if >=26.3 {
/*// 26.3 chuyển số tick sang từng ClientClockInstance.
@Mixin(ClientClockManager.ClientClockInstance.class)
public abstract class ClientClockMixin {
    @Inject(method = "totalTicks", at = @At("RETURN"), cancellable = true)
    private void lunaclient$timeChanger(CallbackInfoReturnable<Long> cir) {
        if (ModSettings.on(Feature.TIME_CHANGER)) {
            long day = Math.floorDiv(cir.getReturnValue(), 24000L);
            cir.setReturnValue(day * 24000L + ModSettings.get().timeOfDay);
        }
    }
}
*///?} else if >=26.1 {
/*@Mixin(ClientClockManager.class)
public abstract class ClientClockMixin {
    @Inject(method = "getTotalTicks", at = @At("RETURN"), cancellable = true)
    private void lunaclient$timeChanger(CallbackInfoReturnable<Long> cir) {
        if (ModSettings.on(Feature.TIME_CHANGER)) {
            long day = Math.floorDiv(cir.getReturnValue(), 24000L);
            cir.setReturnValue(day * 24000L + ModSettings.get().timeOfDay);
        }
    }
}
*///?}
