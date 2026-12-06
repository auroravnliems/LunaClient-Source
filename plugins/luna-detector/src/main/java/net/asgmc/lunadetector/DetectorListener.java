package net.asgmc.lunadetector;

import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.EventPriority;
import org.bukkit.event.Listener;
import org.bukkit.event.player.PlayerJoinEvent;
import org.bukkit.event.player.PlayerQuitEvent;
import org.bukkit.event.player.PlayerRegisterChannelEvent;
import org.bukkit.event.player.PlayerUnregisterChannelEvent;
import org.bukkit.plugin.messaging.PluginMessageListener;
import org.jetbrains.annotations.NotNull;

/** Nghe vào/ra server, đăng ký kênh và gói hello của client. */
final class DetectorListener implements Listener, PluginMessageListener {
    private final LunaClientDetectorPlugin plugin;
    private final ClientRegistry registry;
    private final BadgeService badge;

    DetectorListener(LunaClientDetectorPlugin plugin, ClientRegistry registry, BadgeService badge) {
        this.plugin = plugin;
        this.registry = registry;
        this.badge = badge;
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onJoin(PlayerJoinEvent event) {
        track(event.getPlayer());
    }

    /** Bắt đầu theo dõi một người chơi (cũng dùng cho người đã online lúc plugin bật/reload). */
    void track(Player player) {
        registry.join(player);
        checkChannel(player);
        // Sau thời gian ân hạn: kiểm tra lại kênh và hỏi huy hiệu riêng cho người này.
        player.getScheduler().runDelayed(plugin, t -> {
            checkChannel(player);
            badge.lookupNow(player.getUniqueId());
        }, null, plugin.settings().graceTicks);
    }

    private void checkChannel(Player player) {
        if (player.getListeningPluginChannels().contains(Settings.CHANNEL)) {
            registry.onChannel(player, true);
        }
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onQuit(PlayerQuitEvent event) {
        registry.remove(event.getPlayer().getUniqueId());
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onRegister(PlayerRegisterChannelEvent event) {
        if (Settings.CHANNEL.equalsIgnoreCase(event.getChannel())) {
            registry.onChannel(event.getPlayer(), true);
            plugin.debug(event.getPlayer().getName() + " đã đăng ký kênh " + Settings.CHANNEL + ".");
        }
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onUnregister(PlayerUnregisterChannelEvent event) {
        if (Settings.CHANNEL.equalsIgnoreCase(event.getChannel())) {
            registry.onChannel(event.getPlayer(), false);
        }
    }

    @Override
    public void onPluginMessageReceived(@NotNull String channel, @NotNull Player player, byte @NotNull [] message) {
        if (!Settings.CHANNEL.equalsIgnoreCase(channel)) {
            return;
        }
        HelloParser.Hello hello = HelloParser.parse(message);
        if (hello == null) {
            plugin.debug(player.getName() + " gửi gói hello quá lớn (" + message.length + " byte), bỏ qua.");
            return;
        }
        registry.onHello(player, hello);
        plugin.debug(player.getName() + " gửi hello: brand=" + hello.brandName() + "/" + hello.brandId()
                + " version=" + hello.version() + " mc=" + hello.mc() + " hasInfo=" + hello.hasInfo());
    }
}
