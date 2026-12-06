package net.asgmc.lunaclient.mixin;

import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
import net.asgmc.lunaclient.features.Tooltips;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.screens.inventory.tooltip.ClientTooltipPositioner;
import org.joml.Vector2ic;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;

/** Tooltip cuộn được: dời vị trí tooltip sau khi game tính xong (hàm vẽ tooltip đổi tên theo bản). */
@Mixin(GuiGraphics.class)
public abstract class TooltipPositionMixin {
    //? if >=26.1 {
    /*private static final String METHOD = "tooltip";
    *///?} else if >=1.21.6 {
    private static final String METHOD = "renderTooltip";
    //?} else {
    /*private static final String METHOD = "renderTooltipInternal";
    *///?}

    @WrapOperation(method = METHOD, at = @At(value = "INVOKE",
            target = "Lnet/minecraft/client/gui/screens/inventory/tooltip/ClientTooltipPositioner;positionTooltip(IIIIII)Lorg/joml/Vector2ic;"))
    private Vector2ic lunaclient$scroll(ClientTooltipPositioner positioner, int screenW, int screenH, int x, int y, int w, int h,
            Operation<Vector2ic> original) {
        return Tooltips.shift(original.call(positioner, screenW, screenH, x, y, w, h), screenH, w, h);
    }
}
