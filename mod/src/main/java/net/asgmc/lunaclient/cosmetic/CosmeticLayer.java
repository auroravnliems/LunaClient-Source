package net.asgmc.lunaclient.cosmetic;

import com.mojang.blaze3d.vertex.PoseStack;
import java.util.UUID;
import net.asgmc.lunaclient.RemoteCosmetics;
//? if >=1.21.11 {
import net.minecraft.client.model.player.PlayerModel;
//?} else {
/*import net.minecraft.client.model.PlayerModel;
*///?}
import net.minecraft.client.model.geom.ModelPart;
import net.minecraft.client.renderer.entity.layers.RenderLayer;
import net.minecraft.client.renderer.entity.RenderLayerParent;
import net.minecraft.client.renderer.texture.OverlayTexture;
import net.minecraft.resources.Identifier;
//? if >=1.21.9 {
import net.minecraft.client.renderer.SubmitNodeCollector;
import net.minecraft.client.renderer.entity.state.AvatarRenderState;
//?} else if >=1.21.2 {
/*import net.minecraft.client.renderer.MultiBufferSource;
import net.minecraft.client.renderer.entity.state.PlayerRenderState;
*///?} else {
/*import net.minecraft.client.player.AbstractClientPlayer;
import net.minecraft.client.renderer.MultiBufferSource;
import net.minecraft.world.entity.EquipmentSlot;
*///?}
//? if >=1.21.11 {
import net.minecraft.client.renderer.rendertype.RenderType;
import net.minecraft.client.renderer.rendertype.RenderTypes;
//?} else {
/*import net.minecraft.client.renderer.RenderType;
*///?}

/**
 * Vẽ cosmetics mô hình (đầu / lưng / vai / hông — {@link LunaModel} Box UV hoặc {@link ItemModel} vật phẩm Java) lên người chơi, sau khi mô hình người chơi đã tạo dáng: bám theo
 * đầu hoặc thân nên quay đầu / cúi người / ngồi đều theo. Đăng ký ở {@link #register()} qua callback lớp vẽ của Fabric.
 * Đồ đang mặc lấy từ {@link RemoteCosmetics} (máy chủ đã kiểm quyền sở hữu). Ẩn khi tàng hình; mũ (ô đầu) ẩn khi đang đội mũ
 * giáp hoặc đồ đội đầu (mọi bản; 1.21.2–1.21.8 qua {@code wearsHelmet}).
 */
//? if >=1.21.9 {
public final class CosmeticLayer extends RenderLayer<AvatarRenderState, PlayerModel> {
    public CosmeticLayer(RenderLayerParent<AvatarRenderState, PlayerModel> parent) {
        super(parent);
    }
//?} else if >=1.21.2 {
/*public final class CosmeticLayer extends RenderLayer<PlayerRenderState, PlayerModel> {
    public CosmeticLayer(RenderLayerParent<PlayerRenderState, PlayerModel> parent) {
        super(parent);
    }
*///?} else {
/*public final class CosmeticLayer extends RenderLayer<AbstractClientPlayer, PlayerModel<AbstractClientPlayer>> {
    public CosmeticLayer(RenderLayerParent<AbstractClientPlayer, PlayerModel<AbstractClientPlayer>> parent) {
        super(parent);
    }
*///?}

    private static final String[] SLOTS = {"head", "back", "shoulder", "hip"};

    private static RenderType type(Identifier tex) {
        //? if >=26.1 {
        /*return RenderTypes.entityCutout(tex);
        *///?} else if >=1.21.11 {
        return RenderTypes.entityCutoutNoCull(tex);
        //?} else {
        /*return RenderType.entityCutoutNoCull(tex);
        *///?}
    }

    /** Đưa ma trận về đầu / thân của mô hình người chơi (đã tạo dáng). */
    private void anchor(PoseStack pose, String attach) {
        PlayerModel model = this.getParentModel();
        //? if >=1.21.2 {
        model.root().translateAndRotate(pose);
        //?}
        ModelPart part = attach.equals("head") ? model.head : model.body;
        part.translateAndRotate(pose);
    }

    //? if >=1.21.9 {
    @Override
    public void submit(PoseStack pose, SubmitNodeCollector out, int light, AvatarRenderState state, float yRot, float xRot) {
        UUID id = ((CosmeticHolder) state).lunaclient$uuid();
        if (id == null || state.isInvisible) {
            return;
        }
        boolean helmet = state.headEquipment != null && !state.headEquipment.isEmpty();
        for (String slot : SLOTS) {
            RemoteCosmetics.Worn w = RemoteCosmetics.model(id, slot);
            if (w == null || slot.equals("head") && helmet) {
                continue;
            }
            pose.pushPose();
            if (w.model() != null) {
                anchor(pose, w.model().attach);
                ModelPart root = w.model().root;
                out.submitCustomGeometry(pose, type(w.texture()), (p, vc) -> {
                    PoseStack ps = new PoseStack();
                    ps.last().pose().set(p.pose());
                    ps.last().normal().set(p.normal());
                    root.render(ps, vc, light, OverlayTexture.NO_OVERLAY);
                });
            } else {
                ItemModel item = w.item();
                anchor(pose, item.attach);
                item.place(pose);
                out.submitCustomGeometry(pose, type(w.texture()), (p, vc) -> item.emit(p, vc, light, false));
                if (w.animTexture() != null) {
                    out.submitCustomGeometry(pose, type(w.animTexture()), (p, vc) -> item.emit(p, vc, light, true));
                }
            }
            pose.popPose();
        }
    }
    //?} else if >=1.21.2 {
    /*@Override
    public void render(PoseStack pose, MultiBufferSource buffers, int light, PlayerRenderState state, float yRot, float xRot) {
        UUID id = ((CosmeticHolder) state).lunaclient$uuid();
        if (id == null || state.isInvisible) {
            return;
        }
        boolean helmet = wearsHelmet(state);
        for (String slot : SLOTS) {
            RemoteCosmetics.Worn w = RemoteCosmetics.model(id, slot);
            if (w == null || slot.equals("head") && helmet) {
                continue;
            }
            pose.pushPose();
            if (w.model() != null) {
                anchor(pose, w.model().attach);
                w.model().root.render(pose, buffers.getBuffer(type(w.texture())), light, OverlayTexture.NO_OVERLAY);
            } else {
                anchor(pose, w.item().attach);
                w.item().place(pose);
                w.item().emit(pose.last(), buffers.getBuffer(type(w.texture())), light, false);
                if (w.animTexture() != null) {
                    w.item().emit(pose.last(), buffers.getBuffer(type(w.animTexture())), light, true);
                }
            }
            pose.popPose();
        }
    }
    *///?}

    // Đồ đội đầu trong render state: 1.21.2–1.21.3 là headItem (ItemStack), 1.21.4–1.21.8 đổi tên headEquipment (soi jar 28/11).
    //? if >=1.21.4 <1.21.9 {
    /*private static boolean wearsHelmet(PlayerRenderState state) {
        return state.headEquipment != null && !state.headEquipment.isEmpty();
    }
    *///?} else if >=1.21.2 <1.21.4 {
    /*private static boolean wearsHelmet(PlayerRenderState state) {
        return state.headItem != null && !state.headItem.isEmpty();
    }
    *///?}

    //? if <1.21.2 {
    /*@Override
    public void render(PoseStack pose, MultiBufferSource buffers, int light, AbstractClientPlayer player, float limbSwing,
            float limbSwingAmount, float partialTick, float ageInTicks, float netHeadYaw, float headPitch) {
        if (player.isInvisible()) {
            return;
        }
        boolean helmet = !player.getItemBySlot(EquipmentSlot.HEAD).isEmpty();
        for (String slot : SLOTS) {
            RemoteCosmetics.Worn w = RemoteCosmetics.model(player.getUUID(), slot);
            if (w == null || slot.equals("head") && helmet) {
                continue;
            }
            pose.pushPose();
            if (w.model() != null) {
                anchor(pose, w.model().attach);
                w.model().root.render(pose, buffers.getBuffer(type(w.texture())), light, OverlayTexture.NO_OVERLAY);
            } else {
                anchor(pose, w.item().attach);
                w.item().place(pose);
                w.item().emit(pose.last(), buffers.getBuffer(type(w.texture())), light, false);
                if (w.animTexture() != null) {
                    w.item().emit(pose.last(), buffers.getBuffer(type(w.animTexture())), light, true);
                }
            }
            pose.popPose();
        }
    }
    *///?}

    /** 26.2 chuyển hằng số loại thực thể sang {@code EntityTypes}. */
    private static boolean isPlayer(net.minecraft.world.entity.EntityType<?> type) {
        //? if >=26.2 {
        /*return type == net.minecraft.world.entity.EntityTypes.PLAYER;
        *///?} else {
        return type == net.minecraft.world.entity.EntityType.PLAYER;
        //?}
    }

    /** Thêm lớp vẽ vào bộ vẽ người chơi (gọi một lần lúc khởi động mod). */
    @SuppressWarnings({"unchecked", "rawtypes"})
    public static void register() {
        //? if >=26.1 {
        /*net.fabricmc.fabric.api.client.rendering.v1.LivingEntityRenderLayerRegistrationCallback.EVENT.register(
                (type, renderer, helper, ctx) -> {
                    if (isPlayer(type)) {
                        helper.register(new CosmeticLayer((RenderLayerParent) renderer));
                    }
                });
        *///?} else {
        net.fabricmc.fabric.api.client.rendering.v1.LivingEntityFeatureRendererRegistrationCallback.EVENT.register(
                (type, renderer, helper, ctx) -> {
                    if (isPlayer(type)) {
                        helper.register(new CosmeticLayer((RenderLayerParent) renderer));
                    }
                });
        //?}
    }
}
