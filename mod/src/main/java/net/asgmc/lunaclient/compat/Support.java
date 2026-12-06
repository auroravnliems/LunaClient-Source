package net.asgmc.lunaclient.compat;

import net.asgmc.lunaclient.features.Feature;

/** Tính năng chỉ làm được trên một số bản Minecraft (thiếu API của game ở bản cũ); menu mod hiện "KHÔNG HỖ TRỢ". */
public final class Support {
    private Support() {}

    public static boolean has(Feature f) {
        return switch (f) {
            //? if <1.21.2 {
            /*case BLOCK_OUTLINE -> false; // màu viền khối nằm cứng trong hàm vẽ ở 1.21–1.21.1
            *///?}
            //? if <1.21.9 {
            /*case CHAT_HEADS -> false; // mặt người chơi trong chat cần component PlayerSprite (1.21.9+)
            *///?}
            //? if <1.21.11 {
            /*case HITBOX -> false; // màu hitbox F3+B: renderer hitbox viết lại ở 1.21.11
            *///?}
            default -> true;
        };
    }
}
