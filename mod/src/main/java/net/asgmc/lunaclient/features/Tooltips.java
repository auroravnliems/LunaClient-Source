package net.asgmc.lunaclient.features;

import net.minecraft.util.Mth;
import net.minecraft.util.Util;
import org.joml.Vector2i;
import org.joml.Vector2ic;

/** Tooltip cuộn được: tooltip cao hơn màn hình thì cuộn chuột để xem phần bị khuất (mixin: TooltipPositionMixin). */
public final class Tooltips {
    private Tooltips() {}

    private static long shownAt;
    private static int lastW, lastH;
    private static int offset, lo, hi;

    /** Vị trí game đã tính cho tooltip cỡ {@code w×h} → dời theo mức đã cuộn (đổi tooltip khác thì về 0). */
    public static Vector2ic shift(Vector2ic pos, int screenH, int w, int h) {
        if (!ModSettings.on(Feature.SCROLL_TOOLTIPS)) {
            return pos;
        }
        long now = Util.getMillis();
        if (now - shownAt > 300 || w != lastW || h != lastH) {
            offset = 0;
        }
        shownAt = now;
        lastW = w;
        lastH = h;
        lo = Math.min(0, screenH - 4 - (pos.y() + h));
        hi = Math.max(0, 4 - pos.y());
        offset = Mth.clamp(offset, lo, hi);
        return offset == 0 ? pos : new Vector2i(pos.x(), pos.y() + offset);
    }

    /** Con lăn khi đang có tooltip tràn màn hình: cuộn tooltip, trả về true để màn hình không cuộn theo. */
    public static boolean onScroll(double dy) {
        if (!ModSettings.on(Feature.SCROLL_TOOLTIPS) || Util.getMillis() - shownAt > 150 || (lo == 0 && hi == 0) || dy == 0) {
            return false;
        }
        offset = Mth.clamp(offset + (int) Math.signum(dy) * 12, lo, hi);
        return true;
    }
}
