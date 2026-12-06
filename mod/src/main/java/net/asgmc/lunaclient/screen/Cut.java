package net.asgmc.lunaclient.screen;

import net.asgmc.lunaclient.compat.G;
import net.minecraft.client.Minecraft;

/**
 * Khối góc vát của ngôn ngữ thiết kế launcher (clip-path + viền inset 1px + đường chéo ở góc): vuông vức, một hoặc vài
 * góc cắt chéo 45°. Vẽ theo điểm ảnh thật của màn hình (không theo ô GUI) để đường chéo và viền mảnh sắc ở mọi GUI scale;
 * mỗi hàng điểm ảnh là một đoạn ngang, các hàng giống nhau gộp thành một lần {@code fill}.
 *
 * <p>Toạ độ truyền vào là GUI px của pose hiện tại; {@link Shapes#zoom} = hệ số phóng nơi gọi đã áp vào pose.
 */
public final class Cut {
    private Cut() {}

    public static final int TL = 1, TR = 2, BR = 4, BL = 8;

    /** Cách tô: một màu, dải dọc (trên → dưới) hoặc dải ngang 3 điểm (trái → giữa → phải). */
    public record Paint(int a, int b, int c, boolean horizontal) {
        public static Paint solid(int color) {
            return new Paint(color, color, color, false);
        }

        public static Paint vertical(int top, int bottom) {
            return new Paint(top, bottom, bottom, false);
        }

        public static Paint horizontal(int left, int mid, int right) {
            return new Paint(left, mid, right, true);
        }

        public static Paint cta(Theme.Tokens t) {
            return t.ctaVertical() ? new Paint(t.cta0(), t.cta2(), t.cta2(), false) : horizontal(t.cta0(), t.cta1(), t.cta2());
        }

        boolean visible() {
            return ((a | b | c) >>> 24) != 0;
        }

        int at(float f) {
            if (!horizontal) {
                return Ui.mix(a, b, f);
            }
            return f < 0.5f ? Ui.mix(a, b, f / 0.5f) : Ui.mix(b, c, (f - 0.5f) / 0.5f);
        }

        Paint fade(float k) {
            return new Paint(Theme.alpha(a, k), Theme.alpha(b, k), Theme.alpha(c, k), horizontal);
        }
    }

    /** Số điểm ảnh thật trên một GUI px của pose hiện tại. */
    public static float px() {
        return Math.max(1f, (float) Minecraft.getInstance().getWindow().getGuiScale()) * Shapes.zoom;
    }

    /** Độ dày viền mảnh (GUI px) = đúng 1 điểm ảnh thật khi GUI scale ≤ 2, ~nửa GUI px khi lớn hơn. */
    public static float hair() {
        float k = px();
        return Math.max(1f, Math.round(k * 0.5f)) / k;
    }

    /** Cỡ góc vát hợp với một khối cao {@code h} GUI px (launcher: nút 34px vát 7px ≈ 0,2). */
    public static float cutFor(float h) {
        return Math.max(2f, Math.min(8f, Math.round(h * 0.22f)));
    }

    /** Khối vát chỉ có nền. */
    public static void fill(G g, float x, float y, float w, float h, int corners, float cut, Paint paint) {
        draw(g, x, y, w, h, corners, cut, paint, 0, 0f, 1f);
    }

    public static void fill(G g, float x, float y, float w, float h, int corners, float cut, int color) {
        draw(g, x, y, w, h, corners, cut, Paint.solid(color), 0, 0f, 1f);
    }

    /** Khối vát có nền + viền mảnh (đường chéo ở góc cũng có viền). */
    public static void box(G g, float x, float y, float w, float h, int corners, float cut, int fill, int border) {
        draw(g, x, y, w, h, corners, cut, Paint.solid(fill), border, hair(), 1f);
    }

    public static void box(G g, float x, float y, float w, float h, int corners, float cut, Paint fill, int border, float bw) {
        draw(g, x, y, w, h, corners, cut, fill, border, bw, 1f);
    }

    /**
     * Vẽ khối: nền {@code paint}, viền {@code border} dày {@code bw} GUI px (0 = không viền). {@code reveal} (0–1) chỉ
     * vẽ phần bên trái của khối — lớp màu trượt vào khi rê chuột (nút của launcher), vẫn giữ đúng góc vát ở mép phải.
     */
    public static void draw(G g, float x, float y, float w, float h, int corners, float cut, Paint paint, int border, float bw,
                            float reveal) {
        draw(g, x, y, w, h, corners, cut, paint, border, bw, 0f, reveal);
    }

    /**
     * Như trên nhưng chỉ vẽ dải cột {@code [from, to]} (tỉ lệ 0–1 bề rộng) — vd. lớp CTA trượt sang phải của nút lớn
     * (from = tiến độ). Không dùng scissor: scissor trong pose đã phóng xử lý khác nhau giữa các bản game.
     */
    public static void draw(G g, float x, float y, float w, float h, int corners, float cut, Paint paint, int border, float bw,
                            float from, float reveal) {
        float k = px();
        int X = Math.round(x * k), Y = Math.round(y * k);
        int W = Math.round((x + w) * k) - X, H = Math.round((y + h) * k) - Y;
        if (W <= 0 || H <= 0 || reveal <= from) {
            return;
        }
        boolean hasBorder = bw > 0 && (border >>> 24) != 0;
        boolean hasFill = paint != null && paint.visible();
        if (!hasBorder && !hasFill) {
            return;
        }
        int C = Math.max(0, Math.min(Math.round(cut * k), Math.min(W, H) / 2));
        int B = hasBorder ? Math.max(1, Math.round(bw * k)) : 0;
        // Viền trong của đường chéo lùi vào B·√2 theo phương ngang/dọc.
        int CI = C == 0 ? 0 : C + Math.round(B * 0.4142f);
        int clip = reveal >= 1f ? W : Math.round(W * reveal);
        int clip0 = from <= 0f ? 0 : Math.round(W * from);

        g.push();
        g.scale(1f / k, 1f / k);
        Runs runs = new Runs(g, X, Y, W, H, paint, clip0, clip);
        for (int r = 0; r < H; r++) {
            int ol = inset(r, H, corners, TL, BL, C), or = W - inset(r, H, corners, TR, BR, C);
            if (or <= ol) {
                runs.skip(r);
                continue;
            }
            if (B == 0) {
                runs.row(r, ol, or, -1, -1, 0);
                continue;
            }
            if (r < B || r >= H - B) {
                runs.row(r, ol, or, -1, -1, border);
                continue;
            }
            int il = Math.max(B, insetInner(r, H, corners, TL, BL, CI, B)), ir = W - Math.max(B, insetInner(r, H, corners, TR, BR, CI, B));
            il = Math.max(il, ol + 1);
            ir = Math.min(ir, or - 1);
            runs.row(r, ol, or, il, ir, border);
        }
        runs.flush();
        g.pop();
    }

    /** Lề của hàng {@code r} ở một bên (cạnh trên dùng {@code top}, cạnh dưới dùng {@code bottom}). */
    private static int inset(int r, int h, int corners, int top, int bottom, int c) {
        if (c <= 0) {
            return 0;
        }
        if ((corners & top) != 0 && r < c) {
            return c - r;
        }
        if ((corners & bottom) != 0 && r >= h - c) {
            return c - (h - 1 - r);
        }
        return 0;
    }

    private static int insetInner(int r, int h, int corners, int top, int bottom, int ci, int b) {
        if (ci <= 0) {
            return b;
        }
        if ((corners & top) != 0 && r < ci) {
            return b + Math.max(0, ci - r);
        }
        if ((corners & bottom) != 0 && r >= h - ci) {
            return b + Math.max(0, ci - (h - 1 - r));
        }
        return b;
    }

    /** Gộp các hàng có cùng đoạn ngang thành một khối rồi mới vẽ. */
    private static final class Runs {
        private final G g;
        private final int X, Y, W, H, clip0, clip;
        private final Cut.Paint paint;
        private int start = -1, ol, or, il, ir, border;

        Runs(G g, int X, int Y, int W, int H, Cut.Paint paint, int clip0, int clip) {
            this.clip0 = clip0;
            this.g = g;
            this.X = X;
            this.Y = Y;
            this.W = W;
            this.H = H;
            this.paint = paint;
            this.clip = clip;
        }

        void row(int r, int ol, int or, int il, int ir, int border) {
            if (start >= 0 && ol == this.ol && or == this.or && il == this.il && ir == this.ir && border == this.border) {
                return;
            }
            flushTo(r);
            start = r;
            this.ol = ol;
            this.or = or;
            this.il = il;
            this.ir = ir;
            this.border = border;
        }

        void skip(int r) {
            flushTo(r);
            start = -1;
        }

        void flush() {
            flushTo(H);
        }

        private void flushTo(int end) {
            if (start < 0 || end <= start) {
                return;
            }
            int y0 = Y + start, y1 = Y + end;
            if (il < 0) {
                // Hàng không có phần trong: cả đoạn là viền (border != 0) hoặc là nền.
                if (border != 0) {
                    span(ol, or, y0, y1, border);
                } else {
                    paintSpan(ol, or, start, end);
                }
            } else {
                span(ol, il, y0, y1, border);
                paintSpan(il, ir, start, end);
                span(ir, or, y0, y1, border);
            }
            start = -1;
        }

        private void span(int x0, int x1, int y0, int y1, int color) {
            x0 = Math.max(x0, clip0);
            x1 = Math.min(x1, clip);
            if (x1 > x0 && (color >>> 24) != 0) {
                g.fill(X + x0, y0, X + x1, y1, color);
            }
        }

        private void paintSpan(int x0, int x1, int r0, int r1) {
            x0 = Math.max(x0, clip0);
            x1 = Math.min(x1, clip);
            if (x1 <= x0 || paint == null || !paint.visible()) {
                return;
            }
            if (!paint.horizontal()) {
                int top = paint.at(r0 / (float) H), bottom = paint.at(r1 / (float) H);
                if (top == bottom) {
                    g.fill(X + x0, Y + r0, X + x1, Y + r1, top);
                } else {
                    g.gradient(X + x0, Y + r0, X + x1, Y + r1, top, bottom);
                }
                return;
            }
            // Dải ngang: chia cột 3 điểm ảnh (mắt không thấy bậc).
            for (int x = x0; x < x1; x += 3) {
                int e = Math.min(x1, x + 3);
                g.fill(X + x, Y + r0, X + e, Y + r1, paint.at((x + e) * 0.5f / W));
            }
        }
    }
}
