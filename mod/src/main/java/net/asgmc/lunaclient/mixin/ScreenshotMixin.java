package net.asgmc.lunaclient.mixin;

import com.mojang.blaze3d.pipeline.RenderTarget;
import java.io.File;
import java.util.function.Consumer;
import net.asgmc.lunaclient.features.Extras;
import net.minecraft.client.Screenshot;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Copy ảnh chụp: mỗi lần chụp (F2) thì đợi file mới xuất hiện rồi copy vào clipboard. */
@Mixin(Screenshot.class)
public abstract class ScreenshotMixin {
    //? if >=1.21.6 {
    @Inject(method = "grab(Ljava/io/File;Ljava/lang/String;Lcom/mojang/blaze3d/pipeline/RenderTarget;ILjava/util/function/Consumer;)V",
            at = @At("HEAD"))
    private static void lunaclient$copy(File gameDir, String name, RenderTarget target, int downscale, Consumer<Component> done,
            CallbackInfo ci) {
    //?} else {
    /*@Inject(method = "grab(Ljava/io/File;Ljava/lang/String;Lcom/mojang/blaze3d/pipeline/RenderTarget;Ljava/util/function/Consumer;)V",
            at = @At("HEAD"))
    private static void lunaclient$copy(File gameDir, String name, RenderTarget target, Consumer<Component> done, CallbackInfo ci) {
    *///?}
        Extras.copyLatestScreenshot(gameDir);
    }
}
