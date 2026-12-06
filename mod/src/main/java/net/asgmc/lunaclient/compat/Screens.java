package net.asgmc.lunaclient.compat;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.options.OptionsScreen;
import net.minecraft.world.level.Level;

/** Hàm của game đổi chữ ký giữa các bản. */
public final class Screens {
    private Screens() {}

    /** Màn hình Tuỳ chọn; {@code inWorld} = mở từ trong thế giới (26.1 cần biết để hiện tuỳ chọn thế giới). */
    public static Screen options(Screen parent, boolean inWorld) {
        Minecraft mc = Minecraft.getInstance();
        //? if >=26.1 <26.3 {
        /*return new OptionsScreen(parent, mc.options, inWorld);
        *///?} else {
        return new OptionsScreen(parent, mc.options);
        //?}
    }

    /** Tên bản Minecraft đang chạy (vd. "1.21.11"). */
    public static String gameVersion() {
        //? if >=1.21.6 {
        return net.minecraft.SharedConstants.getCurrentVersion().name();
        //?} else {
        /*return net.minecraft.SharedConstants.getCurrentVersion().getName();
        *///?}
    }

    /** Giờ trong ngày cộng dồn (tick) của thế giới Overworld — 26.1 thay getDayTime bằng hệ đồng hồ thế giới. */
    public static long dayTime(Level level) {
        //? if >=26.1 {
        /*return level.getOverworldClockTime();
        *///?} else {
        return level.getDayTime();
        //?}
    }
}
