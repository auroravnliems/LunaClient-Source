package net.asgmc.lunaclient.mixin;

//? if <1.21.2 {
/*import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
import net.asgmc.lunaclient.Capes;
import net.minecraft.client.player.AbstractClientPlayer;
import net.minecraft.client.renderer.entity.layers.CapeLayer;
import net.minecraft.client.resources.PlayerSkin;
import net.minecraft.resources.Identifier;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;

/^*
 * Cape LunaClient (1.21–1.21.1): chỉ đổi skin mà lớp vẽ cape đọc, nên Elytra (ElytraLayer đọc skin gốc) không lấy nhầm ảnh cape.
 * 1.21.2+: PlayerRendererMixin / AvatarRendererMixin.
 *^/
@Mixin(CapeLayer.class)
public abstract class CapeLayerMixin {
    @WrapOperation(
            method = "render(Lcom/mojang/blaze3d/vertex/PoseStack;Lnet/minecraft/client/renderer/MultiBufferSource;ILnet/minecraft/client/player/AbstractClientPlayer;FFFFFF)V",
            at = @At(value = "INVOKE", target = "Lnet/minecraft/client/player/AbstractClientPlayer;getSkin()Lnet/minecraft/client/resources/PlayerSkin;"))
    private PlayerSkin lunaclient$cape(AbstractClientPlayer player, Operation<PlayerSkin> original) {
        PlayerSkin skin = original.call(player);
        Identifier cape = Capes.forPlayer(player.getUUID());
        if (cape == null || skin.capeTexture() == cape) {
            return skin;
        }
        return new PlayerSkin(skin.texture(), skin.textureUrl(), cape, skin.elytraTexture(), skin.model(), skin.secure());
    }
}
*///?}
