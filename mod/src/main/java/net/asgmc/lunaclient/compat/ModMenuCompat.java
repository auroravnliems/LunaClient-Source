package net.asgmc.lunaclient.compat;

import net.asgmc.lunaclient.LunaClientMod;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.gui.screens.Screen;

/**
 * Mở danh sách mod của mod Mod Menu (Terraformers, tải trên Modrinth; launcher cài sẵn) — không phải menu mod của client.
 * Màn hình chính của client thay TitleScreen gốc nên mất nút "Mods" mà Mod Menu tự chèn → các màn hình của mod có nút
 * riêng gọi vào đây. Gọi qua reflection ({@code ModMenuApi.createModsScreen(Screen)}) để không phụ thuộc lúc biên dịch.
 */
public final class ModMenuCompat {
    private ModMenuCompat() {}

    private static Boolean loaded;

    /** Có cài Mod Menu không (nút chỉ hiện khi có). */
    public static boolean available() {
        if (loaded == null) {
            loaded = FabricLoader.getInstance().isModLoaded("modmenu");
        }
        return loaded;
    }

    /** Mở danh sách mod; quay lại {@code parent} khi đóng. Lỗi (API đổi) thì chỉ ghi log. */
    public static void open(Screen parent) {
        if (!available()) {
            return;
        }
        try {
            Screen s;
            try {
                Class<?> api = Class.forName("com.terraformersmc.modmenu.api.ModMenuApi");
                s = (Screen) api.getMethod("createModsScreen", Screen.class).invoke(null, parent);
            } catch (NoSuchMethodException e) {
                Class<?> mods = Class.forName("com.terraformersmc.modmenu.gui.ModsScreen");
                s = (Screen) mods.getConstructor(Screen.class).newInstance(parent);
            }
            Mc.setScreen(s);
        } catch (Throwable t) {
            LunaClientMod.LOGGER.warn("Không mở được Mod Menu", t);
        }
    }
}
