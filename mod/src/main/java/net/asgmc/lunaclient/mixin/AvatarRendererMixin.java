package net.asgmc.lunaclient.mixin;

//? if >=1.21.9 {
import net.asgmc.lunaclient.compat.Mc;
import net.asgmc.lunaclient.Badges;
import net.asgmc.lunaclient.Capes;
import net.asgmc.lunaclient.features.Pvp;
import net.minecraft.core.ClientAsset;
import net.minecraft.world.entity.player.PlayerSkin;
import net.minecraft.client.renderer.entity.player.AvatarRenderer;
import net.minecraft.client.renderer.entity.state.AvatarRenderState;
import net.minecraft.world.entity.Avatar;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;
import net.asgmc.lunaclient.features.Feature;
import net.asgmc.lunaclient.features.ModSettings;
import net.minecraft.client.Minecraft;

/** Huy hiệu trên tên lơ lửng trên đầu người chơi + cape LunaClient + thấy tên mình ở góc nhìn 3. */
@Mixin(AvatarRenderer.class)
public abstract class AvatarRendererMixin {
    @Inject(method = "shouldShowName(Lnet/minecraft/world/entity/Avatar;D)Z", at = @At("RETURN"), cancellable = true)
    private void lunaclient$ownName(Avatar avatar, double distanceSq, CallbackInfoReturnable<Boolean> cir) {
        Minecraft mc = Minecraft.getInstance();
        if (!cir.getReturnValueZ() && avatar == mc.player && ModSettings.on(Feature.OWN_NAMETAG)
                && !mc.options.getCameraType().isFirstPerson() && Mc.renderNames()) {
            cir.setReturnValue(true);
        }
    }

    @Inject(
            method = "extractRenderState(Lnet/minecraft/world/entity/Avatar;Lnet/minecraft/client/renderer/entity/state/AvatarRenderState;F)V",
            at = @At("TAIL"))
    private void lunaclient$badge(Avatar avatar, AvatarRenderState state, float delta, CallbackInfo ci) {
        // Cosmetics mô hình (cosmetic/CosmeticLayer) cần biết đây là ai.
        ((net.asgmc.lunaclient.cosmetic.CosmeticHolder) state).lunaclient$setUuid(avatar.getUUID());
        if (state.nameTag != null) {
            state.nameTag = Pvp.decorateName(avatar, Badges.decorate(avatar.getUUID(), state.nameTag));
        }
        // Cape LunaClient thay cape gốc khi người chơi đã chọn; vẫn tôn trọng tuỳ chọn "Cape" trong Tuỳ chỉnh skin (showCape).
        ClientAsset.Texture cape = Capes.forPlayer(avatar.getUUID());
        PlayerSkin skin = state.skin;
        if (cape != null && skin != null && skin.cape() != cape) {
            state.skin = new PlayerSkin(skin.body(), cape, skin.elytra(), skin.model(), skin.secure());
        }
    }
}
//?}
