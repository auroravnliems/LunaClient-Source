package net.asgmc.lunaclient.mixin;

import com.llamalad7.mixinextras.injector.ModifyExpressionValue;
import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
//? if >=1.21.6
import com.mojang.blaze3d.pipeline.RenderPipeline;
import net.asgmc.lunaclient.compat.G;
import net.asgmc.lunaclient.features.Extras;
import net.asgmc.lunaclient.features.Feature;
import net.asgmc.lunaclient.features.ModSettings;
//? if >=26.2 {
/*import net.minecraft.client.gui.Hud;
*///?} else {
import net.minecraft.client.gui.Gui;
//?}
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.network.chat.numbers.BlankFormat;
import net.minecraft.network.chat.numbers.NumberFormat;
import net.minecraft.resources.Identifier;
import net.minecraft.world.scores.Objective;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Unique;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Tâm ngắm tự chỉnh, bảng điểm (ẩn số đỏ, đổi cỡ). 26.2 chuyển các phần này từ Gui sang Hud. Ẩn thanh boss: BossHealthOverlayMixin. */
//? if >=26.2 {
/*@Mixin(Hud.class)
*///?} else {
@Mixin(Gui.class)
//?}
public abstract class GuiMixin {
    // Lần vẽ sprite đầu tiên trong renderCrosshair là tâm ngắm; thanh hồi đòn bên dưới giữ nguyên.
    // Chữ ký blitSprite đổi theo bản: RenderPipeline (1.21.6+), hàm chọn RenderType (1.21.2–1.21.5), chỉ id (1.21–1.21.1).
    //? if >=1.21.6 {
    @WrapOperation(
            method = "renderCrosshair",
            at = @At(value = "INVOKE",
                    target = "Lnet/minecraft/client/gui/GuiGraphics;blitSprite(Lcom/mojang/blaze3d/pipeline/RenderPipeline;Lnet/minecraft/resources/Identifier;IIII)V",
                    ordinal = 0))
    private void lunaclient$crosshair(GuiGraphics g, RenderPipeline pipeline, Identifier sprite, int x, int y, int w, int h,
            Operation<Void> original) {
        if (ModSettings.on(Feature.CROSSHAIR)) {
            Extras.drawCrosshair(new G(g));
        } else {
            original.call(g, pipeline, sprite, x, y, w, h);
        }
    }
    //?} else if >=1.21.2 {
    /*@WrapOperation(
            method = "renderCrosshair",
            at = @At(value = "INVOKE",
                    target = "Lnet/minecraft/client/gui/GuiGraphics;blitSprite(Ljava/util/function/Function;Lnet/minecraft/resources/Identifier;IIII)V",
                    ordinal = 0))
    private void lunaclient$crosshair(GuiGraphics g, java.util.function.Function<Identifier, net.minecraft.client.renderer.RenderType> type,
            Identifier sprite, int x, int y, int w, int h, Operation<Void> original) {
        if (ModSettings.on(Feature.CROSSHAIR)) {
            Extras.drawCrosshair(new G(g));
        } else {
            original.call(g, type, sprite, x, y, w, h);
        }
    }
    *///?} else {
    /*@WrapOperation(
            method = "renderCrosshair",
            at = @At(value = "INVOKE",
                    target = "Lnet/minecraft/client/gui/GuiGraphics;blitSprite(Lnet/minecraft/resources/Identifier;IIII)V",
                    ordinal = 0))
    private void lunaclient$crosshair(GuiGraphics g, Identifier sprite, int x, int y, int w, int h, Operation<Void> original) {
        if (ModSettings.on(Feature.CROSSHAIR)) {
            Extras.drawCrosshair(new G(g));
        } else {
            original.call(g, sprite, x, y, w, h);
        }
    }
    *///?}

    @ModifyExpressionValue(
            method = "displayScoreboardSidebar",
            at = @At(value = "INVOKE",
                    target = "Lnet/minecraft/world/scores/Objective;numberFormatOrDefault(Lnet/minecraft/network/chat/numbers/NumberFormat;)Lnet/minecraft/network/chat/numbers/NumberFormat;"))
    private NumberFormat lunaclient$hideScores(NumberFormat original) {
        return ModSettings.on(Feature.SCOREBOARD) && !ModSettings.get().scoreboardNumbers ? BlankFormat.INSTANCE : original;
    }

    /** Lần vẽ bảng điểm này có đẩy ma trận không (chỉ đẩy khi thật sự đổi cỡ — mặc định không đụng gì mỗi khung hình). */
    @Unique private boolean lunaclient$scaled;

    /** Đổi cỡ bảng điểm quanh mép phải, giữa chiều cao (đúng chỗ game đặt bảng). */
    @Inject(method = "displayScoreboardSidebar", at = @At("HEAD"))
    private void lunaclient$scoreboardScaleBegin(GuiGraphics g, Objective objective, CallbackInfo ci) {
        float s = ModSettings.on(Feature.SCOREBOARD) ? ModSettings.get().scoreboardScale / 100f : 1f;
        lunaclient$scaled = s != 1f;
        if (lunaclient$scaled) {
            G gg = new G(g);
            gg.push();
            gg.translate(gg.width(), gg.height() / 2f);
            gg.scale(s, s);
            gg.translate(-gg.width(), -gg.height() / 2f);
        }
    }

    @Inject(method = "displayScoreboardSidebar", at = @At("RETURN"))
    private void lunaclient$scoreboardScaleEnd(GuiGraphics g, Objective objective, CallbackInfo ci) {
        if (lunaclient$scaled) {
            lunaclient$scaled = false;
            new G(g).pop();
        }
    }
}
