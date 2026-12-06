package net.asgmc.lunaclient.screen;

import com.mojang.blaze3d.platform.NativeImage;
import java.awt.Graphics2D;
import java.awt.RenderingHints;
import java.awt.image.BufferedImage;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.atomic.AtomicInteger;
import javax.imageio.ImageIO;
import net.asgmc.lunaclient.LunaClientMod;
import net.asgmc.lunaclient.compat.G;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.texture.DynamicTexture;
import net.minecraft.resources.Identifier;

/**
 * Ảnh nạp ngoài hệ thống resource pack: tệp trên đĩa và ảnh JPEG trong
 * jar tài nguyên (nền màn hình chính cute — PNG cùng cỡ nặng gấp 5 lần).
 *
 * <p>Ảnh được thu nhỏ trên luồng riêng về đúng số pixel thật sẽ hiện (GUI px × GUI scale) rồi mới đưa lên GPU: vẽ 1 texel
 * = 1 pixel nên nét như ảnh gốc mà không cần bộ lọc của texture (API lọc đổi qua từng bản game). Đổi cỡ cửa sổ thì
 * nạp lại theo cỡ mới; khi chưa nạp xong thì không vẽ gì (khung trống một hai khung hình).
 */
public final class ExtTex {
    private ExtTex() {}

    /** Nguồn ảnh: file trên đĩa hoặc tài nguyên trong jar (đường dẫn classpath, vd. "/assets/clientui/…"). */
    public record Src(Path file, String resource) {
        public static Src file(Path p) {
            return new Src(p, null);
        }

        public static Src jar(String path) {
            return new Src(null, path);
        }

        String key() {
            return file != null ? file.toString() : "jar:" + resource;
        }
    }

    private record Key(String src, int w, int h, boolean cover) {}

    private static final class Entry {
        volatile int[] argb;
        volatile int pw, ph;
        Identifier id;
        DynamicTexture tex;
        volatile boolean failed;
    }

    private static final Map<Key, Entry> CACHE = new ConcurrentHashMap<>();
    /** Cỡ gốc của ảnh (đọc một lần) — để tính khung "contain" trước khi ảnh nạp xong. */
    private static final Map<String, int[]> SIZES = new ConcurrentHashMap<>();
    private static final AtomicInteger SEQ = new AtomicInteger();
    private static final ExecutorService POOL = Executors.newFixedThreadPool(2, r -> {
        Thread t = new Thread(r, "LunaClient-ExtTex");
        t.setDaemon(true);
        t.setPriority(Thread.MIN_PRIORITY);
        return t;
    });
    /** Quá nhiều mục (đổi cỡ cửa sổ liên tục) thì xoá bớt để không giữ texture cũ trên GPU. */
    private static final int MAX_ENTRIES = 48;

    private static BufferedImage read(Src src) throws Exception {
        if (src.file() != null) {
            return ImageIO.read(src.file().toFile());
        }
        try (InputStream in = ExtTex.class.getResourceAsStream(src.resource())) {
            if (in == null) {
                throw new java.io.FileNotFoundException(src.resource());
            }
            return ImageIO.read(in);
        }
    }

    /** Cỡ gốc (rộng, cao) của ảnh; null khi chưa biết (đang đọc ở luồng riêng). */
    public static int[] size(Src src) {
        return size(src, false);
    }

    /** {@code sync}: đọc ngay trên luồng gọi (màn hình tải — xem {@link #containNow}). */
    private static int[] size(Src src, boolean sync) {
        int[] s = SIZES.get(src.key());
        if (s == null && sync) {
            try {
                BufferedImage bi = read(src);
                s = new int[] {bi.getWidth(), bi.getHeight()};
            } catch (Exception e) {
                LunaClientMod.LOGGER.warn("Ảnh {}: {}", src.key(), e.toString());
                s = new int[0];
            }
            SIZES.put(src.key(), s);
            return s.length == 2 ? s : null;
        }
        if (s == null) {
            SIZES.put(src.key(), new int[0]);
            POOL.execute(() -> {
                try {
                    BufferedImage bi = read(src);
                    SIZES.put(src.key(), new int[] {bi.getWidth(), bi.getHeight()});
                } catch (Exception e) {
                    LunaClientMod.LOGGER.warn("Ảnh {}: {}", src.key(), e.toString());
                }
            });
            return null;
        }
        return s.length == 2 ? s : null;
    }

    /** Thu nhỏ chất lượng cao (giảm một nửa nhiều bước rồi bilinear) — ảnh to thu thẳng một bước sẽ bị răng cưa. */
    private static BufferedImage scale(BufferedImage src, int w, int h) {
        BufferedImage cur = src;
        int cw = src.getWidth(), chh = src.getHeight();
        do {
            cw = Math.max(w, cw / 2);
            chh = Math.max(h, chh / 2);
            if (cw < w * 2 && chh < h * 2) {
                cw = w;
                chh = h;
            }
            BufferedImage next = new BufferedImage(cw, chh, BufferedImage.TYPE_INT_ARGB);
            Graphics2D g = next.createGraphics();
            g.setRenderingHint(RenderingHints.KEY_INTERPOLATION, RenderingHints.VALUE_INTERPOLATION_BILINEAR);
            g.setRenderingHint(RenderingHints.KEY_RENDERING, RenderingHints.VALUE_RENDER_QUALITY);
            g.drawImage(cur, 0, 0, cw, chh, null);
            g.dispose();
            cur = next;
        } while (cw != w || chh != h);
        return cur;
    }

    /** Cắt giữa ảnh theo tỉ lệ khung (cover) rồi thu về đúng cỡ. */
    private static BufferedImage cover(BufferedImage src, int w, int h) {
        double k = Math.max(w / (double) src.getWidth(), h / (double) src.getHeight());
        int cw = (int) Math.min(src.getWidth(), Math.round(w / k));
        int ch = (int) Math.min(src.getHeight(), Math.round(h / k));
        BufferedImage crop = src.getSubimage((src.getWidth() - cw) / 2, (src.getHeight() - ch) / 2, cw, ch);
        return scale(crop, w, h);
    }

    private static void decode(Src src, Entry e, int pw, int ph, boolean cover) {
        try {
            BufferedImage bi = read(src);
            if (bi == null) {
                throw new java.io.IOException("không phải ảnh");
            }
            SIZES.put(src.key(), new int[] {bi.getWidth(), bi.getHeight()});
            BufferedImage out = cover ? cover(bi, pw, ph) : (bi.getWidth() == pw && bi.getHeight() == ph ? bi : scale(bi, pw, ph));
            int[] px = out.getRGB(0, 0, pw, ph, null, 0, pw);
            e.pw = pw;
            e.ph = ph;
            e.argb = px;
        } catch (Exception ex) {
            e.failed = true;
            LunaClientMod.LOGGER.warn("Không nạp được ảnh {}: {}", src.key(), ex.toString());
        }
    }

    /** Texture đã sẵn sàng cho khung {@code w×h} GUI px (null = đang nạp / lỗi). Gọi trên luồng vẽ. */
    private static Entry get(Src src, int w, int h, boolean cover) {
        return get(src, w, h, cover, false);
    }

    private static Entry get(Src src, int w, int h, boolean cover, boolean sync) {
        float gs = Math.max(1f, (float) Minecraft.getInstance().getWindow().getGuiScale()) * Shapes.zoom;
        int pw = Math.max(1, Math.round(w * gs)), ph = Math.max(1, Math.round(h * gs));
        Key key = new Key(src.key(), pw, ph, cover);
        Entry e = CACHE.get(key);
        if (e == null) {
            if (CACHE.size() >= MAX_ENTRIES) {
                clear();
            }
            Entry fresh = new Entry();
            CACHE.put(key, fresh);
            if (!sync) {
                POOL.execute(() -> decode(src, fresh, pw, ph, cover));
                return null;
            }
            decode(src, fresh, pw, ph, cover);
            e = fresh;
        }
        if (e.tex == null) {
            int[] px = e.argb;
            if (px == null) {
                return null;
            }
            NativeImage img = new NativeImage(e.pw, e.ph, false);
            for (int y = 0; y < e.ph; y++) {
                for (int x = 0; x < e.pw; x++) {
                    int c = px[y * e.pw + x];
                    //? if >=1.21.2 {
                    img.setPixel(x, y, c);
                    //?} else {
                    /*img.setPixelRGBA(x, y, (c & 0xFF00FF00) | (c & 0xFF) << 16 | (c >> 16) & 0xFF);
                    *///?}
                }
            }
            e.id = Identifier.fromNamespaceAndPath(LunaClientMod.ID, "ext/" + SEQ.incrementAndGet());
            //? if >=1.21.5 {
            e.tex = new DynamicTexture(() -> "LunaClient " + key.src(), img);
            //?} else {
            /*e.tex = new DynamicTexture(img);
            *///?}
            Minecraft.getInstance().getTextureManager().register(e.id, e.tex);
            e.argb = null;
        }
        return e;
    }

    /** Ảnh phủ kín khung (cắt phần thừa). */
    public static void cover(G g, Src src, int x, int y, int w, int h, int color) {
        cover(g, src, x, y, w, h, color, false);
    }

    /**
     * Như {@link #cover} nhưng giải mã ngay trên luồng vẽ nếu chưa có (một lần cho mỗi cỡ). Dùng cho màn hình tải: lúc
     * game nạp tài nguyên mọi nhân CPU đều bận, luồng nạp ảnh ưu tiên thấp có khi không được chạy tới khi tải xong.
     */
    public static void coverNow(G g, Src src, int x, int y, int w, int h, int color) {
        cover(g, src, x, y, w, h, color, true);
    }

    private static void cover(G g, Src src, int x, int y, int w, int h, int color, boolean sync) {
        Entry e = get(src, w, h, true, sync);
        if (e != null) {
            g.blit(e.id, x, y, 0f, 0f, w, h, e.pw, e.ph, e.pw, e.ph, color);
        }
    }

    public static void cover(G g, Src src, int x, int y, int w, int h) {
        cover(g, src, x, y, w, h, 0xFFFFFFFF);
    }

    /** Ảnh vừa khung, giữ tỉ lệ (contain), canh giữa; {@code flip} = lật ngang. */
    public static void contain(G g, Src src, int x, int y, int w, int h, boolean flip, int color) {
        contain(g, src, x, y, w, h, flip, color, false);
    }

    /** {@link #contain} giải mã ngay trên luồng vẽ — xem {@link #coverNow}. */
    public static void containNow(G g, Src src, int x, int y, int w, int h, int color) {
        contain(g, src, x, y, w, h, false, color, true);
    }

    private static void contain(G g, Src src, int x, int y, int w, int h, boolean flip, int color, boolean sync) {
        int[] s = size(src, sync);
        if (s == null) {
            return;
        }
        float k = Math.min(w / (float) s[0], h / (float) s[1]);
        int dw = Math.max(1, Math.round(s[0] * k)), dh = Math.max(1, Math.round(s[1] * k));
        Entry e = get(src, dw, dh, false, sync);
        if (e == null) {
            return;
        }
        int dx = x + (w - dw) / 2, dy = y + (h - dh) / 2;
        if (flip) {
            // Lật bằng toạ độ texture (u chạy ngược): scale âm làm đảo chiều tam giác → bị loại khi vẽ GUI.
            g.blit(e.id, dx, dy, e.pw, 0f, dw, dh, -e.pw, e.ph, e.pw, e.ph, color);
        } else {
            g.blit(e.id, dx, dy, 0f, 0f, dw, dh, e.pw, e.ph, e.pw, e.ph, color);
        }
    }

    public static void contain(G g, Src src, int x, int y, int w, int h) {
        contain(g, src, x, y, w, h, false, 0xFFFFFFFF);
    }

    /** Giải phóng mọi texture (cache đầy). */
    public static void clear() {
        var tm = Minecraft.getInstance().getTextureManager();
        for (Entry e : CACHE.values()) {
            if (e.id != null) {
                tm.release(e.id);
            }
        }
        CACHE.clear();
    }

    /** Tồn tại không (file trên đĩa) — để bỏ qua phần tử khi gói thiếu ảnh. */
    public static boolean exists(Src src) {
        return src.file() == null ? ExtTex.class.getResource(src.resource()) != null : Files.isRegularFile(src.file());
    }
}
