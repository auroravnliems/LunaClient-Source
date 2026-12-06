package net.asgmc.lunaclient.screen;

import net.asgmc.lunaclient.compat.G;

/**
 * Vẽ từng thành phần ({@link Skin.Part}) bằng code theo ngôn ngữ thiết kế của launcher (globals.css 18/11/2026):
 * nút vát góc dưới-phải có lớp màu trượt vào từ trái khi rê chuột, thẻ vát góc trên-phải, ô nhập vuông gạch chân khi
 * focus, công tắc có núm vuông trượt, chip/tab gạch dưới màu nhấn. Màu lấy từ {@link Theme}.
 *
 * <p>Thay cho ảnh nine-slice của bộ asset (launcher đã bỏ ảnh widget từ 18/11). {@code a} = độ đục chung (kính trong
 * suốt của menu, tint alpha của nơi gọi).
 */
final class Look {
    private Look() {}

    private static boolean has(String state, String s) {
        return state.equals(s) || state.startsWith(s + "_") || state.endsWith("_" + s);
    }

    private static String key(Skin.Part p, int x, int y, int w, int h) {
        return p.ordinal() + ":" + x + ":" + y + ":" + w + ":" + h;
    }

    static void draw(G g, Skin.Part p, String state, int x, int y, int w, int h, float a) {
        Theme.Tokens t = Theme.t();
        float hair = Cut.hair();
        boolean hover = has(state, "hover");
        boolean disabled = has(state, "disabled") && p != Skin.Part.STATUS_BAR && p != Skin.Part.MOD_CARD;
        float op = disabled ? a * 0.45f : a;
        switch (p) {
            case PRIMARY, SECONDARY, GHOST, DANGER, ICON_BUTTON -> button(g, t, p, state, x, y, w, h, op, a, hover);
            case TAB -> tab(g, t, state, x, y, w, h, op, hover);
            case CHIP -> {
                boolean sel = has(state, "selected");
                float hv = Anim.to(key(p, x, y, w, h), hover && !sel, 0.16f);
                int border = sel ? Theme.alpha(t.accent(), 0.55f) : Ui.mix(t.line(), t.accent2(), hv);
                Cut.box(g, x, y, w, h, Cut.BR, Math.min(4f, Cut.cutFor(h)), Cut.Paint.solid(Theme.alpha(t.panel2(), op)),
                        Theme.alpha(border, op), hair);
                if (sel) {
                    Cut.fill(g, x, y, w, h, Cut.BR, Math.min(4f, Cut.cutFor(h)), Theme.alpha(t.accentSoft(), op));
                }
            }
            case NAV_ROW -> {
                boolean sel = has(state, "selected");
                float hv = Anim.to(key(p, x, y, w, h), hover, 0.16f);
                int border = sel ? Theme.alpha(t.accent(), 0.7f) : Ui.mix(t.line(), Theme.alpha(t.accent2(), 0.6f), hv);
                Cut.box(g, x, y, w, h, Cut.TR, Math.min(5f, Cut.cutFor(h)), Cut.Paint.solid(Theme.alpha(t.panel(), op)),
                        Theme.alpha(border, op), hair);
                if (sel) {
                    Cut.fill(g, x, y, w, h, Cut.TR, Math.min(5f, Cut.cutFor(h)), Theme.alpha(t.accentSoft(), op));
                    g.fill(x, y, x + 2, y + h, Theme.alpha(t.accent(), op));
                }
                // Lớp màu trượt vào khi rê chuột (như nút).
                if (hv > 0.001f && !sel) {
                    Cut.draw(g, x, y, w, h, Cut.TR, Math.min(5f, Cut.cutFor(h)), Cut.Paint.solid(Theme.alpha(t.accentSoft(), op)),
                            0, 0, hv);
                }
            }
            case PROFILE_ROW -> {
                boolean sel = has(state, "selected");
                float hv = Anim.to(key(p, x, y, w, h), hover && !sel, 0.16f);
                if (sel) {
                    g.fill(x, y, x + w, y + h, Theme.alpha(t.accentSoft(), op));
                    g.fill(x, y, x + 2, y + h, Theme.alpha(t.accent(), op));
                } else if (hv > 0.001f) {
                    Cut.draw(g, x, y, w, h, 0, 0, Cut.Paint.solid(Theme.alpha(t.panelHi(), op)), 0, 0, hv);
                }
            }
            case MOD_CARD -> card(g, t, state, x, y, w, h, a, hover);
            case STATUS_BAR -> status(g, t, state, x, y, w, h, a, hover);
            case TEXT_FIELD -> {
                boolean focus = has(state, "focus");
                int border = has(state, "invalid") ? t.danger() : focus ? t.accent2() : hover ? t.line2() : t.line();
                Cut.box(g, x, y, w, h, 0, 0, Cut.Paint.solid(Theme.alpha(t.field(), op)), Theme.alpha(border, op), hair);
                if (focus) {
                    Cut.fill(g, x, y + h - hair * 2, w, hair * 2, 0, 0, Theme.alpha(t.accent2(), op));
                }
            }
            case TOGGLE -> toggle(g, t, state, x, y, w, h, op, hover);
            case KEYCAP -> {
                boolean pressed = has(state, "pressed");
                Cut.box(g, x, y, w, h, Cut.BR, 2f, Cut.Paint.solid(Theme.alpha(pressed ? t.accentSoft() : t.field(), op)),
                        Theme.alpha(pressed ? t.accent() : t.line2(), op), hair);
                Cut.fill(g, x + hair, y + h - hair * 2, w - hair * 2 - 2, hair, 0, 0, Theme.alpha(t.line2(), op));
            }
            case FOCUS_RING -> Cut.box(g, x, y, w, h, Cut.BR, Cut.cutFor(h), Cut.Paint.solid(0), Theme.alpha(t.focus(), a), hair * 2);
            case WINDOW, MODAL -> {
                float c = Math.min(10f, Math.max(5f, Math.min(w, h) * 0.04f));
                Cut.box(g, x, y, w, h, Cut.TR, c, Cut.Paint.solid(Theme.alpha(t.panel(), op)), Theme.alpha(t.line(), a), hair);
                if (((t.sheen() >>> 24) & 0xFF) != 0) {
                    Cut.fill(g, x, y, w, Math.min(h, 40), Cut.TR, c, Cut.Paint.vertical(t.sheen(), t.sheen() & 0xFFFFFF));
                }
                // Vạch nhấn ở góc trên-trái (.panel::before).
                Cut.fill(g, x, y, Math.min(16, w / 5f), hair * 2, 0, 0, Theme.alpha(t.accent(), a));
            }
            case SIDEBAR -> {
                Cut.box(g, x, y, w, h, 0, 0, Cut.Paint.solid(Theme.alpha(t.panel2(), op)), Theme.alpha(t.line(), a), hair);
            }
            case CARD -> Cut.box(g, x, y, w, h, Cut.TR, Math.min(8f, Cut.cutFor(Math.min(w, h))),
                    Cut.Paint.solid(Theme.alpha(t.panel(), op)), Theme.alpha(t.line(), a), hair);
            case POPOVER, TOOLTIP -> Cut.box(g, x, y, w, h, Cut.BR, p == Skin.Part.TOOLTIP ? 3f : 5f,
                    Cut.Paint.solid(Theme.alpha(t.panel(), Math.min(1f, op / 0.96f))), Theme.alpha(t.line2(), a), hair);
            case HUD -> Cut.fill(g, x, y, w, h, Cut.BR, 2f, Theme.alpha(t.panel(), op * 0.8f));
            case SCROLL_TRACK -> Cut.fill(g, x + w / 2f - hair / 2, y, hair, h, 0, 0, Theme.alpha(t.line(), a));
            case SCROLL_THUMB -> Cut.fill(g, x, y, w, h, 0, 0,
                    Theme.alpha(has(state, "hover") || has(state, "pressed") ? t.accent() : t.line2(), a));
        }
    }

    /** Nút: .btn / .btn-primary / .btn-ghost / .btn-danger của launcher. */
    private static void button(G g, Theme.Tokens t, Skin.Part p, String state, int x, int y, int w, int h, float op, float a,
                               boolean hover) {
        boolean selected = has(state, "selected");
        boolean pressed = has(state, "pressed");
        boolean focus = has(state, "focus");
        float hv = Anim.to(key(p, x, y, w, h), hover || pressed, 0.45f);
        float c = p == Skin.Part.ICON_BUTTON ? Math.min(4f, Cut.cutFor(h)) : Cut.cutFor(h);
        float hair = Cut.hair();
        switch (p) {
            case PRIMARY -> {
                Cut.draw(g, x, y, w, h, Cut.BR, c, Cut.Paint.cta(t).fade(op), 0, 0, 1f);
                if (hv > 0.001f) {
                    Cut.draw(g, x, y, w, h, Cut.BR, c, Cut.Paint.solid(Theme.alpha(0x2EFFFFFF, op)), 0, 0, hv);
                }
                if (focus) {
                    Cut.box(g, x, y, w, h, Cut.BR, c, Cut.Paint.solid(0), Theme.alpha(t.focus(), a), hair * 2);
                }
            }
            case GHOST -> {
                if (selected) {
                    Cut.fill(g, x, y, w, h, Cut.BR, c, Theme.alpha(t.accentSoft(), op));
                }
                if (hv > 0.001f) {
                    Cut.draw(g, x, y, w, h, Cut.BR, c, Cut.Paint.solid(Theme.alpha(t.panelHi(), op)), 0, 0, hv);
                    Cut.box(g, x, y, w, h, Cut.BR, c, Cut.Paint.solid(0), Theme.alpha(t.line2(), op * hv), hair);
                }
            }
            case DANGER -> {
                int border = hover ? t.danger() : Theme.alpha(t.danger(), 0.55f);
                Cut.box(g, x, y, w, h, Cut.BR, c, Cut.Paint.solid(Theme.alpha(t.danger(), 0.10f * op)), Theme.alpha(border, op), hair);
                if (hv > 0.001f) {
                    Cut.draw(g, x, y, w, h, Cut.BR, c, Cut.Paint.solid(Theme.alpha(t.danger(), 0.26f * op)), 0, 0, hv);
                }
            }
            default -> {
                int fill = selected ? Ui.mix(t.panel2(), t.accent() | 0xFF000000, 0.14f) : t.panel2();
                int border = focus ? t.focus() : selected ? t.accent() : Ui.mix(t.line(), t.accent2(), hv);
                Cut.box(g, x, y, w, h, Cut.BR, c, Cut.Paint.solid(Theme.alpha(fill, op)), 0, 0);
                if (hv > 0.001f) {
                    Cut.draw(g, x, y, w, h, Cut.BR, c, Cut.Paint.solid(Theme.alpha(t.panelHi(), op)), 0, 0, hv);
                }
                Cut.box(g, x, y, w, h, Cut.BR, c, Cut.Paint.solid(0), Theme.alpha(border, op), focus ? hair * 2 : hair);
            }
        }
    }

    /** Tab / nút của nhóm chọn một (.seg): mục đang chọn có nền nhấn nhạt + gạch dưới màu nhấn (giãn ra từ giữa). */
    private static void tab(G g, Theme.Tokens t, String state, int x, int y, int w, int h, float op, boolean hover) {
        boolean sel = has(state, "selected");
        float s = Anim.to(key(Skin.Part.TAB, x, y, w, h) + ":sel", sel, 0.4f, true);
        float hv = Anim.to(key(Skin.Part.TAB, x, y, w, h), hover && !sel, 0.16f);
        if (s > 0.001f) {
            g.fill(x, y, x + w, y + h, Theme.alpha(t.accentSoft(), op * s));
        }
        if (hv > 0.001f) {
            g.fill(x, y, x + w, y + h, Theme.alpha(t.panelHi(), op * hv * 0.7f));
        }
        float lw = (w - 6) * s;
        if (lw > 0.5f) {
            float hair = Cut.hair();
            Cut.fill(g, x + w / 2f - lw / 2, y + h - hair * 2, lw, hair * 2, 0, 0, Theme.alpha(t.accent(), op));
        }
    }

    /** Thẻ mod (.card + .hov): vát trên-phải, ánh sáng mảnh phía trên, viền sáng khi rê; đang bật = viền màu nhấn. */
    private static void card(G g, Theme.Tokens t, String state, int x, int y, int w, int h, float a, boolean hover) {
        boolean locked = has(state, "locked");
        boolean on = has(state, "enabled");
        float hv = Anim.to(key(Skin.Part.MOD_CARD, x, y, w, h), hover && !locked, 0.16f);
        float op = locked ? a * 0.6f : a;
        float c = Math.min(9f, Math.max(4f, Math.min(w, h) * 0.1f));
        float hair = Cut.hair();
        int border = on ? t.accent() : Ui.mix(t.line(), t.accent2(), hv * 0.6f);
        Cut.box(g, x, y, w, h, Cut.TR, c, Cut.Paint.solid(Theme.alpha(t.panel(), op)), 0, 0);
        if (((t.sheen() >>> 24) & 0xFF) != 0) {
            Cut.fill(g, x, y, w, h * 0.42f, Cut.TR, c, Cut.Paint.vertical(Theme.alpha(t.sheen(), op), t.sheen() & 0xFFFFFF));
        }
        if (on) {
            Cut.fill(g, x, y, w, h, Cut.TR, c, Theme.alpha(t.accentSoft(), op * 0.6f));
        }
        Cut.box(g, x, y, w, h, Cut.TR, c, Cut.Paint.solid(0), Theme.alpha(border, op), hair);
        // Vạch nhấn góc trên-trái giãn ra khi rê chuột (dấu hiệu "bấm được" không chỉ dựa vào màu viền).
        float bar = 6 + 8 * hv;
        Cut.fill(g, x, y, bar, hair * 2, 0, 0, Theme.alpha(on ? t.accent() : Ui.mix(t.line2(), t.accent2(), hv), op));
    }

    /** Thanh BẬT / TẮT / SERVER KHOÁ của thẻ mod — như công tắc của launcher (bật = nền nhấn nhạt + viền nhấn). */
    private static void status(G g, Theme.Tokens t, String state, int x, int y, int w, int h, float a, boolean hover) {
        float hair = Cut.hair();
        float c = Math.min(4f, Cut.cutFor(h));
        float hv = Anim.to(key(Skin.Part.STATUS_BAR, x, y, w, h), hover, 0.45f);
        if (state.startsWith("enabled")) {
            Cut.box(g, x, y, w, h, Cut.BR, c, Cut.Paint.solid(Theme.alpha(t.accentSoft(), a)), 0, 0);
            if (hv > 0.001f) {
                Cut.draw(g, x, y, w, h, Cut.BR, c, Cut.Paint.solid(Theme.alpha(t.accentSoft(), a)), 0, 0, hv);
            }
            Cut.box(g, x, y, w, h, Cut.BR, c, Cut.Paint.solid(0), Theme.alpha(t.accent(), a), hair);
        } else if (state.startsWith("locked")) {
            Cut.box(g, x, y, w, h, Cut.BR, c, Cut.Paint.solid(Theme.alpha(t.panel2(), a * 0.7f)), Theme.alpha(t.line(), a), hair);
        } else {
            Cut.box(g, x, y, w, h, Cut.BR, c, Cut.Paint.solid(Theme.alpha(t.field(), a)), 0, 0);
            if (hv > 0.001f) {
                Cut.draw(g, x, y, w, h, Cut.BR, c, Cut.Paint.solid(Theme.alpha(t.panelHi(), a)), 0, 0, hv);
            }
            Cut.box(g, x, y, w, h, Cut.BR, c, Cut.Paint.solid(0), Theme.alpha(Ui.mix(t.line2(), t.accent2(), hv), a), hair);
        }
    }

    /** Công tắc (.switch): khung vát, núm vuông trượt sang phải khi bật, đổi màu theo màu nhấn. */
    private static void toggle(G g, Theme.Tokens t, String state, int x, int y, int w, int h, float op, boolean hover) {
        boolean on = state.startsWith("on") || state.equals("disabled_on") || state.equals("focus_on");
        float s = Anim.to(key(Skin.Part.TOGGLE, x, y, w, h) + ":on", on, 0.45f, true);
        float hair = Cut.hair();
        float c = Math.min(4f, Cut.cutFor(h));
        int fill = Ui.mix(t.field(), Ui.mix(t.field(), t.accent() | 0xFF000000, 0.16f), s);
        int border = hover ? t.accent2() : Ui.mix(t.line2(), t.accent(), s);
        Cut.box(g, x, y, w, h, Cut.BR, c, Cut.Paint.solid(Theme.alpha(fill, op)), Theme.alpha(border, op), hair);
        float pad = Math.max(2f, h * 4f / 24f);
        float knob = h - pad * 2;
        float kx = x + pad + (w - pad * 2 - knob) * s;
        Cut.fill(g, kx, y + pad, knob, knob, 0, 0, Theme.alpha(Ui.mix(t.text3(), t.accent(), s), op));
    }
}
