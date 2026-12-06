package net.asgmc.lunaclient.mixin;

//? if >=26.2 {
/*import net.asgmc.lunaclient.screen.LunaTitleScreen;
import net.minecraft.client.gui.Gui;
import net.minecraft.client.gui.screens.Screen;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.ModifyVariable;

/^* 26.2+: quản lý màn hình nằm ở Gui (bản cũ: MinecraftMixin) — thay màn hình chính của game bằng màn hình LunaClient. ^/
@Mixin(Gui.class)
public abstract class GuiScreenMixin {
    @ModifyVariable(method = "setScreen", at = @At("HEAD"), argsOnly = true)
    private Screen lunaclient$replaceTitle(Screen screen) {
        return LunaTitleScreen.swap(screen);
    }
}
*///?}
