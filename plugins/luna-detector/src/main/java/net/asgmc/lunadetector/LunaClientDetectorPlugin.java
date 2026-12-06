package net.asgmc.lunadetector;

import org.bukkit.Bukkit;
import org.bukkit.command.PluginCommand;
import org.bukkit.entity.Player;
import org.bukkit.plugin.java.JavaPlugin;

/**
 * LunaClientDetector — nhận diện người chơi dùng LunaClient/TachyonClient.
 * Hỗ trợ Paper và Folia (không dùng BukkitScheduler).
 */
public final class LunaClientDetectorPlugin extends JavaPlugin {
    private volatile Settings settings;
    private volatile Messages messages;
    private ClientRegistry registry;
    private BadgeService badge;
    private DetectorListener listener;
    private Runnable papiUnregister;

    @Override
    public void onEnable() {
        saveDefaultConfig();
        reloadConfig();
        settings = Settings.load(getConfig(), getLogger());
        messages = new Messages(getConfig());

        registry = new ClientRegistry(this);
        badge = new BadgeService(this, registry);
        listener = new DetectorListener(this, registry, badge);
        LunaClientAPI.bind(registry);

        // Kênh lunaclient:hello: nhận gói hello từ client; đăng ký thêm chiều gửi để Paper quảng bá kênh cho client.
        getServer().getMessenger().registerIncomingPluginChannel(this, Settings.CHANNEL, listener);
        getServer().getMessenger().registerOutgoingPluginChannel(this, Settings.CHANNEL);
        getServer().getPluginManager().registerEvents(listener, this);

        PluginCommand cmd = getCommand("lunaclient");
        if (cmd != null) {
            LunaCommand handler = new LunaCommand(this, registry);
            cmd.setExecutor(handler);
            cmd.setTabCompleter(handler);
        }

        if (getServer().getPluginManager().isPluginEnabled("PlaceholderAPI")) {
            papiUnregister = PapiHook.register(this, registry);
        } else {
            getLogger().info("Không thấy PlaceholderAPI — bỏ qua phần placeholder (plugin vẫn nhận diện bình thường).");
        }

        badge.restart();

        // Người đã online khi plugin bật (ví dụ dùng PlugMan/reload): theo dõi ngay trên luồng của họ.
        for (Player p : Bukkit.getOnlinePlayers()) {
            p.getScheduler().run(this, t -> listener.track(p), null);
        }
        getLogger().info("Đã bật LunaClientDetector " + getPluginMeta().getVersion()
                + " — nguồn đang bật: " + settings.enabledSourcesText());
    }

    @Override
    public void onDisable() {
        if (badge != null) {
            badge.stop();
        }
        if (papiUnregister != null) {
            try {
                papiUnregister.run();
            } catch (RuntimeException ignored) {
                // PlaceholderAPI có thể đã tắt trước.
            }
            papiUnregister = null;
        }
        getServer().getMessenger().unregisterIncomingPluginChannel(this);
        getServer().getMessenger().unregisterOutgoingPluginChannel(this);
        LunaClientAPI.unbind();
        if (registry != null) {
            registry.clear();
        }
    }

    /** Tải lại config.yml và áp dụng ngay (placeholder đọc cấu hình mới ở lần gọi kế tiếp). */
    void reloadAll() {
        reloadConfig();
        settings = Settings.load(getConfig(), getLogger());
        messages = new Messages(getConfig());
        badge.restart();
    }

    Settings settings() {
        return settings;
    }

    Messages messages() {
        return messages;
    }

    /** Ghi log chẩn đoán khi {@code debug: true}. */
    void debug(String message) {
        Settings s = settings;
        if (s != null && s.debug) {
            getLogger().info("[debug] " + message);
        }
    }
}
