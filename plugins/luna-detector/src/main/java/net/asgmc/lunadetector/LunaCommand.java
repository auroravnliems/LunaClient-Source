package net.asgmc.lunadetector;

import org.bukkit.Bukkit;
import org.bukkit.command.Command;
import org.bukkit.command.CommandExecutor;
import org.bukkit.command.CommandSender;
import org.bukkit.command.TabCompleter;
import org.bukkit.entity.Player;
import org.jetbrains.annotations.NotNull;

import java.io.IOException;
import java.time.ZoneId;
import java.time.format.DateTimeFormatter;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Locale;
import java.util.Optional;

/** Lệnh /lunaclient (alias /lcd): list, check, reload, pack. */
final class LunaCommand implements CommandExecutor, TabCompleter {
    private static final List<String> SUBS = List.of("list", "check", "reload", "pack");
    private static final DateTimeFormatter TIME = DateTimeFormatter.ofPattern("HH:mm:ss dd/MM/yyyy")
            .withZone(ZoneId.systemDefault());

    private final LunaClientDetectorPlugin plugin;
    private final ClientRegistry registry;

    LunaCommand(LunaClientDetectorPlugin plugin, ClientRegistry registry) {
        this.plugin = plugin;
        this.registry = registry;
    }

    @Override
    public boolean onCommand(@NotNull CommandSender sender, @NotNull Command command, @NotNull String label,
                             @NotNull String[] args) {
        Messages m = plugin.messages();
        if (!sender.hasPermission("lunaclient.admin")) {
            m.send(sender, "no-permission");
            return true;
        }
        if (args.length == 0) {
            m.send(sender, "usage");
            return true;
        }
        switch (args[0].toLowerCase(Locale.ROOT)) {
            case "list" -> list(sender, m);
            case "check" -> check(sender, m, args);
            case "reload" -> reload(sender, m);
            case "pack" -> pack(sender, m);
            default -> {
                m.send(sender, "unknown-sub", "sub", args[0]);
                m.send(sender, "usage");
            }
        }
        return true;
    }

    private void list(CommandSender sender, Messages m) {
        List<PlayerState> using = new ArrayList<>();
        for (PlayerState s : registry.all()) {
            if (registry.effectiveSource(s) != null) {
                using.add(s);
            }
        }
        if (using.isEmpty()) {
            m.send(sender, "list-empty");
            return;
        }
        using.sort(Comparator.comparing(s -> s.name.toLowerCase(Locale.ROOT)));
        m.send(sender, "list-header", "count", Integer.toString(using.size()),
                "online", Integer.toString(registry.all().size()));
        for (PlayerState s : using) {
            Optional<ClientInfo> info = registry.info(s);
            if (info.isEmpty()) {
                continue;
            }
            ClientInfo i = info.get();
            m.sendPlain(sender, "list-line",
                    "name", s.name,
                    "brand", i.brand(),
                    "version", dash(i.version()),
                    "mc", dash(i.mc()),
                    "source", i.source().displayName());
        }
    }

    private void check(CommandSender sender, Messages m, String[] args) {
        if (args.length < 2) {
            m.send(sender, "check-usage");
            return;
        }
        Player target = Bukkit.getPlayerExact(args[1]);
        PlayerState s = target == null ? null : registry.state(target.getUniqueId());
        if (target == null || s == null) {
            m.send(sender, "check-not-found", "name", args[1]);
            return;
        }
        Settings cfg = plugin.settings();
        Optional<ClientInfo> info = registry.info(s);
        m.send(sender, "check-header", "name", s.name);
        if (info.isPresent()) {
            ClientInfo i = info.get();
            m.sendPlain(sender, "check-using-yes", "source", i.source().displayName());
            m.sendPlain(sender, "check-brand", "brand", i.brand(), "version", dash(i.version()), "mc", dash(i.mc()));
            m.sendPlain(sender, "check-since", "since", TIME.format(i.since()));
        } else {
            m.sendPlain(sender, "check-using-no");
        }
        HelloParser.Hello h = s.hello;
        String detail = h == null ? "" : h.hasInfo()
                ? h.resolveBrand(cfg.defaultBrand) + " " + dash(h.version()) + ", MC " + dash(h.mc())
                : "không có thông tin phiên bản";
        sendFlag(sender, m, h != null, cfg.srcHello, "check-hello-yes", "check-hello-no", "detail", detail);
        sendFlag(sender, m, s.channel, cfg.srcChannel && !cfg.requireHello, "check-channel-yes", "check-channel-no");
        sendFlag(sender, m, s.badge, cfg.srcBadge && !cfg.requireHello, "check-badge-yes", "check-badge-no");
    }

    /** Gửi dòng trạng thái của một nguồn; nếu nguồn đó đang tắt trong config thì thêm ghi chú. */
    private void sendFlag(CommandSender sender, Messages m, boolean value, boolean enabled, String yes, String no,
                          String... kv) {
        String line = m.raw(value ? yes : no, kv);
        if (!enabled) {
            line += m.raw("check-source-off");
        }
        sender.sendMessage(TextUtil.component(line));
    }

    private void reload(CommandSender sender, Messages unused) {
        plugin.reloadAll();
        Messages m = plugin.messages();
        m.send(sender, "reloaded", "sources", plugin.settings().enabledSourcesText());
        if (!plugin.settings().anySourceEnabled()) {
            m.send(sender, "reload-warn-no-source");
        }
    }

    private void pack(CommandSender sender, Messages m) {
        try {
            PackExporter.Result r = PackExporter.export(plugin);
            m.send(sender, "pack-done", "path", r.folder().toString(),
                    "count", Integer.toString(r.fileCount()), "zip", r.zip().getFileName().toString());
        } catch (IOException e) {
            m.send(sender, "pack-fail", "error", String.valueOf(e.getMessage()));
            plugin.getLogger().warning("Xuất resource pack thất bại: " + e);
        }
    }

    private static String dash(String s) {
        return s == null || s.isEmpty() ? "?" : s;
    }

    @Override
    public List<String> onTabComplete(@NotNull CommandSender sender, @NotNull Command command, @NotNull String alias,
                                      @NotNull String[] args) {
        if (!sender.hasPermission("lunaclient.admin")) {
            return List.of();
        }
        List<String> out = new ArrayList<>();
        if (args.length == 1) {
            String p = args[0].toLowerCase(Locale.ROOT);
            for (String s : SUBS) {
                if (s.startsWith(p)) {
                    out.add(s);
                }
            }
        } else if (args.length == 2 && args[0].equalsIgnoreCase("check")) {
            String p = args[1].toLowerCase(Locale.ROOT);
            for (PlayerState s : registry.all()) {
                if (s.name.toLowerCase(Locale.ROOT).startsWith(p)) {
                    out.add(s.name);
                }
            }
        }
        return out;
    }
}
