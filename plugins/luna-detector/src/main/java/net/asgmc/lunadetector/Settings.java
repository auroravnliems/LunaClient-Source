package net.asgmc.lunadetector;

import org.bukkit.configuration.file.FileConfiguration;

import java.net.URI;
import java.util.ArrayList;
import java.util.List;
import java.util.logging.Logger;

/** Cấu hình đã đọc và kiểm tra, bất biến (đổi cấu hình = tạo bản mới khi reload). */
final class Settings {
    static final String CHANNEL = "lunaclient:hello";

    final boolean srcHello;
    final boolean srcChannel;
    final boolean srcBadge;
    final boolean requireHello;
    final String defaultBrand;
    final int helloWaitTicks;
    final int graceTicks;
    final URI badgeUrl;
    final int badgeIntervalSeconds;
    final int badgeTimeoutSeconds;
    final String trueText;
    final String falseText;
    /** Các chuỗi icon đã đổi sang mã màu § sẵn. */
    final String iconText;
    final String iconFallback;
    final String iconNotUsing;
    final boolean plainUsesText;
    final boolean debug;

    private Settings(FileConfiguration c, Logger log) {
        this.srcHello = c.getBoolean("sources.hello", true);
        this.srcChannel = c.getBoolean("sources.channel", true);
        boolean badge = c.getBoolean("sources.badge", true);
        this.requireHello = c.getBoolean("require-hello", false);
        this.defaultBrand = clean(c.getString("default-brand", "LunaClient"), "LunaClient");
        this.helloWaitTicks = Math.max(0, Math.min(200, c.getInt("hello-wait-ticks", 20)));
        this.graceTicks = Math.max(1, Math.min(600, c.getInt("grace-seconds", 3) * 20));
        this.badgeIntervalSeconds = Math.max(10, c.getInt("badge-api.interval-seconds", 30));
        this.badgeTimeoutSeconds = Math.max(1, Math.min(60, c.getInt("badge-api.timeout-seconds", 8)));

        URI uri = null;
        String url = c.getString("badge-api.url", "https://luna-badge.asgmc.net/v1/lookup");
        try {
            uri = URI.create(url.trim());
            String scheme = uri.getScheme();
            if (scheme == null || !(scheme.equalsIgnoreCase("https") || scheme.equalsIgnoreCase("http")) || uri.getHost() == null) {
                throw new IllegalArgumentException("không phải địa chỉ http/https hợp lệ");
            }
        } catch (IllegalArgumentException e) {
            log.warning("badge-api.url không hợp lệ (" + url + "): " + e.getMessage() + " — tắt nguồn huy hiệu.");
            uri = null;
            badge = false;
        }
        this.badgeUrl = uri;
        this.srcBadge = badge;

        this.trueText = c.getString("placeholders.true", "true");
        this.falseText = c.getString("placeholders.false", "false");
        this.iconText = TextUtil.colorize(c.getString("icon.text", ""));
        this.iconFallback = TextUtil.colorize(c.getString("icon.fallback", "&#ff7eb6☾"));
        this.iconNotUsing = TextUtil.colorize(c.getString("icon.not-using", ""));
        this.plainUsesText = !"fallback".equalsIgnoreCase(c.getString("icon.plain", "text"));
        this.debug = c.getBoolean("debug", false);

        if (!anySourceEnabled()) {
            log.warning("Không có nguồn phát hiện nào đang bật — sẽ không ai được nhận là dùng client.");
        }
        if (requireHello && !srcHello) {
            log.warning("require-hello = true nhưng sources.hello = false — sẽ không ai được nhận là dùng client.");
        }
    }

    static Settings load(FileConfiguration config, Logger log) {
        return new Settings(config, log);
    }

    boolean anySourceEnabled() {
        return srcHello || (!requireHello && (srcChannel || srcBadge));
    }

    /** Có đang hỏi dịch vụ huy hiệu không (bật và không bị require-hello chặn). */
    boolean badgeActive() {
        return srcBadge && !requireHello && badgeUrl != null;
    }

    /** Danh sách tên nguồn đang bật, để hiển thị. */
    String enabledSourcesText() {
        List<String> list = new ArrayList<>();
        if (srcHello) {
            list.add("hello");
        }
        if (!requireHello && srcChannel) {
            list.add("channel");
        }
        if (badgeActive()) {
            list.add("badge");
        }
        return list.isEmpty() ? "(không có)" : String.join(", ", list);
    }

    private static String clean(String s, String def) {
        return s == null || s.isBlank() ? def : s.trim();
    }
}
