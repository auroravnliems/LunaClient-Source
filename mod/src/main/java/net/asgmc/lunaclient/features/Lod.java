package net.asgmc.lunaclient.features;

import java.util.Locale;
import java.util.concurrent.ThreadLocalRandom;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.minecraft.client.Minecraft;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.phys.Vec3;

/**
 * Giảm chi tiết theo khoảng cách + tự co khi tụt FPS (người dùng 28/11/2026: tụt FPS trong công trình khép kín, tụt
 * nặng hơn khi quái và người chơi đánh nhau ra rất nhiều hạt — Lunar không bị).
 *
 * <p><b>Hạt</b> ({@link Feature#PARTICLE_OPT}): server (MythicMobs, plugin hiệu ứng) hay gửi hạt "ép hiện" — bỏ qua giới
 * hạn 32 khối của game — mỗi gói hàng trăm hạt. Ở đây mọi hạt đi qua {@code ParticleEngine.createParticle/add}
 * ({@code ParticleEngineMixin}):
 * <ul>
 *   <li>trần tổng số hạt đang sống ({@link ModSettings#particleLimit} × hệ số);</li>
 *   <li>gần hơn {@link #NEAR} khối: giữ hết; xa dần thì thưa dần tuyến tính tới {@link ModSettings#particleDistance} thì bỏ;</li>
 *   <li>sau lưng (ngoài tầm nhìn) và xa hơn 6 khối: chỉ giữ 30%.</li>
 * </ul>
 *
 * <p><b>Hệ số tự co</b> ({@link #scale()}, 0,4–1): mỗi tick so FPS (trung bình trượt) với {@link ModSettings#lodTargetFps};
 * thấp hơn thì co nhanh, cao hơn thì nới chậm — khoảng cách vẽ vật trang trí ({@link EntityOpt}) và trần/khoảng cách hạt
 * nhân với hệ số này. Tắt "Tự giảm khi tụt FPS" thì hệ số luôn 1.
 *
 * <p>Chạy trên luồng vẽ/luồng chính của client — chỉ phép tính rẻ, không cấp phát mỗi hạt.
 */
public final class Lod {
    private Lod() {}

    /** Gần hơn khoảng này (khối) luôn giữ đủ hạt — hạt của trận đánh trước mặt không bao giờ bị cắt. */
    static final double NEAR = 12;
    private static final double MIN_SCALE = 0.4;

    private static double scale = 1;
    private static double fpsAvg = -1;

    // Bộ đếm hạt: số đang sống đọc từ countParticles() mỗi tick + số đã thêm từ tick đó.
    private static int live;
    private static int addedSinceTick;
    private static int droppedWindow, droppedPerSec;
    private static int tickInSecond;

    // Bộ đếm vật trang trí (EntityOpt): mỗi giây chụp lại để ô chẩn đoán hiện.
    private static int decorDrawn, decorHidden, decorDrawnShown, decorHiddenShown;

    public static void init() {
        ClientTickEvents.END_CLIENT_TICK.register(mc -> tick(mc));
    }

    /** Hệ số giảm chi tiết hiện tại (1 = đủ, nhỏ hơn = đang tự co vì tụt FPS). */
    public static double scale() {
        return scale;
    }

    private static void tick(Minecraft mc) {
        ModSettings s = ModSettings.get();
        if (mc.level == null || !s.adaptiveLod) {
            scale = 1;
            fpsAvg = -1;
        } else {
            int fps = mc.getFps();
            fpsAvg = fpsAvg < 0 ? fps : fpsAvg * 0.85 + fps * 0.15;
            double target = s.lodTargetFps;
            if (fpsAvg < target * 0.9) {
                scale = Math.max(MIN_SCALE, scale - 0.04);
            } else if (fpsAvg > target * 1.15) {
                scale = Math.min(1, scale + 0.01);
            }
        }
        if (++tickInSecond >= 20) {
            tickInSecond = 0;
            droppedPerSec = droppedWindow;
            droppedWindow = 0;
            // Tổng một giây chia cho số khung hình trong giây đó = số vật mỗi khung.
            int f = Math.max(1, mc.getFps());
            decorDrawnShown = decorDrawn / f;
            decorHiddenShown = decorHidden / f;
            decorDrawn = decorHidden = 0;
        }
    }

    // ------------------------------------------------------------------ Hạt

    /** Gọi ở cuối {@code ParticleEngine.tick()} với kết quả {@code countParticles()} (chuỗi số). */
    public static void afterParticleTick(String count) {
        try {
            live = Integer.parseInt(count.trim());
        } catch (NumberFormatException e) {
            live = 0;
        }
        addedSinceTick = 0;
    }

    private static int limit() {
        return (int) Math.max(200, ModSettings.get().particleLimit * scale);
    }

    /** {@code ParticleEngine.add}: true = bỏ hạt này (đã chạm trần). */
    public static boolean dropOnAdd() {
        if (!ModSettings.on(Feature.PARTICLE_OPT)) {
            return false;
        }
        if (live + addedSinceTick >= limit()) {
            droppedWindow++;
            return true;
        }
        addedSinceTick++;
        return false;
    }

    /** {@code ParticleEngine.createParticle}: true = bỏ hạt ở vị trí này (xa / sau lưng / chạm trần). */
    public static boolean dropOnCreate(double x, double y, double z) {
        if (!ModSettings.on(Feature.PARTICLE_OPT)) {
            return false;
        }
        if (live + addedSinceTick >= limit()) {
            droppedWindow++;
            return true;
        }
        Entity cam = Minecraft.getInstance().getCameraEntity();
        if (cam == null) {
            return false;
        }
        double dx = x - cam.getX(), dy = y - cam.getEyeY(), dz = z - cam.getZ();
        double d2 = dx * dx + dy * dy + dz * dz;
        if (d2 <= NEAR * NEAR) {
            return false;
        }
        double d = Math.sqrt(d2);
        double far = Math.max(NEAR + 4, ModSettings.get().particleDistance * scale);
        if (d >= far) {
            droppedWindow++;
            return true;
        }
        double keep = 1 - (d - NEAR) / (far - NEAR);
        if (d > 6) {
            Vec3 look = cam.getViewVector(1f);
            if ((dx * look.x + dy * look.y + dz * look.z) / d < -0.1) {
                keep *= 0.3;
            }
        }
        if (ThreadLocalRandom.current().nextDouble() >= keep) {
            droppedWindow++;
            return true;
        }
        return false;
    }

    // --------------------------------------------------------- Vật trang trí

    /** {@link EntityOpt}: đếm một vật trang trí được vẽ (false) / bị bỏ (true) ở khung hình này. */
    static void countDecor(boolean hidden) {
        if (hidden) {
            decorHidden++;
        } else {
            decorDrawn++;
        }
    }

    /** Dòng của ô HUD "Chẩn đoán FPS". */
    public static String diagnostics(Minecraft mc) {
        if (mc.level == null) {
            return "";
        }
        int entities = 0;
        for (Entity ignored : mc.level.entitiesForRendering()) {
            entities++;
        }
        return String.format(Locale.ROOT, "%d FPS · Hạt %d (bỏ %d/s) · Trang trí %d vẽ/%d ẩn · Thực thể %d · LOD %d%%",
                mc.getFps(), live, droppedPerSec, decorDrawnShown, decorHiddenShown, entities, Math.round(scale * 100));
    }
}
