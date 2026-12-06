package net.asgmc.lunaclient.mixin;

import net.asgmc.lunaclient.DevShot;
import net.asgmc.lunaclient.Pins;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.screens.multiplayer.JoinMultiplayerScreen;
import net.minecraft.client.gui.screens.multiplayer.ServerSelectionList;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Chọn server đã ghim thì nút Sửa / Xoá bị khoá. */
@Mixin(JoinMultiplayerScreen.class)
public abstract class JoinMultiplayerScreenMixin {
    @Shadow private Button editButton;
    @Shadow private Button deleteButton;
    @Shadow protected ServerSelectionList serverSelectionList;

    @Inject(method = "onSelectedChange", at = @At("TAIL"))
    private void lunaclient$lockButtons(CallbackInfo ci) {
        if (this.serverSelectionList.getSelected() instanceof ServerSelectionList.OnlineServerEntry entry
                && Pins.isPinned(entry.getServerData())) {
            this.editButton.active = false;
            this.deleteButton.active = false;
        }
    }

    @Inject(method = "tick", at = @At("TAIL"))
    private void lunaclient$devShot(CallbackInfo ci) {
        DevShot.onMultiplayerTick();
    }
}
