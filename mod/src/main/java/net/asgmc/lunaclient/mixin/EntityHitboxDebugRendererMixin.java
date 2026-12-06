package net.asgmc.lunaclient.mixin;

//? if >=1.21.11 {
import net.asgmc.lunaclient.features.Extras;
import net.asgmc.lunaclient.features.Feature;
import net.asgmc.lunaclient.features.ModSettings;
import net.minecraft.client.renderer.debug.EntityHitboxDebugRenderer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.ModifyVariable;

/** Màu hitbox (F3 + B): đổi màu khung trắng quanh thực thể. */
@Mixin(EntityHitboxDebugRenderer.class)
public abstract class EntityHitboxDebugRendererMixin {
    @ModifyVariable(method = "showHitboxes", at = @At("STORE"), ordinal = 0)
    private int lunaclient$hitboxColor(int color) {
        return ModSettings.on(Feature.HITBOX) ? Extras.color(ModSettings.get().hitboxColor) : color;
    }
}
//?}
