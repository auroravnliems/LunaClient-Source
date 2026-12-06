package net.asgmc.lunaclient.mixin;

import java.util.Optional;
import net.asgmc.lunaclient.features.ShulkerPreview;
import net.minecraft.world.inventory.tooltip.TooltipComponent;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemStack;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** Xem trước shulker: hộp shulker có đồ trả về ảnh tooltip lưới 27 ô. */
@Mixin(Item.class)
public abstract class ItemMixin {
    @Inject(method = "getTooltipImage", at = @At("HEAD"), cancellable = true)
    private void lunaclient$shulkerPreview(ItemStack stack, CallbackInfoReturnable<Optional<TooltipComponent>> cir) {
        Optional<TooltipComponent> image = ShulkerPreview.image(stack);
        if (image != null) {
            cir.setReturnValue(image);
        }
    }
}
