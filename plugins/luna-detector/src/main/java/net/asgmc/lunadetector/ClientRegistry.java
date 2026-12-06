package net.asgmc.lunadetector;

import org.bukkit.Bukkit;
import org.bukkit.entity.Player;

import java.time.Instant;
import java.util.Collection;
import java.util.Optional;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;

/**
 * Kho trạng thái của người chơi đang online + logic quyết định "có đang dùng client không".
 * An toàn luồng: chỉ dùng ConcurrentHashMap và trường volatile, không chạm vào Bukkit trừ lúc bắn sự kiện
 * (và việc đó luôn đi qua scheduler của người chơi để chạy đúng luồng trên Folia).
 */
final class ClientRegistry {
    private final LunaClientDetectorPlugin plugin;
    private final ConcurrentHashMap<UUID, PlayerState> states = new ConcurrentHashMap<>();

    ClientRegistry(LunaClientDetectorPlugin plugin) {
        this.plugin = plugin;
    }

    // ---------- Vòng đời ----------

    /**
     * Trạng thái của phiên mới. Giữ tín hiệu đã nhận TRƯỚC PlayerJoinEvent (1.20.2+: client đăng ký kênh ngay ở pha
     * cấu hình, trước khi vào thế giới) — thoát server thì {@link #remove} đã xoá nên vào lại vẫn là phiên mới.
     */
    PlayerState join(Player player) {
        return states.computeIfAbsent(player.getUniqueId(), id -> new PlayerState(id, player.getName()));
    }

    void remove(UUID uuid) {
        states.remove(uuid);
    }

    void clear() {
        states.clear();
    }

    private PlayerState stateOf(Player player) {
        return states.computeIfAbsent(player.getUniqueId(), id -> new PlayerState(id, player.getName()));
    }

    PlayerState state(UUID uuid) {
        return states.get(uuid);
    }

    Collection<PlayerState> all() {
        return states.values();
    }

    Set<UUID> trackedUuids() {
        return Set.copyOf(states.keySet());
    }

    // ---------- Tín hiệu từ các nguồn ----------

    void onHello(Player player, HelloParser.Hello hello) {
        PlayerState s = stateOf(player);
        s.hello = hello;
        evaluate(s, true);
    }

    void onChannel(Player player, boolean registered) {
        PlayerState s = stateOf(player);
        s.channel = registered;
        if (registered) {
            evaluate(s, false);
        }
    }

    /** Gọi từ luồng bất đồng bộ của dịch vụ huy hiệu. */
    void onBadge(UUID uuid, boolean online) {
        PlayerState s = states.get(uuid);
        if (s == null) {
            return;
        }
        s.badge = online;
        if (online) {
            evaluate(s, false);
        }
    }

    // ---------- Truy vấn ----------

    /** Nguồn đang có hiệu lực theo cấu hình, hoặc null nếu không dùng client. */
    DetectionSource effectiveSource(PlayerState s) {
        Settings cfg = plugin.settings();
        if (cfg.srcHello && s.hello != null) {
            return DetectionSource.HELLO;
        }
        if (cfg.requireHello) {
            return null;
        }
        if (cfg.srcChannel && s.channel) {
            return DetectionSource.CHANNEL;
        }
        if (cfg.srcBadge && s.badge) {
            return DetectionSource.BADGE;
        }
        return null;
    }

    Optional<ClientInfo> info(UUID uuid) {
        PlayerState s = states.get(uuid);
        return s == null ? Optional.empty() : info(s);
    }

    Optional<ClientInfo> info(PlayerState s) {
        DetectionSource src = effectiveSource(s);
        if (src == null) {
            return Optional.empty();
        }
        Settings cfg = plugin.settings();
        Instant since = s.since.updateAndGet(old -> old != null ? old : Instant.now());
        HelloParser.Hello h = s.hello;
        if (src == DetectionSource.HELLO && h != null) {
            return Optional.of(new ClientInfo(h.resolveBrand(cfg.defaultBrand), h.version(), h.mc(), src, since));
        }
        return Optional.of(new ClientInfo(cfg.defaultBrand, "", "", src, since));
    }

    int count() {
        int n = 0;
        for (PlayerState s : states.values()) {
            if (effectiveSource(s) != null) {
                n++;
            }
        }
        return n;
    }

    // ---------- Sự kiện LunaClientDetectEvent ----------

    /**
     * Kiểm tra xem đã đủ điều kiện bắn sự kiện chưa. Gói hello bắn ngay (đã có đủ thông tin);
     * nguồn khác thì chờ {@code hello-wait-ticks} để hello kịp đến.
     */
    private void evaluate(PlayerState s, boolean fromHello) {
        if (s.eventFired.get()) {
            return;
        }
        DetectionSource src = effectiveSource(s);
        if (src == null) {
            return;
        }
        info(s); // chốt thời điểm "since"
        Settings cfg = plugin.settings();
        if (fromHello || src == DetectionSource.HELLO || cfg.helloWaitTicks <= 0) {
            fire(s);
            return;
        }
        if (s.fireScheduled.compareAndSet(false, true)) {
            Player p = Bukkit.getPlayer(s.uuid);
            if (p == null) {
                s.fireScheduled.set(false);
                return;
            }
            p.getScheduler().runDelayed(plugin, t -> fire(s), () -> s.fireScheduled.set(false), cfg.helloWaitTicks);
        }
    }

    private void fire(PlayerState s) {
        if (states.get(s.uuid) != s || !s.eventFired.compareAndSet(false, true)) {
            return;
        }
        Player p = Bukkit.getPlayer(s.uuid);
        if (p == null) {
            return;
        }
        // Luôn chạy trên luồng của người chơi (Paper = luồng chính, Folia = luồng vùng).
        p.getScheduler().run(plugin, t -> {
            Optional<ClientInfo> info = info(s);
            if (info.isPresent()) {
                plugin.debug(s.name + " được nhận là dùng client (" + info.get().source().id() + ").");
                Bukkit.getPluginManager().callEvent(new LunaClientDetectEvent(p, info.get()));
            }
        }, null);
    }
}
