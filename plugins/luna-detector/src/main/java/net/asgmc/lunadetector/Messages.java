package net.asgmc.lunadetector;

import net.kyori.adventure.text.Component;
import org.bukkit.command.CommandSender;
import org.bukkit.configuration.file.FileConfiguration;

/** Thông báo cấu hình được trong mục {@code messages} của config.yml. */
final class Messages {
    private final FileConfiguration config;

    Messages(FileConfiguration config) {
        this.config = config;
    }

    /** Lấy thông báo thô (chưa đổi màu), thay {khoá} bằng giá trị. {@code kv} là cặp khoá, giá trị liên tiếp. */
    String raw(String key, String... kv) {
        String s = config.getString("messages." + key, "<" + key + ">");
        for (int i = 0; i + 1 < kv.length; i += 2) {
            s = s.replace("{" + kv[i] + "}", kv[i + 1] == null ? "" : kv[i + 1]);
        }
        return s;
    }

    Component component(String key, String... kv) {
        return TextUtil.component(raw(key, kv));
    }

    /** Gửi thông báo kèm tiền tố. */
    void send(CommandSender to, String key, String... kv) {
        to.sendMessage(TextUtil.component(config.getString("messages.prefix", "") + raw(key, kv)));
    }

    /** Gửi thông báo không kèm tiền tố (dòng chi tiết). */
    void sendPlain(CommandSender to, String key, String... kv) {
        to.sendMessage(component(key, kv));
    }
}
