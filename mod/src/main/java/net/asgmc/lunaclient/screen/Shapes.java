package net.asgmc.lunaclient.screen;

import java.util.Random;
import net.asgmc.lunaclient.compat.G;
import net.minecraft.client.Minecraft;

/**
 * Hình vẽ bằng code cho các màn hình thiết kế ở Luna UI Studio: khung bo góc chuyển sắc có viền (nút hồng, kính mờ)
 * và hạt lấp lánh. Vẽ theo pixel thật của màn hình (không theo ô GUI) để góc bo mịn ở mọi GUI scale, mép góc có khử răng cưa.
 *
 * <p>Toạ độ truyền vào là GUI px của pose hiện tại; {@link #zoom} = hệ số phóng mà nơi gọi đã áp vào pose (màn hình
 * thiết kế vẽ trong khung 1280×720 rồi scale) để tính đúng số pixel thật.
 */
public final class Shapes {
    private Shapes() {}

    /** Hệ số scale của pose do nơi gọi áp (DesignTitle đặt khi vẽ, trả về 1 khi xong). */
    public static float zoom = 1f;

    private static float px() {
        return Math.max(1f, (float) Minecraft.getInstance().getWindow().getGuiScale()) * zoom;
    }

    private static int alpha(int c, float a) {
        int al = Math.round(((c >>> 24) & 0xFF) * Math.max(0f, Math.min(1f, a)));
        return (al << 24) | (c & 0xFFFFFF);
    }

    /** Lề trái của hàng {@code row} (0 = mép trên) trong hình chữ nhật cao {@code h} bo góc {@code r} (pixel thật, số thực). */
    private static float inset(int row, int h, float r) {
        if (r <= 0) {
            return 0;
        }
        float cy;
        if (row + 0.5f < r) {
            cy = r - (row + 0.5f);
        } else if (row + 0.5f > h - r) {
            cy = (row + 0.5f) - (h - r);
        } else {
            return 0;
        }
        return r - (float) Math.sqrt(Math.max(0, r * r - cy * cy));
    }

    /**
     * Khung bo góc: nền chuyển sắc dọc {@code top → bottom}, viền {@code bw} GUI px màu {@code border} (0 = không viền).
     * Màu ARGB, có alpha thì trộn với nền phía sau (viền và nền không chồng lên nhau).
     */
    public static void round(G g, float x, float y, float w, float h, float r, int top, int bottom, float bw, int border) {
        float k = px();
        int X = Math.round(x * k), Y = Math.round(y * k), W = Math.round(w * k), H = Math.round(h * k);
        if (W <= 0 || H <= 0) {
            return;
        }
        float R = Math.min(r * k, Math.min(W, H) / 2f);
        int B = bw <= 0 ? 0 : Math.max(1, Math.round(bw * k));
        g.push();
        g.scale(1f / k, 1f / k);
        int cornerRows = (int) Math.ceil(R) + 1;
        for (int row = 0; row < H; row++) {
            boolean corner = row < cornerRows || row >= H - cornerRows;
            // Hàng giữa (không có góc): gộp thành một khối.
            if (!corner) {
                int end = H - cornerRows;
                int fillTop = Ui.mix(top, bottom, row / (float) H), fillBot = Ui.mix(top, bottom, end / (float) H);
                if (B > 0) {
                    g.fill(X, Y + row, X + B, Y + end, border);
                    g.fill(X + W - B, Y + row, X + W, Y + end, border);
                }
                g.gradient(X + B, Y + row, X + W - B, Y + end, fillTop, fillBot);
                row = end - 1;
                continue;
            }
            float o = inset(row, H, R);
            int oi = (int) Math.floor(o);
            float frac = o - oi;
            int fill = Ui.mix(top, bottom, (row + 0.5f) / H);
            boolean borderRow = B > 0 && (row < B || row >= H - B);
            int edge = B > 0 ? border : fill;
            // Pixel mép (khử răng cưa): phủ một phần theo độ che.
            if (frac > 0.02f && oi < W / 2) {
                g.fill(X + oi, Y + row, X + oi + 1, Y + row + 1, alpha(edge, 1f - frac));
                g.fill(X + W - oi - 1, Y + row, X + W - oi, Y + row + 1, alpha(edge, 1f - frac));
                oi++;
            }
            if (oi >= W - oi) {
                continue;
            }
            if (B == 0) {
                g.fill(X + oi, Y + row, X + W - oi, Y + row + 1, fill);
            } else if (borderRow) {
                g.fill(X + oi, Y + row, X + W - oi, Y + row + 1, border);
            } else {
                float ii = B + inset(row - B, H - 2 * B, Math.max(0, R - B));
                int in = Math.max(oi, Math.round(ii));
                g.fill(X + oi, Y + row, X + in, Y + row + 1, border);
                g.fill(X + W - in, Y + row, X + W - oi, Y + row + 1, border);
                if (in < W - in) {
                    g.fill(X + in, Y + row, X + W - in, Y + row + 1, fill);
                }
            }
        }
        g.pop();
    }

    /** Bóng đổ mềm đơn giản: vài lớp bo góc mờ dần quanh khung. */
    public static void shadow(G g, float x, float y, float w, float h, float r, float dy, float blur, int color) {
        int layers = 5;
        for (int i = layers; i >= 1; i--) {
            float grow = blur * i / layers;
            int c = alpha(color, 1f / (layers + 1));
            round(g, x - grow, y + dy - grow, w + grow * 2, h + grow * 2, r + grow, c, c, 0, 0);
        }
    }

    /** Hạt lấp lánh (sao 4 cánh) bay lên chậm và nhấp nháy, vị trí cố định theo seed. */
    public static final class Sparkles {
        private final float[] x, y, size, phase, speed;
        private final int[] color;

        public Sparkles(int count, float minSize, float maxSize, int[] colors, long seed) {
            Random rnd = new Random(seed);
            x = new float[count];
            y = new float[count];
            size = new float[count];
            phase = new float[count];
            speed = new float[count];
            color = new int[count];
            for (int i = 0; i < count; i++) {
                x[i] = rnd.nextFloat();
                y[i] = rnd.nextFloat();
                size[i] = minSize + rnd.nextFloat() * (maxSize - minSize);
                phase[i] = rnd.nextFloat() * 6.283f;
                speed[i] = 0.6f + rnd.nextFloat() * 0.8f;
                color[i] = colors[i % colors.length];
            }
        }

        /** Vẽ trong khung {@code (x0, y0, w, h)}; {@code t} = giây. */
        public void draw(G g, float x0, float y0, float w, float h, double t) {
            float k = px();
            g.push();
            g.scale(1f / k, 1f / k);
            for (int i = 0; i < x.length; i++) {
                float fy = (float) ((y[i] - t * 0.012 * speed[i]) % 1.0);
                if (fy < 0) {
                    fy += 1;
                }
                float drift = (float) Math.sin(t * 0.5 * speed[i] + phase[i]) * 6f;
                float a = 0.25f + 0.75f * (float) Math.abs(Math.sin(t * 1.6 * speed[i] + phase[i]));
                int cx = Math.round((x0 + x[i] * w + drift) * k), cy = Math.round((y0 + fy * h) * k);
                int s = Math.max(2, Math.round(size[i] * k * 0.5f));
                int c = alpha(color[i], a);
                int arm = Math.max(1, s / 4);
                g.fill(cx - arm, cy - s, cx + arm, cy + s, c);
                g.fill(cx - s, cy - arm, cx + s, cy + arm, c);
                g.fill(cx - arm * 2, cy - arm * 2, cx + arm * 2, cy + arm * 2, alpha(color[i], a * 0.7f));
            }
            g.pop();
        }
    }
}
