package net.asgmc.lunaclient.cosmetic;

import java.util.UUID;

/**
 * Gắn vào render state người chơi (1.21.2+, {@code mixin/CosmeticStateMixin}): lớp vẽ chỉ nhận render state chứ không nhận
 * thực thể, nên UUID được chép vào lúc {@code extractRenderState} (PlayerRendererMixin / AvatarRendererMixin).
 */
public interface CosmeticHolder {
    UUID lunaclient$uuid();

    void lunaclient$setUuid(UUID id);
}
