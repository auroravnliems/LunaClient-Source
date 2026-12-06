package net.asgmc.lunaclient;

import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.mojang.blaze3d.platform.NativeImage;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.Map;
import java.util.TreeMap;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;
import net.asgmc.lunaclient.compat.Nullable;
import net.asgmc.lunaclient.cosmetic.ItemModel;
import net.asgmc.lunaclient.cosmetic.LunaModel;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.minecraft.client.Minecraft;
//? if >=1.21.9
import net.minecraft.core.ClientAsset;
import net.minecraft.client.renderer.texture.DynamicTexture;
import net.minecraft.resources.Identifier;

/**
 * Cosmetics tải từ máy chủ (services/badge-api/src/cosmetics.rs): thêm món mới không cần bản mod mới.
 *
 * <p>Dịch vụ huy hiệu trả {@code cosmetics {ô: "id@version"}} cho mỗi người đang online ({@link Badges}) — đã kiểm quyền
 * sở hữu ở máy chủ, nên client sửa đổi chỉ tự thấy đồ trên máy mình. Ô {@code cape} thay texture cape của game ({@link Capes});
 * đầu / lưng / vai là mô hình Blockbench ({@link LunaModel}) vẽ bằng {@code CosmeticLayer}.
 *
 * <p>Gói: {@code /v1/cosmetics/file/<id>-<version>.zip}, lưu đệm ở {@code .minecraft/lunaclient/cosmetics/}. Cape động giữ các
 * khung PNG <b>nén</b> trong RAM (~4,6 MB/cape), một luồng phụ giải mã khung kế tiếp, mỗi tick game chép vào MỘT
 * {@link DynamicTexture} rồi upload — không nạp 120 texture lên card đồ hoạ (gói Synth80-V2 cảnh báo 240 MB/cape).
 * Đồng hồ chung theo thời gian thật nên mọi người đeo cùng cape chạy cùng khung. Cape không ai đeo quá 2 giây thì đứng
 * yên; quá 5 phút thì giải phóng.
 */
public final class RemoteCosmetics {
    private RemoteCosmetics() {}

    private static final long MAX_PACK = 16L * 1024 * 1024;
    private static final int MAX_FRAMES = 240;
    private static final long IDLE_ANIMATE_MS = 2_000, EVICT_MS = 5 * 60_000;

    /** Người chơi → (ô → "id@version") đang mặc, theo lần tra cứu gần nhất. */
    private static final Map<UUID, Map<String, String>> WORN = new ConcurrentHashMap<>();
    private static final Map<String, Entry> CACHE = new ConcurrentHashMap<>();

    private static final ExecutorService NET = Executors.newSingleThreadExecutor(r -> daemon(r, "LunaClient cosmetics tải"));
    private static final ExecutorService DECODE = Executors.newSingleThreadExecutor(r -> daemon(r, "LunaClient cosmetics giải mã"));
    private static final HttpClient HTTP = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(8)).build();

    private static Thread daemon(Runnable r, String name) {
        Thread t = new Thread(r, name);
        t.setDaemon(true);
        return t;
    }

    private static final class Entry {
        final String key;
        volatile boolean failed;
        /** Khung PNG nén (cape tĩnh: 1 khung; mô hình: 1 khung = texture.png). */
        byte[][] frames;
        int fps;
        /** Mô hình đầu / lưng / vai (null = cape). Dựng ngoài luồng chính (chỉ là đối tượng Java). */
        volatile LunaModel model;
        /** Mô hình vật phẩm Java (item.json). Có texture động thì `frames` = khung #1 và texture #0 nằm ở baseTexture. */
        volatile ItemModel item;
        byte[] baseTexture;
        Identifier baseTexId;
        DynamicTexture baseTex;
        // Chỉ dùng trên luồng chính:
        Identifier texId;
        DynamicTexture tex;
        //? if >=1.21.9
        ClientAsset.Texture asset;
        int shown = -1;
        Future<NativeImage> next;
        int nextIndex = -1;
        volatile long lastUsed = System.currentTimeMillis();

        Entry(String key) {
            this.key = key;
        }

        boolean ready() {
            return tex != null && (baseTexture == null || baseTex != null);
        }
    }

    public static void init() {
        ClientTickEvents.END_CLIENT_TICK.register(mc -> tick());
        net.asgmc.lunaclient.cosmetic.CosmeticLayer.register();
    }

    /** {@link Badges}: cosmetics của những người đang online (người không còn trong danh sách thì bỏ). */
    static void replaceWorn(Map<UUID, Map<String, String>> found) {
        WORN.keySet().retainAll(found.keySet());
        WORN.putAll(found);
        // Tải trước ngay khi biết ai mặc gì (không đợi khung hình đầu tiên vẽ người đó) → hiện cùng lúc với huy hiệu.
        for (Map<String, String> slots : found.values()) {
            for (String key : slots.values()) {
                CACHE.computeIfAbsent(key, k -> {
                    Entry n = new Entry(k);
                    NET.execute(() -> load(n));
                    return n;
                });
            }
        }
    }

    static void clear() {
        WORN.clear();
    }

    private static @Nullable Entry ready(UUID id, String slot) {
        Map<String, String> w = id == null ? null : WORN.get(id);
        String key = w == null ? null : w.get(slot);
        if (key == null) {
            return null;
        }
        Entry e = CACHE.computeIfAbsent(key, k -> {
            Entry n = new Entry(k);
            NET.execute(() -> load(n));
            return n;
        });
        if (!e.ready()) {
            return null;
        }
        e.lastUsed = System.currentTimeMillis();
        return e;
    }

    /** Mô hình + texture đang mặc ở ô {@code head} / {@code back} / {@code shoulder} (null = không có / đang tải). */
    /** Một món đang mặc: {@code model} (Box UV) HOẶC {@code item} (vật phẩm Java); {@code animTexture} = texture #1 động. */
    public record Worn(@Nullable LunaModel model, @Nullable ItemModel item, Identifier texture, @Nullable Identifier animTexture) {}

    public static @Nullable Worn model(UUID id, String slot) {
        Entry e = ready(id, slot);
        if (e == null) {
            return null;
        }
        if (e.model != null) {
            return new Worn(e.model, null, e.texId, null);
        }
        if (e.item != null) {
            return e.baseTexId != null ? new Worn(null, e.item, e.baseTexId, e.texId) : new Worn(null, e.item, e.texId, null);
        }
        return null;
    }

    /** Cape server của người chơi nếu đã tải xong (null = không có / đang tải → Capes dùng cape cũ nếu có). */
    //? if >=1.21.9 {
    public static ClientAsset.@Nullable Texture cape(UUID id) {
    //?} else {
    /*public static @Nullable Identifier cape(UUID id) {
    *///?}
        Entry e = ready(id, "cape");
        if (e == null || e.model != null) {
            return null;
        }
        //? if >=1.21.9 {
        return e.asset;
        //?} else {
        /*return e.texId;
        *///?}
    }

    //? if >=1.21.9 {
    public static boolean isOurs(ClientAsset.@Nullable Texture t) {
        for (Entry e : CACHE.values()) {
            if (e.asset != null && e.asset == t) {
                return true;
            }
        }
        return false;
    }
    //?} else {
    /*public static boolean isOurs(@Nullable Identifier t) {
        for (Entry e : CACHE.values()) {
            if (e.texId != null && e.texId.equals(t)) {
                return true;
            }
        }
        return false;
    }
    *///?}

    /** Trạng thái cho DevShot / chẩn đoán: mỗi gói đang có — sẵn sàng?, số khung, khung đang hiện. */
    public static String debugState() {
        StringBuilder b = new StringBuilder("đeo ").append(WORN.size()).append(" người");
        for (Entry e : CACHE.values()) {
            b.append(" | ").append(e.key).append(e.failed ? " LỖI" : e.ready() ? " sẵn sàng" : " đang tải");
            if (e.ready()) {
                b.append(e.model != null ? ", mô hình " + e.model.attach
                        : e.item != null ? ", vật phẩm " + e.item.attach + (e.baseTexId != null ? ", động " + e.frames.length + " khung, khung " + e.shown : "")
                        : ", " + e.frames.length + " khung, khung " + e.shown);
            }
        }
        return b.toString();
    }

    // ---------------------------------------------------------------------------------------- Tải gói

    private static Path cacheFile(String key) {
        return Minecraft.getInstance().gameDirectory.toPath().resolve("lunaclient").resolve("cosmetics")
                .resolve(key.replace('@', '-') + ".zip");
    }

    private static void load(Entry e) {
        try {
            String[] p = e.key.split("@", 2);
            if (p.length != 2 || !p[0].matches("[a-z0-9_]{1,40}") || !p[1].matches("[0-9]{1,12}")) {
                throw new IllegalArgumentException("khoá lạ " + e.key);
            }
            Path file = cacheFile(e.key);
            byte[] zip;
            if (Files.isRegularFile(file)) {
                zip = Files.readAllBytes(file);
            } else {
                HttpRequest req = HttpRequest.newBuilder(URI.create(Badges.api("/v1/cosmetics/file/" + p[0] + "-" + p[1] + ".zip")))
                        .timeout(Duration.ofSeconds(60))
                        .header("User-Agent", "LunaClient-Mod/" + LunaClientMod.VERSION)
                        .build();
                HttpResponse<byte[]> res = HTTP.send(req, HttpResponse.BodyHandlers.ofByteArray());
                if (res.statusCode() != 200 || res.body().length > MAX_PACK) {
                    throw new IllegalStateException("HTTP " + res.statusCode());
                }
                zip = res.body();
                Files.createDirectories(file.getParent());
                Path tmp = file.resolveSibling(file.getFileName() + ".part");
                Files.write(tmp, zip);
                Files.move(tmp, file, java.nio.file.StandardCopyOption.REPLACE_EXISTING);
            }
            unpack(e, zip);
            byte[] first = e.frames[0];
            NativeImage img = NativeImage.read(first);
            boolean cape = e.model == null && e.item == null;
            boolean badSize = cape ? img.getWidth() != img.getHeight() * 2 : img.getHeight() < 1;
            if (badSize || img.getWidth() > 2048 || img.getHeight() > 2048) {
                img.close();
                throw new IllegalStateException(e.model == null ? "ảnh cape phải tỉ lệ 2:1, tối đa 2048" : "texture quá lớn");
            }
            NativeImage baseImg = e.baseTexture != null ? NativeImage.read(e.baseTexture) : null;
            Minecraft.getInstance().execute(() -> install(e, img, baseImg));
        } catch (Exception ex) {
            e.failed = true;
            LunaClientMod.LOGGER.warn("Cosmetics: không tải được {}: {}", e.key, ex.toString());
        }
    }

    private static void unpack(Entry e, byte[] zip) throws Exception {
        Map<Integer, byte[]> frames = new TreeMap<>();
        byte[] still = null;
        JsonObject meta = null;
        JsonObject modelJson = null;
        JsonObject itemJson = null;
        byte[] texture = null;
        long total = 0;
        try (ZipInputStream in = new ZipInputStream(new ByteArrayInputStream(zip))) {
            ZipEntry z;
            while ((z = in.getNextEntry()) != null) {
                String n = z.getName();
                boolean frame = n.matches("frames/[0-9]{3}\\.png");
                if (n.equals("model.json") || n.equals("item.json") || n.equals("texture.png")) {
                    byte[] mb = readLimited(in, 4L * 1024 * 1024);
                    total += mb.length;
                    if (n.equals("model.json")) {
                        modelJson = JsonParser.parseString(new String(mb, StandardCharsets.UTF_8)).getAsJsonObject();
                    } else if (n.equals("item.json")) {
                        itemJson = JsonParser.parseString(new String(mb, StandardCharsets.UTF_8)).getAsJsonObject();
                    } else {
                        texture = mb;
                    }
                    continue;
                }
                if (!frame && !n.equals("cape.png") && !n.equals("cosmetic.json")) {
                    continue; // preview.png không dùng trong game
                }
                byte[] b = readLimited(in, 4L * 1024 * 1024);
                total += b.length;
                if (total > 4 * MAX_PACK) {
                    throw new IllegalStateException("gói giải nén quá lớn");
                }
                if (frame) {
                    frames.put(Integer.parseInt(n.substring(7, 10)), b);
                } else if (n.equals("cape.png")) {
                    still = b;
                } else {
                    meta = JsonParser.parseString(new String(b, StandardCharsets.UTF_8)).getAsJsonObject();
                }
            }
        }
        if (meta == null) {
            throw new IllegalStateException("thiếu cosmetic.json");
        }
        String kind = meta.get("kind").getAsString();
        if (!kind.equals("cape") && itemJson != null) {
            if (texture == null) {
                throw new IllegalStateException("gói vật phẩm thiếu texture.png");
            }
            JsonObject placement = meta.has("placement") ? meta.getAsJsonObject("placement") : new JsonObject();
            ItemModel item = ItemModel.parse(itemJson, placement);
            if (item.hasAnim() && !frames.isEmpty()) {
                if (frames.size() > MAX_FRAMES) {
                    throw new IllegalStateException("quá nhiều khung");
                }
                e.frames = frames.values().toArray(new byte[0][]);
                e.fps = Math.max(1, Math.min(30, meta.has("fps") ? meta.get("fps").getAsInt() : 10));
                e.baseTexture = texture;
            } else {
                e.frames = new byte[][] {texture};
                e.fps = 0;
            }
            e.item = item;
            return;
        }
        if (!kind.equals("cape")) {
            if (modelJson == null || texture == null) {
                throw new IllegalStateException("gói mô hình thiếu model.json / texture.png");
            }
            e.model = LunaModel.parse(modelJson);
            e.frames = new byte[][] {texture};
            e.fps = 0;
            return;
        }
        if (!frames.isEmpty()) {
            if (frames.size() > MAX_FRAMES) {
                throw new IllegalStateException("quá nhiều khung");
            }
            e.frames = frames.values().toArray(new byte[0][]);
            e.fps = Math.max(1, Math.min(30, meta.has("fps") ? meta.get("fps").getAsInt() : 20));
        } else if (still != null) {
            e.frames = new byte[][] {still};
            e.fps = 0;
        } else {
            throw new IllegalStateException("gói cape trống");
        }
    }

    private static byte[] readLimited(ZipInputStream in, long max) throws Exception {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        byte[] buf = new byte[16384];
        int r;
        while ((r = in.read(buf)) > 0) {
            out.write(buf, 0, r);
            if (out.size() > max) {
                throw new IllegalStateException("tệp trong gói quá lớn");
            }
        }
        return out.toByteArray();
    }

    /** Luồng chính: đăng ký texture từ khung đầu. */
    private static void install(Entry e, NativeImage first, @Nullable NativeImage baseImg) {
        if (CACHE.get(e.key) != e) {
            first.close();
            if (baseImg != null) {
                baseImg.close();
            }
            return;
        }
        if (baseImg != null) {
            e.baseTexId = Identifier.fromNamespaceAndPath(LunaClientMod.ID, "cosmetic/" + e.key.replace('@', '_') + "_base");
            //? if >=1.21.5 {
            e.baseTex = new DynamicTexture(() -> "LunaClient cosmetic " + e.key + " base", baseImg);
            //?} else {
            /*e.baseTex = new DynamicTexture(baseImg);
            *///?}
            Minecraft.getInstance().getTextureManager().register(e.baseTexId, e.baseTex);
        }
        e.texId = Identifier.fromNamespaceAndPath(LunaClientMod.ID, "cosmetic/" + e.key.replace('@', '_'));
        //? if >=1.21.5 {
        e.tex = new DynamicTexture(() -> "LunaClient cosmetic " + e.key, first);
        //?} else {
        /*e.tex = new DynamicTexture(first);
        *///?}
        Minecraft.getInstance().getTextureManager().register(e.texId, e.tex);
        //? if >=1.21.9
        e.asset = new ClientAsset.ResourceTexture(e.texId, e.texId);
        e.shown = 0;
    }

    // ------------------------------------------------------------------------------------- Chạy khung

    private static void tick() {
        long now = System.currentTimeMillis();
        for (Entry e : CACHE.values()) {
            if (!e.ready()) {
                if (e.failed && now - e.lastUsed > EVICT_MS) {
                    CACHE.remove(e.key); // thử tải lại sau 5 phút
                }
                continue;
            }
            if (now - e.lastUsed > EVICT_MS) {
                release(e);
                continue;
            }
            if (e.fps <= 0 || e.frames.length < 2 || now - e.lastUsed > IDLE_ANIMATE_MS) {
                continue;
            }
            // Đồng hồ chung: khung = (thời gian thật / độ dài khung) mod số khung.
            int want = (int) ((System.nanoTime() / (1_000_000_000L / e.fps)) % e.frames.length);
            if (want == e.shown) {
                continue;
            }
            if (e.next != null && e.next.isDone()) {
                try {
                    NativeImage img = e.next.get();
                    if (img.getWidth() == e.tex.getPixels().getWidth() && img.getHeight() == e.tex.getPixels().getHeight()) {
                        e.tex.getPixels().copyFrom(img);
                        e.tex.upload();
                        e.shown = e.nextIndex;
                    }
                    img.close();
                } catch (Exception ex) {
                    LunaClientMod.LOGGER.debug("Cosmetics: khung lỗi {}", ex.toString());
                }
                e.next = null;
            }
            if (e.next == null) {
                // Giải mã sẵn khung đang cần (nếu chậm hơn đồng hồ thì nhảy tới khung hiện tại, không dồn việc).
                int idx = want;
                byte[] png = e.frames[idx];
                e.nextIndex = idx;
                e.next = DECODE.submit(() -> NativeImage.read(png));
            }
        }
    }

    private static void release(Entry e) {
        CACHE.remove(e.key);
        if (e.next != null) {
            e.next.cancel(false);
            if (e.next.isDone() && !e.next.isCancelled()) {
                try {
                    e.next.get().close();
                } catch (Exception ignored) {
                    // khung chưa giải mã xong — luồng phụ tự bỏ
                }
            }
        }
        Minecraft.getInstance().getTextureManager().release(e.texId);
        if (e.baseTexId != null) {
            Minecraft.getInstance().getTextureManager().release(e.baseTexId);
            e.baseTex = null;
        }
        e.tex = null;
        e.frames = null;
    }
}
