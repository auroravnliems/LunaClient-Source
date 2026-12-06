package net.asgmc.lunaclient.mixin;

import net.asgmc.lunaclient.features.Pvp;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ClientPacketListener;
import net.minecraft.network.protocol.game.ClientboundDamageEventPacket;
import net.minecraft.network.protocol.game.ClientboundEntityEventPacket;
import net.minecraft.world.entity.Entity;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Nghe gói tin sát thương / sự kiện thực thể cho combo, khoảng cách đánh, đếm Totem (chỉ đọc). */
@Mixin(ClientPacketListener.class)
public abstract class ClientPacketListenerMixin {
    // TAIL: chỉ chạy trên luồng game (lần gọi đầu từ luồng mạng bị chuyển luồng trước khi tới đây).
    @Inject(method = "handleDamageEvent", at = @At("TAIL"))
    private void lunaclient$damage(ClientboundDamageEventPacket packet, CallbackInfo ci) {
        Pvp.onDamage(packet);
    }

    @Inject(method = "handleEntityEvent", at = @At("TAIL"))
    private void lunaclient$entityEvent(ClientboundEntityEventPacket packet, CallbackInfo ci) {
        Minecraft mc = Minecraft.getInstance();
        if (mc.level != null) {
            Entity e = packet.getEntity(mc.level);
            if (e != null) {
                Pvp.onEntityEvent(e, packet.getEventId());
            }
        }
    }
}
