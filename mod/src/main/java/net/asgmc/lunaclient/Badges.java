package net.asgmc.lunaclient;

import net.asgmc.lunaclient.compat.Profiles;
import com.google.gson.Gson;
import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.net.http.WebSocket;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Collection;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionStage;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.ScheduledFuture;
import java.util.concurrent.TimeUnit;
import net.asgmc.lunaclient.features.ModSettings;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ClientPacketListener;
import net.minecraft.client.multiplayer.PlayerInfo;
import net.minecraft.network.chat.Component;
//? if >=1.21.9
import net.minecraft.network.chat.FontDescription;
import net.minecraft.network.chat.MutableComponent;
import net.minecraft.resources.Identifier;

/**
 * Huy hiệu ☾ cạnh tên người dùng LunaClient (danh sách Tab và tên trên đầu), cape + cosmetics của họ.
 *
 * <p><b>Kênh trực tiếp</b> (máy chủ {@code /v1/live}, WebSocket — {@code services/badge-api/src/live.rs}): mở ngay khi game
 * chạy và báo "mình đang dùng LunaClient" ({@code hello}), nên lúc mình vào server người khác đã biết sẵn. Mỗi lần danh
 * sách Tab có người mới (kiểm 4 tick/lần, không cần mixin gói tin) gửi {@code add} → máy chủ trả ngay ai trong số đó dùng
 * LunaClient; máy chủ còn tự đẩy tin khi ai đó vào game, đổi cape, mặc / tháo cosmetics ở launcher hay thoát game. Mỗi 60
 * giây gửi {@code sync} (cả danh sách) để tự sửa nếu lỡ tin.
 *
 * <p><b>Dự phòng HTTP</b> (máy chủ cũ / mạng chặn WebSocket): heartbeat 30 giây + lookup 15 giây như trước, kèm lookup
 * ngay khi có người mới. Kết nối lại kênh trực tiếp theo nhịp 2 → 60 giây.
 *
 * <p>Mọi trạng thái chỉ sửa trên MỘT luồng riêng ({@code LunaClient-Badges}); luồng game chỉ đọc.
 */
public final class Badges {
    private Badges() {}

    /** Người dùng LunaClient đang thấy: uuid → cape + cosmetics. */
    private record Info(Capes.Cape cape, Map<String, String> cosmetics) {}

    private static final Map<UUID, Info> KNOWN = new ConcurrentHashMap<>();
    private static final Gson GSON = new Gson();
    //? if >=1.21.9 {
    private static final FontDescription FONT =
            new FontDescription.Resource(Identifier.fromNamespaceAndPath("lunaclient", "badge"));
    //?} else {
    /*private static final Identifier FONT = Identifier.fromNamespaceAndPath("lunaclient", "badge");
    *///?}
    /** Ký tự riêng (vùng Private Use) được font lunaclient:badge vẽ thành biểu tượng mặt trăng. */
    private static final String GLYPH = "\uE000"; // viết bằng mã thoát: ký tự Private Use dễ bị trình sửa nuốt mất (lỗi 1.0.1)

    private static final long HEARTBEAT_MS = 30_000;
    private static final long LOOKUP_MS = 15_000;
    private static final long SYNC_MS = 60_000;
    private static final int MAX_LOOKUP = 500;

    private static HttpClient http;
    private static ScheduledExecutorService scheduler;

    // ---- chỉ luồng Badges
    /** Người chơi trong danh sách Tab (bản chụp mới nhất từ luồng game). */
    private static Set<UUID> around = Set.of();
    private static @org.jetbrains.annotations.Nullable WebSocket live;
    private static CompletableFuture<?> sending = CompletableFuture.completedFuture(null);
    private static boolean connecting;
    private static long retryMs = 2_000;
    private static long lastHeartbeat;
    private static long lastLookup;
    private static long lastSync;
    private static @org.jetbrains.annotations.Nullable ScheduledFuture<?> pendingLookup;
    private static final Set<UUID> pendingNew = new HashSet<>();
    private static @org.jetbrains.annotations.Nullable UUID self;
    private static String selfName = "";

    // ---- chỉ luồng game
    private static Set<UUID> lastSeen = Set.of();
    private static int tickCounter;
    private static boolean started;

    public static void start() {
        String api = LunaConfig.get().badgeApi;
        if (api == null || api.isBlank() || scheduler != null) {
            return;
        }
        http = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(5)).build();
        scheduler = Executors.newSingleThreadScheduledExecutor(r -> {
            Thread t = new Thread(r, "LunaClient-Badges");
            t.setDaemon(true);
            return t;
        });
        ClientTickEvents.END_CLIENT_TICK.register(Badges::gameTick);
        scheduler.scheduleWithFixedDelay(Badges::periodic, 1, 1, TimeUnit.SECONDS);
    }

    /** Đổi cape: báo ngay (kênh trực tiếp) hoặc gửi heartbeat ở lượt kế tiếp. */
    public static void capeChanged() {
        if (scheduler == null) {
            return;
        }
        scheduler.execute(() -> {
            JsonObject m = new JsonObject();
            m.addProperty("t", "cape");
            m.addProperty("cape", ModSettings.get().cape);
            if (!send(m)) {
                lastHeartbeat = 0;
            }
        });
    }

    public static boolean has(UUID id) {
        return id != null && KNOWN.containsKey(id);
    }

    /** Huy hiệu + khoảng trắng dựng một lần, dùng chung (decorate chạy mỗi người dùng LunaClient mỗi khung hình; component không bị sửa). */
    private static final MutableComponent BADGE = Component.literal(GLYPH).withStyle(s -> s.withFont(FONT).withColor(0xFFFFFF));
    private static final MutableComponent SPACE = Component.literal(" ");

    /** Thêm huy hiệu trước tên nếu người chơi này dùng LunaClient. */
    public static Component decorate(UUID id, Component name) {
        if (name == null || !has(id)) {
            return name;
        }
        return Component.empty().append(BADGE).append(SPACE).append(name);
    }

    static String api(String path) {
        String base = LunaConfig.get().badgeApi.trim();
        return (base.endsWith("/") ? base.substring(0, base.length() - 1) : base) + path;
    }

    // ============================================================================================ luồng game

    /** 4 tick/lần: chụp danh sách Tab (chỉ đọc an toàn ở luồng game), có thay đổi thì chuyển cho luồng Badges. */
    private static void gameTick(Minecraft mc) {
        if (!started) {
            UUID id = mc.getUser().getProfileId();
            if (id == null) {
                return;
            }
            started = true;
            String name = mc.getUser().getName();
            scheduler.execute(() -> {
                self = id;
                selfName = name;
                connect();
            });
        }
        if (++tickCounter % 4 != 0) {
            return;
        }
        ClientPacketListener conn = mc.getConnection();
        Set<UUID> now;
        if (conn == null) {
            now = Set.of();
        } else {
            Collection<PlayerInfo> infos = conn.getOnlinePlayers();
            if (infos.size() == lastSeen.size()) {
                boolean same = true;
                for (PlayerInfo info : infos) {
                    if (!lastSeen.contains(Profiles.id(info.getProfile()))) {
                        same = false;
                        break;
                    }
                }
                if (same) {
                    return;
                }
            }
            now = new HashSet<>();
            for (PlayerInfo info : infos) {
                now.add(Profiles.id(info.getProfile()));
            }
        }
        if (now.equals(lastSeen)) {
            return;
        }
        Set<UUID> snapshot = Set.copyOf(now);
        lastSeen = snapshot;
        scheduler.execute(() -> aroundChanged(snapshot));
    }

    // ============================================================================================ luồng Badges

    private static void aroundChanged(Set<UUID> now) {
        Set<UUID> before = around;
        around = now;
        List<UUID> added = new ArrayList<>();
        for (UUID u : now) {
            if (!before.contains(u)) {
                added.add(u);
            }
        }
        List<UUID> removed = new ArrayList<>();
        for (UUID u : before) {
            if (!now.contains(u)) {
                removed.add(u);
            }
        }
        if (now.isEmpty()) {
            KNOWN.clear();
            publish();
        } else if (!removed.isEmpty() && KNOWN.keySet().removeAll(removed)) {
            publish();
        }
        if (live != null) {
            if (!added.isEmpty()) {
                send(listMessage("add", added));
            }
            if (!removed.isEmpty()) {
                send(listMessage("remove", removed));
            }
            return;
        }
        // Dự phòng HTTP: gom người mới trong 150 ms rồi hỏi một lần.
        pendingNew.addAll(added);
        if (!pendingNew.isEmpty() && pendingLookup == null) {
            pendingLookup = scheduler.schedule(() -> {
                pendingLookup = null;
                List<UUID> ids = new ArrayList<>(pendingNew);
                pendingNew.clear();
                ids.retainAll(around);
                if (live == null && !ids.isEmpty()) {
                    httpLookup(ids, false);
                }
            }, 150, TimeUnit.MILLISECONDS);
        }
    }

    /** Mỗi giây: kết nối lại / sync định kỳ / dự phòng HTTP khi chưa có kênh trực tiếp. */
    private static void periodic() {
        try {
            long now = System.currentTimeMillis();
            if (live != null) {
                if (now - lastSync >= SYNC_MS) {
                    sendSync();
                }
                return;
            }
            if (self == null) {
                return;
            }
            // Như bản cũ: chỉ heartbeat / lookup HTTP khi đang ở trong một thế giới.
            if (around.isEmpty()) {
                return;
            }
            if (now - lastHeartbeat > HEARTBEAT_MS) {
                JsonObject hb = new JsonObject();
                hb.addProperty("uuid", self.toString());
                hb.addProperty("name", selfName);
                hb.addProperty("brand", LunaConfig.get().brandId);
                hb.addProperty("cape", ModSettings.get().cape);
                if (post("/v1/heartbeat", hb).statusCode() / 100 == 2) {
                    lastHeartbeat = now;
                }
            }
            if (now - lastLookup >= LOOKUP_MS) {
                lastLookup = now;
                httpLookup(new ArrayList<>(around), true);
            }
        } catch (Exception e) {
            LunaClientMod.LOGGER.debug("Huy hiệu: {}", e.toString());
        }
    }

    private static void httpLookup(List<UUID> ids, boolean full) {
        try {
            JsonObject q = new JsonObject();
            JsonArray arr = new JsonArray();
            ids.stream().limit(MAX_LOOKUP).forEach(id -> arr.add(id.toString()));
            q.add("uuids", arr);
            HttpResponse<String> res = post("/v1/lookup", q);
            if (res.statusCode() == 200) {
                apply(GSON.fromJson(res.body(), JsonObject.class).getAsJsonArray("users"), full);
            }
        } catch (Exception e) {
            LunaClientMod.LOGGER.debug("Huy hiệu: {}", e.toString());
        }
    }

    private static HttpResponse<String> post(String path, JsonObject body) throws Exception {
        HttpRequest req = HttpRequest.newBuilder(URI.create(api(path)))
                .timeout(Duration.ofSeconds(8))
                .header("Content-Type", "application/json")
                .header("User-Agent", "LunaClient-Mod/" + LunaClientMod.VERSION)
                .POST(HttpRequest.BodyPublishers.ofString(GSON.toJson(body)))
                .build();
        return http.send(req, HttpResponse.BodyHandlers.ofString());
    }

    // ---------------------------------------------------------------------------------------- kênh trực tiếp

    private static void connect() {
        if (live != null || connecting || self == null) {
            return;
        }
        String base = api("/v1/live");
        URI uri;
        if (base.startsWith("https://")) {
            uri = URI.create("wss://" + base.substring(8));
        } else if (base.startsWith("http://")) {
            uri = URI.create("ws://" + base.substring(7));
        } else {
            return;
        }
        connecting = true;
        http.newWebSocketBuilder()
                .connectTimeout(Duration.ofSeconds(5))
                .header("User-Agent", "LunaClient-Mod/" + LunaClientMod.VERSION)
                .buildAsync(uri, new Listener())
                .whenComplete((ws, err) -> scheduler.execute(() -> {
                    connecting = false;
                    if (err != null) {
                        LunaClientMod.LOGGER.debug("Huy hiệu: chưa mở được kênh trực tiếp ({}), dùng HTTP", err.toString());
                        retryLater();
                        return;
                    }
                    live = ws;
                    sending = CompletableFuture.completedFuture(null);
                    retryMs = 2_000;
                    JsonObject hello = new JsonObject();
                    hello.addProperty("t", "hello");
                    hello.addProperty("uuid", self.toString());
                    hello.addProperty("name", selfName);
                    hello.addProperty("brand", LunaConfig.get().brandId);
                    hello.addProperty("cape", ModSettings.get().cape);
                    send(hello);
                    sendSync();
                    LunaClientMod.LOGGER.info("Huy hiệu: đã mở kênh trực tiếp");
                }));
    }

    private static void retryLater() {
        long wait = retryMs;
        retryMs = Math.min(retryMs * 2, 60_000);
        scheduler.schedule(Badges::connect, wait, TimeUnit.MILLISECONDS);
    }

    private static void dropped(WebSocket ws) {
        if (live != ws) {
            return;
        }
        live = null;
        // HTTP tiếp quản ngay: lookup ở giây kế tiếp.
        lastLookup = 0;
        lastHeartbeat = 0;
        retryLater();
    }

    private static void sendSync() {
        lastSync = System.currentTimeMillis();
        send(listMessage("sync", around));
    }

    private static JsonObject listMessage(String type, Collection<UUID> ids) {
        JsonObject m = new JsonObject();
        m.addProperty("t", type);
        JsonArray arr = new JsonArray();
        ids.stream().limit(MAX_LOOKUP).forEach(id -> arr.add(id.toString()));
        m.add("uuids", arr);
        return m;
    }

    /** Gửi một tin trên kênh trực tiếp (nối đuôi: WebSocket Java không cho gửi chồng). false = chưa có kênh. */
    private static boolean send(JsonObject m) {
        WebSocket ws = live;
        if (ws == null) {
            return false;
        }
        String text = GSON.toJson(m);
        sending = sending.thenCompose(x -> ws.sendText(text, true)).exceptionally(err -> {
            scheduler.execute(() -> dropped(ws));
            return null;
        });
        return true;
    }

    private static void onMessage(String text) {
        try {
            JsonObject m = GSON.fromJson(text, JsonObject.class);
            String t = m.has("t") ? m.get("t").getAsString() : "";
            switch (t) {
                case "users" -> apply(m.getAsJsonArray("users"), false);
                case "sync" -> apply(m.getAsJsonArray("users"), true);
                case "gone" -> {
                    boolean changed = false;
                    for (JsonElement e : m.getAsJsonArray("uuids")) {
                        changed |= KNOWN.remove(fromHex(e.getAsString())) != null;
                    }
                    if (changed) {
                        publish();
                    }
                }
                default -> {}
            }
        } catch (Exception e) {
            LunaClientMod.LOGGER.debug("Huy hiệu: tin lạ ({})", e.toString());
        }
    }

    private static final class Listener implements WebSocket.Listener {
        private final StringBuilder buf = new StringBuilder();

        @Override
        public CompletionStage<?> onText(WebSocket ws, CharSequence data, boolean last) {
            buf.append(data);
            if (last) {
                String text = buf.toString();
                buf.setLength(0);
                scheduler.execute(() -> onMessage(text));
            }
            ws.request(1);
            return null;
        }

        @Override
        public CompletionStage<?> onClose(WebSocket ws, int status, String reason) {
            scheduler.execute(() -> dropped(ws));
            return null;
        }

        @Override
        public void onError(WebSocket ws, Throwable error) {
            LunaClientMod.LOGGER.debug("Huy hiệu: kênh trực tiếp lỗi ({})", error.toString());
            scheduler.execute(() -> dropped(ws));
        }
    }

    // ---------------------------------------------------------------------------------------- áp kết quả

    /** {@code full}: danh sách đầy đủ (ai không có = không dùng LunaClient); không thì chỉ thêm / cập nhật. */
    private static void apply(JsonArray users, boolean full) {
        Map<UUID, Info> found = new HashMap<>();
        for (JsonElement e : users) {
            JsonObject u = e.getAsJsonObject();
            UUID id = fromHex(u.get("uuid").getAsString());
            if (!around.contains(id)) {
                continue; // tin đến muộn sau khi người đó đã rời đi
            }
            Capes.Cape cape = u.has("cape") ? Capes.Cape.byId(u.get("cape").getAsString()) : null;
            // Cosmetics của tài khoản LunaClient (máy chủ đã kiểm quyền sở hữu): ô → "id@version".
            Map<String, String> slots = new HashMap<>();
            if (u.has("cosmetics") && u.get("cosmetics").isJsonObject()) {
                for (var en : u.getAsJsonObject("cosmetics").entrySet()) {
                    if (en.getValue().isJsonPrimitive()) {
                        slots.put(en.getKey(), en.getValue().getAsString());
                    }
                }
            }
            found.put(id, new Info(cape, Map.copyOf(slots)));
        }
        if (full) {
            KNOWN.keySet().retainAll(found.keySet());
        }
        KNOWN.putAll(found);
        publish();
    }

    /** Đẩy trạng thái sang cape / cosmetics (cả hai tự bỏ người không còn trong danh sách). */
    private static void publish() {
        Map<UUID, Capes.Cape> capes = new HashMap<>();
        Map<UUID, Map<String, String>> worn = new HashMap<>();
        KNOWN.forEach((id, info) -> {
            if (info.cape() != null) {
                capes.put(id, info.cape());
            }
            if (!info.cosmetics().isEmpty()) {
                worn.put(id, info.cosmetics());
            }
        });
        if (KNOWN.isEmpty()) {
            Capes.clearOthers();
            RemoteCosmetics.clear();
        } else {
            Capes.replaceOthers(capes);
            RemoteCosmetics.replaceWorn(worn);
        }
    }

    private static UUID fromHex(String hex) {
        String h = hex.replace("-", "");
        return new UUID(Long.parseUnsignedLong(h.substring(0, 16), 16), Long.parseUnsignedLong(h.substring(16), 16));
    }
}
