package net.asgmc.lunaclient;

import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import net.asgmc.lunaclient.features.ModSettings;
import net.minecraft.client.Minecraft;
//? if >=1.21.9
import net.minecraft.core.ClientAsset;
import net.minecraft.resources.Identifier;
import net.asgmc.lunaclient.compat.Nullable;

/**
 * Cape của LunaClient (ảnh từ bộ asset: atlas 1024×512, đúng UV cape 64×32 của game nhân 16).
 *
 * <p>Người chơi chọn cape trong menu mod (tab CAPE). Cape của chính mình luôn hiện trên máy mình;
 * người dùng LunaClient khác trong cùng server thấy được nhờ dịch vụ huy hiệu ({@link Badges}) gửi kèm id cape.
 * Người không dùng LunaClient không thấy gì — đây không phải cape tài khoản Minecraft.
 */
public final class Capes {
    private Capes() {}

    public enum Cape {
        MOON("moon", "Crystal Moon", "Trăng pha lê xanh, khối lập phương và quỹ đạo"),
        AURORA("aurora", "Aurora", "Aurora tai thỏ trên nền kem hồng");

        public final String id;
        public final String title;
        public final String description;
        /** Ảnh atlas, dùng cả cho màn hình chọn (cắt mặt ngoài). */
        public final Identifier texturePath;
        /** Cape gắn vào skin: 1.21.9+ là ClientAsset, bản cũ là thẳng id ảnh. */
        //? if >=1.21.9 {
        final ClientAsset.Texture asset;
        //?} else {
        /*final Identifier asset;
        *///?}

        Cape(String id, String title, String description) {
            this.id = id;
            this.title = title;
            this.description = description;
            this.texturePath = Identifier.fromNamespaceAndPath("clientui", "textures/capes/" + id + ".png");
            //? if >=1.21.9 {
            this.asset = new ClientAsset.ResourceTexture(Identifier.fromNamespaceAndPath("clientui", "capes/" + id), texturePath);
            //?} else {
            /*this.asset = texturePath;
            *///?}
        }

        /** values() sao chép mảng mỗi lần gọi mà byId / isOurs chạy mỗi người chơi mỗi khung hình → giữ một bản. */
        static final Cape[] ALL = values();

        public static @Nullable Cape byId(@Nullable String id) {
            if (id != null) {
                for (Cape c : ALL) {
                    if (c.id.equals(id)) {
                        return c;
                    }
                }
            }
            return null;
        }
    }

    /** Kích thước atlas và vùng mặt ngoài (x, y, rộng, cao) theo cape_uv.json × 16. */
    public static final int ATLAS_W = 1024, ATLAS_H = 512;
    public static final int OUTER_X = 16, OUTER_Y = 16, OUTER_W = 160, OUTER_H = 256;

    /** Cape người dùng LunaClient khác đang dùng (theo dịch vụ huy hiệu). */
    private static final Map<UUID, Cape> OTHERS = new ConcurrentHashMap<>();

    /** Cape đang chọn: nhớ kết quả theo chuỗi id (chạy mỗi người chơi mỗi khung hình qua forPlayer). */
    private static String selectedId;
    private static Cape selectedCape;

    public static @Nullable Cape selected() {
        String id = ModSettings.get().cape;
        if (id != selectedId) {
            selectedCape = Cape.byId(id);
            selectedId = id;
        }
        return selectedCape;
    }

    public static void select(@Nullable Cape cape) {
        ModSettings s = ModSettings.get();
        s.cape = cape == null ? "" : cape.id;
        s.save();
        Badges.capeChanged();
    }

    /** Cập nhật danh sách cape người khác sau mỗi lần tra cứu (người không còn trong danh sách thì bỏ). */
    static void replaceOthers(Map<UUID, Cape> found) {
        OTHERS.keySet().retainAll(found.keySet());
        OTHERS.putAll(found);
    }

    static void clearOthers() {
        OTHERS.clear();
    }

    //? if >=1.21.9 {
    public static ClientAsset.@Nullable Texture forPlayer(UUID id) {
    //?} else {
    /*public static @Nullable Identifier forPlayer(UUID id) {
    *///?}
        if (id == null) {
            return null;
        }
        // Cape tài khoản LunaClient (tải từ máy chủ, đã kiểm quyền) thắng cape miễn phí chọn trong menu mod.
        var remote = RemoteCosmetics.cape(id);
        if (remote != null) {
            return remote;
        }
        Minecraft mc = Minecraft.getInstance();
        Cape c = id.equals(mc.getUser().getProfileId()) ? selected() : OTHERS.get(id);
        return c == null ? null : c.asset;
    }

    /** Texture này là cape của LunaClient (để cánh Elytra không lấy nhầm ảnh cape). */
    //? if >=1.21.9 {
    public static boolean isOurs(ClientAsset.@Nullable Texture t) {
    //?} else {
    /*public static boolean isOurs(@Nullable Identifier t) {
    *///?}
        for (Cape c : Cape.ALL) {
            if (c.asset == t) {
                return true;
            }
        }
        return RemoteCosmetics.isOurs(t);
    }
}
