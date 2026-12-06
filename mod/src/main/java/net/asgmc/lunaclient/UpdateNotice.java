package net.asgmc.lunaclient;

import net.asgmc.lunaclient.compat.Mc;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.components.toasts.SystemToast;
import net.minecraft.network.chat.Component;

/**
 * Thông báo "có bản launcher mới" ngay trong game. Launcher (đang chạy ẩn khi chơi) ghi
 * {@code config/lunaclient-update.json} = {"version": "...", "title": "..."} khi thấy bản mới; mod kiểm tra file 5 giây
 * một lần và hiện toast một lần cho mỗi bản. Launcher xoá file ở lần chơi sau.
 */
public final class UpdateNotice {
    private UpdateNotice() {}

    private static final SystemToast.SystemToastId TOAST = new SystemToast.SystemToastId(12000L);
    private static final int CHECK_TICKS = 100;

    private static int ticks;
    private static long lastModified;
    private static String shownVersion = "";
    private static String shownTitle = "";
    /** Đã bấm chuông ở màn hình chính sau khi có bản mới (tắt chấm đỏ). */
    private static boolean seen = true;

    /** Có bản launcher mới mà người chơi chưa xem (chấm đỏ trên nút chuông của màn hình chính). */
    public static boolean unseen() {
        return !seen && !shownVersion.isBlank();
    }

    private static void showPending() {
        String brand = LunaConfig.get().brandName;
        String body = (shownTitle.isBlank() ? "" : shownTitle + " — ") + "tự cài khi bạn mở lại launcher";
        Mc.toast(TOAST, Component.literal("☾ " + brand + " " + shownVersion + " đã có bản mới"), Component.literal(body));
    }

    /** Nút chuông: nhắc lại bản mới (nếu có), không thì báo chưa có thông báo. */
    public static void bell() {
        seen = true;
        if (!shownVersion.isBlank()) {
            showPending();
            return;
        }
        String brand = LunaConfig.get().brandName;
        Mc.toast(TOAST, Component.literal("☾ Chưa có thông báo mới"),
                Component.literal("Đang dùng " + brand + " " + LunaClientMod.VERSION + ". Có bản mới sẽ báo ở đây."));
    }

    public static void init() {
        ClientTickEvents.END_CLIENT_TICK.register(UpdateNotice::tick);
    }

    private static Path file() {
        return FabricLoader.getInstance().getConfigDir().resolve("lunaclient-update.json");
    }

    private static void tick(Minecraft mc) {
        if (++ticks < CHECK_TICKS) {
            return;
        }
        ticks = 0;
        Path p = file();
        try {
            if (!Files.isRegularFile(p)) {
                return;
            }
            long mod = Files.getLastModifiedTime(p).toMillis();
            if (mod == lastModified) {
                return;
            }
            lastModified = mod;
            JsonObject o = JsonParser.parseString(Files.readString(p, StandardCharsets.UTF_8)).getAsJsonObject();
            String version = o.has("version") ? o.get("version").getAsString() : "";
            String title = o.has("title") ? o.get("title").getAsString() : "";
            if (version.isBlank() || version.equals(shownVersion)) {
                return;
            }
            shownVersion = version;
            shownTitle = title;
            seen = false;
            showPending();
            LunaClientMod.LOGGER.info("Có bản launcher mới {}: {}", version, title);
        } catch (Exception e) {
            LunaClientMod.LOGGER.debug("Không đọc được thông báo cập nhật: {}", e.toString());
        }
    }
}
