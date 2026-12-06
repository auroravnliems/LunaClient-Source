package net.asgmc.lunaclient.features;

import java.util.Optional;
import net.asgmc.lunaclient.compat.G;
//? if >=26.1 {
/*import net.fabricmc.fabric.api.client.rendering.v1.ClientTooltipComponentCallback;
*///?} else {
import net.fabricmc.fabric.api.client.rendering.v1.TooltipComponentCallback;
//?}
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.screens.inventory.tooltip.ClientTooltipComponent;
import net.minecraft.core.NonNullList;
import net.minecraft.core.component.DataComponents;
import net.minecraft.world.inventory.tooltip.TooltipComponent;
import net.minecraft.world.item.BlockItem;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.component.ItemContainerContents;
import net.minecraft.world.level.block.ShulkerBoxBlock;

/** Xem trước shulker: rê chuột lên hộp shulker có đồ thì tooltip hiện lưới 27 ô (mixin: ItemMixin). */
public final class ShulkerPreview {
    private ShulkerPreview() {}

    private static final int SLOT = 18;

    /** Dữ liệu tooltip phía logic: 27 ô của hộp. */
    public record Data(NonNullList<ItemStack> items) implements TooltipComponent {}

    public static void init() {
        //? if >=26.1 {
        /*ClientTooltipComponentCallback.EVENT.register(data -> data instanceof Data d ? new Client(d) : null);
        *///?} else {
        TooltipComponentCallback.EVENT.register(data -> data instanceof Data d ? new Client(d) : null);
        //?}
    }

    /** Ảnh tooltip cho {@code stack} (null = không phải shulker có đồ, hoặc module đang tắt). */
    public static Optional<TooltipComponent> image(ItemStack stack) {
        if (!ModSettings.on(Feature.SHULKER_PREVIEW) || !(stack.getItem() instanceof BlockItem bi)
                || !(bi.getBlock() instanceof ShulkerBoxBlock)) {
            return null;
        }
        ItemContainerContents contents = stack.get(DataComponents.CONTAINER);
        if (contents == null) {
            return null;
        }
        NonNullList<ItemStack> items = NonNullList.withSize(27, ItemStack.EMPTY);
        contents.copyInto(items);
        if (items.stream().allMatch(ItemStack::isEmpty)) {
            return null;
        }
        return Optional.of(new Data(items));
    }

    private static final class Client implements ClientTooltipComponent {
        private final Data data;

        Client(Data data) {
            this.data = data;
        }

        //? if >=1.21.2 {
        @Override
        public int getHeight(Font font) {
            return 3 * SLOT + 4;
        }
        //?} else {
        /*@Override
        public int getHeight() {
            return 3 * SLOT + 4;
        }
        *///?}

        @Override
        public int getWidth(Font font) {
            return 9 * SLOT + 2;
        }

        //? if >=26.1 {
        /*@Override
        public void extractImage(Font font, int x, int y, int w, int h, GuiGraphics g) {
            draw(new G(g), font, x, y);
        }
        *///?} else if >=1.21.2 {
        @Override
        public void renderImage(Font font, int x, int y, int w, int h, GuiGraphics g) {
            draw(new G(g), font, x, y);
        }
        //?} else {
        /*@Override
        public void renderImage(Font font, int x, int y, GuiGraphics g) {
            draw(new G(g), font, x, y);
        }
        *///?}

        private void draw(G g, Font font, int x, int y) {
            for (int i = 0; i < 27; i++) {
                int sx = x + 1 + (i % 9) * SLOT, sy = y + 1 + (i / 9) * SLOT;
                g.fill(sx, sy, sx + SLOT - 1, sy + SLOT - 1, 0x40FFFFFF);
                ItemStack st = data.items().get(i);
                if (!st.isEmpty()) {
                    g.item(st, sx, sy);
                    g.itemDecorations(font, st, sx, sy);
                }
            }
        }
    }
}
