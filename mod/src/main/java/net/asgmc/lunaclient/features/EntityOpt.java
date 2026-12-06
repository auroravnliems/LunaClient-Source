package net.asgmc.lunaclient.features;

import net.minecraft.client.renderer.culling.Frustum;
import net.minecraft.world.entity.Display;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.decoration.ArmorStand;
import net.minecraft.world.entity.decoration.ItemFrame;
import net.minecraft.world.phys.AABB;

/**
 * Tối ưu thực thể (vườn CustomCrops, nội thất Nexo/ItemsAdder…).
 *
 * <p>Nội thất / cây trồng của các plugin này là {@link Display} (item_display, block_display) mà server không đặt kích thước
 * (width/height = 0). Khi đó game coi thực thể là "không cắt theo khung nhìn" và vẽ TẤT CẢ trong tầm nhìn — kể cả hàng trăm
 * cây ở sau lưng. Module này:
 * <ul>
 *   <li>cắt theo khung nhìn các display đó bằng một hộp quanh vị trí (rộng 5, cao 5 khối — đủ cho nội thất to);</li>
 *   <li>bỏ vẽ vật trang trí (display, khung vật phẩm, giá giáp) xa hơn {@link ModSettings#decorDistance} khối.</li>
 * </ul>
 * text_display (bảng chữ nổi) chỉ bị giới hạn khoảng cách: chữ dài có thể rộng hơn hộp nên không cắt theo khung nhìn.
 */
public final class EntityOpt {
    private EntityOpt() {}

    private static final double HALF_W = 2.5, BELOW = 1.5, ABOVE = 3.5;

    /** true = khỏi vẽ thực thể này ở khung hình này. Chạy trên luồng vẽ, mỗi thực thể mỗi khung — phải thật rẻ. */
    public static boolean skip(Entity e, Frustum frustum, double camX, double camY, double camZ) {
        boolean display = e instanceof Display;
        if (!display && !(e instanceof ItemFrame) && !(e instanceof ArmorStand)) {
            return false;
        }
        if (!ModSettings.on(Feature.ENTITY_OPT)) {
            return false;
        }
        double x = e.getX(), y = e.getY(), z = e.getZ();
        double dx = x - camX, dy = y - camY, dz = z - camZ;
        // Tự co theo FPS (Lod.scale): vào khu đông đồ trang trí mà tụt FPS thì vật xa biến mất sớm hơn.
        double max = Math.max(16, ModSettings.get().decorDistance * Lod.scale());
        boolean hide = dx * dx + dy * dy + dz * dz > max * max
                || display && !(e instanceof Display.TextDisplay) && !culledByGame((Display) e)
                        && !frustum.isVisible(new AABB(x - HALF_W, y - BELOW, z - HALF_W, x + HALF_W, y + ABOVE, z + HALF_W));
        Lod.countDecor(hide);
        return hide;
    }

    /** Game đã tự cắt theo khung nhìn (server có đặt width/height) thì để nguyên. */
    private static boolean culledByGame(Display d) {
        //? if >=1.21.2 {
        return d.affectedByCulling();
        //?} else {
        /*return !d.noCulling;
        *///?}
    }
}
