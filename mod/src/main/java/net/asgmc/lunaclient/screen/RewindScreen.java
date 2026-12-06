package net.asgmc.lunaclient.screen;

import com.mojang.blaze3d.platform.InputConstants;
import com.mojang.blaze3d.platform.NativeImage;
import java.io.File;
import java.nio.file.Path;
import java.util.List;
import net.asgmc.lunaclient.LunaClientMod;
import net.asgmc.lunaclient.compat.G;
import net.asgmc.lunaclient.compat.Mc;
import net.asgmc.lunaclient.compat.Nullable;
import net.asgmc.lunaclient.compat.Open;
import net.asgmc.lunaclient.features.Rewind;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.renderer.texture.DynamicTexture;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;
import net.minecraft.util.Util;

/** Xem lại một lần Rewind: tự phát, Space dừng / phát, ← → từng khung, bấm thanh thời gian để tua. */
public class RewindScreen extends LunaScreen {
    private static final Identifier TEX = Identifier.fromNamespaceAndPath(LunaClientMod.ID, "rewind_frame");

    private final @Nullable Screen parent;
    private final Path dir;
    private final List<File> frames;
    private final Ui.Hits hits = new Ui.Hits();
    private DynamicTexture texture;
    private int texW, texH;
    private int shown = -1;
    private int frame;
    private boolean playing = true;
    private long lastStep;

    public RewindScreen(@Nullable Screen parent, Path dir) {
        super(Component.literal("Rewind"));
        this.parent = parent;
        this.dir = dir;
        this.frames = Rewind.savedFrames(dir);
    }

    /** Đọc JPEG (NativeImage.read của game chỉ nhận PNG) rồi chép sang NativeImage. */
    private static NativeImage decode(File file) throws java.io.IOException {
        java.awt.image.BufferedImage bi = javax.imageio.ImageIO.read(file);
        if (bi == null) {
            throw new java.io.IOException("không phải ảnh");
        }
        NativeImage img = new NativeImage(bi.getWidth(), bi.getHeight(), false);
        for (int y = 0; y < bi.getHeight(); y++) {
            for (int x = 0; x < bi.getWidth(); x++) {
                int rgb = bi.getRGB(x, y);
                //? if >=1.21.2 {
                img.setPixel(x, y, 0xFF000000 | rgb);
                //?} else {
                /*img.setPixelRGBA(x, y, 0xFF000000 | (rgb & 0xFF) << 16 | (rgb & 0xFF00) | (rgb >> 16) & 0xFF);
                *///?}
            }
        }
        return img;
    }

    /** Nạp khung {@code i} vào texture (cùng cỡ thì thay điểm ảnh, khác cỡ thì tạo texture mới). */
    private void show(int i) {
        if (i == shown || i < 0 || i >= frames.size()) {
            return;
        }
        try {
            NativeImage img = decode(frames.get(i));
            var tm = Minecraft.getInstance().getTextureManager();
            if (texture == null || img.getWidth() != texW || img.getHeight() != texH) {
                if (texture != null) {
                    tm.release(TEX);
                }
                //? if >=1.21.5 {
                texture = new DynamicTexture(() -> "LunaClient rewind", img);
                //?} else {
                /*texture = new DynamicTexture(img);
                *///?}
                tm.register(TEX, texture);
                texW = img.getWidth();
                texH = img.getHeight();
            } else {
                texture.setPixels(img);
            }
            texture.upload();
            shown = i;
        } catch (Exception e) {
            LunaClientMod.LOGGER.warn("Rewind: không đọc được {}: {}", frames.get(i), e.toString());
            shown = i;
        }
    }

    @Override
    protected void draw(G g, int mx, int my, float delta) {
        hits.clear();
        g.fill(0, 0, this.width, this.height, 0xF0101014);
        if (frames.isEmpty()) {
            g.text(this.font, "Không có khung hình nào.", this.width / 2 - 60, this.height / 2, Ui.muted(), false);
            drawChildren(g, mx, my, delta);
            return;
        }
        long now = Util.getMillis();
        if (playing && now - lastStep >= 1000 / Rewind.FPS) {
            lastStep = now;
            frame = (frame + 1) % frames.size();
        }
        show(frame);

        // Ảnh vừa khung, giữ tỉ lệ; chừa 40 px dưới cho thanh điều khiển.
        int areaW = this.width - 20, areaH = this.height - 60;
        if (texture != null && texW > 0) {
            float k = Math.min(areaW / (float) texW, areaH / (float) texH);
            int w = Math.round(texW * k), h = Math.round(texH * k);
            int x = (this.width - w) / 2, y = 10 + (areaH - h) / 2;
            g.blit(TEX, x, y, 0f, 0f, w, h, texW, texH, texW, texH);
        }

        // Thanh thời gian (bấm để tua) + nút.
        int barX = 10, barY = this.height - 44, barW = this.width - 20;
        g.fill(barX, barY, barX + barW, barY + 4, 0x40FFFFFF);
        g.fill(barX, barY, barX + Math.round(barW * (frame + 1) / (float) frames.size()), barY + 4, Ui.accent());
        hits.add(barX, barY - 4, barW, 12, mx, my, () -> {
            frame = Math.max(0, Math.min(frames.size() - 1, (int) ((mx - barX) / (float) barW * frames.size())));
            playing = false;
        });
        int by = this.height - 32;
        String time = String.format("%.1f / %.1f giây", (frame + 1) / (float) Rewind.FPS, frames.size() / (float) Rewind.FPS);
        g.text(this.font, time, barX, by + 6, Ui.text(), false);
        int bx = this.width - 10;
        bx -= 64;
        Ui.button(g, hits, bx, by, 64, 20, "ĐÓNG", mx, my, this::onClose);
        bx -= 94;
        Ui.button(g, hits, bx, by, 90, 20, "MỞ THƯ MỤC", mx, my, () -> Open.path(dir));
        bx -= 74;
        Ui.button(g, hits, bx, by, 70, 20, playing ? "DỪNG" : "PHÁT", mx, my, () -> playing = !playing);
        drawChildren(g, mx, my, delta);
    }

    @Override
    protected void drawBackground(G g, int mx, int my, float delta) {}

    @Override
    protected boolean onKey(int key, int scancode, int modifiers) {
        if (key == InputConstants.KEY_SPACE) {
            playing = !playing;
            return true;
        }
        if (key == InputConstants.KEY_LEFT || key == InputConstants.KEY_RIGHT) {
            playing = false;
            frame = Math.floorMod(frame + (key == InputConstants.KEY_LEFT ? -1 : 1), Math.max(1, frames.size()));
            return true;
        }
        return keyChildren(key, scancode, modifiers);
    }

    @Override
    protected boolean onClick(double mx, double my, int button, boolean doubleClick) {
        if (button == InputConstants.MOUSE_BUTTON_LEFT && hits.click(mx, my)) {
            return true;
        }
        return clickChildren(mx, my, button, doubleClick);
    }

    @Override
    public void removed() {
        if (texture != null) {
            Minecraft.getInstance().getTextureManager().release(TEX);
            texture = null;
        }
        super.removed();
    }

    @Override
    public void onClose() {
        Mc.setScreen(parent);
    }

    @Override
    public boolean isPauseScreen() {
        return false;
    }
}
