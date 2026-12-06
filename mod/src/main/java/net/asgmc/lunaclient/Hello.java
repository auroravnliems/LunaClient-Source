package net.asgmc.lunaclient;

import com.google.gson.JsonObject;
import net.asgmc.lunaclient.compat.Screens;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayConnectionEvents;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayNetworking;
import net.fabricmc.fabric.api.networking.v1.PayloadTypeRegistry;
import net.minecraft.network.codec.ByteBufCodecs;
import net.minecraft.network.codec.StreamCodec;
import net.minecraft.network.protocol.common.custom.CustomPacketPayload;
import net.minecraft.resources.Identifier;

/**
 * Cho server biết người chơi đang dùng client (plugin LunaClientDetector ở {@code plugins/luna-detector}, placeholder
 * {@code %lunaclient_using%}). Hai dấu hiệu:
 * <ol>
 *   <li>Đăng ký nhận kênh {@code lunaclient:hello} → client tự báo kênh này trong {@code minecraft:register}.</li>
 *   <li>Khi server cũng đăng ký kênh đó (plugin đã cài), gửi một gói JSON {@code {brand, brandName, version, mc}}
 *       (chuỗi UTF-8 có độ dài VarInt đứng trước) — mỗi lần vào server, kể cả chuyển server sau proxy Velocity.</li>
 * </ol>
 * Server không cài plugin thì không gửi gì (Fabric chỉ gửi khi server nhận kênh này).
 */
public final class Hello {
    private Hello() {}

    public record Payload(String json) implements CustomPacketPayload {
        public static final Type<Payload> TYPE = new Type<>(Identifier.fromNamespaceAndPath(LunaClientMod.ID, "hello"));
        public static final StreamCodec<io.netty.buffer.ByteBuf, Payload> CODEC =
                ByteBufCodecs.STRING_UTF8.map(Payload::new, Payload::json);

        @Override
        public Type<? extends CustomPacketPayload> type() {
            return TYPE;
        }
    }

    /** Đã gửi cho kết nối hiện tại chưa (vào server mới / chuyển server qua proxy thì gửi lại). */
    private static volatile boolean sent;

    public static void init() {
        try {
            //? if >=26.1 {
            /*PayloadTypeRegistry.serverboundPlay().register(Payload.TYPE, Payload.CODEC);
            PayloadTypeRegistry.clientboundPlay().register(Payload.TYPE, Payload.CODEC);
            *///?} else {
            PayloadTypeRegistry.playC2S().register(Payload.TYPE, Payload.CODEC);
            PayloadTypeRegistry.playS2C().register(Payload.TYPE, Payload.CODEC);
            //?}
            // Không cần xử lý gói từ server — chỉ để kênh xuất hiện trong danh sách client đăng ký.
            ClientPlayNetworking.registerGlobalReceiver(Payload.TYPE, (payload, context) -> {});
        } catch (Exception e) {
            LunaClientMod.LOGGER.warn("Không đăng ký được kênh lunaclient:hello: {}", e.toString());
            return;
        }
        ClientPlayConnectionEvents.JOIN.register((handler, sender, client) -> sent = false);
        ClientPlayConnectionEvents.DISCONNECT.register((handler, client) -> sent = false);
        // Danh sách kênh của server đến sau JOIN một chút → kiểm tra mỗi tick tới khi gửi được.
        ClientTickEvents.END_CLIENT_TICK.register(client -> {
            if (sent || client.getConnection() == null || !ClientPlayNetworking.canSend(Payload.TYPE)) {
                return;
            }
            sent = true;
            LunaConfig cfg = LunaConfig.get();
            JsonObject o = new JsonObject();
            o.addProperty("brand", cfg.brandId);
            o.addProperty("brandName", cfg.brandName);
            o.addProperty("version", LunaClientMod.VERSION);
            o.addProperty("mc", Screens.gameVersion());
            ClientPlayNetworking.send(new Payload(o.toString()));
        });
    }
}
