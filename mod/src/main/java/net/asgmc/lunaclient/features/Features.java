package net.asgmc.lunaclient.features;

import net.asgmc.lunaclient.compat.Keys;
import net.asgmc.lunaclient.compat.Mc;
import com.mojang.blaze3d.platform.InputConstants;
import java.util.ArrayDeque;
import java.util.Deque;
import net.asgmc.lunaclient.LunaClientMod;
import net.asgmc.lunaclient.screen.LunaOverlayScreen;
import net.fabricmc.loader.api.FabricLoader;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.minecraft.client.CameraType;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.resources.Identifier;
import net.minecraft.util.Mth;

/** Trạng thái chạy của các tính năng: phím tắt, zoom, freelook, CPS. */
public final class Features {
    private Features() {}

    private static final Keys.Group CATEGORY = Keys.group("main");
    public static KeyMapping menuKey;
    public static KeyMapping zoomKey;
    public static KeyMapping freelookKey;
    public static KeyMapping fullbrightKey;

    public static void init() {
        menuKey = Keys.register("key.lunaclient.menu", InputConstants.KEY_RSHIFT, CATEGORY);
        zoomKey = Keys.register("key.lunaclient.zoom", InputConstants.KEY_C, CATEGORY);
        freelookKey = Keys.register("key.lunaclient.freelook", InputConstants.KEY_LALT, CATEGORY);
        fullbrightKey = Keys.register("key.lunaclient.fullbright", InputConstants.UNKNOWN.getValue(), CATEGORY);
        ClientTickEvents.END_CLIENT_TICK.register(Features::tick);
    }

    private static void tick(Minecraft mc) {
        while (menuKey.consumeClick()) {
            if (Mc.screen() == null) {
                Mc.setScreen(new LunaOverlayScreen());
            }
        }
        while (fullbrightKey.consumeClick()) {
            if (!ModSettings.blockedByServer(Feature.FULLBRIGHT)) {
                ModSettings.get().toggle(Feature.FULLBRIGHT);
            }
        }
        yieldZoomKey(mc);
        updateFreelook(mc);
    }

    // ------------------------------------------------------------------ Zoom

    /** Zoomify (có sẵn trong Fabulously Optimized) cũng zoom bằng phím C → Zoom của mod nhường phím cho nó. */
    public static final boolean ZOOMIFY = FabricLoader.getInstance().isModLoaded("zoomify");
    private static boolean zoomKeyChecked;

    /**
     * Một lần sau khi đã đọc options.txt: có Zoomify mà phím zoom của mod vẫn là C thì bỏ gán (hai phím trùng thì bản cũ chỉ
     * nhận một, bản mới zoom chồng hai lần). Gỡ Zoomify thì trả lại C nếu chính mod đã bỏ gán.
     */
    private static void yieldZoomKey(Minecraft mc) {
        if (zoomKeyChecked) {
            return;
        }
        zoomKeyChecked = true;
        ModSettings s = ModSettings.get();
        InputConstants.Key c = InputConstants.Type.KEYSYM.getOrCreate(InputConstants.KEY_C);
        if (ZOOMIFY && zoomKey.saveString().equals(c.getName())) {
            zoomKey.setKey(InputConstants.UNKNOWN);
            s.zoomKeyYielded = true;
        } else if (!ZOOMIFY && s.zoomKeyYielded && zoomKey.isUnbound()) {
            zoomKey.setKey(c);
            s.zoomKeyYielded = false;
        } else {
            return;
        }
        KeyMapping.resetMapping();
        mc.options.save();
        s.save();
        LunaClientMod.LOGGER.info("Zoom: {}", ZOOMIFY ? "nhường phím C cho Zoomify" : "trả lại phím C (đã gỡ Zoomify)");
    }

    private static float zoom = 1f;
    private static long lastFrame;

    public static boolean zooming() {
        Minecraft mc = Minecraft.getInstance();
        return ModSettings.on(Feature.ZOOM) && zoomKey != null && zoomKey.isDown() && Mc.screen() == null && mc.player != null;
    }

    /** Hệ số chia FOV hiện tại (1 = không zoom), có làm mượt theo thời gian thực. */
    public static float zoomDivisor() {
        float target = zooming() ? ModSettings.get().zoomFactor : 1f;
        long now = System.nanoTime();
        float dt = lastFrame == 0 ? 0.016f : Math.min(0.1f, (now - lastFrame) / 1e9f);
        lastFrame = now;
        if (!ModSettings.get().smoothZoom) {
            zoom = target;
        } else {
            float a = 1f - (float) Math.exp(-dt * 14f);
            zoom += (target - zoom) * a;
            if (Math.abs(zoom - target) < 0.001f) {
                zoom = target;
            }
        }
        return zoom;
    }

    /** Cuộn chuột khi đang zoom: đổi mức zoom thay vì đổi ô hotbar. Trả về true nếu đã xử lý. */
    public static boolean onScroll(double amount) {
        if (!zooming() || amount == 0) {
            return false;
        }
        ModSettings s = ModSettings.get();
        s.zoomFactor = Mth.clamp(s.zoomFactor * (amount > 0 ? 1.15f : 1f / 1.15f), 1.5f, 50f);
        s.save();
        return true;
    }

    /** Chuột chậm lại theo mức zoom để ngắm dễ hơn. */
    public static double mouseScale() {
        return zoom > 1.01f ? 1.0 / zoom : 1.0;
    }

    // -------------------------------------------------------------- Freelook

    private static boolean freelook;
    private static CameraType savedCamera;
    public static float lookYaw;
    public static float lookPitch;

    public static boolean freelooking() {
        return freelook;
    }

    private static void updateFreelook(Minecraft mc) {
        boolean want = ModSettings.on(Feature.FREELOOK) && freelookKey.isDown() && mc.player != null && Mc.screen() == null;
        if (want && !freelook) {
            freelook = true;
            lookYaw = mc.player.getYRot();
            lookPitch = mc.player.getXRot();
            savedCamera = mc.options.getCameraType();
            if (savedCamera.isFirstPerson()) {
                mc.options.setCameraType(CameraType.THIRD_PERSON_BACK);
            }
        } else if (!want && freelook) {
            freelook = false;
            if (savedCamera != null) {
                mc.options.setCameraType(savedCamera);
            }
        }
    }

    /** Chuột xoay camera (không xoay nhân vật) khi đang freelook. */
    public static void freelookTurn(double dx, double dy) {
        lookYaw += (float) dx * 0.15f;
        lookPitch = Mth.clamp(lookPitch + (float) dy * 0.15f, -90f, 90f);
    }

    // ------------------------------------------------------------------- CPS

    private static final Deque<Long> LEFT = new ArrayDeque<>();
    private static final Deque<Long> RIGHT = new ArrayDeque<>();

    public static void click(int button) {
        long now = System.currentTimeMillis();
        if (button == InputConstants.MOUSE_BUTTON_LEFT) {
            LEFT.addLast(now);
        } else if (button == InputConstants.MOUSE_BUTTON_RIGHT) {
            RIGHT.addLast(now);
        }
    }

    private static int count(Deque<Long> q) {
        long cut = System.currentTimeMillis() - 1000;
        while (!q.isEmpty() && q.peekFirst() < cut) {
            q.pollFirst();
        }
        return q.size();
    }

    public static int leftCps() {
        return count(LEFT);
    }

    public static int rightCps() {
        return count(RIGHT);
    }
}
