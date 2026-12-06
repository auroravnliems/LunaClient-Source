package net.asgmc.lunaclient.features;

import net.asgmc.lunaclient.compat.Mc;
import net.asgmc.lunaclient.compat.Chat;
import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.reflect.TypeToken;
import java.io.Reader;
import java.io.Writer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import net.asgmc.lunaclient.LunaClientMod;
import net.asgmc.lunaclient.screen.Ui;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.ChatFormatting;
import net.minecraft.client.Camera;
import net.minecraft.client.Minecraft;
import net.asgmc.lunaclient.compat.G;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.core.BlockPos;
import net.minecraft.network.chat.Component;
import net.minecraft.world.phys.Vec3;
import org.joml.Vector3fc;

/**
 * Waypoint: điểm đánh dấu theo từng server / thế giới chơi đơn và từng chiều không gian, lưu ở
 * {@code config/lunaclient-waypoints.json}. Vẽ trên HUD bằng cách chiếu toạ độ thế giới lên màn hình
 * (không cần vẽ trong thế giới 3D): ô vuông màu + tên + khoảng cách.
 */
public final class Waypoints {
    private Waypoints() {}

    public static final class Point {
        public String name;
        public int x, y, z;
        public String dim;
        public int color;

        Point(String name, int x, int y, int z, String dim, int color) {
            this.name = name;
            this.x = x;
            this.y = y;
            this.z = z;
            this.dim = dim;
            this.color = color;
        }
    }

    private static final Gson GSON = new GsonBuilder().setPrettyPrinting().create();
    private static Map<String, List<Point>> data;

    private static Path path() {
        return FabricLoader.getInstance().getConfigDir().resolve("lunaclient-waypoints.json");
    }

    private static Map<String, List<Point>> data() {
        if (data == null) {
            data = new LinkedHashMap<>();
            Path p = path();
            if (Files.isRegularFile(p)) {
                try (Reader r = Files.newBufferedReader(p, StandardCharsets.UTF_8)) {
                    Map<String, List<Point>> m = GSON.fromJson(r, new TypeToken<LinkedHashMap<String, List<Point>>>() {}.getType());
                    if (m != null) {
                        m.values().removeIf(v -> v == null);
                        data.putAll(m);
                    }
                } catch (Exception e) {
                    LunaClientMod.LOGGER.warn("lunaclient-waypoints.json lỗi: {}", e.toString());
                }
            }
        }
        return data;
    }

    private static void save() {
        try (Writer w = Files.newBufferedWriter(path(), StandardCharsets.UTF_8)) {
            GSON.toJson(data(), w);
        } catch (Exception e) {
            LunaClientMod.LOGGER.warn("Không lưu được waypoint: {}", e.toString());
        }
    }

    // Nhớ khoá nơi chơi theo (server, chuỗi địa chỉ, server chơi đơn): current() chạy mỗi khung hình (HUD + bản đồ nhỏ) mà trước
    // đây mỗi lần nối chuỗi + trim + toLowerCase.
    private static ServerData keyServer;
    private static String keyIp;
    private static Object keySingle;
    private static String keyCache;

    /** Khoá theo nơi đang chơi: địa chỉ server, hoặc tên thế giới chơi đơn. */
    private static String worldKey(Minecraft mc) {
        ServerData server = mc.getCurrentServer();
        Object single = server == null ? mc.getSingleplayerServer() : null;
        String ip = server == null ? null : server.ip;
        if (keyCache != null && server == keyServer && ip == keyIp && single == keySingle) {
            return keyCache;
        }
        String key;
        if (server != null) {
            key = "server:" + server.ip.trim().toLowerCase();
        } else if (mc.getSingleplayerServer() != null) {
            key = "world:" + mc.getSingleplayerServer().getWorldData().getLevelName();
        } else {
            key = "unknown";
        }
        keyServer = server;
        keyIp = ip;
        keySingle = single;
        keyCache = key;
        return key;
    }

    // Tên chiều không gian: ClientLevel mới cho mỗi lần đổi chiều nên nhớ theo khoá chiều (ResourceKey, dùng chung một bản).
    private static Object dimKeyObj;
    private static String dimName = "";

    static String dim(Minecraft mc) {
        if (mc.level == null) {
            return "";
        }
        Object k = mc.level.dimension();
        if (k != dimKeyObj) {
            dimName = mc.level.dimension().identifier().toString();
            dimKeyObj = k;
        }
        return dimName;
    }

    /** Waypoint của nơi đang chơi (mọi chiều không gian). */
    public static List<Point> current() {
        Minecraft mc = Minecraft.getInstance();
        return data().computeIfAbsent(worldKey(mc), k -> new ArrayList<>());
    }

    public static void addHere(Minecraft mc) {
        List<Point> list = current();
        BlockPos pos = mc.player.blockPosition();
        String name = "Điểm " + (list.size() + 1);
        list.add(new Point(name, pos.getX(), pos.getY(), pos.getZ(), dim(mc), list.size() % Extras.COLORS.length));
        save();
        Chat.say(Component.literal("☾ Đã thêm waypoint " + name + " tại " + pos.getX() + " " + pos.getY() + " " + pos.getZ())
                .withStyle(ChatFormatting.GRAY));
    }

    public static void remove(Point p) {
        current().remove(p);
        save();
    }

    public static void cycleColor(Point p) {
        p.color = (p.color + 1) % Extras.COLORS.length;
        save();
    }

    /** Vẽ các waypoint cùng chiều không gian lên HUD. */
    public static void render(G g) {
        Minecraft mc = Minecraft.getInstance();
        if (!ModSettings.on(Feature.WAYPOINTS) || mc.level == null || mc.player == null) {
            return;
        }
        List<Point> list = current();
        if (list.isEmpty()) {
            return;
        }
        Camera cam = Mc.camera();
        //? if >=1.21.6 {
        Vec3 eye = cam.position();
        //?} else {
        /*Vec3 eye = cam.getPosition();
        *///?}
        //? if >=1.21.11 {
        Vector3fc fwd = cam.forwardVector(), up = cam.upVector(), left = cam.leftVector();
        //?} else {
        /*Vector3fc fwd = cam.getLookVector(), up = cam.getUpVector(), left = cam.getLeftVector();
        *///?}
        double fovY = Math.toRadians(mc.options.fov().get() / Math.max(1f, Features.zoomDivisor()));
        double f = (g.height() / 2.0) / Math.tan(fovY / 2.0);
        String here = dim(mc);
        for (Point p : list) {
            if (!here.equals(p.dim)) {
                continue;
            }
            double dx = p.x + 0.5 - eye.x, dy = p.y + 1.0 - eye.y, dz = p.z + 0.5 - eye.z;
            double z = dx * fwd.x() + dy * fwd.y() + dz * fwd.z();
            if (z < 0.2) {
                continue; // sau lưng
            }
            double x = -(dx * left.x() + dy * left.y() + dz * left.z());
            double y = dx * up.x() + dy * up.y() + dz * up.z();
            int sx = (int) Math.round(g.width() / 2.0 + x / z * f);
            int sy = (int) Math.round(g.height() / 2.0 - y / z * f);
            if (sx < -50 || sx > g.width() + 50 || sy < -20 || sy > g.height() + 20) {
                continue;
            }
            int color = Extras.color(p.color);
            int dist = (int) Math.round(Math.sqrt(dx * dx + dy * dy + dz * dz));
            String label = p.name + "  " + dist + "m";
            int w = Ui.font().width(label);
            g.fill(sx - 3, sy - 3, sx + 3, sy + 3, 0xFF000000);
            g.fill(sx - 2, sy - 2, sx + 2, sy + 2, color);
            g.fill(sx - w / 2 - 3, sy - 16, sx + w / 2 + 3, sy - 5, 0x90000000);
            g.text(Ui.font(), label, sx - w / 2, sy - 14, color, false);
        }
    }
}
