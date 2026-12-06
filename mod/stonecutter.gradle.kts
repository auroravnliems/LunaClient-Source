plugins {
    id("dev.kikugie.stonecutter")
}

stonecutter active "1.21.11"

stonecutter parameters {
    replacements {
        // 1.21.11 đổi tên ResourceLocation → Identifier trong Mojang mappings.
        string(current.parsed >= "1.21.11") {
            replace("ResourceLocation", "Identifier")
            replace("import net.minecraft.Util;", "import net.minecraft.util.Util;")
            replace(".dimension().location()", ".dimension().identifier()")
            replace("net.minecraft.world.entity.monster.Zombie", "net.minecraft.world.entity.monster.zombie.Zombie")
        }
        // 26.1: GuiGraphics → GuiGraphicsExtractor, các hàm vẽ GUI render* → extract*, Fabric keybinding → keymapping.
        string(current.parsed >= "26.1") {
            replace("GuiGraphics", "GuiGraphicsExtractor")
            replace("keybinding.v1.KeyBindingHelper", "keymapping.v1.KeyMappingHelper")
            replace("KeyBindingHelper.registerKeyBinding", "KeyMappingHelper.registerKeyMapping")
            replace("method = \"renderCrosshair\"", "method = \"extractCrosshair\"")
            replace("method = \"renderBossOverlay\"", "method = \"extractBossOverlay\"")
            replace("method = \"renderPingIcon\"", "method = \"extractPingIcon\"")
            replace("method = \"renderContent\"", "method = \"extractContent\"")
        }
        // 26.3: SDL thay GLFW (mã phím SDL), bộ render mới RenderPearl.
        string(current.parsed >= "26.3") {
            replace("InputConstants.Type.KEYSYM", "InputConstants.Type.KEYBOARD")
            replace("com.mojang.blaze3d.pipeline.RenderPipeline", "com.mojang.renderpearl.api.pipeline.RenderPipeline")
            replace("Lcom/mojang/blaze3d/pipeline/RenderPipeline;", "Lcom/mojang/renderpearl/api/pipeline/RenderPipeline;")
        }
    }
}
