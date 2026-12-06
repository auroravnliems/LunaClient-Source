package net.asgmc.lunaclient.screen;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.asgmc.lunaclient.compat.G;
import net.minecraft.client.gui.components.AbstractButton;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.gui.GuiGraphics;
//? if >=1.21.9
import net.minecraft.client.input.InputWithModifiers;
import net.minecraft.network.chat.Component;

/**
 * Nút dùng chung của mod, vẽ bằng ảnh nine-slice của bộ asset theo theme ({@link Skin}).
 * DARK = secondary, ACCENT = primary, GHOST = ghost; BRAND = nền màu riêng; BANNER = thẻ lớn có ảnh nền + Aurora
 * (như thẻ "Join our Discord" của Lunar). Có thể gắn glyph bên trái nhãn bằng {@link #icon(int)}.
 */
public class LunaButton extends AbstractButton {
    public enum Style { DARK, ACCENT, GHOST, BRAND, BANNER }

    private final Runnable action;
    private final Style style;
    private final int accent;
    private Component sub;
    private int icon = -1;
    private String bannerArt, bannerFigure;
    private boolean large;

    public LunaButton(int x, int y, int w, int h, Component label, Style style, int accentRgb, Runnable action) {
        super(x, y, w, h, label);
        this.action = action;
        this.style = style;
        this.accent = accentRgb;
    }

    /** Dòng chữ phụ nhỏ bên dưới (dùng cho banner). */
    public LunaButton sub(Component sub) {
        this.sub = sub;
        return this;
    }

    /** Glyph (chỉ số {@code Ui.I_*}) bên trái nhãn. */
    public LunaButton icon(int icon) {
        this.icon = icon;
        return this;
    }

    /** Chữ cỡ lớn (nút cao, màn hình chính ở cửa sổ rộng). */
    public LunaButton large(boolean large) {
        this.large = large;
        return this;
    }

    /** Cắt chữ cỡ lớn cho vừa {@code maxW}. */
    private static String fitLarge(Font font, String s, int maxW, boolean bold) {
        if (font.width(Ui.large(s, bold)) <= maxW) {
            return s;
        }
        String cut = s;
        while (!cut.isEmpty() && font.width(Ui.large(cut + "…", bold)) > maxW) {
            cut = cut.substring(0, cut.length() - 1);
        }
        return cut + "…";
    }

    /** Ảnh nền (textures/art, 384×128) và nhân vật (128×128) cho kiểu BANNER. */
    public LunaButton banner(String art, String figure) {
        this.bannerArt = art;
        this.bannerFigure = figure;
        return this;
    }

    //? if >=1.21.9 {
    @Override
    public void onPress(InputWithModifiers input) {
        action.run();
    }
    //?} else {
    /*@Override
    public void onPress() {
        action.run();
    }
    *///?}

    /** Hình chữ nhật bo góc 1px (đủ mềm ở độ phân giải GUI của Minecraft). */
    static void roundRect(G g, int x, int y, int w, int h, int color) {
        g.fill(x + 1, y, x + w - 1, y + h, color);
        g.fill(x, y + 1, x + 1, y + h - 1, color);
        g.fill(x + w - 1, y + 1, x + w, y + h - 1, color);
    }

    private Skin.Part part() {
        return switch (style) {
            case ACCENT -> Skin.Part.PRIMARY;
            case GHOST -> Skin.Part.GHOST;
            default -> Skin.Part.SECONDARY;
        };
    }

    //? if >=26.1 {
    /*@Override
    protected void extractContents(GuiGraphics g, int mouseX, int mouseY, float delta) {
        draw(new G(g));
    }
    *///?} else if >=1.21.11 {
    @Override
    protected void renderContents(GuiGraphics g, int mouseX, int mouseY, float delta) {
        draw(new G(g));
    }
    //?} else {
    /*@Override
    protected void renderWidget(GuiGraphics g, int mouseX, int mouseY, float delta) {
        draw(new G(g));
    }
    *///?}

    private void draw(G g) {
        boolean hover = this.active && this.isHovered();
        // Viền focus chỉ khi đang dùng bàn phím (Tab/mũi tên), không phải sau khi bấm chuột.
        boolean keyFocus = this.active && this.isFocused() && Minecraft.getInstance().getLastInputType().isKeyboard();
        int x = getX(), y = getY(), w = getWidth(), h = getHeight();
        if (style == Style.BANNER) {
            renderBanner(g, x, y, w, h, hover || keyFocus);
            if (keyFocus) {
                Skin.draw(g, Skin.Part.FOCUS_RING, "default", x - 1, y - 1, w + 2, h + 2);
            }
            return;
        }
        int color;
        if (style == Style.BRAND) {
            roundRect(g, x, y, w, h, !this.active ? 0x90101012 : hover || keyFocus ? Ui.mix(0xFF000000 | accent, 0xFFFFFFFF, 0.15f) : 0xFF000000 | accent);
            g.fill(x + 2, y, x + w - 2, y + 1, hover ? 0x40FFFFFF : 0x1FFFFFFF);
            color = this.active ? 0xFFFFFFFF : 0xFF7A7D86;
        } else {
            Skin.draw(g, part(), !this.active ? "disabled" : hover ? "hover" : "default", x, y, w, h);
            color = this.active ? Ui.text() : Ui.pal().disabled();
        }
        if (keyFocus) {
            Skin.draw(g, Skin.Part.FOCUS_RING, "default", x - 1, y - 1, w + 2, h + 2);
        }

        Font font = Ui.font();
        // Nút nhỏ: cắt chữ cho vừa thay vì tràn ra ngoài.
        if (sub == null && large) {
            int is = icon >= 0 ? Math.min(12, h - 8) : 0;
            int gap = icon >= 0 ? 6 : 0;
            String label = fitLarge(font, getMessage().getString(), w - 12 - is - gap, false);
            Component text = Ui.large(label, false);
            int tx = x + (w - (font.width(text) + is + gap)) / 2;
            if (icon >= 0) {
                Ui.icon(g, icon, tx, y + (h - is) / 2, is, color);
            }
            g.text(font, text, tx + is + gap, y + (h - 11) / 2 + 1, color, false);
        } else if (sub == null) {
            int is = icon >= 0 ? Math.min(9, h - 6) : 0;
            int gap = icon >= 0 ? 4 : 0;
            String label = Ui.ellipsize(getMessage().getString(), w - 8 - is - gap);
            int tx = x + (w - (font.width(label) + is + gap)) / 2;
            if (icon >= 0) {
                Ui.icon(g, icon, tx, y + (h - is) / 2, is, color);
            }
            g.text(font, label, tx + is + gap, y + (h - 8) / 2, color, false);
        } else {
            g.text(font, Ui.ellipsize(getMessage().getString(), w - 26), x + 10, y + h / 2 - 9, color, false);
            g.text(font, Ui.ellipsize(sub.getString(), w - 26), x + 10, y + h / 2 + 2, (color & 0xFFFFFF) | 0xCC000000, false);
            g.text(font, "›", x + w - 14, y + (h - 8) / 2, color, false);
        }
    }

    /** Thẻ banner: ảnh nền phủ kín, phủ tối dần sang phải để chữ trắng đọc rõ, Aurora bên trái, mũi tên góc phải. */
    private void renderBanner(G g, int x, int y, int w, int h, boolean hot) {
        g.scissor(x, y, x + w, y + h);
        Skin.artCover(g, bannerArt, x, y, w, h, 384, 128);
        g.gradient(x, y, x + w, y + h, hot ? 0x30000000 : 0x50000000, hot ? 0x90000000 : 0xB0000000);
        g.fill(x, y, x + w, y + h, (accent & 0xFFFFFF) | (hot ? 0x50000000 : 0x38000000));
        int fig = h + 6;
        Skin.art(g, bannerFigure, x + 2, y + h - fig + 4, fig, fig, 128, 128);
        g.noScissor();
        g.outline(x, y, w, h, hot ? 0xC0FFFFFF : 0x60FFFFFF);

        Font font = Ui.font();
        int tx = x + fig + 2;
        int maxW = w - fig - 18;
        if (large) {
            String title = fitLarge(font, getMessage().getString(), maxW, true);
            g.text(font, Ui.large(title, true), tx, y + h / 2 - 12, 0xFFFFFFFF, false);
            if (sub != null) {
                g.text(font, Ui.large(fitLarge(font, sub.getString(), maxW, false), false), tx, y + h / 2 + 2, 0xDDFFFFFF, false);
            }
        } else {
            String title = Ui.ellipsize(getMessage().getString(), maxW);
            g.text(font, Component.literal(title).withStyle(net.minecraft.ChatFormatting.BOLD), tx, y + h / 2 - 9, 0xFFFFFFFF, false);
            if (sub != null) {
                g.text(font, Ui.ellipsize(sub.getString(), maxW), tx, y + h / 2 + 2, 0xDDFFFFFF, false);
            }
        }
        Skin.glyph(g, "chevron_right", x + w - 13, y + h - 13, 9, 0xFFFFFFFF);
    }

    @Override
    protected void updateWidgetNarration(NarrationElementOutput output) {
        this.defaultButtonNarrationText(output);
    }
}
