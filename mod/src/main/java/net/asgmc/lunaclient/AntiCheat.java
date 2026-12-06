package net.asgmc.lunaclient;

import java.lang.management.ManagementFactory;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Set;
import net.fabricmc.loader.api.FabricLoader;
import net.fabricmc.loader.api.ModContainer;
import net.fabricmc.loader.api.metadata.ModDependency;

/**
 * Lớp chống gian lận thứ hai, chạy trong game (lớp thứ nhất là launcher quét thư mục mods trước mỗi lần chơi,
 * xem {@code crates/luna-core/src/anticheat.rs} — hai danh sách phải giữ giống nhau).
 *
 * <p>Launcher đã cách ly mod gian lận trước khi mở game, nên lớp này chỉ bắt các cách lách: nạp mod ngoài thư mục
 * mods ({@code -Dfabric.addMods}), java agent, thêm mod sau khi launcher quét. Phát hiện là dừng game ngay với
 * thông báo rõ ràng. Không có tuỳ chọn tắt. Freecam được phép.
 */
public final class AntiCheat {
    private AntiCheat() {}

    private static final Set<String> CHEAT_IDS = Set.of(
            "liquidbounce", "meteor-client", "wurst", "aristois", "bleachhack", "thunderhack", "coffeeclient", "boze",
            "kamiblue", "salhack", "konas", "phobos", "rusherhack", "baritone", "baritone-meteor", "aoba", "nightware",
            "doomsday", "gamesense", "advanced-xray", "advancedxray", "advanced_xray", "xray", "xray-fabric", "autototem",
            "auto-totem", "auto_totem", "triggerbot", "autoclicker", "auto-clicker", "killaura", "maceattackassistance",
            "mace-attack-assistance", "mace_attack_assistance");

    private static final List<String> CHEAT_ID_WORDS = List.of(
            "killaura", "triggerbot", "aimbot", "autoclick", "autototem", "xray", "crystalaura", "autocrystal", "anchoraura",
            "maceattack", "attackassist", "hitboxexpand", "reachhack");

    private static final List<String> BAD_JVM_ARGS = List.of(
            "-javaagent", "-agentpath", "-agentlib", "-xbootclasspath", "fabric.addmods", "fabric.loadmods");

    private static boolean allowed(String id) {
        return id.startsWith("freecam");
    }

    static String reason(String rawId) {
        String id = rawId.toLowerCase(Locale.ROOT);
        if (allowed(id)) {
            return null;
        }
        if (CHEAT_IDS.contains(id)) {
            return "mod gian lận \"" + id + "\"";
        }
        String squashed = id.replaceAll("[^a-z0-9]", "");
        for (String w : CHEAT_ID_WORDS) {
            if (squashed.contains(w)) {
                return "mod \"" + id + "\" có tính năng gian lận (" + w + ")";
            }
        }
        return null;
    }

    /** Gọi đầu tiên trong {@link LunaClientMod#onInitializeClient()}. */
    public static void enforce() {
        if (FabricLoader.getInstance().isDevelopmentEnvironment()) {
            return;
        }
        List<String> found = new ArrayList<>();
        for (ModContainer mod : FabricLoader.getInstance().getAllMods()) {
            String id = mod.getMetadata().getId();
            String r = reason(id);
            if (r != null) {
                found.add(r);
                continue;
            }
            for (ModDependency dep : mod.getMetadata().getDependencies()) {
                if (dep.getKind() == ModDependency.Kind.DEPENDS && CHEAT_IDS.contains(dep.getModId().toLowerCase(Locale.ROOT))) {
                    found.add("addon \"" + id + "\" của client hack \"" + dep.getModId() + "\"");
                }
            }
        }
        try {
            boolean android = isAndroid();
            for (String arg : ManagementFactory.getRuntimeMXBean().getInputArguments()) {
                if (android && MobileArgs.isLauncherArg(arg, MobileArgs::sha256)) {
                    continue;
                }
                String lower = arg.toLowerCase(Locale.ROOT);
                for (String bad : BAD_JVM_ARGS) {
                    if (lower.contains(bad)) {
                        found.add("tham số JVM \"" + bad + "\"");
                    }
                }
            }
        } catch (Throwable t) {
            // Không có java.management (JRE rút gọn): bỏ qua, launcher đã kiểm tra tham số JVM.
        }
        if (!found.isEmpty()) {
            String msg = LunaConfig.get().brandName + " đã chặn khởi động: phát hiện " + String.join(", ", found)
                    + ". Gỡ chúng khỏi thư mục mods / tham số JVM rồi mở lại game.";
            LunaClientMod.LOGGER.error(msg);
            throw new IllegalStateException(msg);
        }
    }

    /** Đang chạy trong app LunaClient Android (JVM của Amethyst trên Android). */
    private static boolean isAndroid() {
        String osVersion = System.getProperty("os.version", "");
        return osVersion.toLowerCase(Locale.ROOT).contains("android")
                && new java.io.File("/system/build.prop").isFile();
    }
}
