package net.asgmc.lunaclient.features;

import com.mojang.blaze3d.platform.NativeImage;
import net.asgmc.lunaclient.LunaClientMod;
import net.asgmc.lunaclient.compat.G;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.client.renderer.texture.DynamicTexture;
import net.minecraft.core.BlockPos;
import net.minecraft.resources.Identifier;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.levelgen.Heightmap;
import net.minecraft.world.level.material.MapColor;

/**
 * Bản đồ nhỏ: ảnh 64×64 khối quanh người chơi (hướng Bắc ở trên), tô theo màu bản đồ của game và đổ bóng theo độ cao
 * như bản đồ giấy. Vẽ lại mỗi 5 tick trên luồng chính (4096 ô, chỉ đọc chunk đã tải).
 */
public final class Minimap {
    private Minimap() {}

    public static final int SIZE = 64;
    private static final Identifier TEX = Identifier.fromNamespaceAndPath(LunaClientMod.ID, "minimap");
    private static DynamicTexture texture;
    private static long lastUpdate;
    private static int centerX, centerZ;

    private static DynamicTexture texture() {
        if (texture == null) {
            //? if >=1.21.5 {
            texture = new DynamicTexture(() -> "LunaClient minimap", SIZE, SIZE, true);
            //?} else {
            /*texture = new DynamicTexture(SIZE, SIZE, true);
            *///?}
            Minecraft.getInstance().getTextureManager().register(TEX, texture);
        }
        return texture;
    }

    /** Màu ARGB (1.21.1: ABGR — kiểu điểm ảnh NativeImage của bản đó) của ô bản đồ. */
    private static int color(MapColor c, MapColor.Brightness b) {
        //? if >=1.21.2 {
        return c.calculateARGBColor(b);
        //?} else {
        /*return c.calculateRGBColor(b);
        *///?}
    }

    private static void setPixel(NativeImage img, int x, int y, int color) {
        //? if >=1.21.2 {
        img.setPixel(x, y, color);
        //?} else {
        /*img.setPixelRGBA(x, y, color);
        *///?}
    }

    /** Độ cao mặt đất tại (x, z); thế giới có trần (Nether) thì dò xuống từ ngang đầu người chơi. */
    private static int surface(ClientLevel level, BlockPos.MutableBlockPos pos, int x, int z, int playerY) {
        if (!level.dimensionType().hasCeiling()) {
            return level.getHeight(Heightmap.Types.WORLD_SURFACE, x, z) - 1;
        }
        for (int y = playerY + 2; y > playerY - 40; y--) {
            if (!level.getBlockState(pos.set(x, y, z)).isAir() && level.getBlockState(pos.set(x, y + 1, z)).isAir()) {
                return y;
            }
        }
        return Integer.MIN_VALUE;
    }

    private static void update(Minecraft mc, LocalPlayer p) {
        ClientLevel level = mc.level;
        NativeImage img = texture().getPixels();
        if (img == null) {
            return;
        }
        centerX = p.getBlockX();
        centerZ = p.getBlockZ();
        int py = p.getBlockY();
        BlockPos.MutableBlockPos pos = new BlockPos.MutableBlockPos();
        int x0 = centerX - SIZE / 2, z0 = centerZ - SIZE / 2;
        for (int dx = 0; dx < SIZE; dx++) {
            int x = x0 + dx;
            // Độ cao ô phía Bắc của cột này, để đổ bóng như bản đồ của game.
            int prev = Integer.MIN_VALUE;
            for (int dz = -1; dz < SIZE; dz++) {
                int z = z0 + dz;
                if (!level.hasChunk(x >> 4, z >> 4)) {
                    if (dz >= 0) {
                        setPixel(img, dx, dz, 0);
                    }
                    prev = Integer.MIN_VALUE;
                    continue;
                }
                int y = surface(level, pos, x, z, py);
                if (dz < 0) {
                    prev = y;
                    continue;
                }
                if (y == Integer.MIN_VALUE) {
                    setPixel(img, dx, dz, 0xFF000000);
                    prev = y;
                    continue;
                }
                BlockState state = level.getBlockState(pos.set(x, y, z));
                MapColor mc2 = state.getMapColor(level, pos);
                MapColor.Brightness b = prev == Integer.MIN_VALUE || y == prev ? MapColor.Brightness.NORMAL
                        : y > prev ? MapColor.Brightness.HIGH : MapColor.Brightness.LOW;
                if (mc2 == MapColor.WATER) {
                    // Nước sâu thì tối hơn.
                    int depth = 0;
                    while (depth < 10 && level.getBlockState(pos.set(x, y - depth - 1, z)).getMapColor(level, pos) == MapColor.WATER) {
                        depth++;
                    }
                    b = depth > 6 ? MapColor.Brightness.LOW : depth > 2 ? MapColor.Brightness.NORMAL : MapColor.Brightness.HIGH;
                }
                setPixel(img, dx, dz, mc2 == MapColor.NONE ? 0 : color(mc2, b) | 0xFF000000);
                prev = y;
            }
        }
        texture().upload();
    }

    /** Vẽ bản đồ vào khung vuông {@code size}: chấm trắng = bạn (vạch chỉ hướng nhìn), chấm màu = waypoint. */
    public static void render(G g, int x, int y, int size, boolean preview) {
        Minecraft mc = Minecraft.getInstance();
        LocalPlayer p = mc.player;
        g.fill(x - 1, y - 1, x + size + 1, y + size + 1, 0xA0000000);
        if (p == null || mc.level == null) {
            g.fill(x, y, x + size, y + size, 0xFF3A5A40);
            return;
        }
        long now = mc.level.getGameTime();
        if (texture == null || now - lastUpdate >= 5 || now < lastUpdate) {
            lastUpdate = now;
            update(mc, p);
        }
        g.blit(TEX, x, y, 0f, 0f, size, size, SIZE, SIZE, SIZE, SIZE);
        float k = size / (float) SIZE;
        // Waypoint trong khung.
        String dim = Waypoints.dim(mc);
        for (Waypoints.Point w : Waypoints.current()) {
            if (!dim.equals(w.dim)) {
                continue;
            }
            int wx = Math.round((w.x - centerX + SIZE / 2f) * k), wz = Math.round((w.z - centerZ + SIZE / 2f) * k);
            if (wx >= 1 && wz >= 1 && wx < size - 1 && wz < size - 1) {
                g.fill(x + wx - 1, y + wz - 1, x + wx + 2, y + wz + 2, Extras.color(w.color));
            }
        }
        // Người chơi ở giữa + vạch hướng nhìn (yaw 0 = Nam).
        int cx = x + size / 2, cy = y + size / 2;
        double yaw = Math.toRadians(p.getYRot());
        for (int i = 2; i <= 6; i++) {
            int lx = cx + (int) Math.round(-Math.sin(yaw) * i), ly = cy + (int) Math.round(Math.cos(yaw) * i);
            g.fill(lx, ly, lx + 1, ly + 1, 0xFFFFFFFF);
        }
        g.fill(cx - 1, cy - 1, cx + 2, cy + 2, 0xFFFFFFFF);
        g.fill(cx, cy, cx + 1, cy + 1, 0xFFFF4D4D);
    }
}
