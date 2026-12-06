package net.asgmc.lunaclient.features;

import net.asgmc.lunaclient.compat.Keys;
import net.asgmc.lunaclient.compat.Profiles;
import net.asgmc.lunaclient.compat.Mc;
import net.asgmc.lunaclient.compat.Chat;
import com.mojang.blaze3d.platform.InputConstants;
import java.io.File;
import java.time.LocalTime;
import java.time.format.DateTimeFormatter;
import java.util.Locale;
import java.util.regex.Pattern;
import net.asgmc.lunaclient.LunaClientMod;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.minecraft.ChatFormatting;
import net.minecraft.client.CameraType;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.asgmc.lunaclient.compat.G;
import net.minecraft.client.multiplayer.PlayerInfo;
import net.minecraft.core.particles.ParticleTypes;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.MutableComponent;
//? if >=1.21.9
import net.minecraft.network.chat.contents.objects.PlayerSprite;
import net.minecraft.resources.Identifier;
import net.minecraft.util.Util;
import net.minecraft.world.entity.Entity;
//? if >=1.21.9
import net.minecraft.world.item.component.ResolvableProfile;

/**
 * Các tính năng thêm (kiểu Dawn / Feather / Lunar, tự viết): phím tắt nhìn ra sau, bấm giờ, waypoint; tốc độ; tâm ngắm;
 * hạt khi đánh; giờ / mặt người chơi trong chat; copy ảnh chụp vào clipboard.
 */
public final class Extras {
    private Extras() {}

    /** Bảng màu chọn được (tâm ngắm, màu trúng đòn, viền khối, hitbox). */
    public static final int[] COLORS = {
        0xFFFFFFFF, 0xFFFF4D4D, 0xFF55FF55, 0xFF55FFFF, 0xFF4D8DFF, 0xFFFFE04D, 0xFFFF6BD5, 0xFFFFA13D, 0xFFB57BFF, 0xFF000000
    };
    public static final String[] COLOR_NAMES = {"Trắng", "Đỏ", "Xanh lá", "Xanh ngọc", "Xanh dương", "Vàng", "Hồng", "Cam", "Tím", "Đen"};
    public static final String[] CROSSHAIR_STYLES = {"Dấu cộng", "Chấm", "Cộng + chấm", "Chữ T", "Góc vuông"};
    /** Mốc giờ cho Đổi giờ: tick trong ngày. */
    public static final int[] TIMES = {1000, 6000, 11500, 13000, 18000};
    public static final String[] TIME_NAMES = {"Sáng", "Trưa", "Hoàng hôn", "Chập tối", "Nửa đêm"};

    public static int color(int index) {
        return COLORS[Math.floorMod(index, COLORS.length)];
    }

    public static String colorName(int index) {
        return COLOR_NAMES[Math.floorMod(index, COLOR_NAMES.length)];
    }

    private static final Keys.Group CATEGORY = Keys.group("extras");
    public static KeyMapping snaplookKey;
    public static KeyMapping waypointKey;
    public static KeyMapping stopwatchKey;
    public static KeyMapping stopwatchResetKey;

    public static void init() {
        snaplookKey = Keys.register("key.lunaclient.snaplook", InputConstants.UNKNOWN.getValue(), CATEGORY);
        waypointKey = Keys.register("key.lunaclient.waypoint", InputConstants.KEY_B, CATEGORY);
        stopwatchKey = Keys.register("key.lunaclient.stopwatch", InputConstants.UNKNOWN.getValue(), CATEGORY);
        stopwatchResetKey = Keys.register("key.lunaclient.stopwatch_reset", InputConstants.UNKNOWN.getValue(), CATEGORY);
        ClientTickEvents.END_CLIENT_TICK.register(Extras::tick);
    }

    private static void tick(Minecraft mc) {
        updateSnaplook(mc);
        updateSpeed(mc);
        while (waypointKey.consumeClick()) {
            if (ModSettings.on(Feature.WAYPOINTS) && mc.player != null) {
                Waypoints.addHere(mc);
            }
        }
        while (stopwatchKey.consumeClick()) {
            if (ModSettings.on(Feature.STOPWATCH)) {
                toggleStopwatch();
            }
        }
        while (stopwatchResetKey.consumeClick()) {
            resetStopwatch();
        }
    }

    // ------------------------------------------------------------- Nhìn ra sau

    private static boolean snapping;
    private static CameraType snapSaved;

    private static void updateSnaplook(Minecraft mc) {
        boolean want = ModSettings.on(Feature.SNAPLOOK) && snaplookKey.isDown() && mc.player != null && Mc.screen() == null;
        if (want && !snapping) {
            snapping = true;
            snapSaved = mc.options.getCameraType();
            mc.options.setCameraType(CameraType.THIRD_PERSON_FRONT);
        } else if (!want && snapping) {
            snapping = false;
            if (snapSaved != null) {
                mc.options.setCameraType(snapSaved);
            }
        }
    }

    // ------------------------------------------------------------------ Tốc độ

    private static double lastX, lastZ;
    private static boolean hasLast;
    /** Tốc độ ngang (khối/giây), làm mượt. */
    public static double speed;

    private static void updateSpeed(Minecraft mc) {
        if (mc.player == null) {
            hasLast = false;
            speed = 0;
            return;
        }
        double x = mc.player.getX(), z = mc.player.getZ();
        if (hasLast) {
            double now = Math.sqrt((x - lastX) * (x - lastX) + (z - lastZ) * (z - lastZ)) * 20.0;
            speed += (now - speed) * 0.5;
        }
        lastX = x;
        lastZ = z;
        hasLast = true;
    }

    // ---------------------------------------------------------------- Bấm giờ

    private static long swStart;
    private static long swAccum;
    private static boolean swRunning;

    public static void toggleStopwatch() {
        long now = System.nanoTime();
        if (swRunning) {
            swAccum += now - swStart;
        } else {
            swStart = now;
        }
        swRunning = !swRunning;
    }

    private static void resetStopwatch() {
        swRunning = false;
        swAccum = 0;
    }

    public static boolean stopwatchRunning() {
        return swRunning;
    }

    public static String stopwatchText() {
        long ns = swAccum + (swRunning ? System.nanoTime() - swStart : 0);
        long ms = ns / 1_000_000;
        // Ghép tay thay String.format (ra đúng "%d:%02d.%02d").
        long sec = (ms / 1000) % 60, cs = (ms / 10) % 100;
        return (ms / 60000) + ":" + (sec < 10 ? "0" : "") + sec + "." + (cs < 10 ? "0" : "") + cs;
    }

    // --------------------------------------------------------------- Tâm ngắm

    /** Vẽ tâm ngắm tự chỉnh ở giữa màn hình (thay cho tâm gốc khi bật). */
    public static void drawCrosshair(G g) {
        ModSettings s = ModSettings.get();
        int cx = g.width() / 2, cy = g.height() / 2;
        int len = s.crosshairSize, gap = s.crosshairGap, t = s.crosshairThickness;
        int color = color(s.crosshairColor);
        int lo = -(t / 2), hi = lo + t;
        int style = Math.floorMod(s.crosshairStyle, CROSSHAIR_STYLES.length);
        for (int pass = s.crosshairOutline ? 0 : 1; pass < 2; pass++) {
            int o = pass == 0 ? 1 : 0;
            int c = pass == 0 ? 0xC0000000 : color;
            boolean arms = style == 0 || style == 2 || style == 3;
            if (arms) {
                g.fill(cx + gap + 1 - o, cy + lo - o, cx + gap + 1 + len + o, cy + hi + o, c); // phải
                g.fill(cx - gap - len - o, cy + lo - o, cx - gap + o, cy + hi + o, c); // trái
                g.fill(cx + lo - o, cy + gap + 1 - o, cx + hi + o, cy + gap + 1 + len + o, c); // dưới
                if (style != 3) {
                    g.fill(cx + lo - o, cy - gap - len - o, cx + hi + o, cy - gap + o, c); // trên
                }
            }
            if (style == 1 || style == 2) {
                g.fill(cx + lo - o, cy + lo - o, cx + hi + o, cy + hi + o, c);
            }
            if (style == 4) {
                int r = gap + len;
                int k = Math.max(2, len / 2);
                for (int sx = -1; sx <= 1; sx += 2) {
                    for (int sy = -1; sy <= 1; sy += 2) {
                        int x0 = cx + sx * r, y0 = cy + sy * r;
                        g.fill(Math.min(x0, x0 - sx * k) - o, y0 + lo - o, Math.max(x0, x0 - sx * k) + o, y0 + hi + o, c);
                        g.fill(x0 + lo - o, Math.min(y0, y0 - sy * k) - o, x0 + hi + o, Math.max(y0, y0 - sy * k) + o, c);
                    }
                }
            }
        }
    }

    // ----------------------------------------------------------- Hạt khi đánh

    /** Đòn của mình được server xác nhận trúng: thêm hạt chí mạng / sắc bén. */
    public static void onConfirmedHit(Entity target) {
        if (!ModSettings.on(Feature.PARTICLES)) {
            return;
        }
        Minecraft mc = Minecraft.getInstance();
        ModSettings s = ModSettings.get();
        for (int i = 1; i < s.particleMultiplier; i++) {
            mc.particleEngine.createTrackingEmitter(target, ParticleTypes.CRIT);
        }
        if (s.alwaysSharpness) {
            mc.particleEngine.createTrackingEmitter(target, ParticleTypes.ENCHANTED_HIT);
        }
    }

    // ------------------------------------------------------------------- Chat

    private static final DateTimeFormatter HM = DateTimeFormatter.ofPattern("HH:mm");
    private static final DateTimeFormatter HMS = DateTimeFormatter.ofPattern("HH:mm:ss");

    /** Giờ gửi + mặt người chơi trước tin nhắn (theo tính năng đang bật). */
    public static Component decorateChat(Component message) {
        MutableComponent prefix = null;
        if (ModSettings.on(Feature.CHAT_TIMESTAMP)) {
            String time = LocalTime.now().format(ModSettings.get().chatSeconds ? HMS : HM);
            prefix = Component.literal("[" + time + "] ").withStyle(ChatFormatting.GRAY);
        }
        //? if >=1.21.9 {
        if (ModSettings.on(Feature.CHAT_HEADS)) {
            PlayerInfo sender = senderOf(message.getString());
            if (sender != null) {
                MutableComponent head = Component.object(new PlayerSprite(ResolvableProfile.createResolved(sender.getProfile()), true))
                        .append(Component.literal(" "));
                prefix = prefix == null ? head : prefix.append(head);
            }
        }
        //?}
        return prefix == null ? message : prefix.append(message);
    }

    /**
     * Phần đứng trước tên người gửi chỉ được là thẻ / ký hiệu: "[VIP] ", "<", "[Admin] [Clan] ", "VIP | ", "» ".
     * Câu hệ thống có chữ thường trước tên ("Đã dịch chuyển LunaTest…") thì không phải tin của người đó.
     */
    private static final Pattern SENDER_PREFIX =
            Pattern.compile("^(?:\\s*(?:[\\[(<{][^\\])>}]{0,24}[\\])>}]|[\\p{Lu}0-9_+*✦★☆♦◆•]{1,12}|[»>|:\\-]))*\\s*[\\[<(]?$");

    /** Người chơi trong bảng Tab có tên đứng ở đầu tin nhắn ("<Tên> …", "[VIP] Tên: …"). */
    private static PlayerInfo senderOf(String text) {
        Minecraft mc = Minecraft.getInstance();
        if (mc.getConnection() == null || text.isEmpty()) {
            return null;
        }
        String head = text.length() > 64 ? text.substring(0, 64) : text;
        PlayerInfo best = null;
        int bestAt = Integer.MAX_VALUE;
        for (PlayerInfo info : mc.getConnection().getOnlinePlayers()) {
            String name = Profiles.name(info.getProfile());
            if (name == null || name.length() < 3 || head.indexOf(name) < 0) {
                continue; // không có tên trong đoạn đầu thì khỏi biên dịch regex (mỗi tin nhắn × mọi người trong Tab)
            }
            var m = Pattern.compile("(?<![A-Za-z0-9_])" + Pattern.quote(name) + "(?![A-Za-z0-9_])").matcher(head);
            if (m.find() && m.start() < bestAt && SENDER_PREFIX.matcher(head.substring(0, m.start())).matches()) {
                bestAt = m.start();
                best = info;
            }
        }
        return best;
    }

    // ----------------------------------------------------------- Copy ảnh chụp

    /** Sau khi chụp màn hình: copy ảnh mới nhất trong screenshots/ vào clipboard (Windows / Linux). Chạy ở luồng riêng. */
    public static void copyLatestScreenshot(File gameDir) {
        if (!ModSettings.on(Feature.SCREENSHOT_COPY) || Boolean.getBoolean("lunaclient.devshot")) {
            return;
        }
        Thread t = new Thread(() -> {
            try {
                File dir = new File(gameDir, "screenshots");
                File newest = null;
                for (int i = 0; i < 20 && newest == null; i++) {
                    Thread.sleep(150);
                    File[] files = dir.listFiles((d, n) -> n.toLowerCase(Locale.ROOT).endsWith(".png"));
                    if (files != null) {
                        for (File f : files) {
                            if (System.currentTimeMillis() - f.lastModified() < 10_000
                                    && (newest == null || f.lastModified() > newest.lastModified())) {
                                newest = f;
                            }
                        }
                    }
                }
                if (newest == null) {
                    return;
                }
                boolean ok = copyImage(newest);
                Minecraft mc = Minecraft.getInstance();
                mc.execute(() -> {
                    if (mc.gui != null) {
                        Chat.say(Component.literal(ok ? "☾ Đã copy ảnh chụp, dán (Ctrl+V) vào Discord là được."
                                : "☾ Không copy được ảnh vào clipboard trên máy này.").withStyle(ChatFormatting.GRAY));
                    }
                });
            } catch (Exception e) {
                LunaClientMod.LOGGER.warn("Copy ảnh chụp lỗi: {}", e.toString());
            }
        }, "LunaClient-screenshot-copy");
        t.setDaemon(true);
        t.start();
    }

    private static boolean copyImage(File png) throws Exception {
        String path = png.getAbsolutePath();
        ProcessBuilder pb;
        if (Util.getPlatform() == Util.OS.WINDOWS) {
            String quoted = "'" + path.replace("'", "''") + "'";
            pb = new ProcessBuilder("powershell", "-NoProfile", "-NonInteractive", "-STA", "-Command",
                    "Add-Type -AssemblyName System.Windows.Forms,System.Drawing; $i=[System.Drawing.Image]::FromFile(" + quoted
                            + "); [System.Windows.Forms.Clipboard]::SetImage($i); $i.Dispose()");
        } else if (Util.getPlatform() == Util.OS.LINUX) {
            pb = System.getenv("WAYLAND_DISPLAY") != null
                    ? new ProcessBuilder("wl-copy", "--type", "image/png")
                    : new ProcessBuilder("xclip", "-selection", "clipboard", "-t", "image/png", "-i", path);
            if (System.getenv("WAYLAND_DISPLAY") != null) {
                pb.redirectInput(png);
            }
        } else {
            return false;
        }
        pb.redirectErrorStream(true);
        Process p = pb.start();
        p.getInputStream().transferTo(java.io.OutputStream.nullOutputStream());
        return p.waitFor() == 0;
    }
}
