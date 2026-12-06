package net.asgmc.lunaclient.compat;

import com.mojang.blaze3d.platform.InputConstants;
import net.asgmc.lunaclient.LunaClientMod;
import net.fabricmc.fabric.api.client.keybinding.v1.KeyBindingHelper;
import net.minecraft.client.KeyMapping;
import net.minecraft.resources.Identifier;
//? if >=1.21.9
import net.minecraft.client.input.KeyEvent;

/** Phím tắt của mod: đăng ký theo nhóm và so khớp phím (1.21.9 đổi nhóm sang KeyMapping.Category, phím sang KeyEvent). */
public final class Keys {
    private Keys() {}

    /** Nhóm phím trong Tuỳ chọn → Điều khiển (tên dịch: key.category.lunaclient.<nhóm> / key.categories.lunaclient.<nhóm>). */
    //? if >=1.21.9 {
    public record Group(KeyMapping.Category category) {}

    /** Mỗi nhóm chỉ đăng ký một lần (game báo lỗi nếu đăng ký trùng); gọi lại thì trả nhóm đã có. */
    private static final java.util.Map<String, Group> GROUPS = new java.util.HashMap<>();

    public static Group group(String name) {
        return GROUPS.computeIfAbsent(name,
                n -> new Group(KeyMapping.Category.register(Identifier.fromNamespaceAndPath(LunaClientMod.ID, n))));
    }
    //?} else {
    /*public record Group(String category) {}

    public static Group group(String name) {
        return new Group("key.categories." + LunaClientMod.ID + "." + name);
    }
    *///?}

    /** Đăng ký phím (mã phím {@code InputConstants.KEY_*}, chưa gán = {@code InputConstants.UNKNOWN.getValue()}). */
    public static KeyMapping register(String name, int key, Group group) {
        return KeyBindingHelper.registerKeyBinding(new KeyMapping(name, InputConstants.Type.KEYSYM, key, group.category()));
    }

    public static boolean matches(KeyMapping mapping, int key, int scancode) {
        //? if >=1.21.9 {
        return mapping.matches(new KeyEvent(key, scancode, 0));
        //?} else {
        /*return mapping.matches(key, scancode);
        *///?}
    }
}
