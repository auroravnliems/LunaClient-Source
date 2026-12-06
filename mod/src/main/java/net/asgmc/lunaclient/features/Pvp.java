package net.asgmc.lunaclient.features;

import net.asgmc.lunaclient.compat.Chat;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayConnectionEvents;
import net.fabricmc.fabric.api.event.player.AttackEntityCallback;
import net.minecraft.ChatFormatting;
import net.minecraft.client.Minecraft;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.MutableComponent;
import net.minecraft.network.protocol.game.ClientboundDamageEventPacket;
import net.minecraft.world.InteractionResult;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.EntityHitResult;
import net.minecraft.world.phys.Vec3;

/**
 * Số liệu PvP lấy từ gói tin server gửi (không đoán, không gửi thêm gì lên server):
 * combo + khoảng cách đánh (đòn của mình được server xác nhận gây sát thương), số Totem đối thủ đã nổ.
 */
public final class Pvp {
    private Pvp() {}

    /** Combo / reach biến mất khỏi HUD sau khoảng này (ms). */
    public static final long SHOW_MS = 2500;
    /** Đòn đánh chỉ được tính nếu server xác nhận trong khoảng này (ms). */
    private static final long CONFIRM_MS = 1000;

    private static int pendingTarget = -1;
    private static double pendingReach;
    private static long pendingAt;

    public static int combo;
    public static long comboAt;
    public static double reach = -1;
    public static long reachAt;

    public static final class Pops {
        public final String name;
        public int count;
        public long at;

        Pops(String name) {
            this.name = name;
        }
    }

    private static final Map<UUID, Pops> POPS = new HashMap<>();

    public static void init() {
        AttackEntityCallback.EVENT.register((player, level, hand, entity, hit) -> {
            if (level.isClientSide() && player == Minecraft.getInstance().player) {
                onAttack(player, entity);
            }
            return InteractionResult.PASS;
        });
        ClientPlayConnectionEvents.DISCONNECT.register((handler, mc) -> reset());
        ClientPlayConnectionEvents.JOIN.register((handler, sender, mc) -> reset());
    }

    private static void reset() {
        POPS.clear();
        combo = 0;
        reach = -1;
        pendingTarget = -1;
    }

    private static void onAttack(Player player, Entity target) {
        Vec3 eye = player.getEyePosition();
        Vec3 point = null;
        if (Minecraft.getInstance().hitResult instanceof EntityHitResult ehr && ehr.getEntity() == target) {
            point = ehr.getLocation();
        }
        if (point == null) {
            AABB box = target.getBoundingBox();
            point = new Vec3(
                    Math.clamp(eye.x, box.minX, box.maxX), Math.clamp(eye.y, box.minY, box.maxY), Math.clamp(eye.z, box.minZ, box.maxZ));
        }
        pendingTarget = target.getId();
        pendingReach = eye.distanceTo(point);
        pendingAt = System.currentTimeMillis();
    }

    /** Server báo một thực thể vừa nhận sát thương. */
    public static void onDamage(ClientboundDamageEventPacket p) {
        Minecraft mc = Minecraft.getInstance();
        if (mc.player == null) {
            return;
        }
        long now = System.currentTimeMillis();
        int self = mc.player.getId();
        if (p.entityId() == self) {
            combo = 0;
            return;
        }
        if (p.sourceCauseId() == self && p.entityId() == pendingTarget && now - pendingAt < CONFIRM_MS) {
            combo = now - comboAt < SHOW_MS ? combo + 1 : 1;
            comboAt = now;
            reach = pendingReach;
            reachAt = now;
            pendingTarget = -1;
            Entity target = mc.level == null ? null : mc.level.getEntity(p.entityId());
            if (target != null) {
                Extras.onConfirmedHit(target);
            }
        }
    }

    /** Sự kiện thực thể: 35 = nổ Totem, 3 = chết. */
    public static void onEntityEvent(Entity e, byte id) {
        if (!(e instanceof Player pl)) {
            return;
        }
        if (id == 3) {
            POPS.remove(pl.getUUID());
            return;
        }
        if (id != 35) {
            return;
        }
        Pops p = POPS.computeIfAbsent(pl.getUUID(), u -> new Pops(pl.getName().getString()));
        p.count++;
        p.at = System.currentTimeMillis();
        Minecraft mc = Minecraft.getInstance();
        if (pl != mc.player && ModSettings.on(Feature.TOTEM_POPS) && ModSettings.get().totemChat && mc.gui != null) {
            Chat.say(Component.literal("☾ ")
                    .withStyle(ChatFormatting.LIGHT_PURPLE)
                    .append(Component.literal(p.name).withStyle(ChatFormatting.WHITE))
                    .append(Component.literal(" đã nổ " + p.count + " Totem").withStyle(ChatFormatting.GRAY)));
        }
    }

    /** Thêm máu (Máu trên tên) và số Totem đã nổ (Đếm Totem) vào tên trên đầu người chơi khác. */
    public static Component decorateName(LivingEntity e, Component name) {
        if (e == Minecraft.getInstance().player) {
            return name;
        }
        MutableComponent out = null;
        if (ModSettings.on(Feature.NAMETAG_HEALTH)) {
            float hp = e.getHealth() + e.getAbsorptionAmount();
            float max = Math.max(1f, e.getMaxHealth());
            ChatFormatting c = hp > max * 0.6f ? ChatFormatting.GREEN : hp > max * 0.3f ? ChatFormatting.YELLOW : ChatFormatting.RED;
            // Thay String.format (chạy mỗi người chơi mỗi khung hình): làm tròn tới 0,1 rồi ghép tay, ra đúng chuỗi cũ.
            long tenths = Math.round((double) (hp / 2f) * 10.0);
            out = name.copy().append(Component.literal(" " + tenths / 10 + "." + tenths % 10 + "❤").withStyle(c));
        }
        int n = ModSettings.on(Feature.TOTEM_POPS) ? pops(e.getUUID()) : 0;
        if (n > 0) {
            out = (out == null ? name.copy() : out).append(Component.literal(" -" + n).withStyle(ChatFormatting.GOLD));
        }
        return out == null ? name : out;
    }

    public static int pops(UUID id) {
        Pops p = POPS.get(id);
        return p == null ? 0 : p.count;
    }

    /** Những người đã nổ Totem gần đây (mới nhất trước), dùng cho ô HUD. */
    public static List<Pops> recentPops(long withinMs) {
        long cut = System.currentTimeMillis() - withinMs;
        List<Pops> out = new ArrayList<>();
        for (Pops p : POPS.values()) {
            if (p.at >= cut) {
                out.add(p);
            }
        }
        out.sort((a, b) -> Long.compare(b.at, a.at));
        return out;
    }
}
