package net.asgmc.lunadetector;

import org.bukkit.entity.Player;
import org.bukkit.event.HandlerList;
import org.bukkit.event.player.PlayerEvent;
import org.jetbrains.annotations.NotNull;

/**
 * Bắn ra khi LẦN ĐẦU phát hiện một người chơi đang dùng LunaClient/TachyonClient trong phiên chơi.
 * <p>
 * Sự kiện được bắn trên luồng của người chơi (luồng chính với Paper, luồng vùng chứa người chơi với Folia),
 * nên có thể thao tác với {@link Player} ngay trong trình xử lý.
 */
public class LunaClientDetectEvent extends PlayerEvent {
    private static final HandlerList HANDLERS = new HandlerList();

    private final ClientInfo info;

    public LunaClientDetectEvent(@NotNull Player player, @NotNull ClientInfo info) {
        super(player);
        this.info = info;
    }

    /** Thông tin client tại thời điểm phát hiện. */
    public @NotNull ClientInfo getInfo() {
        return info;
    }

    @Override
    public @NotNull HandlerList getHandlers() {
        return HANDLERS;
    }

    public static @NotNull HandlerList getHandlerList() {
        return HANDLERS;
    }
}
