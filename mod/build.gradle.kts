plugins {
    id("dev.kikugie.loom-back-compat")
}

version = "${property("mod.version")}+${sc.current.version}"
base.archivesName = "lunaclient"

val mc = sc.current.parsed

// Mixin theo bản game: lớp đích đổi tên / chỉ có ở một số bản thì ghi điều kiện ở đây
// (file Java của mixin không dùng được bị Stonecutter chú thích hết, nên không được liệt kê).
val mixins: List<String> = listOf(
    "MinecraftMixin" to true,
    "GuiScreenMixin" to (mc >= "26.2"),
    "ServerListMixin" to true,
    "OnlineServerEntryMixin" to true,
    "JoinMultiplayerScreenMixin" to true,
    "PlayerTabOverlayMixin" to true,
    "AvatarRendererMixin" to (mc >= "1.21.9"),
    "PlayerRendererMixin" to (mc < "1.21.9"),
    "CapeLayerMixin" to (mc < "1.21.2"),
    "LivingEntityRendererMixin" to (mc < "1.21.9"),
    "WingsLayerMixin" to (mc >= "1.21.2"),
    "GameRendererMixin" to true,
    "MouseHandlerMixin" to true,
    "EntityMixin" to true,
    "EntityRendererMixin" to true,
    "ParticleEngineMixin" to true,
    "CosmeticStateMixin" to (mc >= "1.21.2"),
    "CameraMixin" to true,
    "LightTextureMixin" to true,
    "ClientPacketListenerMixin" to true,
    "ScreenEffectRendererMixin" to true,
    "GuiMixin" to true,
    "BossHealthOverlayMixin" to true,
    "LoadingOverlayMixin" to true,
    "OverlayTextureMixin" to true,
    "LevelRendererMixin" to (mc >= "1.21.2"),
    "EntityHitboxDebugRendererMixin" to (mc >= "1.21.11"),
    "LevelMixin" to true,
    "ClientClockMixin" to (mc >= "26.1"),
    "ChatComponentMixin" to true,
    "ScreenshotMixin" to true,
    "OptionsMixin" to true,
    "ItemStackMixin" to true,
    "FogRendererMixin" to (mc < "1.21.2"),
    "ItemMixin" to true,
    "HandItemsMixin" to true,
    "TooltipPositionMixin" to true,
    "ItemEntityRendererMixin" to true,
    "GameRendererAccessor" to (mc >= "1.21.6" && mc < "26.3"),
).filter { it.second }.map { it.first }

val requiredJava: JavaVersion = when {
    sc.current.parsed >= "26.1" -> JavaVersion.VERSION_25
    else -> JavaVersion.VERSION_21
}

dependencies {
    minecraft("com.mojang:minecraft:${sc.current.version}")
    loomx.applyMojangMappings()
    modImplementation("net.fabricmc:fabric-loader:${property("deps.fabric_loader")}")
    // HUD, phím tắt, sự kiện tick, nạp ảnh/font trong jar.
    modImplementation("net.fabricmc.fabric-api:fabric-api:${property("deps.fabric_api")}")
    // Ảnh/font của mod (jar lunaclient-assets) — chỉ để chạy thử trong môi trường dev.
    runtimeOnly(project(":assets"))
}

java {
    targetCompatibility = requiredJava
    sourceCompatibility = requiredJava
    toolchain { languageVersion = JavaLanguageVersion.of(requiredJava.majorVersion) }
}

tasks {
    withType<JavaCompile>().configureEach { options.encoding = "UTF-8" }

    processResources {
        val props = mapOf(
            "version" to project.version.toString(),
            "minecraft" to project.property("mod.mc_compat").toString(),
            "java" to requiredJava.majorVersion,
            "mixins" to mixins.joinToString(", ") { "\"$it\"" },
        )
        inputs.properties(props)
        filesMatching("fabric.mod.json") { expand(props) }
        filesMatching("*.mixins.json") { expand(props) }
    }

    // Gom jar mọi bản vào build/libs/all/ để scripts/build-mod.ps1 chép vào launcher.
    register<Copy>("buildAndCollect") {
        group = "build"
        from(loomx.modJar.flatMap { it.archiveFile })
        into(rootProject.layout.buildDirectory.dir("libs/all"))
        rename { "lunaclient-${sc.current.version}.jar" }
    }
}
