package net.asgmc.lunaclient.features;

import com.mojang.blaze3d.platform.NativeImage;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.minecraft.client.renderer.texture.DynamicTexture;

/**
 * Màu trúng đòn: tô lại 8 hàng trên của texture phủ màu thực thể (game gốc: đỏ, alpha 0xB2) rồi tải lên GPU.
 * Chỉ tô lại khi màu / trạng thái bật đổi (kiểm tra mỗi tick, chạy trên luồng vẽ).
 */
public final class HitColor {
    private HitColor() {}

    /** Màu gốc của game (ARGB). */
    private static final int VANILLA = 0xB2FF0000;

    private static DynamicTexture texture;
    private static int applied = VANILLA;

    public static void register(DynamicTexture tex) {
        texture = tex;
        applied = VANILLA;
    }

    public static void init() {
        ClientTickEvents.END_CLIENT_TICK.register(mc -> update());
    }

    private static void update() {
        if (texture == null) {
            return;
        }
        int want = ModSettings.on(Feature.HIT_COLOR) ? 0xB2000000 | (Extras.color(ModSettings.get().hitColor) & 0xFFFFFF) : VANILLA;
        if (want == applied) {
            return;
        }
        NativeImage img = texture.getPixels();
        if (img == null) {
            return;
        }
        for (int y = 0; y < 8; y++) {
            for (int x = 0; x < 16; x++) {
                //? if >=1.21.2 {
                img.setPixel(x, y, want);
                //?} else {
                /*// Bản cũ ghi điểm ảnh dạng ABGR.
                img.setPixelRGBA(x, y, (want & 0xFF00FF00) | ((want >> 16) & 0xFF) | ((want & 0xFF) << 16));
                *///?}
            }
        }
        texture.upload();
        applied = want;
    }
}
