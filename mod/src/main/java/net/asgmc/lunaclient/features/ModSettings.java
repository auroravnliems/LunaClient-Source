package net.asgmc.lunaclient.features;

import net.asgmc.lunaclient.compat.Support;
import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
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
import net.asgmc.lunaclient.LunaConfig;
import net.fabricmc.loader.api.FabricLoader;

/**
 * Lựa chọn của người chơi cho các tính năng (bật/tắt, vị trí HUD, mức zoom), lưu ở
 * {@code config/lunaclient-mods.json}. Khác với lunaclient.json (do launcher ghi đè mỗi lần chơi),
 * file này do chính người chơi chỉnh trong game và được giữ nguyên.
 */
public final class ModSettings {
    /** Bật/tắt theo id tính năng. */
    public Map<String, Boolean> enabled = new LinkedHashMap<>();
    /** Vị trí HUD: tỉ lệ 0..1 của khoảng trống màn hình (không phụ thuộc độ phân giải). */
    public Map<String, double[]> positions = new LinkedHashMap<>();
    public float zoomFactor = 4.0f;
    public boolean smoothZoom = true;
    /** Mod đã tự bỏ gán phím zoom vì có Zoomify (xem Features.yieldZoomKey). */
    public boolean zoomKeyYielded = false;
    public boolean coordsBiome = true;
    public boolean keystrokesMouse = true;
    /** Giảm rung: phần trăm độ rung giữ lại (0 = tắt hẳn). */
    public int hurtCamPercent = 30;
    /** Totem nhỏ: kích thước hiệu ứng (%). */
    public int totemScale = 40;
    /** Lửa thấp: hạ xuống bao nhiêu (đơn vị màn hình, 0.1..0.5). */
    public float fireOffset = 0.3f;
    /** Báo trong chat khi đối thủ nổ Totem. */
    public boolean totemChat = true;

    // --- Hình ảnh (chỉ số màu = Extras.COLORS)
    public int crosshairStyle = 0;
    public int crosshairColor = 0;
    public int crosshairSize = 5;
    public int crosshairGap = 2;
    public int crosshairThickness = 1;
    public boolean crosshairOutline = true;
    public int hitColor = 1;
    public int outlineColor = 0;
    public int outlineWidth = 2;
    public int hitboxColor = 3;
    /** Giờ trong ngày (tick 0..23999) khi bật Đổi giờ. */
    public int timeOfDay = 6000;
    /** Số lần nhân hạt chí mạng (1..5) + luôn có hạt sắc bén. */
    public int particleMultiplier = 2;
    public boolean alwaysSharpness = true;

    // --- Chat & bảng điểm
    public boolean chatSeconds = false;
    public boolean scoreboardNumbers = false;
    public int scoreboardScale = 100;
    // --- Module đợt 28/10/2026
    /** Tin nhắn nhanh: nội dung gửi theo 3 phím (bắt đầu bằng "/" = lệnh). */
    public String[] autoText = {"gg", "gl hf", "gg wp"};
    /** Màu ánh phù phép: chỉ số trong Modules.GLINTS. */
    public int glintColor = 1;
    /** Ẩn tên: tên hiện thay cho tên bạn trong chat và bảng Tab. */
    public String nickName = "Ẩn danh";
    /** Ngồi bật sẵn: giá trị "Ngồi: bật/tắt" của game trước khi module bật (null = module chưa đổi gì). */
    public Boolean sneakPrev = null;

    /** Motion blur: độ mạnh 1–5 (3 = như bản cũ). Mỗi mức là một hiệu ứng hậu kỳ riêng (motion_blur_<a|b|c><mức>). */
    public int motionBlurStrength = 3;
    /** Tối ưu thực thể: khoảng cách vẽ tối đa của vật trang trí (khối). */
    public int decorDistance = 64;
    /** Giảm hạt hiệu ứng: trần số hạt đang sống (game gốc tới 16384 mỗi loại). */
    public int particleLimit = 1500;
    /** Giảm hạt hiệu ứng: xa hơn khoảng này (khối) thì bỏ hạt; từ 12 khối tới đây thưa dần. */
    public int particleDistance = 48;
    /** Tự giảm chi tiết (khoảng cách vật trang trí, trần + khoảng cách hạt) khi FPS thấp hơn {@link #lodTargetFps}. */
    public boolean adaptiveLod = true;
    /** FPS mục tiêu của chế độ tự giảm chi tiết. */
    public int lodTargetFps = 50;
    /** Độ đục của menu mod và trang chỉnh HUD (%; 100 = đặc như cũ). */
    public int menuOpacity = 70;

    /** Ẩn toàn bộ HUD của mod (nút con mắt ở menu Right Shift). */
    public boolean hudHidden = false;
    /** Cape LunaClient đang dùng ("moon", "aurora"; rỗng = không dùng). Không theo hồ sơ. */
    public String cape = "";

    public static final String DEFAULT_PROFILE = "Mặc định";
    /** Hồ sơ đang dùng; {@link #enabled} và {@link #positions} là dữ liệu sống của hồ sơ này. */
    public String profile = DEFAULT_PROFILE;
    /** Ảnh chụp bật/tắt + vị trí HUD của từng hồ sơ (kể cả hồ sơ đang dùng, cập nhật khi đổi hồ sơ). */
    public Map<String, Profile> profiles = new LinkedHashMap<>();

    public static final class Profile {
        public Map<String, Boolean> enabled = new LinkedHashMap<>();
        public Map<String, double[]> positions = new LinkedHashMap<>();
    }

    private static final Gson GSON = new GsonBuilder().setPrettyPrinting().create();
    private static ModSettings instance;

    public static ModSettings get() {
        if (instance == null) {
            instance = load();
        }
        return instance;
    }

    private static Path path() {
        return FabricLoader.getInstance().getConfigDir().resolve("lunaclient-mods.json");
    }

    private static ModSettings load() {
        ModSettings s = null;
        Path p = path();
        if (Files.isRegularFile(p)) {
            try (Reader r = Files.newBufferedReader(p, StandardCharsets.UTF_8)) {
                s = GSON.fromJson(r, ModSettings.class);
            } catch (Exception e) {
                LunaClientMod.LOGGER.warn("lunaclient-mods.json lỗi, dùng mặc định: {}", e.toString());
            }
        }
        if (s == null) {
            s = new ModSettings();
        }
        if (s.enabled == null) {
            s.enabled = new LinkedHashMap<>();
        }
        if (s.positions == null) {
            s.positions = new LinkedHashMap<>();
        }
        if (s.profiles == null) {
            s.profiles = new LinkedHashMap<>();
        }
        s.profiles.values().removeIf(x -> x == null);
        if (s.cape == null) {
            s.cape = "";
        }
        if (s.profile == null || s.profile.isBlank()) {
            s.profile = DEFAULT_PROFILE;
        }
        s.fillDefaults();
        String[] texts = {"gg", "gl hf", "gg wp"};
        for (int i = 0; s.autoText != null && i < Math.min(3, s.autoText.length); i++) {
            if (s.autoText[i] != null) {
                texts[i] = s.autoText[i];
            }
        }
        s.autoText = texts;
        if (s.nickName == null || s.nickName.isBlank()) {
            s.nickName = "Ẩn danh";
        }
        s.zoomFactor = Math.max(1.5f, Math.min(50f, s.zoomFactor));
        s.hurtCamPercent = Math.max(0, Math.min(100, s.hurtCamPercent));
        s.totemScale = Math.max(0, Math.min(100, s.totemScale));
        s.fireOffset = Math.max(0.1f, Math.min(0.5f, s.fireOffset));
        s.crosshairSize = Math.max(1, Math.min(15, s.crosshairSize));
        s.crosshairGap = Math.max(0, Math.min(10, s.crosshairGap));
        s.crosshairThickness = Math.max(1, Math.min(4, s.crosshairThickness));
        s.outlineWidth = Math.max(1, Math.min(6, s.outlineWidth));
        s.timeOfDay = Math.floorMod(s.timeOfDay, 24000);
        s.particleMultiplier = Math.max(1, Math.min(5, s.particleMultiplier));
        s.scoreboardScale = Math.max(50, Math.min(150, s.scoreboardScale));
        s.motionBlurStrength = Math.max(1, Math.min(5, s.motionBlurStrength));
        s.decorDistance = Math.max(16, Math.min(256, s.decorDistance));
        s.particleLimit = Math.max(200, Math.min(8000, s.particleLimit));
        s.particleDistance = Math.max(16, Math.min(128, s.particleDistance));
        s.lodTargetFps = Math.max(30, Math.min(240, s.lodTargetFps));
        s.menuOpacity = Math.max(30, Math.min(100, s.menuOpacity));
        return s;
    }

    /** Ghi file trên luồng riêng, gộp các lần lưu liên tiếp (cuộn chỉnh zoom, kéo thanh trượt) thành một lần ghi. */
    private static final java.util.concurrent.ScheduledExecutorService SAVER =
            java.util.concurrent.Executors.newSingleThreadScheduledExecutor(r -> {
                Thread t = new Thread(r, "LunaClient-Settings");
                t.setDaemon(true);
                return t;
            });
    private static java.util.concurrent.ScheduledFuture<?> pending;
    private static String pendingJson;

    static {
        // Game tắt ngay sau khi đổi cài đặt: ghi nốt bản đang chờ.
        Runtime.getRuntime().addShutdownHook(new Thread(ModSettings::flush, "LunaClient-Settings-Flush"));
    }

    public void save() {
        // Chụp nội dung ngay trên luồng game (tránh đọc map khi đang bị sửa), ghi đĩa sau 400 ms.
        String json = GSON.toJson(this);
        synchronized (ModSettings.class) {
            if (pending != null) {
                pending.cancel(false);
            }
            pendingJson = json;
            pending = SAVER.schedule(ModSettings::flush, 400, java.util.concurrent.TimeUnit.MILLISECONDS);
        }
    }

    private static void flush() {
        String json;
        synchronized (ModSettings.class) {
            json = pendingJson;
            pendingJson = null;
        }
        if (json != null) {
            write(json);
        }
    }

    private static void write(String json) {
        try {
            Files.createDirectories(path().getParent());
            try (Writer w = Files.newBufferedWriter(path(), StandardCharsets.UTF_8)) {
                w.write(json);
            }
        } catch (Exception e) {
            LunaClientMod.LOGGER.warn("Không lưu được lunaclient-mods.json: {}", e.toString());
        }
    }

    private void fillDefaults() {
        for (Feature f : Feature.values()) {
            enabled.putIfAbsent(f.id, f.defaultOn);
        }
    }

    private Profile snapshot() {
        Profile p = new Profile();
        p.enabled = new LinkedHashMap<>(enabled);
        for (Map.Entry<String, double[]> e : positions.entrySet()) {
            p.positions.put(e.getKey(), e.getValue().clone());
        }
        return p;
    }

    /** Tên các hồ sơ, "Mặc định" luôn đứng đầu. */
    public List<String> profileNames() {
        List<String> names = new ArrayList<>();
        names.add(DEFAULT_PROFILE);
        for (String n : profiles.keySet()) {
            if (!names.contains(n)) {
                names.add(n);
            }
        }
        if (!names.contains(profile)) {
            names.add(profile);
        }
        return names;
    }

    public void switchProfile(String name) {
        if (name.equals(profile)) {
            return;
        }
        profiles.put(profile, snapshot());
        load(name);
    }

    private void load(String name) {
        Profile p = profiles.get(name);
        enabled = p == null ? new LinkedHashMap<>() : new LinkedHashMap<>(p.enabled);
        positions = new LinkedHashMap<>();
        if (p != null) {
            for (Map.Entry<String, double[]> e : p.positions.entrySet()) {
                positions.put(e.getKey(), e.getValue().clone());
            }
        }
        fillDefaults();
        profile = name;
        invalidate();
        save();
    }

    /** Lưu cấu hình hiện tại thành hồ sơ mới ("Hồ sơ 2", "Hồ sơ 3"…) và chuyển sang nó. */
    public String newProfile() {
        int n = 2;
        while (profileNames().contains("Hồ sơ " + n)) {
            n++;
        }
        String name = "Hồ sơ " + n;
        profiles.put(profile, snapshot());
        profiles.put(name, snapshot());
        profile = name;
        save();
        return name;
    }

    /** Xoá hồ sơ (không xoá được "Mặc định"); đang dùng thì quay về "Mặc định". */
    public void deleteProfile(String name) {
        if (name.equals(DEFAULT_PROFILE)) {
            return;
        }
        profiles.remove(name);
        if (name.equals(profile)) {
            load(DEFAULT_PROFILE);
        } else {
            save();
        }
    }

    public static boolean blockedByServer(Feature f) {
        return LunaConfig.get().disabledModules.contains(f.id);
    }

    /**
     * Kết quả {@link #on} của từng tính năng, tra theo thứ tự enum. {@code on()} được gọi cả trăm lần mỗi khung hình (mỗi thực thể,
     * mỗi ô HUD, mỗi mixin) mà trước đây mỗi lần là 3 lần tra bảng băm (danh sách chủ server tắt + bật/tắt theo id) → giữ sẵn
     * một mảng boolean, chỉ dựng lại khi bật/tắt đổi ({@link #invalidate()}).
     */
    private static boolean[] onCache;
    private static volatile boolean onValid;

    /** Báo bảng bật/tắt đã đổi (gọi sau mọi lần sửa {@link #enabled} hoặc đổi hồ sơ) để {@link #on} dựng lại. */
    public static void invalidate() {
        onValid = false;
    }

    private static boolean[] rebuildOn() {
        Feature[] all = Feature.values();
        boolean[] c = new boolean[all.length];
        Map<String, Boolean> map = get().enabled;
        for (Feature f : all) {
            c[f.ordinal()] = !blockedByServer(f) && Support.has(f) && map.getOrDefault(f.id, f.defaultOn);
        }
        onCache = c;
        onValid = true;
        return c;
    }

    /** Đang bật, không bị chủ server tắt và bản game này làm được. Rất rẻ: một lần đọc mảng. */
    public static boolean on(Feature f) {
        boolean[] c = onValid ? onCache : rebuildOn();
        return c[f.ordinal()];
    }

    /** Đặt bật/tắt thẳng (không lưu file) — DevShot dùng để chụp. */
    public void setEnabled(Feature f, boolean value) {
        enabled.put(f.id, value);
        invalidate();
    }

    public void toggle(Feature f) {
        enabled.put(f.id, !enabled.getOrDefault(f.id, f.defaultOn));
        invalidate();
        save();
    }
}
