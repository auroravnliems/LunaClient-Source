package net.asgmc.lunaclient.features;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.mojang.blaze3d.platform.InputConstants;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import net.asgmc.lunaclient.LunaClientMod;
import net.asgmc.lunaclient.compat.Keys;
import net.asgmc.lunaclient.compat.Mc;
import net.asgmc.lunaclient.screen.RadioScreen;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.util.Util;

/**
 * Radio + Media player: gọi cầu nối của launcher (HTTP 127.0.0.1, cổng + token truyền qua tham số JVM) — launcher phát đài
 * và đọc bài đang phát trên máy (src-tauri/src/bridge.rs). Mở game không qua launcher thì hai module báo không dùng được.
 */
public final class Media {
    private Media() {}

    private static final int PORT = Integer.getInteger("lunaclient.bridge.port", 0);
    private static final String TOKEN = System.getProperty("lunaclient.bridge.token", "");
    private static final HttpClient HTTP = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(2)).build();

    private static final Keys.Group CATEGORY = Keys.group("media");
    public static KeyMapping playPauseKey;
    public static KeyMapping nextKey;
    public static KeyMapping prevKey;
    public static KeyMapping radioKey;

    /** Bài đang phát trên máy (cập nhật mỗi 2 giây khi module bật). */
    public static volatile boolean mediaAvailable = true;
    public static volatile boolean mediaActive;
    public static volatile boolean mediaPlaying;
    public static volatile String title = "";
    public static volatile String artist = "";
    public static volatile String app = "";

    /** Đài đang phát: status = playing | loading | paused | stopped. */
    public static volatile boolean radioAvailable = true;
    public static volatile String radioStatus = "stopped";
    public static volatile String radioName = "";
    public static volatile double radioVolume = 0.5;

    private static long lastPoll;
    private static boolean polling;

    public static boolean connected() {
        return PORT > 0 && !TOKEN.isEmpty();
    }

    public static void init() {
        playPauseKey = Keys.register("key.lunaclient.media_toggle", InputConstants.UNKNOWN.getValue(), CATEGORY);
        nextKey = Keys.register("key.lunaclient.media_next", InputConstants.UNKNOWN.getValue(), CATEGORY);
        prevKey = Keys.register("key.lunaclient.media_prev", InputConstants.UNKNOWN.getValue(), CATEGORY);
        radioKey = Keys.register("key.lunaclient.radio", InputConstants.UNKNOWN.getValue(), CATEGORY);
        ClientTickEvents.END_CLIENT_TICK.register(Media::tick);
    }

    private static void tick(Minecraft mc) {
        while (playPauseKey.consumeClick()) {
            command("toggle");
        }
        while (nextKey.consumeClick()) {
            command("next");
        }
        while (prevKey.consumeClick()) {
            command("prev");
        }
        while (radioKey.consumeClick()) {
            if (ModSettings.on(Feature.RADIO) && Mc.screen() == null) {
                Mc.setScreen(new RadioScreen(null));
            }
        }
        boolean wantMedia = ModSettings.on(Feature.MEDIA_PLAYER);
        boolean wantRadio = ModSettings.on(Feature.RADIO) || Mc.screen() instanceof RadioScreen;
        long now = Util.getMillis();
        if (!connected() || polling || (!wantMedia && !wantRadio) || now - lastPoll < 2000) {
            return;
        }
        lastPoll = now;
        polling = true;
        CompletableFuture<Void> media = wantMedia ? get("/media").thenAccept(Media::readMedia) : CompletableFuture.completedFuture(null);
        CompletableFuture<Void> radio = wantRadio ? get("/radio").thenAccept(Media::readRadio) : CompletableFuture.completedFuture(null);
        CompletableFuture.allOf(media, radio).whenComplete((v, e) -> polling = false);
    }

    /** Đọc lại ngay trạng thái đài (sau khi bấm phát / dừng). */
    public static void refreshRadio() {
        if (connected()) {
            get("/radio").thenAccept(Media::readRadio);
        }
    }

    private static String str(JsonObject o, String k) {
        JsonElement e = o.get(k);
        return e == null || e.isJsonNull() ? "" : e.getAsString();
    }

    private static boolean bool(JsonObject o, String k) {
        JsonElement e = o.get(k);
        return e != null && !e.isJsonNull() && e.getAsBoolean();
    }

    private static void readMedia(JsonObject o) {
        mediaAvailable = bool(o, "available");
        mediaActive = bool(o, "active");
        mediaPlaying = bool(o, "playing");
        title = str(o, "title");
        artist = str(o, "artist");
        app = str(o, "app");
    }

    private static void readRadio(JsonObject o) {
        radioAvailable = bool(o, "available");
        radioStatus = str(o, "status");
        radioName = str(o, "name");
        if (o.has("volume")) {
            radioVolume = o.get("volume").getAsDouble();
        }
    }

    // ------------------------------------------------------------------ lệnh

    /** Điều khiển trình phát nhạc trên máy: toggle | next | prev. */
    public static void command(String cmd) {
        if (connected() && ModSettings.on(Feature.MEDIA_PLAYER)) {
            post("/media/" + cmd, new JsonObject()).thenRun(() -> lastPoll = 0);
        }
    }

    public static CompletableFuture<JsonObject> playRadio(Station s) {
        JsonObject body = new JsonObject();
        body.addProperty("name", s.name());
        body.addProperty("url", s.url());
        radioStatus = "loading";
        radioName = s.name();
        return post("/radio/play", body).whenComplete((o, e) -> refreshRadio());
    }

    public static void stopRadio() {
        radioStatus = "stopped";
        radioName = "";
        post("/radio/stop", new JsonObject()).whenComplete((o, e) -> refreshRadio());
    }

    public static void setVolume(double v) {
        radioVolume = Math.max(0, Math.min(1, v));
        JsonObject body = new JsonObject();
        body.addProperty("volume", radioVolume);
        post("/radio/volume", body);
    }

    public record Station(String name, String url, String country, String codec, int bitrate) {}

    /** Danh sách đài theo nhóm (vn, lofi, pop, edm, kpop, chill); lỗi mạng → ném lỗi kèm thông báo của launcher. */
    public static CompletableFuture<List<Station>> stations(String group) {
        return get("/radio/stations?group=" + group).thenApply(o -> {
            if (o.has("error")) {
                throw new IllegalStateException(str(o, "error"));
            }
            List<Station> out = new ArrayList<>();
            JsonArray arr = o.getAsJsonArray("stations");
            for (JsonElement e : arr) {
                JsonObject s = e.getAsJsonObject();
                out.add(new Station(str(s, "name"), str(s, "url"), str(s, "country"), str(s, "codec"),
                        s.has("bitrate") ? s.get("bitrate").getAsInt() : 0));
            }
            return out;
        });
    }

    // ------------------------------------------------------------------ HTTP

    private static HttpRequest.Builder request(String path) {
        return HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + PORT + path))
                .timeout(Duration.ofSeconds(10))
                .header("X-Luna-Token", TOKEN);
    }

    private static CompletableFuture<JsonObject> send(HttpRequest req) {
        if (!connected()) {
            return CompletableFuture.failedFuture(new IllegalStateException("Chưa mở game từ launcher"));
        }
        return HTTP.sendAsync(req, HttpResponse.BodyHandlers.ofString())
                .thenApply(r -> JsonParser.parseString(r.body()).getAsJsonObject())
                .whenComplete((o, e) -> {
                    if (e != null) {
                        LunaClientMod.LOGGER.debug("Cầu nối launcher: {}", e.toString());
                    }
                });
    }

    private static CompletableFuture<JsonObject> get(String path) {
        return send(request(path).GET().build());
    }

    private static CompletableFuture<JsonObject> post(String path, JsonObject body) {
        return send(request(path).header("Content-Type", "application/json")
                .POST(HttpRequest.BodyPublishers.ofString(body.toString())).build());
    }
}
