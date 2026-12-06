package net.asgmc.lunaclient.hud;

import net.asgmc.lunaclient.features.Feature;
import net.asgmc.lunaclient.features.ModSettings;
import net.asgmc.lunaclient.screen.Ui;
import net.minecraft.client.gui.Font;
import net.asgmc.lunaclient.compat.G;

/** Một ô HUD có thể kéo vị trí. Vị trí lưu dạng tỉ lệ của khoảng trống màn hình. */
public abstract class HudWidget {
    public final Feature feature;
    /** Vị trí mặc định dựng một lần: fraction() chạy mỗi ô mỗi khung hình (x() và y()), không cấp phát mảng mới mỗi lần. */
    private final double[] defaults;

    protected HudWidget(Feature feature, double defaultX, double defaultY) {
        this.feature = feature;
        this.defaults = new double[] {defaultX, defaultY};
    }

    protected static Font font() {
        return Ui.font();
    }

    /** Kích thước hiện tại (có thể đổi theo nội dung). {@code preview} = đang trong màn hình chỉnh vị trí. */
    public abstract int width(boolean preview);

    public abstract int height(boolean preview);

    /** Có gì để hiện không (ví dụ không có hiệu ứng thuốc thì ẩn). */
    public boolean visible() {
        return true;
    }

    public abstract void render(G g, int x, int y, boolean preview);

    public double[] fraction() {
        double[] p = ModSettings.get().positions.get(feature.id);
        return p != null && p.length == 2 ? p : defaults;
    }

    public int x(int screenW, boolean preview) {
        return (int) Math.round(fraction()[0] * Math.max(0, screenW - width(preview)));
    }

    public int y(int screenH, boolean preview) {
        return (int) Math.round(fraction()[1] * Math.max(0, screenH - height(preview)));
    }

    public void moveTo(int x, int y, int screenW, int screenH, boolean preview) {
        double fx = clamp01((double) x / Math.max(1, screenW - width(preview)));
        double fy = clamp01((double) y / Math.max(1, screenH - height(preview)));
        ModSettings.get().positions.put(feature.id, new double[] {fx, fy});
    }

    private static double clamp01(double v) {
        return Math.max(0, Math.min(1, v));
    }

    // --- Vẽ dùng chung: khung nền mờ kiểu Lunar ---

    public static final int BG = 0x70000000;
    public static final int TEXT = 0xFFFFFFFF;
    public static final int MUTED = 0xFFB8BCC6;

    protected static void box(G g, int x, int y, int w, int h) {
        g.fill(x, y, x + w, y + h, BG);
    }

    /** Ô một dòng chữ có nền, dùng cho FPS / CPS / Ping / Đồng hồ. */
    protected static int textBoxWidth(String s) {
        return font().width(s) + 8;
    }

    protected static void textBox(G g, int x, int y, String s) {
        box(g, x, y, textBoxWidth(s), 13);
        g.text(font(), s, x + 4, y + 3, TEXT);
    }
}
