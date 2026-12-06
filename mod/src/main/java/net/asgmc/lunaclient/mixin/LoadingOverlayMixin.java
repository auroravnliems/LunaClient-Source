package net.asgmc.lunaclient.mixin;

import com.llamalad7.mixinextras.injector.ModifyExpressionValue;
import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
//? if >=1.21.6
import com.mojang.blaze3d.pipeline.RenderPipeline;
import net.asgmc.lunaclient.DevShot;
import net.asgmc.lunaclient.compat.G;
import net.asgmc.lunaclient.features.Feature;
import net.asgmc.lunaclient.features.ModSettings;
import net.asgmc.lunaclient.screen.LunaLoading;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.screens.LoadingOverlay;
import net.minecraft.resources.Identifier;
import net.minecraft.server.packs.resources.ReloadInstance;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.Unique;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * Màn hình tải Luna ({@link LunaLoading}) thay logo Mojang. Không huỷ hàm vẽ gốc (nó còn lo mờ dần, báo tải xong, đóng
 * overlay — 1.21.10 chuyển một phần sang tick()), chỉ: đổi màu nền gốc (3 lần đọc {@code BRAND_BACKGROUND}: 2 lớp phủ +
 * lệnh xoá màn hình), bỏ 2 lần blit logo và thanh tải gốc, rồi vẽ phần Luna ở cuối.
 * Trường và chữ ký giống nhau ở cả 10 bản (soi javap 28/11/2026); chỉ đổi: render → extractRenderState (26.1),
 * drawProgressBar → extractProgressBar (26.1), kiểu tham số của blit (3 nhánh như GuiMixin).
 */
@Mixin(LoadingOverlay.class)
public abstract class LoadingOverlayMixin {
    //? if >=26.1 {
    /*private static final String RENDER = "extractRenderState";
    private static final String BAR = "extractProgressBar";
    *///?} else {
    private static final String RENDER = "render";
    private static final String BAR = "drawProgressBar";
    //?}

    @Shadow @Final private ReloadInstance reload;
    @Shadow @Final private boolean fadeIn;
    @Shadow private float currentProgress;
    @Shadow private long fadeOutStart;
    @Shadow private long fadeInStart;

    @Unique
    private static boolean lunaclient$on() {
        return ModSettings.on(Feature.LOADING_SCREEN);
    }

    @ModifyExpressionValue(method = RENDER, at = @At(value = "INVOKE", target = "Ljava/util/function/IntSupplier;getAsInt()I"))
    private int lunaclient$background(int original) {
        return lunaclient$on() ? LunaLoading.background() : original;
    }

    //? if >=1.21.6 {
    @WrapOperation(method = RENDER, at = @At(value = "INVOKE",
            target = "Lnet/minecraft/client/gui/GuiGraphics;blit(Lcom/mojang/blaze3d/pipeline/RenderPipeline;Lnet/minecraft/resources/Identifier;IIFFIIIIIII)V"))
    private void lunaclient$logo(GuiGraphics g, RenderPipeline pipeline, Identifier tex, int x, int y, float u, float v, int w, int h,
            int uw, int vh, int tw, int th, int color, Operation<Void> original) {
        if (!lunaclient$on()) {
            original.call(g, pipeline, tex, x, y, u, v, w, h, uw, vh, tw, th, color);
        }
    }
    //?} else if >=1.21.2 {
    /*@WrapOperation(method = RENDER, at = @At(value = "INVOKE",
            target = "Lnet/minecraft/client/gui/GuiGraphics;blit(Ljava/util/function/Function;Lnet/minecraft/resources/Identifier;IIFFIIIIIII)V"))
    private void lunaclient$logo(GuiGraphics g, java.util.function.Function<Identifier, net.minecraft.client.renderer.RenderType> type,
            Identifier tex, int x, int y, float u, float v, int w, int h, int uw, int vh, int tw, int th, int color,
            Operation<Void> original) {
        if (!lunaclient$on()) {
            original.call(g, type, tex, x, y, u, v, w, h, uw, vh, tw, th, color);
        }
    }
    *///?} else {
    /*@WrapOperation(method = RENDER, at = @At(value = "INVOKE",
            target = "Lnet/minecraft/client/gui/GuiGraphics;blit(Lnet/minecraft/resources/Identifier;IIIIFFIIII)V"))
    private void lunaclient$logo(GuiGraphics g, Identifier tex, int x, int y, int w, int h, float u, float v, int uw, int vh,
            int tw, int th, Operation<Void> original) {
        if (!lunaclient$on()) {
            original.call(g, tex, x, y, w, h, u, v, uw, vh, tw, th);
        }
    }
    *///?}

    @Inject(method = BAR, at = @At("HEAD"), cancellable = true)
    private void lunaclient$bar(CallbackInfo ci) {
        if (lunaclient$on()) {
            ci.cancel();
        }
    }

    @Inject(method = RENDER, at = @At("RETURN"))
    private void lunaclient$draw(GuiGraphics g, int mouseX, int mouseY, float delta, CallbackInfo ci) {
        if (!lunaclient$on()) {
            return;
        }
        // Cùng công thức mờ dần với hàm gốc (Util.getMillis = nanoTime / 1e6): mờ ra 1 s sau khi tải xong, hiện dần 0,5 s
        // khi tải lại trong lúc chơi.
        long now = System.nanoTime() / 1_000_000L;
        float out = fadeOutStart > -1L ? (now - fadeOutStart) / 1000f : -1f;
        float in = fadeInStart > -1L ? (now - fadeInStart) / 500f : -1f;
        float a;
        if (out >= 1f) {
            a = 1f - Math.min(1f, out - 1f);
        } else if (fadeIn) {
            a = Math.max(0f, Math.min(1f, in));
        } else {
            a = 1f;
        }
        float bar = out >= 0f ? 1f - Math.min(1f, out) : 1f;
        if (reload.isDone()) {
            LunaLoading.markLoaded();
        }
        LunaLoading.draw(new G(g), a, bar, currentProgress);
        DevShot.onLoadingFrame(a, currentProgress);
    }
}
