package net.asgmc.lunaclient.compat;

import net.minecraft.network.chat.Component;

/** Hiện một dòng thông báo của client trong khung chat (không gửi lên server). */
public final class Chat {
    private Chat() {}

    public static void say(Component message) {
        //? if >=26.1 {
        /*Mc.chat().addClientSystemMessage(message);
        *///?} else {
        Mc.chat().addMessage(message);
        //?}
    }
}
