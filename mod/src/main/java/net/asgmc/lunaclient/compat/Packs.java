package net.asgmc.lunaclient.compat;

import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.Optional;
//? if >=26.1 {
/*import net.fabricmc.fabric.api.resource.v1.ResourceLoader;
import net.fabricmc.fabric.api.resource.v1.pack.PackActivationType;
*///?} else {
import net.fabricmc.fabric.api.resource.ResourceManagerHelper;
import net.fabricmc.fabric.api.resource.ResourcePackActivationType;
//?}
import net.fabricmc.loader.api.FabricLoader;
import net.fabricmc.loader.api.ModContainer;
import net.minecraft.client.Minecraft;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;
import net.minecraft.server.packs.repository.PackRepository;

/**
 * Resource pack dựng sẵn trong jar tài nguyên ({@code resourcepacks/<tên>}, tạo bằng scripts/make-packs.py): đăng ký với
 * Fabric (26.1 chuyển sang resource-loader-v1) và bật/tắt theo module — có đổi thì lưu tuỳ chọn + tải lại tài nguyên.
 */
public final class Packs {
    private Packs() {}

    private static final String MOD = "lunaclient_assets";

    public static void register(String name, String title) {
        Optional<ModContainer> mod = FabricLoader.getInstance().getModContainer(MOD);
        if (mod.isEmpty()) {
            return;
        }
        Identifier id = Identifier.fromNamespaceAndPath(MOD, name);
        //? if >=26.1 {
        /*ResourceLoader.registerBuiltinPack(id, mod.get(), Component.literal(title), PackActivationType.NORMAL);
        *///?} else {
        ResourceManagerHelper.registerBuiltinResourcePack(id, mod.get(), Component.literal(title), ResourcePackActivationType.NORMAL);
        //?}
    }

    /** Id trong danh sách pack của game ứng với pack {@code name} của mod (null = không có). */
    private static String find(PackRepository repo, String name) {
        for (String id : repo.getAvailableIds()) {
            if (id.contains(MOD) && id.endsWith(name)) {
                return id;
            }
        }
        return null;
    }

    /** Trong các pack {@code all} của mod, chỉ bật các pack trong {@code wanted}. */
    public static void apply(Collection<String> all, Collection<String> wanted) {
        Minecraft mc = Minecraft.getInstance();
        PackRepository repo = mc.getResourcePackRepository();
        List<String> selected = new ArrayList<>(repo.getSelectedIds());
        boolean changed = false;
        for (String name : all) {
            String id = find(repo, name);
            if (id == null) {
                continue;
            }
            if (wanted.contains(name) && !selected.contains(id)) {
                selected.add(id);
                changed = true;
            } else if (!wanted.contains(name) && selected.remove(id)) {
                changed = true;
            }
        }
        if (changed) {
            repo.setSelected(selected);
            mc.options.updateResourcePacks(repo);
        }
    }
}
