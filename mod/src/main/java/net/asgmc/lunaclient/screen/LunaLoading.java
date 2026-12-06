package net.asgmc.lunaclient.screen;

import net.asgmc.lunaclient.LunaConfig;
import net.asgmc.lunaclient.compat.G;

/**
 * Màn hình tải Luna thay cho màn hình logo Mojang ({@code LoadingOverlay}): lúc mở game, khi tải lại tài nguyên (F3 + T,
 * đổi resource pack). Mixin {@code LoadingOverlayMixin} đổi màu nền gốc sang màu nền chủ đề, bỏ logo + thanh tải gốc, rồi
 * gọi {@link #draw} ở cuối hàm vẽ — luồng tải, thời điểm mờ dần và đóng màn hình vẫn là của game.
 *
 * <p>Lần tải ĐẦU TIÊN font chưa nạp (chữ là tài nguyên đang được tải) nên chỉ vẽ hình: ảnh lấy thẳng từ jar qua
 * {@link ExtTex}, không qua hệ resource pack. Có chữ từ khi lần tải đầu xong.
 */
public final class LunaLoading {
    private LunaLoading() {}

    private static final String TITLE = "/assets/lunaclient/title/";
    private static final String GUI = "/assets/lunaclient/textures/gui/";

    /** Font đã nạp xong ít nhất một lần (lần tải đầu đã xong). */
    private static volatile boolean fontsReady;

    /** Gọi khi một lần tải tài nguyên xong: từ đây vẽ chữ được. */
    public static void markLoaded() {
        fontsReady = true;
    }

    /** Màu nền (ARGB đục) thay cho đỏ / đen Mojang — dùng cả cho lệnh xoá màn hình của game. */
    public static int background() {
        return 0xFF000000 | (Theme.t().bg() & 0xFFFFFF);
    }

    /**
     * Vẽ phần Luna. {@code a} = độ hiện của toàn màn hình (mờ dần theo game), {@code bar} = độ hiện của thanh tải (tắt
     * trước khi cả màn hình mờ đi, như thanh gốc), {@code progress} = tiến độ 0–1 game đã làm mượt.
     */
    public static void draw(G g, float a, float bar, float progress) {
        if (a <= 0.004f) {
            return;
        }
        Theme.Tokens t = Theme.t();
        Theme.Mode mode = Theme.mode();
        int w = g.width(), h = g.height();
        // Nền đục theo độ hiện: lúc tải lại trong game, màn hình phía sau không được lộ ra khi đã hiện hẳn.
        g.fill(0, 0, w, h, Theme.withAlpha(t.bg(), Math.round(255 * a)));

        // Ảnh nền theo chủ đề, chìm xuống để logo nổi lên.
        String bgImage = switch (mode) {
            case SYNTH80 -> "synth_horizon.jpg";
            case CUTE -> "beach_bg_12_night_pool.jpg";
            case SIMPLE -> null;
        };
        if (bgImage != null) {
            ExtTex.coverNow(g, ExtTex.Src.jar(TITLE + bgImage), 0, 0, w, h, Theme.withAlpha(0xFFFFFF, Math.round(255 * a * (t.dark() ? 0.42f : 0.28f))));
        } else {
            // Simple: ánh màu chủ đạo rất nhẹ từ trên xuống (panorama chưa có lúc tải).
            g.gradient(0, 0, w, h / 2, Theme.alpha(t.accentSoft(), a), 0);
        }
        // Chân màn hình tối dần về màu nền cho thanh tải dễ đọc.
        g.gradient(0, h / 2, w, h, 0, Theme.withAlpha(t.bg(), Math.round(220 * a)));

        // Logo giữa màn hình.
        int logo = Math.max(40, Math.min(96, Math.round(h * 0.2f)));
        String logoSrc = switch (mode) {
            case SYNTH80 -> TITLE + "synth_crystal.png";
            case CUTE -> GUI + "logo_cute.png";
            case SIMPLE -> GUI + "logo.png";
        };
        int lx = (w - logo) / 2;
        int ly = Math.round(h * 0.42f - logo / 2f);
        ExtTex.containNow(g, ExtTex.Src.jar(logoSrc), lx, ly, logo, logo, Theme.withAlpha(0xFFFFFF, Math.round(255 * a)));

        boolean text = fontsReady;
        int y = ly + logo + 10;
        if (text) {
            // Tên client hai độ đậm như màn hình chính ("LUNA" đậm + "CLIENT").
            // (Ui.brand cố định độ đục phần sau → tự vẽ để cả hai phần cùng mờ dần.)
            String[] parts = Ui.brandParts(LunaConfig.get().brandName);
            int w0 = Ui.spacedWidth(parts[0], true, true);
            int total = w0 + (parts[1].isEmpty() ? 0 : 5 + Ui.spacedWidth(parts[1], false, true));
            int bx = (w - total) / 2;
            Ui.spaced(g, parts[0], bx, y, Theme.alpha(t.text(), a), true, true);
            if (!parts[1].isEmpty()) {
                Ui.spaced(g, parts[1], bx + w0 + 5, y, Theme.alpha(t.text(), a * 0.82f), false, true);
            }
        }
        y += 26;

        // Thanh tải: khối vát như nút của launcher, dải CTA chạy theo tiến độ.
        float ba = a * bar;
        if (ba > 0.004f) {
            float bw = Math.min(w * 0.5f, 300f), bh = 6f, bx = (w - bw) / 2f;
            float cut = 2f;
            int corners = Cut.TL | Cut.BR;
            Cut.box(g, bx, y, bw, bh, corners, cut, Theme.alpha(t.panel(), ba), Theme.alpha(t.line2(), ba));
            float p = Math.max(0f, Math.min(1f, progress));
            if (p > 0.01f) {
                Cut.fill(g, bx, y, bw * p, bh, corners, cut,
                        Cut.Paint.horizontal(Theme.alpha(t.cta0(), ba), Theme.alpha(t.cta1(), ba), Theme.alpha(t.cta2(), ba)));
            }
            if (text) {
                String label = Ui.caps("Đang tải tài nguyên · " + Math.round(p * 100) + "%");
                Ui.spacedCentered(g, label, w / 2, Math.round(y + bh + 9), Theme.alpha(t.text3(), ba), false);
            }
        }
    }
}
