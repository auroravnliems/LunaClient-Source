package net.asgmc.lunaclient.mixin;

//? if >=1.21.2 <1.21.9 {
/*import net.asgmc.lunaclient.Badges;
import net.asgmc.lunaclient.Capes;
import net.asgmc.lunaclient.features.Pvp;
import net.minecraft.client.player.AbstractClientPlayer;
import net.minecraft.client.renderer.entity.player.PlayerRenderer;
import net.minecraft.client.renderer.entity.state.PlayerRenderState;
import net.minecraft.client.resources.PlayerSkin;
import net.minecraft.resources.Identifier;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/^* Huy hiệu trên tên + cape LunaClient (1.21.2–1.21.8; 1.21.9+ xem AvatarRendererMixin). *^/
@Mixin(PlayerRenderer.class)
public abstract class PlayerRendererMixin {
    @Inject(
            method = "extractRenderState(Lnet/minecraft/client/player/AbstractClientPlayer;Lnet/minecraft/client/renderer/entity/state/PlayerRenderState;F)V",
            at = @At("TAIL"))
    private void lunaclient$badge(AbstractClientPlayer player, PlayerRenderState state, float delta, CallbackInfo ci) {
        ((net.asgmc.lunaclient.cosmetic.CosmeticHolder) state).lunaclient$setUuid(player.getUUID());
        if (state.nameTag != null) {
            state.nameTag = Pvp.decorateName(player, Badges.decorate(player.getUUID(), state.nameTag));
        }
        // Cape LunaClient thay cape gốc khi người chơi đã chọn; vẫn tôn trọng tuỳ chọn "Cape" (showCape) của game.
        Identifier cape = Capes.forPlayer(player.getUUID());
        PlayerSkin skin = state.skin;
        if (cape != null && skin != null && skin.capeTexture() != cape) {
            state.skin = new PlayerSkin(skin.texture(), skin.textureUrl(), cape, skin.elytraTexture(), skin.model(), skin.secure());
        }
    }
}
*///?} else if <1.21.2 {
/*import net.asgmc.lunaclient.Badges;
import net.asgmc.lunaclient.features.Pvp;
import net.minecraft.client.player.AbstractClientPlayer;
import net.minecraft.client.renderer.entity.player.PlayerRenderer;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.ModifyVariable;

/^* Huy hiệu trên tên (1.21–1.21.1: chưa có render state, sửa ngay lúc vẽ tên). Cape: CapeLayerMixin. *^/
@Mixin(PlayerRenderer.class)
public abstract class PlayerRendererMixin {
    @ModifyVariable(method = "renderNameTag", at = @At("HEAD"), argsOnly = true, ordinal = 0)
    private Component lunaclient$badge(Component name, AbstractClientPlayer player) {
        return Pvp.decorateName(player, Badges.decorate(player.getUUID(), name));
    }
}
*///?}
