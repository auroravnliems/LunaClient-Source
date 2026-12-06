package net.asgmc.lunaclient.compat;

import com.mojang.authlib.GameProfile;
import java.util.UUID;

/** GameProfile thành record từ 1.21.9 (id()/name() thay getId()/getName()). */
public final class Profiles {
    private Profiles() {}

    public static UUID id(GameProfile p) {
        //? if >=1.21.9 {
        return p.id();
        //?} else {
        /*return p.getId();
        *///?}
    }

    public static String name(GameProfile p) {
        //? if >=1.21.9 {
        return p.name();
        //?} else {
        /*return p.getName();
        *///?}
    }
}
