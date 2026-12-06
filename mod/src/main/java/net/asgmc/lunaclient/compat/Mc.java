package net.asgmc.lunaclient.compat;

import com.mojang.blaze3d.pipeline.RenderTarget;
import net.minecraft.client.Camera;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.components.ChatComponent;
import net.minecraft.client.gui.components.toasts.SystemToast;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;

/**
 * Truy cập phần của Minecraft đã đổi chỗ giữa các bản: 26.2 chuyển quản lý màn hình vào {@code mc.gui},
 * HUD trong game (chat, ẩn giao diện F1) sang {@code mc.gui.hud}, camera / render target chính sang GameRenderer.
 */
public final class Mc {
    private Mc() {}

    private static Minecraft mc() {
        return Minecraft.getInstance();
    }

    public static @Nullable Screen screen() {
        //? if >=26.2 {
        /*return mc().gui.screen();
        *///?} else {
        return mc().screen;
        //?}
    }

    public static void setScreen(@Nullable Screen screen) {
        //? if >=26.2 {
        /*mc().gui.setScreen(screen);
        *///?} else {
        mc().setScreen(screen);
        //?}
    }

    /**
     * Bảng F3 đang mở. Từ 1.21.9 không dùng showDebugScreen(): hàm đó trả true cả khi chỉ một mục debug luôn bật
     * (vd. ranh giới chunk của module) → HUD của mod sẽ biến mất.
     */
    public static boolean debugOverlayOpen() {
        //? if >=1.21.11 {
        return mc().debugEntries.isOverlayVisible();
        //?} else if >=1.21.9 {
        /*return mc().debugEntries.isF3Visible();
        *///?} else {
        /*return mc().getDebugOverlay().showDebugScreen();
        *///?}
    }

    /** Màn tải tài nguyên đang che (null = không). */
    public static net.minecraft.client.gui.screens.@Nullable Overlay overlay() {
        //? if >=26.2 {
        /*return mc().gui.overlay();
        *///?} else {
        return mc().getOverlay();
        //?}
    }

    /** Ẩn / hiện giao diện như F1 (DevShot chụp ảnh cận). 26.2+ không có hàm đặt công khai → bỏ qua. */
    public static void setHudHidden(boolean hidden) {
        //? if >=26.2 {
        /*
        *///?} else {
        mc().options.hideGui = hidden;
        //?}
    }

    /** Người chơi đã ẩn giao diện (F1). */
    public static boolean hudHidden() {
        //? if >=26.2 {
        /*return mc().gui.hud.isHidden();
        *///?} else {
        return mc().options.hideGui;
        //?}
    }

    public static ChatComponent chat() {
        //? if >=26.2 {
        /*return mc().gui.hud.getChat();
        *///?} else {
        return mc().gui.getChat();
        //?}
    }

    public static Camera camera() {
        //? if >=26.2 {
        /*return mc().gameRenderer.mainCamera();
        *///?} else {
        return mc().gameRenderer.getMainCamera();
        //?}
    }

    public static RenderTarget mainTarget() {
        //? if >=26.2 {
        /*return mc().gameRenderer.mainRenderTarget();
        *///?} else {
        return mc().getMainRenderTarget();
        //?}
    }

    /** Có vẽ tên trên đầu không (game ẩn khi F1). */
    public static boolean renderNames() {
        //? if >=26.2 {
        /*return !mc().gui.hud.isHidden();
        *///?} else {
        return Minecraft.renderNames();
        //?}
    }

    /** Thông báo góc màn hình (thay nội dung nếu thông báo cùng loại đang hiện). */
    public static void toast(SystemToast.SystemToastId id, Component title, @Nullable Component body) {
        //? if >=26.2 {
        /*SystemToast.addOrUpdate(mc().gui.toastManager(), id, title, body);
        *///?} else if >=1.21.2 {
        SystemToast.addOrUpdate(mc().getToastManager(), id, title, body);
        //?} else {
        /*SystemToast.addOrUpdate(mc().getToasts(), id, title, body);
        *///?}
    }
}
