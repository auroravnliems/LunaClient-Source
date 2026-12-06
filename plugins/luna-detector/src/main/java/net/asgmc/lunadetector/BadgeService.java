package net.asgmc.lunadetector;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import io.papermc.paper.threadedregions.scheduler.ScheduledTask;

import java.io.IOException;
import java.io.InputStream;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;

/**
 * Hỏi dịch vụ huy hiệu của LunaClient xem ai đang mở client. Chạy hoàn toàn bất đồng bộ
 * (AsyncScheduler của Paper/Folia), không bao giờ chặn luồng chính hay luồng vùng.
 */
final class BadgeService {
    private static final int MAX_PER_REQUEST = 500;
    private static final int MAX_RESPONSE_BYTES = 4 * 1024 * 1024;
    private static final long WARN_EVERY_MILLIS = 10 * 60 * 1000L;

    private final LunaClientDetectorPlugin plugin;
    private final ClientRegistry registry;
    private final AtomicBoolean pollRunning = new AtomicBoolean();

    private volatile ScheduledTask task;
    private volatile HttpClient client;
    private volatile long lastWarnMillis;
    private volatile boolean lastOk = true;

    BadgeService(LunaClientDetectorPlugin plugin, ClientRegistry registry) {
        this.plugin = plugin;
        this.registry = registry;
    }

    /** (Khởi động lại) việc hỏi định kỳ theo cấu hình hiện tại. */
    void restart() {
        stop();
        Settings cfg = plugin.settings();
        if (!cfg.badgeActive()) {
            plugin.getLogger().info("Nguồn dịch vụ huy hiệu đang tắt.");
            return;
        }
        client = HttpClient.newBuilder()
                .connectTimeout(Duration.ofSeconds(cfg.badgeTimeoutSeconds))
                .followRedirects(HttpClient.Redirect.NORMAL)
                .build();
        task = plugin.getServer().getAsyncScheduler().runAtFixedRate(plugin, t -> poll(),
                5, cfg.badgeIntervalSeconds, TimeUnit.SECONDS);
        plugin.getLogger().info("Hỏi dịch vụ huy hiệu mỗi " + cfg.badgeIntervalSeconds + " giây: " + cfg.badgeUrl);
    }

    void stop() {
        ScheduledTask t = task;
        task = null;
        if (t != null) {
            t.cancel();
        }
    }

    /** Hỏi riêng cho một người chơi ngay (dùng sau khi vào server, chạy bất đồng bộ). */
    void lookupNow(UUID uuid) {
        if (!plugin.settings().badgeActive() || client == null) {
            return;
        }
        plugin.getServer().getAsyncScheduler().runNow(plugin, t -> lookup(List.of(uuid)));
    }

    private void poll() {
        if (!plugin.settings().badgeActive()) {
            return;
        }
        if (!pollRunning.compareAndSet(false, true)) {
            return; // lần trước chưa xong
        }
        try {
            List<UUID> all = new ArrayList<>(registry.trackedUuids());
            for (int i = 0; i < all.size(); i += MAX_PER_REQUEST) {
                lookup(all.subList(i, Math.min(all.size(), i + MAX_PER_REQUEST)));
            }
        } catch (RuntimeException e) {
            warn("Lỗi không mong đợi khi hỏi dịch vụ huy hiệu: " + e);
        } finally {
            pollRunning.set(false);
        }
    }

    /** Gửi một lô UUID rồi cập nhật trạng thái. Chạy trên luồng bất đồng bộ. */
    private void lookup(List<UUID> batch) {
        Settings cfg = plugin.settings();
        HttpClient http = client;
        if (batch.isEmpty() || http == null || cfg.badgeUrl == null) {
            return;
        }
        JsonArray arr = new JsonArray();
        for (UUID u : batch) {
            arr.add(u.toString());
        }
        JsonObject body = new JsonObject();
        body.add("uuids", arr);
        HttpRequest req = HttpRequest.newBuilder(cfg.badgeUrl)
                .timeout(Duration.ofSeconds(cfg.badgeTimeoutSeconds))
                .header("Content-Type", "application/json")
                .header("Accept", "application/json")
                .header("User-Agent", "LunaClientDetector/" + plugin.getPluginMeta().getVersion())
                .POST(HttpRequest.BodyPublishers.ofString(body.toString(), StandardCharsets.UTF_8))
                .build();
        try {
            HttpResponse<InputStream> res = http.send(req, HttpResponse.BodyHandlers.ofInputStream());
            String text;
            try (InputStream in = res.body()) {
                byte[] bytes = in.readNBytes(MAX_RESPONSE_BYTES + 1);
                if (bytes.length > MAX_RESPONSE_BYTES) {
                    throw new IOException("phản hồi quá lớn");
                }
                text = new String(bytes, StandardCharsets.UTF_8);
            }
            if (res.statusCode() / 100 != 2) {
                throw new IOException("HTTP " + res.statusCode());
            }
            Set<UUID> online = parse(text);
            for (UUID u : batch) {
                registry.onBadge(u, online.contains(u));
            }
            if (!lastOk) {
                plugin.getLogger().info("Dịch vụ huy hiệu đã hoạt động trở lại.");
            }
            lastOk = true;
            plugin.debug("Huy hiệu: hỏi " + batch.size() + " người, " + online.size() + " người đang mở client.");
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        } catch (Exception e) {
            lastOk = false;
            warn("Không hỏi được dịch vụ huy hiệu (" + e.getClass().getSimpleName() + ": " + e.getMessage()
                    + "). Giữ nguyên trạng thái cũ, sẽ thử lại lần sau.");
        }
    }

    /** Đọc {"users":[{"uuid":"..."}]}; UUID có hoặc không có gạch. Phần tử lỗi bị bỏ qua. */
    static Set<UUID> parse(String json) {
        Set<UUID> out = new HashSet<>();
        JsonElement root = JsonParser.parseString(json);
        if (!root.isJsonObject()) {
            return out;
        }
        JsonElement users = root.getAsJsonObject().get("users");
        if (users == null || !users.isJsonArray()) {
            return out;
        }
        for (JsonElement e : users.getAsJsonArray()) {
            if (!e.isJsonObject()) {
                continue;
            }
            JsonElement id = e.getAsJsonObject().get("uuid");
            if (id == null || !id.isJsonPrimitive()) {
                continue;
            }
            UUID u = parseUuid(id.getAsString());
            if (u != null) {
                out.add(u);
            }
        }
        return out;
    }

    static UUID parseUuid(String s) {
        if (s == null) {
            return null;
        }
        String hex = s.replace("-", "").trim();
        if (hex.length() != 32) {
            return null;
        }
        try {
            long hi = Long.parseUnsignedLong(hex.substring(0, 16), 16);
            long lo = Long.parseUnsignedLong(hex.substring(16), 16);
            return new UUID(hi, lo);
        } catch (NumberFormatException e) {
            return null;
        }
    }

    /** Ghi cảnh báo nhưng không quá một lần mỗi 10 phút để khỏi tràn log khi dịch vụ sập. */
    private void warn(String msg) {
        long now = System.currentTimeMillis();
        if (now - lastWarnMillis >= WARN_EVERY_MILLIS) {
            lastWarnMillis = now;
            plugin.getLogger().warning(msg);
        } else {
            plugin.debug(msg);
        }
    }
}
