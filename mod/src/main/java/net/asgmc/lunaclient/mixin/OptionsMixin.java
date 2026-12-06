package net.asgmc.lunaclient.mixin;

import net.asgmc.lunaclient.features.Feature;
import net.asgmc.lunaclient.features.ModSettings;
import net.minecraft.client.Options;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** Tắt mờ menu: game đọc độ mờ nền menu qua hàm này → trả 0, không đổi tuỳ chọn đã lưu của người chơi. */
@Mixin(Options.class)
public abstract class OptionsMixin {
    @Inject(method = "getMenuBackgroundBlurriness", at = @At("HEAD"), cancellable = true)
    private void lunaclient$noMenuBlur(CallbackInfoReturnable<Integer> cir) {
        if (ModSettings.on(Feature.MENU_BLUR)) {
            cir.setReturnValue(0);
        }
    }
}
