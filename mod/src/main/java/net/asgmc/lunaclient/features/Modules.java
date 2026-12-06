package net.asgmc.lunaclient.features;

import com.mojang.blaze3d.platform.InputConstants;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Optional;
import net.asgmc.lunaclient.LunaClientMod;
import net.asgmc.lunaclient.compat.Keys;
import net.asgmc.lunaclient.compat.Mc;
import net.asgmc.lunaclient.compat.Packs;
import net.asgmc.lunaclient.screen.QuickplayScreen;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayConnectionEvents;
import net.fabricmc.fabric.api.event.player.AttackEntityCallback;
//? if >=1.21.9 {
import net.minecraft.client.gui.components.debug.DebugScreenEntries;
import net.minecraft.client.gui.components.debug.DebugScreenEntryStatus;
//?}
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.client.OptionInstance;
import net.minecraft.client.player.LocalPlayer;
//? if >=1.21.6 {
import net.minecraft.client.renderer.fog.FogRenderer;
//?} else if >=1.21.2 {
/*import net.minecraft.client.renderer.FogRenderer;
*///?}
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.MutableComponent;
import net.minecraft.resources.Identifier;
import net.minecraft.world.InteractionResult;
import net.minecraft.world.phys.Vec3;

/**
 * Module đợt 28/10/2026 (dùng icon mod của kit): ngồi bật sẵn, ranh giới chunk, tin nhắn nhanh, vào nhanh,
 * luyện knockback, ẩn tên. Ô HUD của các module này ở {@code hud/Widgets}.
 */
public final class Modules {
    private Modules() {}

    private static final Keys.Group CATEGORY = Keys.group("modules");
    public static final KeyMapping[] autoTextKeys = new KeyMapping[3];
    public static KeyMapping quickplayKey;

    /** Pack ánh phù phép (resourcepacks/glint_<màu>) và tên hiện trong menu. */
    public static final String[] GLINTS = {"red", "blue", "green", "gold", "pink", "white"};
    public static final String[] GLINT_NAMES = {"Đỏ", "Xanh dương", "Xanh lá", "Vàng", "Hồng", "Trắng"};
    private static final List<String> PACKS = new ArrayList<>();

    public static String glintName() {
        return GLINT_NAMES[Math.floorMod(ModSettings.get().glintColor, GLINTS.length)];
    }

    public static void init() {
        for (int i = 0; i < GLINTS.length; i++) {
            Packs.register("glint_" + GLINTS[i], "Ánh phù phép " + GLINT_NAMES[i].toLowerCase(Locale.ROOT));
            PACKS.add("glint_" + GLINTS[i]);
        }
        Packs.register("luna_sky", "Bầu trời Luna");
        PACKS.add("luna_sky");
        for (int i = 0; i < autoTextKeys.length; i++) {
            autoTextKeys[i] = Keys.register("key.lunaclient.autotext" + (i + 1), InputConstants.UNKNOWN.getValue(), CATEGORY);
        }
        quickplayKey = Keys.register("key.lunaclient.quickplay", InputConstants.UNKNOWN.getValue(), CATEGORY);
        ClientTickEvents.END_CLIENT_TICK.register(Modules::tick);
        AttackEntityCallback.EVENT.register((player, level, hand, entity, hit) -> {
            if (level.isClientSide() && player == Minecraft.getInstance().player) {
                attacks++;
                if (player.isSprinting()) {
                    sprintAttacks++;
                }
            }
            return InteractionResult.PASS;
        });
        ClientPlayConnectionEvents.JOIN.register((handler, sender, mc) -> {
            kbFrom = null;
            lastKb = -1;
            attacks = 0;
            sprintAttacks = 0;
            chunkShown = null;
        });
    }

    private static void tick(Minecraft mc) {
        syncToggleSneak(mc);
        syncChunkBorders(mc);
        syncFog();
        syncPacks();
        syncMotionBlur(mc);
        Skin3D.sync();
        trackKnockback(mc.player);
        for (int i = 0; i < autoTextKeys.length; i++) {
            while (autoTextKeys[i].consumeClick()) {
                sendAutoText(mc, ModSettings.get().autoText[i]);
            }
        }
        while (quickplayKey.consumeClick()) {
            if (ModSettings.on(Feature.QUICKPLAY) && Mc.screen() == null) {
                Mc.setScreen(new QuickplayScreen(null));
            }
        }
    }

    // ------------------------------------------------------------------ Ngồi bật sẵn

    /** Dùng tuỳ chọn "Ngồi: bật/tắt" của game; tắt module thì trả lại giá trị cũ của người chơi. */
    private static void syncToggleSneak(Minecraft mc) {
        ModSettings s = ModSettings.get();
        OptionInstance<Boolean> opt = mc.options.toggleCrouch();
        boolean on = ModSettings.on(Feature.TOGGLE_SNEAK);
        if (on && s.sneakPrev == null) {
            s.sneakPrev = opt.get();
            opt.set(true);
            s.save();
        } else if (!on && s.sneakPrev != null) {
            opt.set(s.sneakPrev);
            s.sneakPrev = null;
            s.save();
        }
    }

    // ------------------------------------------------------------------ Ranh giới chunk

    /** Trạng thái module lần trước (null = chưa đồng bộ); chỉ đổi khi bật/tắt module, F3 + G vẫn dùng bình thường. */
    private static Boolean chunkShown;

    private static void syncChunkBorders(Minecraft mc) {
        boolean want = ModSettings.on(Feature.CHUNK_BORDERS);
        if (mc.level == null || (chunkShown != null && chunkShown == want) || (chunkShown == null && !want)) {
            return;
        }
        chunkShown = want;
        //? if >=1.21.9 {
        mc.debugEntries.setStatus(DebugScreenEntries.CHUNK_BORDERS,
                want ? DebugScreenEntryStatus.ALWAYS_ON : DebugScreenEntryStatus.NEVER);
        //?} else {
        /*// Game không cho đọc trạng thái, chỉ có bật/tắt và trả về trạng thái mới.
        if (mc.debugRenderer.switchRenderChunkborder() != want) {
            mc.debugRenderer.switchRenderChunkborder();
        }
        *///?}
    }

    // ------------------------------------------------------------------ Tắt sương mù

    private static Boolean fogOff;

    /** Từ 1.21.2 game có công tắc sương mù (dành cho debug) → bật/tắt theo module; 1.21.1 xem FogRendererMixin. */
    private static void syncFog() {
        boolean want = ModSettings.on(Feature.FOG);
        if ((fogOff != null && fogOff == want) || (fogOff == null && !want)) {
            return;
        }
        fogOff = want;
        //? if >=1.21.2 {
        if (FogRenderer.toggleFog() == want) {
            FogRenderer.toggleFog();
        }
        //?}
    }

    // ------------------------------------------------------------------ Màu ánh phù phép + Bầu trời Luna

    /** Mã lựa chọn pack lần trước (-1 = chưa áp lần nào). Mã = (màu ánh phù phép + 1, 0 nếu tắt) * 2 + (bầu trời Luna ? 1 : 0). */
    private static int packsApplied = -1;

    /**
     * Bật đúng pack theo module; chỉ làm khi lựa chọn đổi (và không đang tải tài nguyên). Chạy mỗi tick nên so bằng số nguyên,
     * chỉ dựng danh sách + chuỗi khi thật sự đổi (trước đây mỗi tick đều tạo ArrayList + String.join).
     */
    private static void syncPacks() {
        boolean glint = ModSettings.on(Feature.GLINT_COLOR);
        boolean sky = ModSettings.on(Feature.LUNA_SKY);
        int glintIdx = Math.floorMod(ModSettings.get().glintColor, GLINTS.length);
        int code = (glint ? glintIdx + 1 : 0) * 2 + (sky ? 1 : 0);
        if (code == packsApplied || Mc.overlay() != null) {
            return;
        }
        packsApplied = code;
        List<String> want = new ArrayList<>();
        if (glint) {
            want.add("glint_" + GLINTS[glintIdx]);
        }
        if (sky) {
            want.add("luna_sky");
        }
        Packs.apply(PACKS, want);
    }

    // ------------------------------------------------------------------ Motion blur

    /** Có Motion blur ở bản game này không (cần target giữ khung cũ của hiệu ứng hậu kỳ, có từ 1.21.6). */
    //? if >=1.21.6 {
    public static final boolean MOTION_BLUR_SUPPORTED = true;
    //?} else {
    /*public static final boolean MOTION_BLUR_SUPPORTED = false;
    *///?}

    //? if >=26.3 {
    /*private static final String BLUR_KIND = "c";
    *///?} else if >=1.21.9 {
    private static final String BLUR_KIND = "b";
    //?} else {
    /*private static final String BLUR_KIND = "a";
    *///?}

    private static final Identifier[] BLUR = new Identifier[5];

    static {
        for (int i = 0; i < BLUR.length; i++) {
            BLUR[i] = Identifier.fromNamespaceAndPath(LunaClientMod.ID, "motion_blur_" + BLUR_KIND + (i + 1));
        }
    }

    private static boolean isBlur(Identifier id) {
        for (Identifier b : BLUR) {
            if (b.equals(id)) {
                return true;
            }
        }
        return false;
    }

    /**
     * Bật/tắt hiệu ứng hậu kỳ motion_blur_* (assets/lunaclient/post_effect) theo mức độ mạnh; nhường hiệu ứng của game khi
     * đang xem qua mob. Đổi mức = thay hiệu ứng (khung cũ được xoá, vệt mờ bắt đầu lại — không nhận ra được).
     */
    private static void syncMotionBlur(Minecraft mc) {
        if (mc.level == null) {
            return;
        }
        boolean on = ModSettings.on(Feature.MOTION_BLUR);
        Identifier want = BLUR[Math.max(1, Math.min(5, ModSettings.get().motionBlurStrength)) - 1];
        //? if >=26.3 {
        /*var requested = mc.gameRenderer.getRequestedPostEffects();
        for (Identifier b : BLUR) {
            if (!(on && b.equals(want))) {
                requested.remove(b);
            }
        }
        if (on && !requested.contains(want)) {
            requested.add(want);
        }
        *///?} else if >=1.21.6 {
        Identifier current = mc.gameRenderer.currentPostEffect();
        if (on && (current == null || (isBlur(current) && !want.equals(current)))) {
            ((net.asgmc.lunaclient.mixin.GameRendererAccessor) mc.gameRenderer).lunaclient$setPostEffect(want);
        } else if (!on && current != null && isBlur(current)) {
            mc.gameRenderer.clearPostEffect();
        }
        //?}
    }

    // ------------------------------------------------------------------ Tin nhắn nhanh

    private static void sendAutoText(Minecraft mc, String text) {
        if (!ModSettings.on(Feature.AUTO_TEXT) || mc.player == null || mc.getConnection() == null || text == null
                || text.isBlank()) {
            return;
        }
        String t = text.strip();
        if (t.startsWith("/")) {
            mc.getConnection().sendCommand(t.substring(1));
        } else {
            mc.getConnection().sendChat(t);
        }
    }

    // ------------------------------------------------------------------ Luyện knockback

    private static Vec3 kbFrom;
    private static int kbTicks;
    private static double lastKb = -1;
    private static int attacks;
    private static int sprintAttacks;

    /** Bị đánh: ghi chỗ đứng; khi chạm đất (hoặc sau 2 giây) đo quãng văng theo phương ngang. */
    private static void trackKnockback(LocalPlayer p) {
        if (p == null || !ModSettings.on(Feature.KNOCKBACK)) {
            kbFrom = null;
            return;
        }
        if (p.hurtTime > 0 && p.hurtTime == p.hurtDuration) {
            kbFrom = p.position();
            kbTicks = 0;
            return;
        }
        if (kbFrom != null && (++kbTicks > 40 || (kbTicks > 2 && p.onGround()))) {
            Vec3 now = p.position();
            lastKb = Math.hypot(now.x - kbFrom.x, now.z - kbFrom.z);
            kbFrom = null;
        }
    }

    /** Dòng HUD: quãng văng lần trước + tỉ lệ đòn đánh khi đang chạy (W-tap đúng thì đòn nào cũng đang chạy). */
    public static String knockbackText() {
        String kb = lastKb < 0 ? "KB —" : String.format(java.util.Locale.ROOT, "KB %.1f khối", lastKb);
        return attacks == 0 ? kb : kb + " · chạy khi đánh " + sprintAttacks + "/" + attacks;
    }

    // ------------------------------------------------------------------ Ẩn tên

    /** Thay tên của bạn trong một dòng chữ bằng tên giả (giữ màu / sự kiện bấm của từng đoạn). */
    public static Component hideNick(Component text) {
        if (!ModSettings.on(Feature.NICK_HIDER)) {
            return text;
        }
        String name = Minecraft.getInstance().getUser().getName();
        if (name == null || name.isEmpty() || !text.getString().contains(name)) {
            return text;
        }
        String nick = ModSettings.get().nickName;
        MutableComponent out = Component.empty();
        text.visit((style, part) -> {
            out.append(Component.literal(part.replace(name, nick)).setStyle(style));
            return Optional.empty();
        }, net.minecraft.network.chat.Style.EMPTY);
        return out;
    }
}
