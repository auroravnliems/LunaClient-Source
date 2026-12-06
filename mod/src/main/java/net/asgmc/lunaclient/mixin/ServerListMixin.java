package net.asgmc.lunaclient.mixin;

import java.util.List;
import net.asgmc.lunaclient.Pins;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.multiplayer.ServerList;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Ghim server ở tầng dữ liệu: luôn đứng đầu sau khi đọc file, không đổi chỗ, sửa hay xoá được. */
@Mixin(ServerList.class)
public abstract class ServerListMixin {
    @Shadow @Final private List<ServerData> serverList;

    @Inject(method = "load", at = @At("TAIL"))
    private void lunaclient$pinAfterLoad(CallbackInfo ci) {
        Pins.enforce(this.serverList);
    }

    @Inject(method = "swap", at = @At("HEAD"), cancellable = true)
    private void lunaclient$lockSwap(int a, int b, CallbackInfo ci) {
        if (Math.min(a, b) < Pins.count()) {
            ci.cancel();
        }
    }

    @Inject(method = "remove", at = @At("HEAD"), cancellable = true)
    private void lunaclient$lockRemove(ServerData data, CallbackInfo ci) {
        if (Pins.isPinned(data)) {
            ci.cancel();
        }
    }

    @Inject(method = "replace", at = @At("HEAD"), cancellable = true)
    private void lunaclient$lockReplace(int index, ServerData data, CallbackInfo ci) {
        if (index < Pins.count()) {
            ci.cancel();
        }
    }
}
