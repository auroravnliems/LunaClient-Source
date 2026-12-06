package net.asgmc.lunadetector;

import org.bukkit.entity.Player;

import java.util.Optional;
import java.util.UUID;

/**
 * API tĩnh cho plugin khác. Có thể gọi từ bất kỳ luồng nào (chỉ đọc dữ liệu an toàn luồng).
 * Khi LunaClientDetector chưa bật, mọi hàm trả về "không dùng".
 */
public final class LunaClientAPI {
    private static volatile ClientRegistry registry;

    private LunaClientAPI() {
    }

    static void bind(ClientRegistry r) {
        registry = r;
    }

    static void unbind() {
        registry = null;
    }

    /** Người chơi này có đang dùng client không. */
    public static boolean isUsing(Player player) {
        return player != null && isUsing(player.getUniqueId());
    }

    /** Người chơi (theo UUID) có đang online và dùng client không. */
    public static boolean isUsing(UUID uuid) {
        return info(uuid).isPresent();
    }

    /** Thông tin client; rỗng nếu người đó không online hoặc không dùng client. */
    public static Optional<ClientInfo> info(UUID uuid) {
        ClientRegistry r = registry;
        if (r == null || uuid == null) {
            return Optional.empty();
        }
        return r.info(uuid);
    }

    /** Số người đang online dùng client. */
    public static int count() {
        ClientRegistry r = registry;
        return r == null ? 0 : r.count();
    }
}
