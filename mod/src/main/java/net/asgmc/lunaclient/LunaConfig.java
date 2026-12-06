package net.asgmc.lunaclient;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import java.io.Reader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import net.fabricmc.loader.api.FabricLoader;

/**
 * Cấu hình do launcher ghi ra {@code config/lunaclient.json} trước mỗi lần chơi
 * (lấy từ branding/brands.json), nên chủ server chỉ cần sửa một chỗ.
 */
public final class LunaConfig {
    public String brandId = "luna";
    public String brandName = "LunaClient";
    /** Màu chủ đạo dạng #RRGGBB. */
    public String accent = "#8b7cff";
    public String launcherVersion = "";
    /**
     * Chủ đề của launcher: "simple" (ShunguangDecor), "synth80" (Synth 80 Crystal), "cute" (kit hồng).
     * Bảng màu ở screen/Theme.
     */
    public String uiMode = "simple";
    /** Sáng / tối của launcher: "dark" (mặc định) hoặc "light". */
    public String themeShade = "dark";
    public List<Server> servers = new ArrayList<>();
    public String discordUrl = "";
    public String discordLabel = "Tham gia Discord";
    /** Gốc API huy hiệu, ví dụ https://luna-badge.asgmc.net — trống thì tắt huy hiệu. */
    public String badgeApi = "";
    /** Tính năng chủ server tắt (ví dụ "freelook"): người chơi không bật được. */
    public List<String> disabledModules = new ArrayList<>();

    public static final class Server {
        public String name = "";
        public String address = "";
        public String description = "";
    }

    private static final Gson GSON = new GsonBuilder().setPrettyPrinting().create();
    private static LunaConfig instance;

    public static LunaConfig get() {
        if (instance == null) {
            instance = load();
        }
        return instance;
    }

    private static LunaConfig load() {
        Path path = FabricLoader.getInstance().getConfigDir().resolve("lunaclient.json");
        LunaConfig cfg = null;
        if (Files.isRegularFile(path)) {
            try (Reader r = Files.newBufferedReader(path, StandardCharsets.UTF_8)) {
                cfg = GSON.fromJson(r, LunaConfig.class);
            } catch (Exception e) {
                LunaClientMod.LOGGER.warn("Không đọc được {}: {}", path, e.toString());
            }
        }
        if (cfg == null) {
            cfg = new LunaConfig();
        }
        if (cfg.servers == null || cfg.servers.isEmpty()) {
            Server s = new Server();
            s.name = "Luna Network";
            s.address = "lunanw.online";
            cfg.servers = new ArrayList<>(List.of(s));
        }
        cfg.servers.removeIf(s -> s == null || s.address == null || s.address.isBlank());
        if (cfg.uiMode == null) {
            cfg.uiMode = "simple";
        }
        if (cfg.disabledModules == null) {
            cfg.disabledModules = new ArrayList<>();
        }
        return cfg;
    }

    public int accentRgb() {
        try {
            return Integer.parseInt(accent.replace("#", ""), 16) & 0xFFFFFF;
        } catch (NumberFormatException e) {
            return 0x8B7CFF;
        }
    }
}
