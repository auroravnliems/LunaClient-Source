package net.asgmc.lunaclient.screen;

import java.util.HashMap;
import java.util.Iterator;
import java.util.Map;

/**
 * Tiến độ chuyển động theo thời gian thật cho phần tử giao diện (rê chuột, chọn, bật/tắt), đặt tên bằng khoá chuỗi.
 * Mỗi khung hình gọi {@link #to} với trạng thái mong muốn; giá trị trả về đã làm mượt (chậm dần cuối, như đường cong
 * {@code --out} của launcher). Khoá lâu không dùng tự bị dọn.
 */
public final class Anim {
    private Anim() {}

    private static final class Slot {
        float v;
        long last;
        long touched;
    }

    private static final Map<String, Slot> SLOTS = new HashMap<>();
    private static long lastSweep;

    /**
     * Tiến tới {@code on ? 1 : 0} trong {@code seconds} giây; trả về giá trị đã làm mượt 0–1.
     * Lần đầu thấy khoá: bắt đầu luôn ở đích nếu {@code snap} (vd. công tắc đang bật sẵn không trượt lúc mở menu).
     */
    public static float to(String key, boolean on, float seconds, boolean snap) {
        long now = System.nanoTime();
        Slot s = SLOTS.get(key);
        if (s == null) {
            s = new Slot();
            s.v = snap && on ? 1f : 0f;
            s.last = now;
            SLOTS.put(key, s);
        }
        float dt = Math.min(0.1f, (now - s.last) / 1e9f);
        s.last = now;
        s.touched = now;
        float step = seconds <= 0 ? 1f : dt / seconds;
        s.v = on ? Math.min(1f, s.v + step) : Math.max(0f, s.v - step);
        sweep(now);
        return ease(s.v);
    }

    public static float to(String key, boolean on, float seconds) {
        return to(key, on, seconds, false);
    }

    /** Thời gian (giây) để vòng lặp trang trí (mũi tên ›››, dải chữ chạy). */
    public static double clock() {
        return System.nanoTime() / 1e9;
    }

    /** Chậm dần cuối (cubic out). */
    public static float ease(float t) {
        float u = 1 - t;
        return 1 - u * u * u;
    }

    private static void sweep(long now) {
        if (now - lastSweep < 5_000_000_000L) {
            return;
        }
        lastSweep = now;
        Iterator<Slot> it = SLOTS.values().iterator();
        while (it.hasNext()) {
            if (now - it.next().touched > 3_000_000_000L) {
                it.remove();
            }
        }
    }
}
