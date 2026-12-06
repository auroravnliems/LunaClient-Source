package net.asgmc.lunaclient.mixin;

import net.asgmc.lunaclient.features.Extras;
import net.asgmc.lunaclient.features.Feature;
import net.asgmc.lunaclient.features.ModSettings;
import net.minecraft.client.renderer.LevelRenderer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.ModifyArg;

/**
 * Viền khối đang nhìn: màu (+ độ dày từ 1.21.11). Game vẽ viền hai lần: lần 1 là viền tương phản cao, lần 2 (ordinal 1)
 * là viền chính. Hàm và vị trí tham số màu đổi theo bản; 1.21–1.21.1 màu nằm cứng trong hàm nên không hỗ trợ (Support).
 */
@Mixin(LevelRenderer.class)
public abstract class LevelRendererMixin {
    //? if >=26.2 {
    /*private static final String METHOD = "submitBlockOutline";
    private static final String OUTLINE = "Lnet/minecraft/client/renderer/LevelRenderer;submitHitOutline("
            + "Lcom/mojang/blaze3d/vertex/PoseStack;Lnet/minecraft/client/renderer/SubmitNodeCollector;"
            + "Lnet/minecraft/client/renderer/rendertype/RenderType;Lnet/minecraft/client/renderer/state/level/BlockOutlineRenderState;IFZ)V";
    private static final int COLOR = 4;
    private static final int WIDTH = 5;
    *///?} else if >=26.1 {
    /*private static final String METHOD = "renderBlockOutline";
    private static final String OUTLINE = "Lnet/minecraft/client/renderer/LevelRenderer;renderHitOutline("
            + "Lcom/mojang/blaze3d/vertex/PoseStack;Lcom/mojang/blaze3d/vertex/VertexConsumer;DDD"
            + "Lnet/minecraft/client/renderer/state/level/BlockOutlineRenderState;IF)V";
    private static final int COLOR = 6;
    private static final int WIDTH = 7;
    *///?} else if >=1.21.11 {
    private static final String METHOD = "renderBlockOutline";
    private static final String OUTLINE = "Lnet/minecraft/client/renderer/LevelRenderer;renderHitOutline("
            + "Lcom/mojang/blaze3d/vertex/PoseStack;Lcom/mojang/blaze3d/vertex/VertexConsumer;DDD"
            + "Lnet/minecraft/client/renderer/state/BlockOutlineRenderState;IF)V";
    private static final int COLOR = 6;
    private static final int WIDTH = 7;
    //?} else if >=1.21.9 {
    /*private static final String METHOD = "renderBlockOutline";
    private static final String OUTLINE = "Lnet/minecraft/client/renderer/LevelRenderer;renderHitOutline("
            + "Lcom/mojang/blaze3d/vertex/PoseStack;Lcom/mojang/blaze3d/vertex/VertexConsumer;DDD"
            + "Lnet/minecraft/client/renderer/state/BlockOutlineRenderState;I)V";
    private static final int COLOR = 6;
    *///?} else {
    /*private static final String METHOD = "renderBlockOutline";
    private static final String OUTLINE = "Lnet/minecraft/client/renderer/LevelRenderer;renderHitOutline("
            + "Lcom/mojang/blaze3d/vertex/PoseStack;Lcom/mojang/blaze3d/vertex/VertexConsumer;Lnet/minecraft/world/entity/Entity;DDD"
            + "Lnet/minecraft/core/BlockPos;Lnet/minecraft/world/level/block/state/BlockState;I)V";
    private static final int COLOR = 8;
    *///?}

    @ModifyArg(method = METHOD, at = @At(value = "INVOKE", target = OUTLINE, ordinal = 1), index = COLOR)
    private int lunaclient$outlineColor(int color) {
        return ModSettings.on(Feature.BLOCK_OUTLINE) ? 0xE0000000 | (Extras.color(ModSettings.get().outlineColor) & 0xFFFFFF) : color;
    }

    //? if >=1.21.11 {
    @ModifyArg(method = METHOD, at = @At(value = "INVOKE", target = OUTLINE, ordinal = 1), index = WIDTH)
    private float lunaclient$outlineWidth(float width) {
        return ModSettings.on(Feature.BLOCK_OUTLINE) ? width * ModSettings.get().outlineWidth * 0.75f : width;
    }
    //?}
}
