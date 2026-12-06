package net.asgmc.lunaclient.compat;

import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;
import net.minecraft.util.FormattedCharSequence;
import net.minecraft.world.item.ItemStack;
//? if >=1.21.6 {
import net.minecraft.client.renderer.RenderPipelines;
//?} else if >=1.21.2 {
/*import net.minecraft.client.renderer.RenderType;
*///?} else {
/*import com.mojang.blaze3d.systems.RenderSystem;
*///?}

/**
 * Lớp bọc thao tác vẽ GUI cho mọi bản Minecraft mod hỗ trợ (1.21 → 26.x): tên hàm vẽ, kiểu ma trận (PoseStack /
 * Matrix3x2fStack) và cách blit có màu khác nhau giữa các bản; mã giao diện của mod chỉ gọi lớp này.
 * 26.1 đổi GuiGraphics thành GuiGraphicsExtractor (Stonecutter tự đổi tên lớp, xem stonecutter.gradle.kts).
 */
public final class G {
    public final GuiGraphics raw;

    public G(GuiGraphics raw) {
        this.raw = raw;
    }

    public int width() {
        return raw.guiWidth();
    }

    public int height() {
        return raw.guiHeight();
    }

    public void fill(int x0, int y0, int x1, int y1, int color) {
        raw.fill(x0, y0, x1, y1, color);
    }

    public void gradient(int x0, int y0, int x1, int y1, int top, int bottom) {
        raw.fillGradient(x0, y0, x1, y1, top, bottom);
    }

    public void outline(int x, int y, int w, int h, int color) {
        //? if >=26.1 {
        /*raw.outline(x, y, w, h, color);
        *///?} else if >=1.21.11 {
        raw.renderOutline(x, y, w, h, color);
        //?} else if >=1.21.9 {
        /*raw.submitOutline(x, y, w, h, color);
        *///?} else {
        /*raw.renderOutline(x, y, w, h, color);
        *///?}
    }

    public void text(Font font, String s, int x, int y, int color, boolean shadow) {
        //? if >=26.1 {
        /*raw.text(font, s, x, y, color, shadow);
        *///?} else {
        raw.drawString(font, s, x, y, color, shadow);
        //?}
    }

    /** Chữ có đổ bóng (như drawString 5 tham số của game). */
    public void text(Font font, String s, int x, int y, int color) {
        text(font, s, x, y, color, true);
    }

    public void text(Font font, Component s, int x, int y, int color) {
        text(font, s, x, y, color, true);
    }

    public void text(Font font, Component s, int x, int y, int color, boolean shadow) {
        //? if >=26.1 {
        /*raw.text(font, s, x, y, color, shadow);
        *///?} else {
        raw.drawString(font, s, x, y, color, shadow);
        //?}
    }

    public void text(Font font, FormattedCharSequence s, int x, int y, int color, boolean shadow) {
        //? if >=26.1 {
        /*raw.text(font, s, x, y, color, shadow);
        *///?} else {
        raw.drawString(font, s, x, y, color, shadow);
        //?}
    }

    public void item(ItemStack stack, int x, int y) {
        //? if >=26.1 {
        /*raw.item(stack, x, y);
        *///?} else {
        raw.renderItem(stack, x, y);
        //?}
    }

    public void itemDecorations(Font font, ItemStack stack, int x, int y) {
        //? if >=26.1 {
        /*raw.itemDecorations(font, stack, x, y);
        *///?} else {
        raw.renderItemDecorations(font, stack, x, y);
        //?}
    }

    public void itemDecorations(Font font, ItemStack stack, int x, int y, String count) {
        //? if >=26.1 {
        /*raw.itemDecorations(font, stack, x, y, count);
        *///?} else {
        raw.renderItemDecorations(font, stack, x, y, count);
        //?}
    }

    public void push() {
        //? if >=1.21.6 {
        raw.pose().pushMatrix();
        //?} else {
        /*raw.pose().pushPose();
        *///?}
    }

    public void pop() {
        //? if >=1.21.6 {
        raw.pose().popMatrix();
        //?} else {
        /*raw.pose().popPose();
        *///?}
    }

    public void translate(float x, float y) {
        //? if >=1.21.6 {
        raw.pose().translate(x, y);
        //?} else {
        /*raw.pose().translate(x, y, 0f);
        *///?}
    }

    public void scale(float x, float y) {
        //? if >=1.21.6 {
        raw.pose().scale(x, y);
        //?} else {
        /*raw.pose().scale(x, y, 1f);
        *///?}
    }

    /** Xoay quanh gốc toạ độ hiện tại (độ, chiều kim đồng hồ trên màn hình). */
    public void rotate(float degrees) {
        //? if >=1.21.6 {
        raw.pose().rotate((float) Math.toRadians(degrees));
        //?} else {
        /*raw.pose().mulPose(com.mojang.math.Axis.ZP.rotationDegrees(degrees));
        *///?}
    }

    public void scissor(int x0, int y0, int x1, int y1) {
        raw.enableScissor(x0, y0, x1, y1);
    }

    public void noScissor() {
        raw.disableScissor();
    }

    /** Vẽ vùng {@code (u, v, uw, vh)} của ảnh {@code tw×th} vào khung {@code (x, y, w, h)}, nhân màu ARGB. */
    public void blit(Identifier tex, int x, int y, float u, float v, int w, int h, int uw, int vh, int tw, int th, int color) {
        //? if >=1.21.6 {
        raw.blit(RenderPipelines.GUI_TEXTURED, tex, x, y, u, v, w, h, uw, vh, tw, th, color);
        //?} else if >=1.21.2 {
        /*raw.blit(RenderType::guiTextured, tex, x, y, u, v, w, h, uw, vh, tw, th, color);
        *///?} else {
        /*RenderSystem.enableBlend();
        raw.setColor(((color >> 16) & 0xFF) / 255f, ((color >> 8) & 0xFF) / 255f, (color & 0xFF) / 255f, ((color >>> 24) & 0xFF) / 255f);
        raw.blit(tex, x, y, w, h, u, v, uw, vh, tw, th);
        raw.setColor(1f, 1f, 1f, 1f);
        *///?}
    }

    public void blit(Identifier tex, int x, int y, float u, float v, int w, int h, int uw, int vh, int tw, int th) {
        blit(tex, x, y, u, v, w, h, uw, vh, tw, th, 0xFFFFFFFF);
    }

    /** Sprite của atlas GUI (vd. thanh hồi đòn, tâm ngắm vanilla). */
    public void sprite(Identifier sprite, int x, int y, int w, int h) {
        //? if >=1.21.6 {
        raw.blitSprite(RenderPipelines.GUI_TEXTURED, sprite, x, y, w, h);
        //?} else if >=1.21.2 {
        /*raw.blitSprite(RenderType::guiTextured, sprite, x, y, w, h);
        *///?} else {
        /*raw.blitSprite(sprite, x, y, w, h);
        *///?}
    }
}
