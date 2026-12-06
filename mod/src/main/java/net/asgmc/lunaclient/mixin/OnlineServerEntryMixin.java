package net.asgmc.lunaclient.mixin;

import net.asgmc.lunaclient.Pins;
import net.asgmc.lunaclient.compat.G;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.screens.multiplayer.ServerSelectionList;
import net.minecraft.client.multiplayer.ServerData;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Dòng server trong màn hình Multiplayer: hiện nhãn "★ Ghim" và chặn nút mũi tên đổi chỗ. */
@Mixin(ServerSelectionList.OnlineServerEntry.class)
public abstract class OnlineServerEntryMixin {
    @Shadow @Final private ServerData serverData;

    @Inject(method = "swap", at = @At("HEAD"), cancellable = true)
    private void lunaclient$lockMove(int a, int b, CallbackInfo ci) {
        if (Math.min(a, b) < Pins.count()) {
            ci.cancel();
        }
    }

    //? if >=1.21.9 {
    @Inject(method = "renderContent", at = @At("TAIL"))
    private void lunaclient$drawPin(GuiGraphics g, int mouseX, int mouseY, boolean hovered, float delta, CallbackInfo ci) {
        ServerSelectionList.Entry self = (ServerSelectionList.Entry) (Object) this;
        drawPin(new G(g), self.getContentX(), self.getContentY());
    }
    //?} else {
    /*@Inject(method = "render", at = @At("TAIL"))
    private void lunaclient$drawPin(GuiGraphics g, int index, int y, int x, int width, int height, int mouseX, int mouseY,
            boolean hovered, float delta, CallbackInfo ci) {
        drawPin(new G(g), x, y);
    }
    *///?}

    /** Nhãn "★ Ghim" sau tên server (x, y = góc trái trên của nội dung dòng). */
    private void drawPin(G g, int x, int y) {
        if (!Pins.isPinned(this.serverData)) {
            return;
        }
        var font = Minecraft.getInstance().font;
        g.text(font, "★ Ghim", x + 35 + font.width(this.serverData.name) + 6, y + 1, 0xFFFFC94A, true);
    }
}
