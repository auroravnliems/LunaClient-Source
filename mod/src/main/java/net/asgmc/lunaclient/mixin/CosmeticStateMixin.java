package net.asgmc.lunaclient.mixin;

//? if >=1.21.2 {
import java.util.UUID;
import net.asgmc.lunaclient.cosmetic.CosmeticHolder;
//? if >=1.21.9 {
import net.minecraft.client.renderer.entity.state.AvatarRenderState;
//?} else {
/*import net.minecraft.client.renderer.entity.state.PlayerRenderState;
*///?}
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Unique;

/** Thêm UUID người chơi vào render state để {@code CosmeticLayer} biết vẽ cosmetics của ai. */
//? if >=1.21.9 {
@Mixin(AvatarRenderState.class)
//?} else {
/*@Mixin(PlayerRenderState.class)
*///?}
public abstract class CosmeticStateMixin implements CosmeticHolder {
    @Unique
    private UUID lunaclient$uuid;

    @Override
    public UUID lunaclient$uuid() {
        return lunaclient$uuid;
    }

    @Override
    public void lunaclient$setUuid(UUID id) {
        lunaclient$uuid = id;
    }
}
//?}
