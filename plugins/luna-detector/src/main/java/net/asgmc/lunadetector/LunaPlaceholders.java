package net.asgmc.lunadetector;

import me.clip.placeholderapi.expansion.PlaceholderExpansion;
import me.clip.placeholderapi.expansion.Relational;
import org.bukkit.OfflinePlayer;
import org.bukkit.entity.Player;
import org.jetbrains.annotations.NotNull;
import org.jetbrains.annotations.Nullable;

import java.util.Locale;
import java.util.Optional;

/**
 * Placeholder PlaceholderAPI, identifier {@code lunaclient}:
 * using, icon, icon_always, brand, version, mc, count, source và relational {@code %rel_lunaclient_icon%}.
 * Tất cả chỉ đọc bộ nhớ nên gọi từ luồng nào cũng an toàn (kể cả Folia).
 */
final class LunaPlaceholders extends PlaceholderExpansion implements Relational {
    private final LunaClientDetectorPlugin plugin;
    private final ClientRegistry registry;

    LunaPlaceholders(LunaClientDetectorPlugin plugin, ClientRegistry registry) {
        this.plugin = plugin;
        this.registry = registry;
    }

    @Override
    public @NotNull String getIdentifier() {
        return "lunaclient";
    }

    @Override
    public @NotNull String getAuthor() {
        return "Luna";
    }

    @Override
    public @NotNull String getVersion() {
        return plugin.getPluginMeta().getVersion();
    }

    /** Giữ placeholder khi chạy /papi reload. */
    @Override
    public boolean persist() {
        return true;
    }

    @Override
    public @Nullable String onRequest(OfflinePlayer player, @NotNull String params) {
        Settings cfg = plugin.settings();
        String key = params.toLowerCase(Locale.ROOT);
        Optional<ClientInfo> info = player == null ? Optional.empty() : registry.info(player.getUniqueId());
        switch (key) {
            case "using":
                return info.isPresent() ? cfg.trueText : cfg.falseText;
            case "icon":
                return info.isPresent() ? plain(cfg) : cfg.iconNotUsing;
            case "icon_always":
                return plain(cfg);
            case "brand":
                return info.map(ClientInfo::brand).orElse("");
            case "version":
                return info.map(ClientInfo::version).orElse("");
            case "mc":
                return info.map(ClientInfo::mc).orElse("");
            case "source":
                return info.map(i -> i.source().id()).orElse("");
            case "count":
                return Integer.toString(registry.count());
            default:
                return null;
        }
    }

    /** %rel_lunaclient_icon%: icon của người thứ hai, chọn glyph/chữ thay thế theo việc người xem có dùng client không. */
    @Override
    public String onPlaceholderRequest(Player one, Player two, String identifier) {
        if (identifier == null || !identifier.equalsIgnoreCase("icon")) {
            return null;
        }
        Settings cfg = plugin.settings();
        if (two == null || registry.info(two.getUniqueId()).isEmpty()) {
            return cfg.iconNotUsing;
        }
        boolean viewerHasClient = one != null && registry.info(one.getUniqueId()).isPresent();
        return viewerHasClient ? cfg.iconText : cfg.iconFallback;
    }

    private static String plain(Settings cfg) {
        return cfg.plainUsesText ? cfg.iconText : cfg.iconFallback;
    }
}
