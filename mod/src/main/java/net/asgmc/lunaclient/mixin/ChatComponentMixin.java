package net.asgmc.lunaclient.mixin;

import java.util.List;
import net.asgmc.lunaclient.features.Extras;
import net.asgmc.lunaclient.features.Feature;
import net.asgmc.lunaclient.features.ModSettings;
import net.asgmc.lunaclient.features.Modules;
import net.minecraft.ChatFormatting;
//? if >=26.1 {
/*import net.minecraft.client.multiplayer.chat.GuiMessage;
*///?} else {
import net.minecraft.client.GuiMessage;
//?}
import net.minecraft.client.gui.components.ChatComponent;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.Unique;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.ModifyVariable;

/** Chat: gộp tin lặp lại (x2, x3…), thêm giờ gửi và mặt người chơi. */
@Mixin(ChatComponent.class)
public abstract class ChatComponentMixin {
    @Shadow @Final private List<GuiMessage> allMessages;

    @Shadow
    protected abstract void refreshTrimmedMessages();

    @Unique private String lunaclient$lastRaw;
    @Unique private Component lunaclient$lastShown;
    @Unique private int lunaclient$count;

    @ModifyVariable(
            //? if >=26.1 {
            /*method = "addMessage(Lnet/minecraft/network/chat/Component;Lnet/minecraft/network/chat/MessageSignature;Lnet/minecraft/client/multiplayer/chat/GuiMessageSource;Lnet/minecraft/client/multiplayer/chat/GuiMessageTag;)V",
            *///?} else {
            method = "addMessage(Lnet/minecraft/network/chat/Component;Lnet/minecraft/network/chat/MessageSignature;Lnet/minecraft/client/GuiMessageTag;)V",
            //?}
            at = @At("HEAD"),
            argsOnly = true,
            ordinal = 0)
    private Component lunaclient$decorate(Component message) {
        String raw = message.getString();
        boolean stacked = false;
        if (ModSettings.on(Feature.CHAT_STACK) && !raw.isBlank() && raw.equals(lunaclient$lastRaw) && !allMessages.isEmpty()
                && allMessages.getFirst().content() == lunaclient$lastShown) {
            // Bỏ dòng cũ, thêm lại kèm số lần.
            allMessages.removeFirst();
            refreshTrimmedMessages();
            lunaclient$count++;
            stacked = true;
        } else {
            lunaclient$count = 1;
        }
        lunaclient$lastRaw = raw;
        Component out = Extras.decorateChat(Modules.hideNick(message));
        if (stacked) {
            out = out.copy().append(Component.literal(" (x" + lunaclient$count + ")").withStyle(ChatFormatting.GRAY));
        }
        lunaclient$lastShown = out;
        return out;
    }
}
