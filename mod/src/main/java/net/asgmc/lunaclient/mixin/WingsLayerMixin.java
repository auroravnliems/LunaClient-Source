package net.asgmc.lunaclient.mixin;

//? if >=1.21.2 {
import net.asgmc.lunaclient.Capes;
import net.minecraft.client.renderer.entity.layers.WingsLayer;
//? if >=1.21.9 {
import net.minecraft.client.renderer.entity.state.AvatarRenderState;
//?} else {
/*import net.minecraft.client.renderer.entity.state.PlayerRenderState;
*///?}
import net.minecraft.client.renderer.entity.state.HumanoidRenderState;
import net.minecraft.resources.Identifier;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/**
 * Game lấy ảnh cape làm ảnh Elytra khi người chơi không có Elytra riêng. Atlas cape LunaClient không
 * vẽ cho Elytra → khi đang đeo cape LunaClient thì Elytra dùng ảnh mặc định của game.
 */
@Mixin(WingsLayer.class)
public abstract class WingsLayerMixin {
    @Inject(method = "getPlayerElytraTexture", at = @At("HEAD"), cancellable = true)
    private static void lunaclient$noCapeOnElytra(HumanoidRenderState state, CallbackInfoReturnable<Identifier> cir) {
        //? if >=1.21.9 {
        if (state instanceof AvatarRenderState s && s.skin != null && s.skin.elytra() == null && Capes.isOurs(s.skin.cape())) {
        //?} else {
        /*if (state instanceof PlayerRenderState s && s.skin != null && s.skin.elytraTexture() == null && Capes.isOurs(s.skin.capeTexture())) {
        *///?}
            cir.setReturnValue(null);
        }
    }
}
//?}
