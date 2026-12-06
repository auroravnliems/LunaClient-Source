package net.asgmc.lunaclient.mixin;

import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
import com.llamalad7.mixinextras.sugar.Local;
import com.mojang.blaze3d.vertex.PoseStack;
import com.mojang.math.Axis;
import net.asgmc.lunaclient.compat.Mc;
import net.asgmc.lunaclient.features.Feature;
import net.asgmc.lunaclient.features.ModSettings;
import net.minecraft.client.renderer.entity.ItemEntityRenderer;
//? if >=1.21.2 {
import net.minecraft.client.renderer.entity.state.ItemEntityRenderState;
//?} else {
/*import net.minecraft.world.entity.item.ItemEntity;
*///?}
import net.minecraft.util.Mth;
//? if <1.21.5 {
/*import org.joml.Quaternionf;
*///?} else if <26.3 {
import org.joml.Quaternionfc;
//?}
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;

/**
 * Vật phẩm rơi trên đất. Vật lý vật phẩm: nằm phẳng, không nhấp nhô, không xoay (góc ngẫu nhiên cố định theo từng vật phẩm).
 * Vật phẩm 2D: luôn quay mặt về phía camera. Game đổi hàm vẽ (render → submit 1.21.9) và kiểu xoay (mulPose → rotate 26.3).
 */
@Mixin(ItemEntityRenderer.class)
public abstract class ItemEntityRendererMixin {
    //? if >=1.21.9 {
    private static final String METHOD = "submit";
    //?} else {
    /*private static final String METHOD = "render";
    *///?}

    private static float lunaclient$bob(float age, float offset) {
        return Mth.sin(age / 10.0F + offset) * 0.1F + 0.1F;
    }

    /** Lần dời đầu tiên = độ nhấp nhô + độ cao nghỉ của model: Vật lý vật phẩm bỏ phần nhấp nhô. */
    //? if >=1.21.2 {
    @WrapOperation(method = METHOD, at = @At(value = "INVOKE", target = "Lcom/mojang/blaze3d/vertex/PoseStack;translate(FFF)V", ordinal = 0))
    private void lunaclient$noBob(PoseStack pose, float x, float y, float z, Operation<Void> original,
            @Local(argsOnly = true) ItemEntityRenderState state) {
        if (ModSettings.on(Feature.ITEM_PHYSICS)) {
            y -= lunaclient$bob(state.ageInTicks, state.bobOffset);
        }
        original.call(pose, x, y, z);
    }
    //?} else {
    /*@WrapOperation(method = METHOD, at = @At(value = "INVOKE", target = "Lcom/mojang/blaze3d/vertex/PoseStack;translate(FFF)V", ordinal = 0))
    private void lunaclient$noBob(PoseStack pose, float x, float y, float z, Operation<Void> original,
            @Local(argsOnly = true) ItemEntity entity, @Local(argsOnly = true, ordinal = 1) float partialTick) {
        if (ModSettings.on(Feature.ITEM_PHYSICS)) {
            y -= lunaclient$bob(entity.getAge() + partialTick, entity.bobOffs);
        }
        original.call(pose, x, y, z);
    }
    *///?}

    /** Thay phép xoay quanh trục đứng của game; trả về false nếu không module nào bật (giữ nguyên của game). */
    private static boolean lunaclient$rotate(PoseStack pose, float offset) {
        if (ModSettings.on(Feature.ITEM_PHYSICS)) {
            //? if >=26.3 {
            /*pose.rotate(Axis.YP, offset);
            pose.rotate(Axis.XP, Mth.HALF_PI);
            *///?} else {
            pose.mulPose(Axis.YP.rotation(offset));
            pose.mulPose(Axis.XP.rotation(Mth.HALF_PI));
            //?}
            return true;
        }
        if (ModSettings.on(Feature.ITEM_2D)) {
            //? if >=26.3 {
            /*pose.rotate(Mc.camera().rotation());
            *///?} else {
            pose.mulPose(Mc.camera().rotation());
            //?}
            return true;
        }
        return false;
    }

    //? if >=26.3 {
    /*@WrapOperation(method = METHOD, at = @At(value = "INVOKE", target = "Lcom/mojang/blaze3d/vertex/PoseStack;rotate(Lcom/mojang/math/Axis;F)V", ordinal = 0))
    private void lunaclient$spin(PoseStack pose, Axis axis, float angle, Operation<Void> original,
            @Local(argsOnly = true) ItemEntityRenderState state) {
        if (!lunaclient$rotate(pose, state.bobOffset)) {
            original.call(pose, axis, angle);
        }
    }
    *///?} else if >=1.21.5 {
    @WrapOperation(method = METHOD, at = @At(value = "INVOKE", target = "Lcom/mojang/blaze3d/vertex/PoseStack;mulPose(Lorg/joml/Quaternionfc;)V", ordinal = 0))
    private void lunaclient$spin(PoseStack pose, Quaternionfc q, Operation<Void> original,
            @Local(argsOnly = true) ItemEntityRenderState state) {
        if (!lunaclient$rotate(pose, state.bobOffset)) {
            original.call(pose, q);
        }
    }
    //?} else if >=1.21.2 {
    /*@WrapOperation(method = METHOD, at = @At(value = "INVOKE", target = "Lcom/mojang/blaze3d/vertex/PoseStack;mulPose(Lorg/joml/Quaternionf;)V", ordinal = 0))
    private void lunaclient$spin(PoseStack pose, Quaternionf q, Operation<Void> original,
            @Local(argsOnly = true) ItemEntityRenderState state) {
        if (!lunaclient$rotate(pose, state.bobOffset)) {
            original.call(pose, q);
        }
    }
    *///?} else {
    /*@WrapOperation(method = METHOD, at = @At(value = "INVOKE", target = "Lcom/mojang/blaze3d/vertex/PoseStack;mulPose(Lorg/joml/Quaternionf;)V", ordinal = 0))
    private void lunaclient$spin(PoseStack pose, Quaternionf q, Operation<Void> original, @Local(argsOnly = true) ItemEntity entity) {
        if (!lunaclient$rotate(pose, entity.bobOffs)) {
            original.call(pose, q);
        }
    }
    *///?}
}
