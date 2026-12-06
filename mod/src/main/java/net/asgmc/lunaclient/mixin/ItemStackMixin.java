package net.asgmc.lunaclient.mixin;

import net.asgmc.lunaclient.features.Feature;
import net.asgmc.lunaclient.features.ModSettings;
import net.minecraft.core.component.DataComponents;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.alchemy.PotionContents;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** Thuốc phát sáng: bình thuốc / thuốc ném / mũi tên tẩm thuốc có hiệu ứng thì lấp lánh như đồ phù phép. */
@Mixin(ItemStack.class)
public abstract class ItemStackMixin {
    @Inject(method = "hasFoil", at = @At("HEAD"), cancellable = true)
    private void lunaclient$shinyPots(CallbackInfoReturnable<Boolean> cir) {
        if (ModSettings.on(Feature.SHINY_POTS)) {
            PotionContents potion = ((ItemStack) (Object) this).get(DataComponents.POTION_CONTENTS);
            if (potion != null && potion.hasEffects()) {
                cir.setReturnValue(true);
            }
        }
    }
}
