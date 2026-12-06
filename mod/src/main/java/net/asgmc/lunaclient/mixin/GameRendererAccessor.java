package net.asgmc.lunaclient.mixin;

//? if >=1.21.6 <26.3 {
import net.minecraft.client.renderer.GameRenderer;
import net.minecraft.resources.Identifier;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.gen.Invoker;

/** Motion blur (1.21.6–26.2): bật hiệu ứng hậu kỳ của mod qua hàm riêng của game (26.3 có danh sách công khai). */
@Mixin(GameRenderer.class)
public interface GameRendererAccessor {
    @Invoker("setPostEffect")
    void lunaclient$setPostEffect(Identifier id);
}
//?}
