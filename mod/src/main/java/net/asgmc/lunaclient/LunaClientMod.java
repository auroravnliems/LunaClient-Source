package net.asgmc.lunaclient;

import net.asgmc.lunaclient.features.Extras;
import net.asgmc.lunaclient.features.Modules;
import net.asgmc.lunaclient.features.Features;
import net.asgmc.lunaclient.features.HitColor;
import net.asgmc.lunaclient.features.Media;
import net.asgmc.lunaclient.features.Pvp;
import net.asgmc.lunaclient.features.Rewind;
import net.asgmc.lunaclient.features.ShulkerPreview;
import net.asgmc.lunaclient.hud.LunaHud;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.loader.api.FabricLoader;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

public final class LunaClientMod implements ClientModInitializer {
    public static final String ID = "lunaclient";
    public static final Logger LOGGER = LoggerFactory.getLogger("LunaClient");
    public static final String VERSION = FabricLoader.getInstance()
            .getModContainer(ID)
            .map(c -> c.getMetadata().getVersion().getFriendlyString())
            .orElse("dev");

    @Override
    public void onInitializeClient() {
        AntiCheat.enforce();
        LunaConfig cfg = LunaConfig.get();
        LOGGER.info("{} {} — {} server ghim", cfg.brandName, VERSION, cfg.servers.size());
        Badges.start();
        Hello.init();
        Features.init();
        LunaFont.init();
        LunaHud.init();
        Pvp.init();
        UpdateNotice.init();
        Extras.init();
        Modules.init();
        ShulkerPreview.init();
        Media.init();
        Rewind.init();
        HitColor.init();
        net.asgmc.lunaclient.features.Lod.init();
        RemoteCosmetics.init();
    }
}
