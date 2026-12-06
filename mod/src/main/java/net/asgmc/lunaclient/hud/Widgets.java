package net.asgmc.lunaclient.hud;

import net.asgmc.lunaclient.compat.Screens;
import java.time.LocalTime;
import java.time.format.DateTimeFormatter;
import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.Locale;
import net.asgmc.lunaclient.features.Extras;
import net.asgmc.lunaclient.features.Feature;
import net.asgmc.lunaclient.features.Features;
import net.asgmc.lunaclient.features.Media;
import net.asgmc.lunaclient.features.Minimap;
import net.asgmc.lunaclient.features.ModSettings;
import net.asgmc.lunaclient.features.Modules;
import net.asgmc.lunaclient.features.Pvp;
import net.asgmc.lunaclient.screen.Ui;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.Minecraft;
import net.asgmc.lunaclient.compat.G;
import net.minecraft.client.multiplayer.PlayerInfo;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.network.chat.Component;
import net.minecraft.util.Mth;
import net.minecraft.world.effect.MobEffectInstance;
import net.minecraft.world.effect.MobEffectUtil;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.entity.EquipmentSlot;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.level.LightLayer;
import net.minecraft.world.phys.BlockHitResult;
import net.minecraft.world.phys.EntityHitResult;
import net.minecraft.world.phys.HitResult;

/** Các ô HUD có sẵn. Thứ tự trong {@link #ALL} là thứ tự vẽ. */
public final class Widgets {
    private Widgets() {}

    private static Minecraft mc() {
        return Minecraft.getInstance();
    }

    private static LocalPlayer player() {
        return mc().player;
    }

    // ------------------------------------------------------------ Bộ nhớ theo tick

    /**
     * Số tick máy khách đã chạy. HUD vẽ mỗi khung hình và mỗi ô gọi nội dung 3-4 lần (visible / width / height / render, thêm x() y()
     * trong LunaHud) → trước đây mỗi lần dựng lại chuỗi, danh sách, quét túi đồ, dịch tên biome… Nay nội dung dựng một lần mỗi tick
     * ({@link Memo}); số liệu gốc (vị trí, máu, hiệu ứng) vốn chỉ đổi theo tick nên hình không đổi.
     */
    static int tickNo;

    static void init() {
        ClientTickEvents.END_CLIENT_TICK.register(mc -> tickNo++);
    }

    /**
     * Giữ kết quả {@link #compute} cho tới khi qua mốc mới ({@link #stamp}, mặc định mỗi tick), hoặc đổi {@code preview} / khoá
     * {@code key} (so bằng ===). Không dùng lambda: gọi mỗi khung hình nên không được cấp phát gì.
     */
    private abstract static class Memo<T> {
        private T value;
        private boolean has;
        private long at;
        private boolean pv;
        private Object k;

        abstract T compute(boolean preview);

        long stamp() {
            return tickNo;
        }

        final T get(boolean preview) {
            return get(preview, null);
        }

        final T get(boolean preview, Object key) {
            long st = stamp();
            if (!has || st != at || preview != pv || key != k) {
                value = compute(preview);
                has = true;
                at = st;
                pv = preview;
                k = key;
            }
            return value;
        }
    }

    /** Độ rộng một đoạn chữ cố định, tính lại tối đa một lần mỗi tick (font / GUI scale có thể đổi). */
    private static final class TextW {
        private int tick = -1;
        private int w;

        int of(String text) {
            if (tick != tickNo) {
                tick = tickNo;
                w = HudWidget.font().width(text);
            }
            return w;
        }
    }

    // ------------------------------------------------------------------------ FPS

    static final HudWidget FPS = new HudWidget(Feature.FPS, 0.0, 0.0) {
        private int lastFps = -1;
        private String lastText = "";

        String text() {
            int f = mc().getFps();
            if (f != lastFps) {
                lastFps = f;
                lastText = f + " FPS";
            }
            return lastText;
        }

        @Override public int width(boolean p) { return textBoxWidth(text()); }
        @Override public int height(boolean p) { return 13; }
        @Override public void render(G g, int x, int y, boolean p) { textBox(g, x, y, text()); }
    };

    // ------------------------------------------------------------------------ CPS

    static final HudWidget CPS = new HudWidget(Feature.CPS, 0.0, 0.035) {
        private int lastL = -1, lastR = -1;
        private String lastText = "";

        String text() {
            int l = Features.leftCps(), r = Features.rightCps();
            if (l != lastL || r != lastR) {
                lastL = l;
                lastR = r;
                lastText = l + " | " + r + " CPS";
            }
            return lastText;
        }

        @Override public int width(boolean p) { return textBoxWidth(text()); }
        @Override public int height(boolean p) { return 13; }
        @Override public void render(G g, int x, int y, boolean p) { textBox(g, x, y, text()); }
    };

    // ----------------------------------------------------------------------- Ping

    static final HudWidget PING = new HudWidget(Feature.PING, 0.0, 0.07) {
        int latency() {
            LocalPlayer pl = player();
            if (pl == null || mc().getConnection() == null) {
                return -1;
            }
            PlayerInfo info = mc().getConnection().getPlayerInfo(pl.getUUID());
            return info == null ? -1 : info.getLatency();
        }

        private int lastLat = Integer.MIN_VALUE;
        private String lastText = "";

        String text() {
            int l = latency();
            if (l != lastLat) {
                lastLat = l;
                lastText = l < 0 ? "— ms" : l + " ms";
            }
            return lastText;
        }

        @Override public boolean visible() { return !mc().isLocalServer(); }
        @Override public int width(boolean p) { return textBoxWidth(text()); }
        @Override public int height(boolean p) { return 13; }

        @Override
        public void render(G g, int x, int y, boolean p) {
            String s = text();
            int l = latency();
            int color = l < 0 ? MUTED : l < 80 ? 0xFF6EE7A0 : l < 160 ? 0xFFF5D06B : 0xFFFF7A7A;
            box(g, x, y, textBoxWidth(s), 13);
            g.text(font(), s, x + 4, y + 3, color);
        }
    };

    // ---------------------------------------------------------------------- Clock

    private static final DateTimeFormatter HM = DateTimeFormatter.ofPattern("HH:mm");

    static final HudWidget CLOCK = new HudWidget(Feature.CLOCK, 1.0, 0.0) {
        private final Memo<String> memo = new Memo<>() {
            @Override String compute(boolean p) { return LocalTime.now().format(HM); }
        };

        String text() {
            return memo.get(false);
        }

        @Override public int width(boolean p) { return textBoxWidth(text()); }
        @Override public int height(boolean p) { return 13; }
        @Override public void render(G g, int x, int y, boolean p) { textBox(g, x, y, text()); }
    };

    // --------------------------------------------------------------------- Coords

    private static String dirName(Direction d) {
        return switch (d) {
            case NORTH -> "Bắc (−Z)";
            case SOUTH -> "Nam (+Z)";
            case EAST -> "Đông (+X)";
            case WEST -> "Tây (−X)";
            default -> d.getName();
        };
    }

    static final HudWidget COORDS = new HudWidget(Feature.COORDS, 0.0, 0.11) {
        private final Memo<List<String>> memo = new Memo<>() {
            @Override List<String> compute(boolean p) { return build(p); }
        };
        private List<String> widthOf;
        private int widthCache;

        List<String> lines(boolean preview) {
            return memo.get(preview);
        }

        List<String> build(boolean preview) {
            List<String> out = new ArrayList<>(3);
            LocalPlayer pl = player();
            if (pl == null) {
                out.add("X: 120  Y: 64  Z: -35");
                out.add("Hướng: Bắc (−Z)");
                if (ModSettings.get().coordsBiome) {
                    out.add("Biome: Đồng bằng");
                }
                return out;
            }
            BlockPos pos = pl.blockPosition();
            out.add("X: " + pos.getX() + "  Y: " + pos.getY() + "  Z: " + pos.getZ());
            out.add("Hướng: " + dirName(pl.getDirection()));
            if (ModSettings.get().coordsBiome && pl.level() != null) {
                String key = pl.level().getBiome(pos).getRegisteredName().replace(':', '.');
                out.add("Biome: " + Component.translatable("biome." + key).getString());
            }
            return out;
        }

        @Override
        public int width(boolean p) {
            List<String> ls = lines(p);
            if (ls != widthOf) {
                int w = 0;
                for (String s : ls) {
                    w = Math.max(w, font().width(s));
                }
                widthCache = w + 8;
                widthOf = ls;
            }
            return widthCache;
        }

        @Override public int height(boolean p) { return lines(p).size() * 10 + 4; }

        @Override
        public void render(G g, int x, int y, boolean p) {
            List<String> ls = lines(p);
            box(g, x, y, width(p), height(p));
            for (int i = 0; i < ls.size(); i++) {
                g.text(font(), ls.get(i), x + 4, y + 3 + i * 10, i == 0 ? TEXT : MUTED);
            }
        }
    };

    // ----------------------------------------------------------------- Keystrokes

    private static final int K = 22;
    private static final int GAP = 2;

    private static void key(G g, int x, int y, int w, int h, String label, boolean down) {
        g.fill(x, y, x + w, y + h, down ? 0xD0FFFFFF : HudWidget.BG);
        int tw = HudWidget.font().width(label);
        g.text(HudWidget.font(), label, x + (w - tw) / 2, y + (h - 8) / 2, down ? 0xFF111111 : HudWidget.TEXT, false);
    }

    static final HudWidget KEYSTROKES = new HudWidget(Feature.KEYSTROKES, 0.0, 0.55) {
        private int lmbN = -1, rmbN = -1;
        private String lmb = "", rmb = "";

        boolean mouse() {
            return ModSettings.get().keystrokesMouse;
        }

        @Override public int width(boolean p) { return K * 3 + GAP * 2; }

        @Override public int height(boolean p) { return K * 2 + GAP + (mouse() ? GAP + K : 0) + GAP + 12; }

        @Override
        public void render(G g, int x, int y, boolean p) {
            var o = mc().options;
            key(g, x + K + GAP, y, K, K, "W", o.keyUp.isDown());
            int row2 = y + K + GAP;
            key(g, x, row2, K, K, "A", o.keyLeft.isDown());
            key(g, x + K + GAP, row2, K, K, "S", o.keyDown.isDown());
            key(g, x + (K + GAP) * 2, row2, K, K, "D", o.keyRight.isDown());
            int row3 = row2 + K + GAP;
            int w = width(p);
            if (mouse()) {
                int half = (w - GAP) / 2;
                int ln = Features.leftCps(), rn = Features.rightCps();
                if (ln != lmbN) {
                    lmbN = ln;
                    lmb = "LMB " + ln;
                }
                if (rn != rmbN) {
                    rmbN = rn;
                    rmb = "RMB " + rn;
                }
                key(g, x, row3, half, K, lmb, o.keyAttack.isDown());
                key(g, x + half + GAP, row3, w - half - GAP, K, rmb, o.keyUse.isDown());
                row3 += K + GAP;
            }
            key(g, x, row3, w, 12, "———", o.keyJump.isDown());
        }
    };

    // ---------------------------------------------------------------------- Armor

    private static final EquipmentSlot[] SLOTS = {
        EquipmentSlot.HEAD, EquipmentSlot.CHEST, EquipmentSlot.LEGS, EquipmentSlot.FEET, EquipmentSlot.MAINHAND
    };
    /**
     * Đồ mẫu khi xem trước ô Giáp. Tạo khi dùng lần đầu: tạo lúc nạp lớp (khởi động mod) làm 26.x crash
     * "Components not bound yet" vì dữ liệu vật phẩm chưa nạp xong (lộ ra khi kiểm toán 28/11/2026).
     */
    private static ItemStack[] preview;

    private static ItemStack[] preview() {
        if (preview == null) {
            preview = new ItemStack[] {
                new ItemStack(Items.DIAMOND_HELMET), new ItemStack(Items.DIAMOND_CHESTPLATE),
                new ItemStack(Items.DIAMOND_LEGGINGS), new ItemStack(Items.DIAMOND_BOOTS), new ItemStack(Items.DIAMOND_SWORD)
            };
        }
        return preview;
    }

    private record ArmorRow(ItemStack stack, String label, int color) {}

    static final HudWidget ARMOR = new HudWidget(Feature.ARMOR, 1.0, 0.6) {
        private final Memo<List<ArmorRow>> memo = new Memo<>() {
            @Override List<ArmorRow> compute(boolean p) { return build(p); }
        };
        private final TextW textW = new TextW();

        List<ArmorRow> rows(boolean preview) {
            return memo.get(preview);
        }

        List<ArmorRow> build(boolean preview) {
            List<ItemStack> items = new ArrayList<>();
            LocalPlayer pl = player();
            for (int i = 0; i < SLOTS.length; i++) {
                ItemStack s = pl == null ? preview()[i] : pl.getItemBySlot(SLOTS[i]);
                if (!s.isEmpty()) {
                    items.add(s);
                }
            }
            if (items.isEmpty() && preview) {
                items.addAll(List.of(preview()));
            }
            List<ArmorRow> out = new ArrayList<>(items.size());
            for (ItemStack s : items) {
                int color = TEXT;
                if (s.isDamageableItem() && s.getMaxDamage() > 0) {
                    float left = (float) (s.getMaxDamage() - s.getDamageValue()) / s.getMaxDamage();
                    color = left > 0.5f ? 0xFF6EE7A0 : left > 0.2f ? 0xFFF5D06B : 0xFFFF7A7A;
                }
                out.add(new ArmorRow(s, label(s), color));
            }
            return out;
        }

        String label(ItemStack s) {
            if (s.isDamageableItem()) {
                return String.valueOf(s.getMaxDamage() - s.getDamageValue());
            }
            return s.getCount() > 1 ? "×" + s.getCount() : "";
        }

        @Override public boolean visible() { return !rows(false).isEmpty(); }
        @Override public int width(boolean p) { return 18 + 4 + textW.of("0000") + 4; }
        @Override public int height(boolean p) { return Math.max(1, rows(p).size()) * 18 + 2; }

        @Override
        public void render(G g, int x, int y, boolean p) {
            List<ArmorRow> list = rows(p);
            box(g, x, y, width(p), height(p));
            for (int i = 0; i < list.size(); i++) {
                ArmorRow r = list.get(i);
                int iy = y + 1 + i * 18;
                g.item(r.stack(), x + 2, iy);
                g.text(font(), r.label(), x + 22, iy + 5, r.color());
            }
        }
    };

    // -------------------------------------------------------------------- Potions

    private static String roman(int n) {
        String[] r = {"", "", " II", " III", " IV", " V", " VI", " VII", " VIII", " IX", " X"};
        return n < r.length ? r[n] : " " + n;
    }

    private record PotRow(String name, String time, int color) {}

    static final HudWidget POTIONS = new HudWidget(Feature.POTIONS, 1.0, 0.2) {
        private final Memo<List<PotRow>> memo = new Memo<>() {
            @Override List<PotRow> compute(boolean p) { return build(p); }
        };
        private List<PotRow> widthOf;
        private int widthCache;

        List<PotRow> lines(boolean preview) {
            return memo.get(preview);
        }

        List<PotRow> build(boolean preview) {
            List<PotRow> out = new ArrayList<>();
            LocalPlayer pl = player();
            Collection<MobEffectInstance> effects = pl == null ? List.of() : pl.getActiveEffects();
            float tick = mc().level == null ? 20f : mc().level.tickRateManager().tickrate();
            for (MobEffectInstance e : effects) {
                String name = e.getEffect().value().getDisplayName().getString() + roman(e.getAmplifier() + 1);
                String time = MobEffectUtil.formatDuration(e, 1.0f, tick).getString();
                out.add(new PotRow(name, time, 0xFF000000 | e.getEffect().value().getColor()));
            }
            if (out.isEmpty() && preview) {
                out.add(new PotRow("Tốc độ II", "1:30", 0xFF000000 | 0x33EBFF));
                out.add(new PotRow("Nhìn đêm", "6:00", 0xFF000000 | 0xC2FF66));
            }
            return out;
        }

        @Override public boolean visible() { return !lines(false).isEmpty(); }

        @Override
        public int width(boolean p) {
            List<PotRow> ls = lines(p);
            if (ls != widthOf) {
                int w = 60;
                for (PotRow l : ls) {
                    w = Math.max(w, font().width(l.name() + "  " + l.time()));
                }
                widthCache = w + 8;
                widthOf = ls;
            }
            return widthCache;
        }

        @Override public int height(boolean p) { return Math.max(1, lines(p).size()) * 10 + 4; }

        @Override
        public void render(G g, int x, int y, boolean p) {
            List<PotRow> ls = lines(p);
            int w = width(p);
            box(g, x, y, w, height(p));
            for (int i = 0; i < ls.size(); i++) {
                PotRow l = ls.get(i);
                int ly = y + 3 + i * 10;
                g.text(font(), l.name(), x + 4, ly, l.color());
                g.text(font(), l.time(), x + w - 4 - font().width(l.time()), ly, MUTED);
            }
        }
    };

    // --------------------------------------------------------------------- Sprint

    static final HudWidget SPRINT = new HudWidget(Feature.SPRINT, 0.0, 0.95) {
        String text(boolean preview) {
            LocalPlayer pl = player();
            var o = mc().options;
            if (pl == null) {
                return preview ? "[Đang chạy (bật sẵn)]" : "";
            }
            if (o.toggleCrouch().get() && o.keyShift.isDown()) {
                return "[Đang ngồi (bật sẵn)]";
            }
            if (pl.isSprinting()) {
                return o.toggleSprint().get() && o.keySprint.isDown() ? "[Đang chạy (bật sẵn)]" : "[Đang chạy]";
            }
            return preview ? "[Đang chạy (bật sẵn)]" : "";
        }

        @Override public boolean visible() { return !text(false).isEmpty(); }
        @Override public int width(boolean p) { return font().width(text(p)) + 4; }
        @Override public int height(boolean p) { return 11; }

        @Override
        public void render(G g, int x, int y, boolean p) {
            g.text(font(), text(p), x + 2, y + 2, TEXT);
        }
    };

    // ------------------------------------------------------------- PvP: vật phẩm

    /** Vật phẩm PvP đếm trong túi (kể cả tay phụ), theo thứ tự hiện. */
    private static final Item[] PVP_ITEMS_LIST = {
        Items.TOTEM_OF_UNDYING, Items.ENCHANTED_GOLDEN_APPLE, Items.GOLDEN_APPLE, Items.ENDER_PEARL, Items.END_CRYSTAL,
        Items.RESPAWN_ANCHOR, Items.GLOWSTONE, Items.OBSIDIAN, Items.EXPERIENCE_BOTTLE, Items.SPLASH_POTION, Items.WIND_CHARGE,
        Items.ARROW, Items.COBWEB
    };
    private static final int[] PVP_PREVIEW = {3, 0, 12, 16, 64, 0, 0, 128, 64, 6, 0, 0, 0};

    private record CountRow(ItemStack stack, String count) {}

    static final HudWidget PVP_ITEMS = new HudWidget(Feature.PVP_ITEMS, 1.0, 0.82) {
        private final Memo<List<CountRow>> memo = new Memo<>() {
            @Override List<CountRow> compute(boolean p) { return build(p); }
        };

        List<CountRow> items(boolean preview) {
            return memo.get(preview);
        }

        /** Quét túi đồ 13 loại × 41 ô: một lần mỗi tick (trước đây 3 lần mỗi khung hình). */
        List<CountRow> build(boolean preview) {
            List<CountRow> out = new ArrayList<>();
            LocalPlayer pl = player();
            for (int i = 0; i < PVP_ITEMS_LIST.length; i++) {
                Item it = PVP_ITEMS_LIST[i];
                int n = 0;
                if (pl != null) {
                    var inv = pl.getInventory();
                    for (int s = 0; s < inv.getContainerSize(); s++) {
                        ItemStack st = inv.getItem(s);
                        if (st.is(it)) {
                            n += st.getCount();
                        }
                    }
                } else if (preview) {
                    n = PVP_PREVIEW[i];
                }
                if (n > 0) {
                    ItemStack shown = new ItemStack(it, n);
                    out.add(new CountRow(shown, String.valueOf(shown.getCount())));
                }
            }
            return out;
        }

        @Override public boolean visible() { return !items(false).isEmpty(); }
        @Override public int width(boolean p) { return Math.max(1, items(p).size()) * 20 + 2; }
        @Override public int height(boolean p) { return 20; }

        @Override
        public void render(G g, int x, int y, boolean p) {
            List<CountRow> list = items(p);
            box(g, x, y, width(p), 20);
            for (int i = 0; i < list.size(); i++) {
                CountRow r = list.get(i);
                int ix = x + 2 + i * 20;
                g.item(r.stack(), ix, y + 2);
                // Số đếm vẽ bằng font game giống ô hotbar (dễ đọc trên icon).
                g.itemDecorations(mc().font, r.stack(), ix, y + 2, r.count());
            }
        }
    };

    // ------------------------------------------------------------- PvP: Totem

    static final HudWidget TOTEM_POPS = new HudWidget(Feature.TOTEM_POPS, 1.0, 0.4) {
        private final Memo<List<String>> memo = new Memo<>() {
            @Override List<String> compute(boolean p) { return build(p); }
        };
        private List<String> widthOf;
        private int widthCache;

        List<String> lines(boolean preview) {
            return memo.get(preview);
        }

        List<String> build(boolean preview) {
            List<String> out = new ArrayList<>();
            for (Pvp.Pops p : Pvp.recentPops(60_000)) {
                out.add(p.name + "  -" + p.count);
                if (out.size() >= 5) {
                    break;
                }
            }
            if (out.isEmpty() && preview) {
                out.add("Doi_Thu  -2");
                out.add("Luna_2026  -1");
            }
            return out;
        }

        @Override public boolean visible() { return !lines(false).isEmpty(); }

        @Override
        public int width(boolean p) {
            List<String> ls = lines(p);
            if (ls != widthOf) {
                int w = font().width("Totem đã nổ");
                for (String s : ls) {
                    w = Math.max(w, font().width(s));
                }
                widthCache = w + 8;
                widthOf = ls;
            }
            return widthCache;
        }

        @Override public int height(boolean p) { return 14 + lines(p).size() * 10; }

        @Override
        public void render(G g, int x, int y, boolean p) {
            List<String> ls = lines(p);
            box(g, x, y, width(p), height(p));
            g.text(font(), "Totem đã nổ", x + 4, y + 3, 0xFFF5D06B);
            for (int i = 0; i < ls.size(); i++) {
                g.text(font(), ls.get(i), x + 4, y + 14 + i * 10, TEXT);
            }
        }
    };

    // ------------------------------------------------------------- PvP: combo / reach

    private static boolean recent(long at) {
        return System.currentTimeMillis() - at < Pvp.SHOW_MS;
    }

    static final HudWidget COMBO = new HudWidget(Feature.COMBO, 0.5, 0.36) {
        private final Memo<String> memo = new Memo<>() {
            @Override String compute(boolean p) { return build(p); }
        };

        String text(boolean preview) {
            return memo.get(preview);
        }

        String build(boolean preview) {
            if (recent(Pvp.comboAt) && Pvp.combo > 0) {
                return Pvp.combo + " Combo";
            }
            return preview ? "3 Combo" : "";
        }

        @Override public boolean visible() { return !text(false).isEmpty(); }
        @Override public int width(boolean p) { return textBoxWidth(text(p)); }
        @Override public int height(boolean p) { return 13; }
        @Override public void render(G g, int x, int y, boolean p) { textBox(g, x, y, text(p)); }
    };

    static final HudWidget REACH = new HudWidget(Feature.REACH, 0.5, 0.41) {
        private final Memo<String> memo = new Memo<>() {
            @Override String compute(boolean p) { return build(p); }
        };

        String text(boolean preview) {
            return memo.get(preview);
        }

        String build(boolean preview) {
            if (recent(Pvp.reachAt) && Pvp.reach >= 0) {
                return String.format(Locale.ROOT, "%.2f khối", Pvp.reach);
            }
            return preview ? "2.87 khối" : "";
        }

        @Override public boolean visible() { return !text(false).isEmpty(); }
        @Override public int width(boolean p) { return textBoxWidth(text(p)); }
        @Override public int height(boolean p) { return 13; }
        @Override public void render(G g, int x, int y, boolean p) { textBox(g, x, y, text(p)); }
    };

    // ------------------------------------------------------------- PvP: độ no

    static final HudWidget FOOD = new HudWidget(Feature.FOOD, 1.0, 0.75) {
        int food() {
            LocalPlayer pl = player();
            return pl == null ? 18 : pl.getFoodData().getFoodLevel();
        }

        float saturation() {
            LocalPlayer pl = player();
            return pl == null ? 4.6f : pl.getFoodData().getSaturationLevel();
        }

        private final Memo<String> memo = new Memo<>() {
            @Override String compute(boolean p) {
                return String.format(Locale.ROOT, "No %d  ·  Bão hoà %.1f", food(), saturation());
            }
        };

        String text() {
            return memo.get(false);
        }

        @Override public int width(boolean p) { return textBoxWidth(text()); }
        @Override public int height(boolean p) { return 13; }

        @Override
        public void render(G g, int x, int y, boolean p) {
            String s = text();
            box(g, x, y, textBoxWidth(s), 13);
            int f = food();
            int color = f >= 18 ? 0xFF6EE7A0 : f > 6 ? 0xFFF5D06B : 0xFFFF7A7A;
            g.text(font(), s, x + 4, y + 3, color);
        }
    };

    // ------------------------------------------------------------- Ô thông tin

    /** Ô một dòng: nội dung rỗng = ẩn (trừ lúc chỉnh vị trí thì hiện mẫu). */
    private abstract static class Line extends HudWidget {
        Line(Feature f, double x, double y) {
            super(f, x, y);
        }

        private final Memo<String> memo = new Memo<>() {
            @Override String compute(boolean p) { return Line.this.compute(); }
            @Override long stamp() { return Line.this.stamp(); }
        };

        /** Nội dung dòng (rỗng = ẩn). Gọi một lần mỗi mốc {@link #stamp()}, không phải mỗi lần width / render. */
        abstract String compute();

        /** Mốc làm mới nội dung: mỗi tick; ô đổi theo từng mili giây (bấm giờ) ghi đè. */
        long stamp() {
            return tickNo;
        }

        String text() {
            return memo.get(false);
        }

        abstract String sample();

        String shown(boolean preview) {
            String t = text();
            return t.isEmpty() && preview ? sample() : t;
        }

        @Override public boolean visible() { return !text().isEmpty(); }
        @Override public int width(boolean p) { return textBoxWidth(shown(p)); }
        @Override public int height(boolean p) { return 13; }
        @Override public void render(G g, int x, int y, boolean p) { textBox(g, x, y, shown(p)); }
    }

    static final HudWidget SERVER_IP = new Line(Feature.SERVER_IP, 0.0, 0.25) {
        @Override String compute() {
            if (mc().player == null) {
                return "";
            }
            var server = mc().getCurrentServer();
            return server != null ? server.ip.trim() : mc().isLocalServer() ? "Chơi đơn" : "";
        }

        @Override String sample() { return "lunanw.online"; }
    };

    static final HudWidget MEMORY = new Line(Feature.MEMORY, 0.0, 0.29) {
        @Override String compute() {
            Runtime rt = Runtime.getRuntime();
            long used = rt.totalMemory() - rt.freeMemory(), max = rt.maxMemory();
            return String.format(Locale.ROOT, "RAM %d%%  %d/%d MB", used * 100 / max, used >> 20, max >> 20);
        }

        @Override String sample() { return "RAM 35%  1430/4096 MB"; }
    };

    static final HudWidget FPS_DIAG = new Line(Feature.FPS_DIAG, 0.5, 0.13) {
        @Override String compute() { return net.asgmc.lunaclient.features.Lod.diagnostics(mc()); }

        // Đếm thực thể cả thế giới: nửa giây một lần là đủ.
        @Override long stamp() { return tickNo / 10; }

        @Override String sample() { return "72 FPS · Hạt 840 (bỏ 310/s) · Trang trí 95 vẽ/420 ẩn · Thực thể 512 · LOD 85%"; }
    };

    static final HudWidget SPEED = new Line(Feature.SPEED, 0.0, 0.33) {
        @Override String compute() {
            return player() == null ? "" : String.format(Locale.ROOT, "%.2f khối/giây", Extras.speed);
        }

        @Override String sample() { return "5.61 khối/giây"; }
    };

    static final HudWidget DAY_COUNTER = new Line(Feature.DAY_COUNTER, 0.0, 0.37) {
        @Override String compute() {
            return mc().level == null ? "" : "Ngày " + (Screens.dayTime(mc().level) / 24000L + 1);
        }

        @Override String sample() { return "Ngày 12"; }
    };

    static final HudWidget PACK_DISPLAY = new Line(Feature.PACK_DISPLAY, 0.0, 0.41) {
        @Override String compute() {
            List<String> names = new ArrayList<>();
            for (var pack : mc().getResourcePackRepository().getSelectedPacks()) {
                // Pack người chơi tự thêm (thư mục resourcepacks) có id "file/…"; bỏ pack có sẵn của game / mod.
                if (pack.getId().startsWith("file/")) {
                    names.add(pack.getTitle().getString());
                }
            }
            return names.isEmpty() ? "" : "Pack: " + String.join(", ", names);
        }

        @Override String sample() { return "Pack: Faithful 32x"; }
    };

    static final HudWidget STOPWATCH = new Line(Feature.STOPWATCH, 0.5, 0.07) {
        // Hiện tới phần trăm giây → làm mới theo ~1 ms thay vì theo tick (vẫn chỉ dựng một lần mỗi khung hình).
        @Override long stamp() { return System.nanoTime() >> 20; }

        @Override String compute() {
            String t = Extras.stopwatchText();
            return !Extras.stopwatchRunning() && t.equals("0:00.00") ? "" : "Bấm giờ " + t;
        }

        @Override String sample() { return "Bấm giờ 0:12.34"; }
    };

    /** La bàn: thanh ±90° quanh hướng nhìn, vạch mỗi 15°, chữ ở 8 hướng. */
    private static final String[] COMPASS = {"B", "ĐB", "Đ", "ĐN", "N", "TN", "T", "TB"};

    static final HudWidget DIRECTION = new HudWidget(Feature.DIRECTION, 0.5, 0.0) {
        @Override public int width(boolean p) { return 150; }
        @Override public int height(boolean p) { return 18; }

        @Override
        public void render(G g, int x, int y, boolean p) {
            LocalPlayer pl = player();
            // yaw của game: 0 = Nam, 90 = Tây → góc la bàn 0 = Bắc.
            double bearing = pl == null ? 0 : Mth.positiveModulo(pl.getYRot() + 180.0, 360.0);
            int w = width(p), cx = x + w / 2;
            box(g, x, y, w, 18);
            g.scissor(x, y, x + w, y + 18);
            for (int a = 0; a < 360; a += 15) {
                double off = Mth.wrapDegrees(a - bearing);
                if (Math.abs(off) > 92) {
                    continue;
                }
                int px = cx + (int) Math.round(off * (w / 2.0 - 6) / 90.0);
                if (a % 45 == 0) {
                    String s = COMPASS[a / 45];
                    g.text(font(), s, px - font().width(s) / 2, y + 2, a == 0 ? 0xFFFF7A7A : TEXT);
                } else {
                    g.fill(px, y + 4, px + 1, y + 8, MUTED);
                }
            }
            g.noScissor();
            String deg = String.valueOf((int) Math.round(bearing) % 360);
            g.fill(cx, y + 11, cx + 1, y + 13, TEXT);
            g.text(font(), deg, cx - font().width(deg) / 2, y + 10, MUTED);
        }
    };

    // ------------------------------------------------------- Module đợt 28/10/2026

    /** Phần còn phải hồi của vật phẩm (0..1); 1.21.1 tính theo Item, từ 1.21.2 theo nhóm hồi của ItemStack. */
    private static float cooldownLeft(LocalPlayer pl, ItemStack stack) {
        //? if >=1.21.2 {
        return pl.getCooldowns().getCooldownPercent(stack, 0f);
        //?} else {
        /*return pl.getCooldowns().getCooldownPercent(stack.getItem(), 0f);
        *///?}
    }

    static final HudWidget COOLDOWNS = new HudWidget(Feature.COOLDOWNS, 0.5, 0.62) {
        private final Memo<List<ItemStack>> memo = new Memo<>() {
            @Override List<ItemStack> compute(boolean p) { return build(p); }
        };

        List<ItemStack> items(boolean preview) {
            return memo.get(preview);
        }

        List<ItemStack> build(boolean preview) {
            List<ItemStack> out = new ArrayList<>();
            LocalPlayer pl = player();
            if (pl != null) {
                List<Item> seen = new ArrayList<>();
                var inv = pl.getInventory();
                int n = inv.getContainerSize();
                for (int i = 0; i <= n; i++) {
                    ItemStack st = i == n ? pl.getOffhandItem() : inv.getItem(i);
                    if (!st.isEmpty() && !seen.contains(st.getItem()) && cooldownLeft(pl, st) > 0) {
                        seen.add(st.getItem());
                        out.add(st);
                    }
                }
            }
            if (out.isEmpty() && preview) {
                out.add(new ItemStack(Items.ENDER_PEARL));
                out.add(new ItemStack(Items.SHIELD));
            }
            return out;
        }

        @Override public boolean visible() { return !items(false).isEmpty(); }
        @Override public int width(boolean p) { return Math.max(1, items(p).size()) * 20 + 2; }
        @Override public int height(boolean p) { return 24; }

        @Override
        public void render(G g, int x, int y, boolean p) {
            List<ItemStack> list = items(p);
            box(g, x, y, width(p), 24);
            for (int i = 0; i < list.size(); i++) {
                ItemStack st = list.get(i);
                int ix = x + 3 + i * 20;
                g.item(st, ix, y + 2);
                float left = player() == null || p ? 0.6f : cooldownLeft(player(), st);
                g.fill(ix, y + 20, ix + 16, y + 22, 0xFF333333);
                g.fill(ix, y + 20, ix + Math.round(16 * (1 - left)), y + 22, 0xFF6EE7A0);
            }
        }
    };

    static final HudWidget KNOCKBACK = new Line(Feature.KNOCKBACK, 0.0, 0.45) {
        @Override String compute() { return Modules.knockbackText(); }
        @Override String sample() { return "KB 2.9 khối · chạy khi đánh 8/10"; }
    };

    static final HudWidget TEAM_VIEW = new HudWidget(Feature.TEAM_VIEW, 1.0, 0.3) {
        private final Memo<List<String[]>> memo = new Memo<>() {
            @Override List<String[]> compute(boolean p) { return build(p); }
        };
        private List<String[]> widthOf;
        private int widthCache;

        List<String[]> rows(boolean preview) {
            return memo.get(preview);
        }

        List<String[]> build(boolean preview) {
            List<String[]> out = new ArrayList<>();
            LocalPlayer me = player();
            if (me != null && me.getTeam() != null && mc().level != null) {
                for (var other : mc().level.players()) {
                    if (other != me && other.getTeam() == me.getTeam() && out.size() < 8) {
                        out.add(new String[] {other.getName().getString(), (int) Math.ceil(other.getHealth()) + " máu",
                                Math.round(me.distanceTo(other)) + "m"});
                    }
                }
            }
            if (out.isEmpty() && preview) {
                out.add(new String[] {"Đồng đội 1", "20 máu", "12m"});
                out.add(new String[] {"Đồng đội 2", "7 máu", "40m"});
            }
            return out;
        }

        @Override public boolean visible() { return !rows(false).isEmpty(); }

        @Override
        public int width(boolean p) {
            List<String[]> rs = rows(p);
            if (rs != widthOf) {
                int w = 60;
                for (String[] r : rs) {
                    w = Math.max(w, font().width(r[0]) + font().width(r[1]) + font().width(r[2]) + 20);
                }
                widthCache = w;
                widthOf = rs;
            }
            return widthCache;
        }

        @Override public int height(boolean p) { return Math.max(1, rows(p).size()) * 10 + 4; }

        @Override
        public void render(G g, int x, int y, boolean p) {
            List<String[]> rs = rows(p);
            int w = width(p);
            box(g, x, y, w, height(p));
            for (int i = 0; i < rs.size(); i++) {
                String[] r = rs.get(i);
                int ry = y + 3 + i * 10;
                g.text(font(), r[0], x + 4, ry, TEXT);
                int dw = font().width(r[2]);
                g.text(font(), r[2], x + w - 4 - dw, ry, MUTED);
                g.text(font(), r[1], x + w - 10 - dw - font().width(r[1]), ry, 0xFFFF7A7A);
            }
        }
    };

    private static String modName(String namespace) {
        return FabricLoader.getInstance().getModContainer(namespace).map(m -> m.getMetadata().getName()).orElse(namespace);
    }

    /** Đang nhìn gì: {icon, tên, dòng phụ}; null = không nhìn vào khối / sinh vật nào. */
    private static Object[] lookTarget(boolean preview) {
        var hit = mc().hitResult;
        var level = mc().level;
        if (hit instanceof BlockHitResult bh && hit.getType() == HitResult.Type.BLOCK && level != null) {
            var state = level.getBlockState(bh.getBlockPos());
            String ns = BuiltInRegistries.BLOCK.getKey(state.getBlock()).getNamespace();
            return new Object[] {new ItemStack(state.getBlock()), state.getBlock().getName().getString(), modName(ns)};
        }
        if (hit instanceof EntityHitResult eh) {
            Entity e = eh.getEntity();
            String sub = e instanceof LivingEntity le
                    ? (int) Math.ceil(le.getHealth()) + " / " + (int) Math.ceil(le.getMaxHealth()) + " máu"
                    : modName(BuiltInRegistries.ENTITY_TYPE.getKey(e.getType()).getNamespace());
            return new Object[] {ItemStack.EMPTY, e.getDisplayName().getString(), sub};
        }
        return preview ? new Object[] {new ItemStack(Items.GRASS_BLOCK), "Khối cỏ", "Minecraft"} : null;
    }

    static final HudWidget WAILA = new HudWidget(Feature.WAILA, 0.5, 0.08) {
        // Khoá = kết quả nhắm hiện tại của game: đổi mục tiêu thì dựng lại ngay, còn cùng mục tiêu thì dựng tối đa một lần mỗi tick
        // (lookTarget tra tên mod + dịch tên khối, trước đây chạy 3 lần mỗi khung hình).
        private final Memo<Object[]> memo = new Memo<>() {
            @Override Object[] compute(boolean p) { return lookTarget(p); }
        };
        private Object[] widthOf;
        private int widthCache;

        private Object[] target(boolean preview) {
            return memo.get(preview, mc().hitResult);
        }

        @Override public boolean visible() { return target(false) != null; }

        @Override
        public int width(boolean p) {
            Object[] t = target(p);
            if (t == null) {
                return 60;
            }
            if (t != widthOf) {
                widthCache = Math.max(font().width((String) t[1]), font().width((String) t[2])) + 28;
                widthOf = t;
            }
            return widthCache;
        }

        @Override public int height(boolean p) { return 24; }

        @Override
        public void render(G g, int x, int y, boolean p) {
            Object[] t = target(p);
            if (t == null) {
                return;
            }
            box(g, x, y, width(p), 24);
            ItemStack icon = (ItemStack) t[0];
            int tx = x + 4;
            if (!icon.isEmpty()) {
                g.item(icon, x + 4, y + 4);
                tx = x + 24;
            }
            g.text(font(), (String) t[1], tx, y + 3, TEXT);
            g.text(font(), (String) t[2], tx, y + 13, MUTED);
        }
    };

    static final HudWidget LIGHT_LEVEL = new HudWidget(Feature.LIGHT_LEVEL, 0.0, 0.5) {
        private final Memo<int[]> lightMemo = new Memo<>() {
            @Override int[] compute(boolean p) { return measure(); }
        };
        private final Memo<String> textMemo = new Memo<>() {
            @Override String compute(boolean p) {
                int[] l = light();
                return "Sáng " + l[0] + " · trời " + l[1];
            }
        };

        int[] light() {
            return lightMemo.get(false);
        }

        int[] measure() {
            LocalPlayer pl = player();
            if (pl == null || mc().level == null) {
                return new int[] {7, 15};
            }
            BlockPos pos = pl.blockPosition();
            return new int[] {mc().level.getBrightness(LightLayer.BLOCK, pos), mc().level.getBrightness(LightLayer.SKY, pos)};
        }

        String text() {
            return textMemo.get(false);
        }

        @Override public int width(boolean p) { return textBoxWidth(text()); }
        @Override public int height(boolean p) { return 13; }

        @Override
        public void render(G g, int x, int y, boolean p) {
            String s = text();
            box(g, x, y, textBoxWidth(s), 13);
            // Quái sinh ra ở chỗ ánh sáng khối = 0 (từ 1.18) → chữ đỏ.
            g.text(font(), s, x + 4, y + 3, light()[0] == 0 ? 0xFFFF7A7A : TEXT);
        }
    };

    static final HudWidget INVENTORY_HUD = new HudWidget(Feature.INVENTORY_HUD, 1.0, 1.0) {
        @Override public int width(boolean p) { return 9 * 18 + 4; }
        @Override public int height(boolean p) { return 3 * 18 + 4; }

        @Override
        public void render(G g, int x, int y, boolean p) {
            box(g, x, y, width(p), height(p));
            LocalPlayer pl = player();
            for (int i = 0; i < 27; i++) {
                int sx = x + 2 + (i % 9) * 18, sy = y + 2 + (i / 9) * 18;
                g.fill(sx, sy, sx + 17, sy + 17, 0x30FFFFFF);
                ItemStack st = pl == null ? ItemStack.EMPTY : pl.getInventory().getItem(9 + i);
                if (!st.isEmpty()) {
                    g.item(st, sx, sy);
                    g.itemDecorations(font(), st, sx, sy);
                }
            }
        }
    };

    static final HudWidget MINIMAP = new HudWidget(Feature.MINIMAP, 1.0, 0.06) {
        private int lastBx = Integer.MIN_VALUE, lastBz = Integer.MIN_VALUE;
        private String lastCoords = "";

        @Override public int width(boolean p) { return 98; }
        @Override public int height(boolean p) { return 108; }

        @Override
        public void render(G g, int x, int y, boolean p) {
            Minimap.render(g, x + 1, y + 1, 96, p);
            // Hướng Bắc ở trên; dưới bản đồ là toạ độ.
            g.text(font(), "B", x + 49 - font().width("B") / 2, y + 2, 0xFFFF7A7A);
            LocalPlayer pl = player();
            String c = "120, -35";
            if (pl != null) {
                if (pl.getBlockX() != lastBx || pl.getBlockZ() != lastBz) {
                    lastBx = pl.getBlockX();
                    lastBz = pl.getBlockZ();
                    lastCoords = lastBx + ", " + lastBz;
                }
                c = lastCoords;
            }
            g.text(font(), c, x + 49 - font().width(c) / 2, y + 99, MUTED);
        }
    };

    static final HudWidget MEDIA = new HudWidget(Feature.MEDIA_PLAYER, 0.0, 0.7) {
        private final Memo<String[]> memo = new Memo<>() {
            @Override String[] compute(boolean p) { return build(p); }
        };
        private String[] widthOf;
        private int widthCache;

        String[] lines(boolean preview) {
            return memo.get(preview);
        }

        String[] build(boolean preview) {
            if (!Media.mediaActive) {
                return preview ? new String[] {"Đang phát: Tên bài hát", "Ca sĩ · Spotify"} : null;
            }
            String sub = Media.artist.isEmpty() ? Media.app : Media.app.isEmpty() ? Media.artist : Media.artist + " · " + Media.app;
            return new String[] {(Media.mediaPlaying ? "Đang phát: " : "Tạm dừng: ") + Media.title, sub};
        }

        @Override public boolean visible() { return lines(false) != null; }

        @Override
        public int width(boolean p) {
            String[] l = lines(p);
            if (l == null) {
                return 60;
            }
            if (l != widthOf) {
                widthCache = Math.min(220, Math.max(font().width(l[0]), font().width(l[1])) + 8);
                widthOf = l;
            }
            return widthCache;
        }

        @Override public int height(boolean p) { return 24; }

        @Override
        public void render(G g, int x, int y, boolean p) {
            String[] l = lines(p);
            if (l == null) {
                return;
            }
            int w = width(p);
            box(g, x, y, w, 24);
            g.text(font(), Ui.ellipsize(l[0], w - 8), x + 4, y + 3, TEXT);
            g.text(font(), Ui.ellipsize(l[1], w - 8), x + 4, y + 13, MUTED);
        }
    };

    static final HudWidget RADIO = new Line(Feature.RADIO, 0.0, 0.78) {
        @Override String compute() {
            return switch (Media.radioStatus) {
                case "playing" -> "Radio: " + Media.radioName;
                case "loading" -> "Radio: đang mở " + Media.radioName;
                default -> "";
            };
        }

        @Override String sample() { return "Radio: Lofi Girl"; }
    };

    public static final List<HudWidget> ALL = List.of(FPS, CPS, PING, CLOCK, COORDS, KEYSTROKES, ARMOR, POTIONS, SPRINT,
            PVP_ITEMS, TOTEM_POPS, COMBO, REACH, FOOD, SERVER_IP, MEMORY, FPS_DIAG, SPEED, DAY_COUNTER, PACK_DISPLAY, STOPWATCH, DIRECTION,
            COOLDOWNS, KNOCKBACK, TEAM_VIEW, WAILA, LIGHT_LEVEL, INVENTORY_HUD, MINIMAP, MEDIA, RADIO);
}
