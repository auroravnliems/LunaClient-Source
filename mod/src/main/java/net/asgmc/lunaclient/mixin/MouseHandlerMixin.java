package net.asgmc.lunaclient.mixin;

import com.mojang.blaze3d.platform.InputConstants;
import net.asgmc.lunaclient.compat.Mc;
import net.asgmc.lunaclient.features.Features;
import net.asgmc.lunaclient.features.Tooltips;
import net.asgmc.lunaclient.screen.RadioScreen;
import net.minecraft.client.Minecraft;
import net.minecraft.client.MouseHandler;
//? if >=1.21.9
import net.minecraft.client.input.MouseButtonInfo;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Đếm CPS; con lăn đổi mức zoom / cuộn tooltip dài. */
@Mixin(MouseHandler.class)
public abstract class MouseHandlerMixin {
    //? if >=1.21.9 {
    @Inject(method = "onButton", at = @At("HEAD"))
    private void lunaclient$cps(long window, MouseButtonInfo info, int action, CallbackInfo ci) {
        if (action == InputConstants.PRESS && Mc.screen() == null) {
            Features.click(info.button());
        }
    }
    //?} else {
    /*@Inject(method = "onPress", at = @At("HEAD"))
    private void lunaclient$cps(long window, int button, int action, int modifiers, CallbackInfo ci) {
        if (action == InputConstants.PRESS && Mc.screen() == null) {
            Features.click(button);
        }
    }
    *///?}

    @Inject(method = "onScroll", at = @At("HEAD"), cancellable = true)
    private void lunaclient$zoomScroll(long window, double dx, double dy, CallbackInfo ci) {
        if (Features.onScroll(dy) || (Mc.screen() != null && Tooltips.onScroll(dy))) {
            ci.cancel();
        } else if (Mc.screen() instanceof RadioScreen radio) {
            radio.scrollBy(dy);
            ci.cancel();
        }
    }
}
