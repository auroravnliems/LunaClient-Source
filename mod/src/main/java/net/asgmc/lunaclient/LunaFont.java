package net.asgmc.lunaclient;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;

/**
 * Font giao diện của mod = font của Minecraft (19/11/2026, theo yêu cầu người dùng: font TTF nhúng bị vỡ nét ở cửa sổ nhỏ).
 * Dùng {@code mc.font} nên tự đổi theo tuỳ chọn "Ép dùng font Unicode" và theo resource pack. Chữ to vẽ bằng cách phóng
 * font pixel theo bội số nguyên điểm ảnh thật ({@code screen/DesignTitle}) để luôn nét.
 *
 * <p>Bản FreeType cũ (DM Sans ghép dấu, dựng theo GUI scale) nằm ở bản sao lưu
 * {@code %LOCALAPPDATA%\LunaClientBuild\backup\2026-11-19-truoc-giao-dien-moi}.
 */
public final class LunaFont {
    private LunaFont() {}

    public static void init() {}

    public static Font get() {
        return Minecraft.getInstance().font;
    }

    /** Luôn false: không còn font nhúng (giữ để nơi gọi cũ chọn nhánh font của game). */
    public static boolean active() {
        return false;
    }
}
