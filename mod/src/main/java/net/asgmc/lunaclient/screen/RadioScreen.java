package net.asgmc.lunaclient.screen;

import com.mojang.blaze3d.platform.InputConstants;
import java.util.List;
import java.util.Locale;
import net.asgmc.lunaclient.compat.G;
import net.asgmc.lunaclient.compat.Keys;
import net.asgmc.lunaclient.compat.Mc;
import net.asgmc.lunaclient.compat.Nullable;
import net.asgmc.lunaclient.features.Media;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;

/** Radio: chọn nhóm đài, bấm đài để phát (launcher phát qua cầu nối), chỉnh âm lượng, tắt đài. */
public class RadioScreen extends LunaScreen {
    private static final String[][] GROUPS = {
        {"vn", "Việt Nam"}, {"lofi", "Lofi"}, {"pop", "Pop"}, {"edm", "EDM"}, {"kpop", "K-Pop"}, {"chill", "Chill"}
    };
    private static final int PANEL_W = 300;
    private static final int PAD = 10;
    private static final int ROW_H = 18;
    private static final int ROWS = 9;

    /** Nhớ nhóm đang xem giữa các lần mở. */
    private static String group = "vn";

    private final @Nullable Screen parent;
    private final Ui.Hits hits = new Ui.Hits();
    private List<Media.Station> stations;
    private String error;
    private int scroll;

    public RadioScreen(@Nullable Screen parent) {
        super(Component.literal("Radio"));
        this.parent = parent;
        load();
    }

    private void load() {
        stations = null;
        error = null;
        scroll = 0;
        if (!Media.connected()) {
            error = "Mở game từ launcher LunaClient để nghe radio.";
            return;
        }
        String g = group;
        Media.stations(g).whenComplete((list, e) -> Minecraft.getInstance().execute(() -> {
            if (!g.equals(group)) {
                return;
            }
            if (e != null) {
                Throwable c = e.getCause() != null ? e.getCause() : e;
                error = c.getMessage() == null ? "Không tải được danh sách đài." : c.getMessage();
            } else {
                stations = list;
            }
        }));
    }

    @Override
    protected void draw(G g, int mx, int my, float delta) {
        hits.clear();
        int panelH = PAD + 12 + 18 + ROWS * ROW_H + 8 + 20 + PAD;
        int px = this.width / 2 - PANEL_W / 2;
        int py = Math.max(4, this.height / 2 - panelH / 2);
        int inner = PANEL_W - PAD * 2;
        Ui.panel(g, Skin.Part.WINDOW, px, py, PANEL_W, panelH);
        Ui.spaced(g, "RADIO", px + PAD, py + PAD, Ui.text(), true);

        // Nhóm đài.
        int cy = py + PAD + 13;
        int cw = (inner - (GROUPS.length - 1) * 3) / GROUPS.length;
        for (int i = 0; i < GROUPS.length; i++) {
            String[] gr = GROUPS[i];
            Ui.chip(g, hits, Skin.Part.CHIP, px + PAD + i * (cw + 3), cy, cw, 14, gr[1], group.equals(gr[0]), mx, my, () -> {
                if (!group.equals(gr[0])) {
                    group = gr[0];
                    load();
                }
            });
        }

        // Danh sách đài.
        int ly = cy + 18;
        if (error != null) {
            g.text(this.font, Ui.ellipsize(error, inner), px + PAD, ly + 6, Ui.muted(), false);
        } else if (stations == null) {
            g.text(this.font, "Đang tải danh sách đài…", px + PAD, ly + 6, Ui.muted(), false);
        } else if (stations.isEmpty()) {
            g.text(this.font, "Nhóm này chưa có đài.", px + PAD, ly + 6, Ui.muted(), false);
        } else {
            scroll = Math.max(0, Math.min(scroll, stations.size() - ROWS));
            for (int i = 0; i < ROWS && scroll + i < stations.size(); i++) {
                Media.Station s = stations.get(scroll + i);
                int ry = ly + i * ROW_H;
                boolean current = s.name().equals(Media.radioName) && !"stopped".equals(Media.radioStatus);
                boolean hot = hits.add(px + PAD, ry, inner, ROW_H - 2, mx, my, () -> Media.playRadio(s));
                Skin.draw(g, Skin.Part.NAV_ROW, current ? "selected" : hot ? "hover" : "default", px + PAD, ry, inner, ROW_H - 2);
                String info = (s.codec().isEmpty() ? "" : s.codec()) + (s.bitrate() > 0 ? " " + s.bitrate() + "k" : "");
                int iw = this.font.width(info);
                g.text(this.font, Ui.ellipsize(s.name(), inner - iw - 16), px + PAD + 5, ry + 4, Ui.text(), false);
                g.text(this.font, info, px + PAD + inner - 5 - iw, ry + 4, Ui.muted(), false);
            }
        }

        // Đang phát + âm lượng + tắt.
        int by = ly + ROWS * ROW_H + 8;
        String status = switch (Media.radioStatus) {
            case "playing" -> "Đang phát: " + Media.radioName;
            case "loading" -> "Đang mở: " + Media.radioName;
            case "paused" -> "Tạm dừng: " + Media.radioName;
            default -> Media.radioAvailable ? "Chưa phát đài nào" : "Radio hiện chỉ có trên Windows";
        };
        int ctrlW = 18 * 2 + 34 + 52 + 12;
        g.text(this.font, Ui.ellipsize(status, inner - ctrlW), px + PAD, by + 5, Ui.text(), false);
        int x = px + PAD + inner - ctrlW;
        Ui.button(g, hits, x, by, 18, 18, "-", mx, my, () -> Media.setVolume(Media.radioVolume - 0.1));
        String vol = String.format(Locale.ROOT, "%d%%", Math.round(Media.radioVolume * 100));
        g.text(this.font, vol, x + 18 + (34 - this.font.width(vol)) / 2, by + 5, Ui.text(), false);
        Ui.button(g, hits, x + 18 + 34, by, 18, 18, "+", mx, my, () -> Media.setVolume(Media.radioVolume + 0.1));
        Ui.button(g, hits, x + 18 * 2 + 34 + 12, by, 52, 18, "TẮT", mx, my, Media::stopRadio);
        drawChildren(g, mx, my, delta);
    }

    /** Mũi tên / Page Up-Down cuộn danh sách đài; phím Radio đóng màn hình. */
    @Override
    protected boolean onKey(int key, int scancode, int modifiers) {
        if (Media.radioKey != null && Keys.matches(Media.radioKey, key, scancode)) {
            this.onClose();
            return true;
        }
        if (key == InputConstants.KEY_DOWN || key == InputConstants.KEY_PAGEDOWN) {
            scroll += key == InputConstants.KEY_DOWN ? 1 : ROWS;
            return true;
        }
        if (key == InputConstants.KEY_UP || key == InputConstants.KEY_PAGEUP) {
            scroll = Math.max(0, scroll - (key == InputConstants.KEY_UP ? 1 : ROWS));
            return true;
        }
        return keyChildren(key, scancode, modifiers);
    }

    /** Con lăn: MouseHandlerMixin chuyển vào đây khi màn hình Radio đang mở. */
    public void scrollBy(double dy) {
        scroll = Math.max(0, scroll - (int) Math.signum(dy));
    }

    @Override
    protected boolean onClick(double mx, double my, int button, boolean doubleClick) {
        if (button == InputConstants.MOUSE_BUTTON_LEFT && hits.click(mx, my)) {
            return true;
        }
        return clickChildren(mx, my, button, doubleClick);
    }

    @Override
    public void onClose() {
        Mc.setScreen(parent);
    }

    @Override
    public boolean isPauseScreen() {
        return false;
    }
}
