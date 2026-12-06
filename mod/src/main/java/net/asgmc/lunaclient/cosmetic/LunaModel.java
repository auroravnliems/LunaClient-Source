package net.asgmc.lunaclient.cosmetic;

import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import net.minecraft.client.model.geom.ModelPart;
import net.minecraft.client.model.geom.PartPose;
import net.minecraft.client.model.geom.builders.CubeDeformation;
import net.minecraft.client.model.geom.builders.CubeListBuilder;
import net.minecraft.client.model.geom.builders.LayerDefinition;
import net.minecraft.client.model.geom.builders.MeshDefinition;
import net.minecraft.client.model.geom.builders.PartDefinition;

/**
 * Mô hình cosmetic định dạng Luna ({@code model.json} do {@code scripts/make-cosmetic-pack.py} chuyển từ Blockbench Box UV):
 * cây phần {@code {pivot, rotation(rad), cubes[{origin, size, uv, inflate, mirror}], children[]}} — đúng cấu trúc
 * {@link PartDefinition} của game, nên dựng bằng hệ mô hình gốc (chạy giống nhau trên cả 10 bản).
 * Toạ độ là pixel, cục bộ so với gốc của phần cha; gốc cây = cổ (gốc của đầu / thân người chơi).
 */
public final class LunaModel {
    private static final int MAX_CUBES = 512, MAX_DEPTH = 16;

    /** "head" = bám theo đầu, "body" = bám theo thân. */
    public final String attach;
    public final ModelPart root;

    private LunaModel(String attach, ModelPart root) {
        this.attach = attach;
        this.root = root;
    }

    public static LunaModel parse(JsonObject json) {
        if (json.get("format").getAsInt() != 1) {
            throw new IllegalArgumentException("model.json format lạ");
        }
        String attach = json.get("attach").getAsString();
        if (!attach.equals("head") && !attach.equals("body")) {
            throw new IllegalArgumentException("attach lạ: " + attach);
        }
        JsonArray size = json.getAsJsonArray("textureSize");
        int tw = size.get(0).getAsInt(), th = size.get(1).getAsInt();
        if (tw < 1 || th < 1 || tw > 4096 || th > 4096) {
            throw new IllegalArgumentException("textureSize lạ");
        }
        MeshDefinition mesh = new MeshDefinition();
        int[] cubes = {0};
        JsonObject root = json.getAsJsonObject("root");
        // Gốc cây đặt thẳng vào gốc mesh (pivot/rotation của gốc luôn 0 — bộ chuyển ghi vậy).
        addContents(mesh.getRoot(), root, cubes, 0);
        return new LunaModel(attach, LayerDefinition.create(mesh, tw, th).bakeRoot());
    }

    private static void addContents(PartDefinition parent, JsonObject node, int[] cubes, int depth) {
        if (depth > MAX_DEPTH) {
            throw new IllegalArgumentException("mô hình lồng quá sâu");
        }
        // Khối của chính nút này: gom vào một phần con không xoay (tên "c").
        JsonArray list = node.getAsJsonArray("cubes");
        if (list != null && !list.isEmpty()) {
            CubeListBuilder b = CubeListBuilder.create();
            for (var el : list) {
                if (++cubes[0] > MAX_CUBES) {
                    throw new IllegalArgumentException("quá nhiều khối");
                }
                JsonObject c = el.getAsJsonObject();
                float[] o = vec(c.getAsJsonArray("origin")), s = vec(c.getAsJsonArray("size"));
                JsonArray uv = c.getAsJsonArray("uv");
                float inflate = c.has("inflate") ? c.get("inflate").getAsFloat() : 0f;
                boolean mirror = c.has("mirror") && c.get("mirror").getAsBoolean();
                b.texOffs(uv.get(0).getAsInt(), uv.get(1).getAsInt()).mirror(mirror)
                        .addBox(o[0], o[1], o[2], s[0], s[1], s[2], new CubeDeformation(inflate));
            }
            parent.addOrReplaceChild("c", b, PartPose.ZERO);
        }
        JsonArray kids = node.getAsJsonArray("children");
        if (kids == null) {
            return;
        }
        int i = 0;
        for (var el : kids) {
            JsonObject k = el.getAsJsonObject();
            float[] p = vec(k.getAsJsonArray("pivot")), r = vec(k.getAsJsonArray("rotation"));
            PartDefinition child = parent.addOrReplaceChild("p" + i++, CubeListBuilder.create(),
                    PartPose.offsetAndRotation(p[0], p[1], p[2], r[0], r[1], r[2]));
            addContents(child, k, cubes, depth + 1);
        }
    }

    private static float[] vec(JsonArray a) {
        float[] v = {a.get(0).getAsFloat(), a.get(1).getAsFloat(), a.get(2).getAsFloat()};
        for (float f : v) {
            if (!Float.isFinite(f) || Math.abs(f) > 512) {
                throw new IllegalArgumentException("toạ độ lạ");
            }
        }
        return v;
    }
}
