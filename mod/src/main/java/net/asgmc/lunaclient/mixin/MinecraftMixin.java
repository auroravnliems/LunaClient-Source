package net.asgmc.lunaclient.mixin;

import net.asgmc.lunaclient.DevShot;
import net.minecraft.client.Minecraft;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;
//? if <26.2 {
import net.asgmc.lunaclient.screen.LunaTitleScreen;
import net.minecraft.client.gui.screens.Screen;
import org.spongepowered.asm.mixin.injection.ModifyVariable;
//?}

/**
 * Mọi chỗ game mở màn hình chính (khởi động, thoát server, thoát thế giới, setScreen(null) ở menu) đều chuyển sang
 * màn hình LunaClient. 26.2 chuyển setScreen sang Gui → xem GuiScreenMixin.
 */
@Mixin(Minecraft.class)
public abstract class MinecraftMixin {
    //? if <26.2 {
    @ModifyVariable(method = "setScreen", at = @At("HEAD"), argsOnly = true)
    private Screen lunaclient$replaceTitle(Screen screen) {
        return LunaTitleScreen.swap(screen);
    }
    //?}

    @Inject(method = "tick", at = @At("TAIL"))
    private void lunaclient$devShot(CallbackInfo ci) {
        DevShot.onClientTick();
    }
}
