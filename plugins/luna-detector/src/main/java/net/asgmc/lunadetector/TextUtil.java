package net.asgmc.lunadetector;

import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.serializer.legacy.LegacyComponentSerializer;

import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** Tiện ích đổi mã màu {@code &} sang chuỗi legacy {@code §} (kể cả màu hex {@code &#RRGGBB}). */
final class TextUtil {
    private static final Pattern HEX = Pattern.compile("&#([0-9a-fA-F]{6})");
    private static final Pattern CODE = Pattern.compile("&([0-9a-fk-orA-FK-OR])");

    private TextUtil() {
    }

    /** {@code &#ff7eb6} thành {@code §x§f§f§7§e§b§6}, {@code &a} thành {@code §a}. */
    static String colorize(String input) {
        if (input == null || input.isEmpty()) {
            return "";
        }
        Matcher m = HEX.matcher(input);
        StringBuilder sb = new StringBuilder();
        while (m.find()) {
            StringBuilder rep = new StringBuilder("§x");
            for (char c : m.group(1).toCharArray()) {
                rep.append('§').append(Character.toLowerCase(c));
            }
            m.appendReplacement(sb, Matcher.quoteReplacement(rep.toString()));
        }
        m.appendTail(sb);
        return CODE.matcher(sb.toString()).replaceAll("§$1");
    }

    /** Chuỗi có mã màu (&) thành Component để gửi cho người chơi/console. */
    static Component component(String input) {
        return LegacyComponentSerializer.legacySection().deserialize(colorize(input));
    }

    /** Xoá mã màu để so sánh/ghi log. */
    static String strip(String input) {
        return input == null ? "" : input.replaceAll("§[0-9a-fk-orxA-FK-ORX]", "");
    }
}
