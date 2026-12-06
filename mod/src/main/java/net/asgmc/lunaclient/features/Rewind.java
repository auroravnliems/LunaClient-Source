package net.asgmc.lunaclient.features;

import com.mojang.blaze3d.pipeline.RenderTarget;
import com.mojang.blaze3d.platform.InputConstants;
import com.mojang.blaze3d.platform.NativeImage;
import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.LocalDateTime;
import java.time.format.DateTimeFormatter;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.atomic.AtomicBoolean;
import javax.imageio.ImageIO;
import net.asgmc.lunaclient.LunaClientMod;
import net.asgmc.lunaclient.compat.Chat;
import net.asgmc.lunaclient.compat.Keys;
import net.asgmc.lunaclient.compat.Mc;
import net.asgmc.lunaclient.screen.RewindScreen;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.minecraft.ChatFormatting;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Screenshot;
import net.minecraft.network.chat.Component;
import net.minecraft.util.Util;

/**
 * Rewind: khi bật, luôn giữ khoảng 30 giây vừa chơi (4 khung hình/giây, ảnh JPEG nhỏ ~640 px trong RAM, tối đa vài MB).
 * Bấm phím Rewind thì lưu thành thư mục ảnh trong {@code .minecraft/rewind/} và mở trình xem lại ngay trong game.
 * Chụp khung hình bằng hàm chụp màn hình của game (từ 1.21.6 game tự thu nhỏ trên GPU), nén JPEG trên luồng riêng.
 */
public final class Rewind {
    private Rewind() {}

    public static final int FPS = 4;
    public static final int SECONDS = 30;
    private static final int MAX = FPS * SECONDS;
    private static final int TARGET_W = 640;

    private static final Keys.Group CATEGORY = Keys.group("modules");
    public static KeyMapping saveKey;

    /** Khung JPEG, cũ nhất ở đầu. */
    private static final ArrayDeque<byte[]> FRAMES = new ArrayDeque<>();
    private static final AtomicBoolean BUSY = new AtomicBoolean();
    private static final ExecutorService WORKER = Executors.newSingleThreadExecutor(r -> {
        Thread t = new Thread(r, "LunaClient-rewind");
        t.setDaemon(true);
        t.setPriority(Thread.MIN_PRIORITY);
        return t;
    });
    private static long lastCapture;

    public static void init() {
        saveKey = Keys.register("key.lunaclient.rewind", InputConstants.KEY_F7, CATEGORY);
        ClientTickEvents.END_CLIENT_TICK.register(Rewind::tick);
    }

    /** Số giây đang giữ trong bộ nhớ. */
    public static int bufferedSeconds() {
        synchronized (FRAMES) {
            return FRAMES.size() / FPS;
        }
    }

    private static void tick(Minecraft mc) {
        boolean on = ModSettings.on(Feature.REWIND);
        while (saveKey.consumeClick()) {
            if (on) {
                save(mc);
            }
        }
        if (!on || mc.level == null) {
            if (!on) {
                synchronized (FRAMES) {
                    FRAMES.clear();
                }
            }
            return;
        }
        long now = Util.getMillis();
        if (now - lastCapture > 3000) {
            BUSY.set(false); // game không gọi lại (lỗi GPU…) thì đừng kẹt mãi
        }
        if (now - lastCapture < 1000 / FPS || !BUSY.compareAndSet(false, true)) {
            return;
        }
        lastCapture = now;
        try {
            capture();
        } catch (Throwable t) {
            BUSY.set(false);
            LunaClientMod.LOGGER.warn("Rewind: không chụp được khung hình: {}", t.toString());
        }
    }

    private static void capture() {
        RenderTarget target = Mc.mainTarget();
        int step = Math.max(1, (int) Math.ceil(target.width / (double) TARGET_W));
        //? if >=1.21.6 {
        Screenshot.takeScreenshot(target, step, img -> WORKER.execute(() -> encode(img, 1)));
        //?} else if >=1.21.5 {
        /*Screenshot.takeScreenshot(target, img -> WORKER.execute(() -> encode(img, step)));
        *///?} else {
        /*NativeImage img = Screenshot.takeScreenshot(target);
        WORKER.execute(() -> encode(img, step));
        *///?}
    }

    /** Màu RGB (0xRRGGBB) của điểm ảnh; 1.21.1 lưu điểm ảnh dạng ABGR. */
    private static int rgb(NativeImage img, int x, int y) {
        //? if >=1.21.2 {
        return img.getPixel(x, y) & 0xFFFFFF;
        //?} else {
        /*int p = img.getPixelRGBA(x, y);
        return (p & 0xFF) << 16 | (p & 0xFF00) | (p >> 16) & 0xFF;
        *///?}
    }

    private static void encode(NativeImage img, int step) {
        try (img) {
            int w = img.getWidth() / step, h = img.getHeight() / step;
            if (w <= 0 || h <= 0) {
                return;
            }
            BufferedImage bi = new BufferedImage(w, h, BufferedImage.TYPE_INT_RGB);
            for (int y = 0; y < h; y++) {
                for (int x = 0; x < w; x++) {
                    bi.setRGB(x, y, rgb(img, x * step, y * step));
                }
            }
            ByteArrayOutputStream out = new ByteArrayOutputStream(32 * 1024);
            ImageIO.write(bi, "jpg", out);
            synchronized (FRAMES) {
                FRAMES.addLast(out.toByteArray());
                while (FRAMES.size() > MAX) {
                    FRAMES.removeFirst();
                }
            }
        } catch (Exception e) {
            LunaClientMod.LOGGER.warn("Rewind: nén khung hình lỗi: {}", e.toString());
        } finally {
            BUSY.set(false);
        }
    }

    /** Lưu ngay (DevShot dùng; người chơi bấm phím Rewind). */
    public static void saveNow() {
        save(Minecraft.getInstance());
    }

    private static void save(Minecraft mc) {
        List<byte[]> frames;
        synchronized (FRAMES) {
            frames = new ArrayList<>(FRAMES);
        }
        if (frames.isEmpty()) {
            Chat.say(Component.literal("☾ Rewind chưa có gì để lưu, chơi thêm vài giây nhé.").withStyle(ChatFormatting.GRAY));
            return;
        }
        Path dir = mc.gameDirectory.toPath().resolve("rewind")
                .resolve(LocalDateTime.now().format(DateTimeFormatter.ofPattern("yyyy-MM-dd_HH.mm.ss")));
        WORKER.execute(() -> {
            try {
                Files.createDirectories(dir);
                for (int i = 0; i < frames.size(); i++) {
                    Files.write(dir.resolve(String.format("%04d.jpg", i + 1)), frames.get(i));
                }
                mc.execute(() -> {
                    Chat.say(Component.literal("☾ Đã lưu " + frames.size() / FPS + " giây Rewind vào rewind/" + dir.getFileName())
                            .withStyle(ChatFormatting.GRAY));
                    Mc.setScreen(new RewindScreen(Mc.screen(), dir));
                });
            } catch (Exception e) {
                LunaClientMod.LOGGER.warn("Rewind: lưu lỗi: {}", e.toString());
            }
        });
    }

    /** Khung hình đã lưu của một lần Rewind (theo thứ tự). */
    public static List<File> savedFrames(Path dir) {
        File[] files = dir.toFile().listFiles((d, n) -> n.endsWith(".jpg"));
        List<File> out = new ArrayList<>(files == null ? List.of() : List.of(files));
        out.sort((a, b) -> a.getName().compareTo(b.getName()));
        return out;
    }
}
