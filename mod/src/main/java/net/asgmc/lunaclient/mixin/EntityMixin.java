package net.asgmc.lunaclient.mixin;

import net.asgmc.lunaclient.features.Features;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.world.entity.Entity;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.ModifyVariable;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Chuột: chậm lại khi zoom; khi freelook thì xoay camera thay vì xoay nhân vật. */
@Mixin(Entity.class)
public abstract class EntityMixin {
    @ModifyVariable(method = "turn", at = @At("HEAD"), argsOnly = true, ordinal = 0)
    private double lunaclient$zoomSensX(double d) {
        return ((Object) this) instanceof LocalPlayer ? d * Features.mouseScale() : d;
    }

    @ModifyVariable(method = "turn", at = @At("HEAD"), argsOnly = true, ordinal = 1)
    private double lunaclient$zoomSensY(double e) {
        return ((Object) this) instanceof LocalPlayer ? e * Features.mouseScale() : e;
    }

    @Inject(method = "turn", at = @At("HEAD"), cancellable = true)
    private void lunaclient$freelook(double d, double e, CallbackInfo ci) {
        if (Features.freelooking() && ((Object) this) instanceof LocalPlayer) {
            Features.freelookTurn(d, e);
            ci.cancel();
        }
    }
}
