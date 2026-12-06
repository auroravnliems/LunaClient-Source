package net.asgmc.lunaclient.features;

import java.lang.reflect.Field;
import net.asgmc.lunaclient.LunaClientMod;

/**
 * Skin 3D: lớp ngoài của skin (mũ, áo khoác, tay áo, ống quần) thành khối nổi — do mod 3D Skin Layers của tr7zw làm
 * (launcher tự cài bản chính chủ từ Modrinth, xem ingame.rs). Module này chỉ bật/tắt mod đó qua cấu hình công khai
 * {@code dev.tr7zw.skinlayers.versionless.ModBase.config}; mod đó đọc cờ mỗi lần vẽ nên đổi là thấy ngay.
 */
public final class Skin3D {
    private Skin3D() {}

    private static final String[] PARTS = {
        "enableHat", "enableJacket", "enableLeftSleeve", "enableRightSleeve", "enableLeftPants", "enableRightPants"
    };
    private static Field configField;
    private static boolean looked;
    private static Boolean applied;

    /** Mod 3D Skin Layers có trong game không. */
    public static boolean available() {
        if (!looked) {
            looked = true;
            try {
                configField = Class.forName("dev.tr7zw.skinlayers.versionless.ModBase").getField("config");
            } catch (Throwable t) {
                configField = null;
            }
        }
        return configField != null;
    }

    /** Gọi mỗi tick: chỉ ghi cờ khi module vừa đổi (người chơi vẫn chỉnh từng phần trong cài đặt của mod đó được). */
    public static void sync() {
        boolean on = ModSettings.on(Feature.SKIN_3D);
        if ((applied != null && applied == on) || !available()) {
            return;
        }
        try {
            Object config = configField.get(null);
            if (config == null) {
                return; // mod đó chưa khởi tạo xong
            }
            for (String part : PARTS) {
                config.getClass().getField(part).setBoolean(config, on);
            }
            applied = on;
        } catch (Throwable t) {
            LunaClientMod.LOGGER.warn("Skin 3D: không đổi được cấu hình 3D Skin Layers: {}", t.toString());
            applied = on;
        }
    }
}
