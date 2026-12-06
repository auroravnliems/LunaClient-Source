package net.asgmc.lunaclient.cosmetic;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.mojang.blaze3d.vertex.PoseStack;
import com.mojang.blaze3d.vertex.VertexConsumer;
import com.mojang.math.Axis;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import net.minecraft.client.renderer.texture.OverlayTexture;
import org.joml.Quaternionf;

/**
 * Cosmetic dạng <b>mô hình vật phẩm Java</b> ({@code item.json} — định dạng "Java Block/Item" của Blockbench, như các bộ đồ
 * ItemsAdder / Nexo): UV từng mặt (0–16), khối xoay một trục quanh {@code origin} (có {@code rescale}), nhiều texture
 * ({@code #0} thường, {@code #1} động nếu gói có {@code frames/}). Khác {@link LunaModel} (thực thể Box UV) nên tự dựng các mặt
 * rồi ghi đỉnh thẳng — API {@code addVertex(pose, x, y, z)…setNormal} giống nhau trên cả 10 bản.
 *
 * <p>Vị trí ({@code placement} trong cosmetic.json):
 * <ul>
 *   <li>{@code "head"}: y hệt game đặt vật phẩm ở ô đầu (CustomHeadLayer: lùi 0,25, xoay Y 180°, co 0,625 lật Y/Z) rồi
 *       {@code display.head} của chính mô hình — nên trông đúng như nhà thiết kế canh trong Blockbench. Áo choàng dùng chế độ
 *       này nhưng bám theo THÂN (quay đầu không kéo áo theo).</li>
 *   <li>{@code "custom"}: lật như trên (đứng thẳng, cùng hướng mặt) rồi {@code translation} (pixel) / {@code rotation} (độ,
 *       XYZ) / {@code scale} do Luna đặt — cho món vốn để cầm tay (trượng đeo sau vai, sách ở hông).</li>
 * </ul>
 */
public final class ItemModel {
    private static final int MAX_ELEMENTS = 1024;
    private static final int FULL_BRIGHT = 0xF000F0;

    /** "head" = bám theo đầu, "body" = bám theo thân. */
    public final String attach;
    private final boolean headMode;
    private final float[] t, r, s;
    /** Mặt theo texture: [0] = #0 (texture.png), [1] = #1 (texture động frames/). */
    private final List<float[]> base = new ArrayList<>(), anim = new ArrayList<>();
    /** Mặt dùng texture động phát sáng (tia lấp lánh của trượng). */
    public final boolean glowAnim;

    private ItemModel(String attach, boolean headMode, float[] t, float[] r, float[] s, boolean glowAnim) {
        this.attach = attach;
        this.headMode = headMode;
        this.t = t;
        this.r = r;
        this.s = s;
        this.glowAnim = glowAnim;
    }

    public boolean hasAnim() {
        return !anim.isEmpty();
    }

    /** @param placement khối {@code placement} của cosmetic.json */
    public static ItemModel parse(JsonObject item, JsonObject placement) {
        String mode = str(placement, "mode", "head");
        String attach = str(placement, "attach", "head");
        if (!attach.equals("head") && !attach.equals("body")) {
            throw new IllegalArgumentException("attach lạ: " + attach);
        }
        float[] t, r, s;
        if (mode.equals("head")) {
            JsonObject head = item.has("display") && item.getAsJsonObject("display").has("head")
                    ? item.getAsJsonObject("display").getAsJsonObject("head") : new JsonObject();
            t = vec(head, "translation", 0);
            r = vec(head, "rotation", 0);
            s = vec(head, "scale", 1);
            // Game giới hạn translation ±80 (pixel) và scale ≤ 4 cho display.
            for (int i = 0; i < 3; i++) {
                t[i] = Math.max(-80, Math.min(80, t[i]));
                s[i] = Math.max(-4, Math.min(4, s[i]));
            }
        } else if (mode.equals("custom")) {
            t = vec(placement, "translation", 0);
            r = vec(placement, "rotation", 0);
            s = vec(placement, "scale", 1);
        } else {
            throw new IllegalArgumentException("placement lạ: " + mode);
        }
        ItemModel m = new ItemModel(attach, mode.equals("head"), t, r, s,
                !placement.has("glow") || placement.get("glow").getAsBoolean());
        JsonArray els = item.getAsJsonArray("elements");
        if (els == null || els.size() > MAX_ELEMENTS) {
            throw new IllegalArgumentException("elements trống hoặc quá nhiều");
        }
        for (JsonElement el : els) {
            m.addElement(el.getAsJsonObject());
        }
        return m;
    }

    private static String str(JsonObject o, String k, String def) {
        return o.has(k) ? o.get(k).getAsString() : def;
    }

    private static float[] vec(JsonObject o, String k, float def) {
        float[] v = {def, def, def};
        if (o.has(k)) {
            JsonArray a = o.getAsJsonArray(k);
            for (int i = 0; i < 3; i++) {
                v[i] = a.get(i).getAsFloat();
                if (!Float.isFinite(v[i]) || Math.abs(v[i]) > 512) {
                    throw new IllegalArgumentException("số lạ trong " + k);
                }
            }
        }
        return v;
    }

    // ---------------------------------------------------------------------------------------- Dựng mặt

    /** 4 góc (x,y,z) theo thứ tự trái-trên, trái-dưới, phải-dưới, phải-trên khi nhìn mặt từ bên ngoài. */
    private static float[][] corners(String dir, float[] a, float[] b) {
        float x1 = a[0], y1 = a[1], z1 = a[2], x2 = b[0], y2 = b[1], z2 = b[2];
        return switch (dir) {
            case "north" -> new float[][] {{x2, y2, z1}, {x2, y1, z1}, {x1, y1, z1}, {x1, y2, z1}};
            case "south" -> new float[][] {{x1, y2, z2}, {x1, y1, z2}, {x2, y1, z2}, {x2, y2, z2}};
            case "east" -> new float[][] {{x2, y2, z2}, {x2, y1, z2}, {x2, y1, z1}, {x2, y2, z1}};
            case "west" -> new float[][] {{x1, y2, z1}, {x1, y1, z1}, {x1, y1, z2}, {x1, y2, z2}};
            case "up" -> new float[][] {{x1, y2, z1}, {x1, y2, z2}, {x2, y2, z2}, {x2, y2, z1}};
            case "down" -> new float[][] {{x1, y1, z2}, {x1, y1, z1}, {x2, y1, z1}, {x2, y1, z2}};
            default -> null;
        };
    }

    private void addElement(JsonObject e) {
        float[] from = vec(e, "from", 0), to = vec(e, "to", 0);
        // Xoay một trục quanh origin (góc bội 22,5 theo chuẩn game, nhưng chấp nhận mọi góc).
        float angle = 0, ox = 8, oy = 8, oz = 8;
        String axis = "y";
        boolean rescale = false;
        if (e.has("rotation") && e.get("rotation").isJsonObject()) {
            JsonObject ro = e.getAsJsonObject("rotation");
            angle = ro.has("angle") ? ro.get("angle").getAsFloat() : 0;
            axis = str(ro, "axis", "y");
            float[] o = vec(ro, "origin", 8);
            ox = o[0];
            oy = o[1];
            oz = o[2];
            rescale = ro.has("rescale") && ro.get("rescale").getAsBoolean();
        }
        double rad = Math.toRadians(angle), cos = Math.cos(rad), sin = Math.sin(rad);
        double grow = rescale && Math.abs(cos) > 1e-4 ? 1 / cos : 1;
        JsonObject faces = e.getAsJsonObject("faces");
        if (faces == null) {
            return;
        }
        for (Map.Entry<String, JsonElement> f : faces.entrySet()) {
            float[][] c = corners(f.getKey(), from, to);
            if (c == null) {
                continue;
            }
            JsonObject face = f.getValue().getAsJsonObject();
            String tex = str(face, "texture", "#0");
            List<float[]> target = tex.equals("#1") ? anim : base;
            float u1 = 0, v1 = 0, u2 = 16, v2 = 16;
            if (face.has("uv")) {
                JsonArray uv = face.getAsJsonArray("uv");
                u1 = uv.get(0).getAsFloat();
                v1 = uv.get(1).getAsFloat();
                u2 = uv.get(2).getAsFloat();
                v2 = uv.get(3).getAsFloat();
            }
            // UV của 4 góc (cùng thứ tự với corners), rồi xoay theo face.rotation (0/90/180/270).
            float[][] uvs = {{u1, v1}, {u1, v2}, {u2, v2}, {u2, v1}};
            int steps = (face.has("rotation") ? face.get("rotation").getAsInt() / 90 : 0) & 3;
            float[] q = new float[4 * 8];
            for (int i = 0; i < 4; i++) {
                double x = c[i][0] - ox, y = c[i][1] - oy, z = c[i][2] - oz, nx = x, ny = y, nz = z;
                switch (axis) {
                    case "x" -> { ny = y * cos - z * sin; nz = y * sin + z * cos; ny *= grow; nz *= grow; }
                    case "y" -> { nx = x * cos + z * sin; nz = -x * sin + z * cos; nx *= grow; nz *= grow; }
                    case "z" -> { nx = x * cos - y * sin; ny = x * sin + y * cos; nx *= grow; ny *= grow; }
                    default -> { }
                }
                float[] uv = uvs[(i + steps) & 3];
                q[i * 8] = (float) ((nx + ox) / 16.0);
                q[i * 8 + 1] = (float) ((ny + oy) / 16.0);
                q[i * 8 + 2] = (float) ((nz + oz) / 16.0);
                q[i * 8 + 3] = uv[0] / 16f;
                q[i * 8 + 4] = uv[1] / 16f;
            }
            // Pháp tuyến từ hai cạnh của mặt đã xoay.
            float ax = q[8] - q[0], ay = q[9] - q[1], az = q[10] - q[2];
            float bx = q[24] - q[0], by = q[25] - q[1], bz = q[26] - q[2];
            float nx = ay * bz - az * by, ny = az * bx - ax * bz, nz = ax * by - ay * bx;
            float len = (float) Math.sqrt(nx * nx + ny * ny + nz * nz);
            if (len < 1e-6f) {
                continue; // mặt dẹt bằng 0 (khối mỏng 0 px vẫn có 2 mặt lớn — mặt suy biến thì bỏ)
            }
            for (int i = 0; i < 4; i++) {
                // (c1 − c0) × (c3 − c0) đã hướng ra ngoài mặt (vd. mặt bắc → −Z).
                q[i * 8 + 5] = nx / len;
                q[i * 8 + 6] = ny / len;
                q[i * 8 + 7] = nz / len;
            }
            target.add(q);
        }
    }

    // ---------------------------------------------------------------------------------------- Vẽ

    /** 26.3 đổi {@code mulPose(Quaternion)} thành {@code rotate}. */
    private static void rotate(PoseStack pose, Quaternionf q) {
        //? if >=26.3 {
        /*pose.rotate(q);
        *///?} else {
        pose.mulPose(q);
        //?}
    }

    /** Sau khi đã đưa ma trận về đầu / thân: áp vị trí của món (xem đầu lớp). */
    public void place(PoseStack pose) {
        if (headMode) {
            pose.translate(0f, -0.25f, 0f);
        }
        rotate(pose, Axis.YP.rotationDegrees(180f));
        if (headMode) {
            pose.scale(0.625f, -0.625f, -0.625f);
        } else {
            pose.scale(1f, -1f, -1f);
        }
        pose.translate(t[0] / 16f, t[1] / 16f, t[2] / 16f);
        rotate(pose, new Quaternionf().rotationXYZ((float) Math.toRadians(r[0]), (float) Math.toRadians(r[1]),
                (float) Math.toRadians(r[2])));
        pose.scale(s[0], s[1], s[2]);
        pose.translate(-0.5f, -0.5f, -0.5f);
    }

    /** Ghi các mặt dùng texture {@code anim ? #1 : #0}. Mặt động phát sáng khi {@link #glowAnim}. */
    public void emit(PoseStack.Pose pose, VertexConsumer vc, int light, boolean animFaces) {
        List<float[]> list = animFaces ? anim : base;
        int l = animFaces && glowAnim ? FULL_BRIGHT : light;
        for (float[] q : list) {
            for (int i = 0; i < 4; i++) {
                int o = i * 8;
                vc.addVertex(pose, q[o], q[o + 1], q[o + 2])
                        .setColor(0xFFFFFFFF)
                        .setUv(q[o + 3], q[o + 4])
                        .setOverlay(OverlayTexture.NO_OVERLAY)
                        .setLight(l)
                        .setNormal(pose, q[o + 5], q[o + 6], q[o + 7]);
            }
        }
    }
}
