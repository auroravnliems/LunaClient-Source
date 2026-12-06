package net.asgmc.lunaclient;

import net.asgmc.lunaclient.compat.Mc;
import net.asgmc.lunaclient.features.Feature;
import net.asgmc.lunaclient.features.Features;
import net.asgmc.lunaclient.features.ModSettings;
import net.asgmc.lunaclient.screen.HudEditorScreen;
import net.asgmc.lunaclient.screen.LunaOverlayScreen;
import net.asgmc.lunaclient.screen.ModMenuScreen;
import net.minecraft.client.CameraType;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Screenshot;
import net.minecraft.client.gui.screens.ConnectScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.multiplayer.JoinMultiplayerScreen;
import net.minecraft.client.gui.screens.worldselection.SelectWorldScreen;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.multiplayer.resolver.ServerAddress;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.player.Player;

/**
 * Chỉ dùng khi phát triển: chạy game với {@code -Dlunaclient.devshot=true} thì mod tự chụp
 * màn hình chính và màn hình Multiplayer vào thư mục screenshots/ rồi thoát game,
 * để kiểm tra giao diện tự động mà không cần người bấm.
 */
public final class DevShot {
    private DevShot() {}

    private static final boolean ENABLED = Boolean.getBoolean("lunaclient.devshot");
    /** Tuỳ chọn: {@code -Dlunaclient.devshot.join=127.0.0.1:25599} để vào thử một server rồi chụp bảng Tab. */
    private static final String JOIN = System.getProperty("lunaclient.devshot.join", "");
    /** Tuỳ chọn: {@code -Dlunaclient.devshot.peer=aurora} = client "bạn chơi" chỉ vào server đeo cape đó và đứng yên
     *  (để client chính chụp được cape của người khác qua dịch vụ huy hiệu). */
    private static final String PEER = System.getProperty("lunaclient.devshot.peer", "");
    /** {@code -Dlunaclient.devshot.world=true}: tạo thế giới phẳng chơi đơn (có lệnh) thay cho vào server (devrun --world). */
    private static final boolean WORLD = Boolean.getBoolean("lunaclient.devshot.world");
    /** {@code -Dlunaclient.devshot.auditonly=true}: chỉ kiểm toán mixin rồi thoát (devrun --audit). */
    private static final boolean AUDIT_ONLY = Boolean.getBoolean("lunaclient.devshot.auditonly");
    private static boolean joining;
    /** Không vào server: chụp các menu của mod ngay trên nền màn hình chính. */
    private static boolean menusOnly;
    private static int menuTicks;
    private static int worldTicks;
    private static int titleTicks;
    private static int mpTicks;
    private static boolean titleDone;
    private static boolean mpDone;

    private static void grab(String name) {
        Minecraft mc = Minecraft.getInstance();
        //? if >=1.21.6 {
        Screenshot.grab(mc.gameDirectory, name, Mc.mainTarget(), 1,
                msg -> LunaClientMod.LOGGER.info("DevShot: {} → {}", name, msg.getString()));
        //?} else {
        /*Screenshot.grab(mc.gameDirectory, name, Mc.mainTarget(),
                msg -> LunaClientMod.LOGGER.info("DevShot: {} → {}", name, msg.getString()));
        *///?}
    }

    /** Ảnh chụp "title-back": giả rê chuột vào mục thứ 2 của cột menu phải để chụp thẻ chi tiết trượt ra. */
    public static int titleHover() {
        return ENABLED && titleTicks >= 70 && !titleDone ? 1 : -1;
    }

    public static void onTitleTick(Screen title) {
        if (!ENABLED || titleDone) {
            return;
        }
        // Còn màn nạp tài nguyên (máy chậm) thì chưa đếm — không thì chụp trúng logo Mojang.
        if (Mc.overlay() != null && titleTicks > 1) {
            return;
        }
        if (++titleTicks == 1) {
            audit();
            if (AUDIT_ONLY) {
                Minecraft.getInstance().stop();
                return;
            }
        }
        if (titleTicks == 40 && !reloadAsked) {
            // Tải lại tài nguyên một lần để chụp màn hình tải Luna có chữ (lần mở game font chưa nạp).
            reloadAsked = true;
            Minecraft.getInstance().reloadResourcePacks();
            return;
        }
        if (titleTicks == 60) {
            grab("lunaclient-title.png");
        } else if (titleTicks == 62) {
            // Mở Chơi đơn rồi thoát ngay (onClientTick bấm "quay lại" sau 2 tick) → chụp lại màn hình chính.
            backTicks = 1;
            Mc.setScreen(new SelectWorldScreen(title));
        } else if (titleTicks == 80) {
            grab("lunaclient-title-back.png");
        } else if (titleTicks == 90) {
            titleDone = true;
            Mc.setScreen(new JoinMultiplayerScreen(title));
        }
    }

    /**
     * Ép áp mọi mixin ngay (bình thường lớp đích chỉ nạp khi cần): mixin sai đích ở bản game này sẽ báo lỗi ngay,
     * không phải đợi tới lúc vào thế giới / mở đúng màn hình. Dùng để thử mod trên từng bản Minecraft.
     */
    private static void audit() {
        try {
            org.spongepowered.asm.mixin.MixinEnvironment.getCurrentEnvironment().audit();
            LunaClientMod.LOGGER.info("DevShot: mixin audit OK ({})", net.asgmc.lunaclient.compat.Screens.gameVersion());
        } catch (Throwable t) {
            LunaClientMod.LOGGER.error("DevShot: mixin audit LỖI", t);
        }
    }

    /** Đếm tick khi đang ở màn hình Chơi đơn của bước thử "thoát ra đột ngột". */
    private static int backTicks;

    public static void onMultiplayerTick() {
        if (!ENABLED || !titleDone || mpDone) {
            return;
        }
        // Chờ ping server xong để thấy MOTD/số người chơi.
        if (++mpTicks == 120) {
            grab("lunaclient-multiplayer.png");
            // Kiểm lỗi "hỏi tải pack mỗi lần vào": nút vào server của client phải lấy lựa chọn pack đã lưu trong servers.dat.
            for (LunaConfig.Server s : Pins.servers()) {
                LunaClientMod.LOGGER.info("DevShot: pack status {} = {}", s.address, Pins.saved(s.name, s.address).getResourcePackStatus());
            }
        } else if (mpTicks == 140) {
            mpDone = true;
            Minecraft mc = Minecraft.getInstance();
            if (WORLD) {
                joining = true;
                // Không tạo thế giới trong lúc màn hình đang tick: doWorldLoad tự chạy tick lồng bên trong → để cuối tick client.
                pendingWorld = true;
            } else if (JOIN.isBlank()) {
                menusOnly = true;
            } else {
                joining = true;
                ServerData data = new ServerData("DevShot", JOIN, ServerData.Type.OTHER);
                ConnectScreen.startConnecting(Mc.screen(), mc, ServerAddress.parseString(JOIN), data, false, null);
            }
        }
    }

    private static boolean pendingWorld;

    /** Màn hình tải Luna: mixin báo tiến độ mỗi khung; chụp ở tick kế tiếp (lúc đó đích vẽ là khung đã vẽ xong). */
    private static volatile float loadingProgress = -1f;
    private static volatile float loadingAlpha;
    private static boolean loadingShot, reloadAsked, reloadShot;

    public static void onLoadingFrame(float alpha, float progress) {
        if (ENABLED) {
            loadingAlpha = alpha;
            loadingProgress = progress;
        }
    }

    /** Chụp màn hình tải lúc mở game, rồi một lần nữa khi tải lại tài nguyên (đã có chữ). */
    private static void loadingShots() {
        // Chỉ chụp khi màn hình tải hiện rõ hẳn (tải lại thì hiện dần 0,5 s, tải xong mờ đi).
        if (Mc.overlay() == null || loadingAlpha < 0.99f || loadingProgress < (loadingShot ? 0.05f : 0.3f)) {
            return;
        }
        if (!loadingShot) {
            loadingShot = true;
            loadingProgress = -1f;
            grab("lunaclient-loading.png");
        } else if (reloadAsked && !reloadShot) {
            reloadShot = true;
            grab("lunaclient-loading-reload.png");
        }
    }

    /** Thế giới phẳng, sáng tạo, hoà bình, cho phép lệnh (chỉ viết cho 1.21.11; bản khác báo không hỗ trợ). */
    private static void createWorld(Minecraft mc) {
        //? if >=1.21.11 <26.1 {
        var data = net.minecraft.world.level.WorldDataConfiguration.DEFAULT;
        var settings = new net.minecraft.world.level.LevelSettings("DevShot " + System.currentTimeMillis(),
                net.minecraft.world.level.GameType.CREATIVE, false, net.minecraft.world.Difficulty.PEACEFUL, true,
                new net.minecraft.world.level.gamerules.GameRules(data.enabledFeatures()), data);
        mc.createWorldOpenFlows().createFreshLevel(settings.levelName(), settings,
                new net.minecraft.world.level.levelgen.WorldOptions(20261028L, false, false),
                net.minecraft.world.level.levelgen.presets.WorldPresets::createFlatWorldDimensions, Mc.screen());
        //?} else {
        /*LunaClientMod.LOGGER.warn("DevShot: --world chỉ viết cho 1.21.11");
        mc.stop();
        *///?}
    }

    /** FPS lấy mẫu mỗi giây trong lúc đo (bình thường / đang zoom + cuộn). */
    private static final java.util.List<Integer> fpsNormal = new java.util.ArrayList<>();
    private static final java.util.List<Integer> fpsZoom = new java.util.ArrayList<>();

    private static double avg(java.util.List<Integer> l) {
        return l.stream().mapToInt(Integer::intValue).average().orElse(0);
    }

    private static void cmd(Minecraft mc, String command) {
        if (mc.player != null) {
            mc.player.connection.sendCommand(command);
        }
    }

    private static <T extends Entity> T nearest(Minecraft mc, Class<T> type) {
        T best = null;
        double bd = Double.MAX_VALUE;
        for (Entity e : mc.level.entitiesForRendering()) {
            if (type.isInstance(e)) {
                double d = e.distanceToSqr(mc.player);
                if (d < bd) {
                    bd = d;
                    best = type.cast(e);
                }
            }
        }
        return best;
    }

    private static Player otherPlayer(Minecraft mc) {
        for (Player p : mc.level.players()) {
            if (p != mc.player) {
                return p;
            }
        }
        return null;
    }

    /** Quay người chơi về hướng (dx, dz) trên mặt phẳng. */
    private static void face(Player p, double dx, double dz) {
        float yaw = (float) Math.toDegrees(Math.atan2(-dx, dz));
        p.setYRot(yaw);
        p.setYHeadRot(yaw);
        p.setYBodyRot(yaw);
        p.setXRot(10f);
    }

    /** Gọi mỗi tick của client: khi đã vào thế giới thì giữ phím Tab, chờ huy hiệu cập nhật rồi chụp. */
    public static void onClientTick() {
        Minecraft mc = Minecraft.getInstance();
        if (pendingWorld) {
            pendingWorld = false;
            createWorld(mc);
            return;
        }
        if (ENABLED) {
            loadingShots();
        }
        if (ENABLED && backTicks > 0) {
            backTicks++;
            String name = Mc.screen() == null ? "null" : Mc.screen().getClass().getName();
            if (backTicks == 4) {
                LunaClientMod.LOGGER.info("DevShot: thoát đột ngột từ {}", name);
                if (Mc.screen() != null) {
                    Mc.screen().onClose();
                }
            } else if (backTicks == 6) {
                LunaClientMod.LOGGER.info("DevShot: sau khi thoát đang ở {}", name);
            } else if (backTicks == 30) {
                grab("lunaclient-after-back.png");
                backTicks = 0;
            }
        }
        if (ENABLED && menusOnly) {
            switch (++menuTicks) {
                case 1 -> Mc.setScreen(new ModMenuScreen(null));
                case 15 -> grab("lunaclient-modmenu.png");
                case 18 -> Mc.setScreen(new ModMenuScreen(null, ModMenuScreen.Tab.SETTINGS));
                case 30 -> grab("lunaclient-modsettings.png");
                case 33 -> Mc.setScreen(new LunaOverlayScreen());
                case 45 -> grab("lunaclient-overlay.png");
                case 48 -> Mc.setScreen(new ModMenuScreen(null, ModMenuScreen.Tab.CAPE));
                case 60 -> grab("lunaclient-capemenu.png");
                case 62 -> Mc.setScreen(new ModMenuScreen(null).pvpFilter());
                case 74 -> grab("lunaclient-pvpmenu.png");
                case 76 -> Mc.setScreen(new ModMenuScreen(null).editing(Feature.CROSSHAIR));
                case 88 -> grab("lunaclient-pvp-option.png");
                case 90 -> {
                    Mc.setScreen(null);
                    // Giả lập launcher báo có bản mới trong lúc đang chơi.
                    try {
                        java.nio.file.Files.writeString(
                                net.fabricmc.loader.api.FabricLoader.getInstance().getConfigDir().resolve("lunaclient-update.json"),
                                "{\"version\":\"9.9.9\",\"title\":\"Thử thông báo cập nhật\"}");
                    } catch (java.io.IOException e) {
                        LunaClientMod.LOGGER.warn("DevShot: không ghi được file thông báo: {}", e.toString());
                    }
                }
                case 215 -> grab("lunaclient-update-toast.png");
                case 220 -> {
                    LunaClientMod.LOGGER.info("DevShot: xong (menu trên màn hình chính), thoát game");
                    mc.stop();
                }
                default -> {}
            }
            return;
        }
        if (!ENABLED || !joining || mc.level == null) {
            return;
        }
        worldTicks++;
        if (!PEER.isBlank()) {
            // Client phụ: đeo cape, đứng yên đủ lâu cho client chính chụp rồi tự thoát.
            if (worldTicks == 1) {
                Capes.select(Capes.Cape.byId(PEER));
            } else if (worldTicks >= 40) {
                // Đi tới cách client chính ~4 block rồi quay lưng lại để nó chụp được cape.
                Player other = otherPlayer(mc);
                if (other != null) {
                    double dx = other.getX() - mc.player.getX(), dz = other.getZ() - mc.player.getZ();
                    boolean far = dx * dx + dz * dz > 16;
                    face(mc.player, far ? dx : -dx, far ? dz : -dz);
                    mc.options.keyUp.setDown(far);
                }
            }
            if (worldTicks == 6000) {
                mc.stop();
            }
            return;
        }
        if (worldTicks == 1) {
            // Bật hết tính năng (chỉ trong bộ nhớ) để chụp đủ; hai module đổi resource pack (tải lại tài nguyên) để sau.
            for (Feature f : Feature.values()) {
                ModSettings.get().setEnabled(f, f != Feature.GLINT_COLOR && f != Feature.LUNA_SKY && f != Feature.MOTION_BLUR);
            }
        }
        switch (worldTicks) {
            case 100 -> grab("lunaclient-hud.png");
            case 105 -> Mc.setScreen(new LunaOverlayScreen());
            case 120 -> grab("lunaclient-overlay.png");
            case 125 -> Mc.setScreen(new ModMenuScreen(null));
            case 138 -> grab("lunaclient-modmenu.png");
            case 141 -> Mc.setScreen(new ModMenuScreen(null, ModMenuScreen.Tab.SETTINGS));
            case 148 -> grab("lunaclient-modsettings.png");
            case 150 -> Mc.setScreen(new HudEditorScreen(null));
            case 180 -> grab("lunaclient-hudeditor.png");
            case 190 -> {
                Mc.setScreen(null);
                Features.zoomKey.setDown(true);
            }
            case 220 -> grab("lunaclient-zoom.png");
            case 230 -> {
                Features.zoomKey.setDown(false);
                Features.freelookKey.setDown(true);
            }
            case 240 -> Features.freelookTurn(900, -150);
            case 260 -> grab("lunaclient-freelook.png");
            case 270 -> Features.freelookKey.setDown(false);
            // Cape của chính mình, nhìn từ sau lưng (góc 3).
            case 280 -> {
                Capes.select(Capes.Cape.MOON);
                mc.options.setCameraType(CameraType.THIRD_PERSON_BACK);
            }
            case 310 -> grab("lunaclient-cape-moon.png");
            case 315 -> Capes.select(Capes.Cape.AURORA);
            case 340 -> grab("lunaclient-cape-aurora.png");
            case 345 -> mc.options.setCameraType(CameraType.THIRD_PERSON_FRONT);
            case 365 -> grab("lunaclient-cape-front.png");
            case 370 -> {
                mc.options.setCameraType(CameraType.FIRST_PERSON);
                Mc.setScreen(new ModMenuScreen(null, ModMenuScreen.Tab.CAPE));
            }
            case 385 -> grab("lunaclient-capemenu.png");
            case 390 -> Mc.setScreen(null);
            // PvP (cần quyền OP trên server thử): đồ PvP, đánh zombie lấy combo/reach, lửa, nổ Totem, máu trên tên.
            case 395 -> {
                cmd(mc, "gamemode survival");
                cmd(mc, "difficulty easy");
                cmd(mc, "clear @s");
                cmd(mc, "give @s totem_of_undying 3");
                cmd(mc, "give @s golden_apple 12");
                cmd(mc, "give @s ender_pearl 16");
                cmd(mc, "give @s end_crystal 64");
                cmd(mc, "give @s obsidian 64");
                cmd(mc, "item replace entity @s weapon.offhand with totem_of_undying");
                cmd(mc, "effect give @s resistance 30 0 true");
            }
            case 400 -> {
                cmd(mc, "summon zombie ^ ^ ^2.6 {NoAI:1b,Silent:1b,PersistenceRequired:1b,attributes:[{id:\"minecraft:max_health\",base:500}],Health:500f}");
                cmd(mc, "summon mannequin ^1.5 ^ ^4 {CustomName:\"Doi_Thu\",CustomNameVisible:1b}");
            }
            case 410, 422, 434, 446 -> {
                Entity z = nearest(mc, net.minecraft.world.entity.monster.zombie.Zombie.class);
                if (z != null) {
                    face(mc.player, z.getX() - mc.player.getX(), z.getZ() - mc.player.getZ());
                    mc.player.setXRot(10f);
                    mc.gameMode.attack(mc.player, z);
                    //? if <26.3
                    mc.player.swing(net.minecraft.world.InteractionHand.MAIN_HAND);
                }
            }
            case 452 -> grab("lunaclient-pvp-hud.png");
            case 455 -> cmd(mc, "setblock ~ ~ ~ fire");
            case 470 -> grab("lunaclient-pvp-fire.png");
            case 472 -> {
                cmd(mc, "setblock ~ ~ ~ air");
                cmd(mc, "effect clear @s");
                cmd(mc, "damage @s 1000 generic");
            }
            case 478 -> grab("lunaclient-pvp-totem.png");
            case 500 -> {
                // Mannequin (1.21.9+) mang tên để thử "Máu trên tên"; bản cũ nhìn người chơi gần nhất.
                //? if >=1.21.9 {
                Entity m = nearest(mc, net.minecraft.world.entity.decoration.Mannequin.class);
                //?} else {
                /*Entity m = nearest(mc, net.minecraft.world.entity.player.Player.class);
                *///?}
                if (m != null) {
                    face(mc.player, m.getX() - mc.player.getX(), m.getZ() - mc.player.getZ());
                    mc.player.setXRot(0f);
                }
            }
            case 510 -> grab("lunaclient-pvp-nametag.png");
            case 515 -> {
                cmd(mc, "kill @e[type=zombie]");
                cmd(mc, "kill @e[type=mannequin]");
            }
            // Cape của người khác (client phụ chạy với --peer): bỏ cape mình, nhìn từ sau lưng.
            case 560 -> {
                Capes.select(null);
                mc.options.setCameraType(CameraType.THIRD_PERSON_BACK);
            }
            case 570, 585 -> {
                Player other = otherPlayer(mc);
                if (other != null) {
                    face(mc.player, other.getX() - mc.player.getX(), other.getZ() - mc.player.getZ());
                }
            }
            case 600 -> grab("lunaclient-cape-peer.png");
            case 605 -> mc.options.setCameraType(CameraType.FIRST_PERSON);
            default -> {}
        }
        if (worldTicks > 890 && worldTicks <= 1010 && worldTicks % 20 == 0) {
            fpsNormal.add(mc.getFps());
        }
        if (worldTicks > 1010 && worldTicks < 1150) {
            Features.onScroll(worldTicks % 2 == 0 ? 1 : -1);
            if (worldTicks % 20 == 0 && worldTicks > 1030) {
                fpsZoom.add(mc.getFps());
            }
        }
        if (worldTicks > 1330 && worldTicks <= 1342) {
            mc.player.setYRot(mc.player.getYRot() + 12f);
        }
        if (worldTicks > 610 && worldTicks < 645) {
            mc.options.keyPlayerList.setDown(true);
        }
        // Huy hiệu: heartbeat sau 5 giây, tra cứu mỗi 15 giây → đợi ~30 giây.
        if (worldTicks == 640) {
            grab("lunaclient-tab.png");
        }
        switch (worldTicks) {
            // Tính năng thêm (HUD thông tin, tâm ngắm, bảng điểm, chat, waypoint, đổi giờ / thời tiết, tên mình, viền khối, màu trúng đòn).
            case 645 -> {
                mc.options.keyPlayerList.setDown(false);
                cmd(mc, "time set 14000");
                cmd(mc, "weather thunder");
                cmd(mc, "scoreboard objectives add luna dummy \"Luna Network\"");
                cmd(mc, "scoreboard objectives setdisplay sidebar luna");
                cmd(mc, "scoreboard players set LunaTest luna 42");
                cmd(mc, "scoreboard players set Doi_Thu luna 7");
                net.asgmc.lunaclient.features.Extras.toggleStopwatch();
            }
            case 650, 652, 654 -> cmd(mc, "say Xin chào");
            case 656 -> mc.player.connection.sendChat("chat thử mặt người chơi");
            case 660 -> net.asgmc.lunaclient.features.Waypoints.addHere(mc);
            case 662 -> cmd(mc, "tp @s ~8 ~ ~12");
            case 670 -> {
                var list = net.asgmc.lunaclient.features.Waypoints.current();
                if (!list.isEmpty()) {
                    var w = list.get(list.size() - 1);
                    face(mc.player, w.x + 0.5 - mc.player.getX(), w.z + 0.5 - mc.player.getZ());
                    mc.player.setXRot(5f);
                }
            }
            case 690 -> grab("lunaclient-extras-hud.png");
            case 695 -> mc.options.setCameraType(CameraType.THIRD_PERSON_BACK);
            case 712 -> grab("lunaclient-extras-nametag.png");
            case 715 -> {
                mc.options.setCameraType(CameraType.FIRST_PERSON);
                mc.player.setXRot(55f);
            }
            case 730 -> grab("lunaclient-extras-outline.png");
            case 731 -> mc.player.setXRot(0f);
            case 736 -> {
                cmd(mc, "summon zombie ^ ^ ^2.4 {NoAI:1b,Silent:1b,PersistenceRequired:1b,attributes:[{id:\"minecraft:max_health\",base:500}],Health:500f}");
            }
            case 748 -> {
                Entity z = nearest(mc, net.minecraft.world.entity.monster.zombie.Zombie.class);
                if (z != null) {
                    face(mc.player, z.getX() - mc.player.getX(), z.getZ() - mc.player.getZ());
                    mc.gameMode.attack(mc.player, z);
                    //? if <26.3
                    mc.player.swing(net.minecraft.world.InteractionHand.MAIN_HAND);
                }
            }
            case 751 -> grab("lunaclient-extras-hitcolor.png");
            case 755 -> {
                cmd(mc, "kill @e[type=zombie]");
                cmd(mc, "scoreboard objectives remove luna");
            }
            // Module đợt 28/10/2026: bản đồ nhỏ, đang nhìn gì, hồi chiêu, mức sáng, túi đồ, vật phẩm rơi, máu thấp, Rewind…
            case 760 -> {
                cmd(mc, "difficulty peaceful");
                cmd(mc, "time set 6000");
                cmd(mc, "weather clear");
                cmd(mc, "gamemode survival");
                cmd(mc, "kill @e[type=item]");
                cmd(mc, "clear @s");
                cmd(mc, "item replace entity @s weapon.mainhand with ender_pearl 4");
                cmd(mc, "give @s cobblestone 64");
                cmd(mc, "give @s golden_apple 5");
                cmd(mc, "give @s oak_planks 32");
                cmd(mc, "setblock ^ ^1 ^3 diamond_block");
                cmd(mc, "summon item ^1 ^ ^2 {Item:{id:\"diamond_sword\",count:1}}");
                cmd(mc, "summon item ^-1 ^ ^2 {Item:{id:\"golden_apple\",count:3}}");
                cmd(mc, "summon item ^ ^ ^1.5 {Item:{id:\"oak_log\",count:1}}");
                mc.player.setXRot(0f);
            }
            case 772 -> mc.gameMode.useItem(mc.player, net.minecraft.world.InteractionHand.MAIN_HAND);
            case 776 -> grab("lunaclient-modules-hud.png");
            case 778 -> mc.player.setXRot(45f);
            case 790 -> grab("lunaclient-modules-items.png");
            case 792 -> {
                mc.player.setXRot(0f);
                cmd(mc, "effect clear @s");
                cmd(mc, "damage @s 15 generic");
            }
            case 800 -> grab("lunaclient-modules-lowhp.png");
            case 802 -> {
                cmd(mc, "effect give @s instant_health 1 5");
                net.asgmc.lunaclient.features.Rewind.saveNow();
            }
            case 840 -> grab("lunaclient-rewind.png");
            case 845 -> Mc.setScreen(new net.asgmc.lunaclient.screen.QuickplayScreen(null));
            case 855 -> grab("lunaclient-quickplay.png");
            case 858 -> Mc.setScreen(new net.asgmc.lunaclient.screen.RadioScreen(null));
            case 868 -> grab("lunaclient-radio.png");
            case 870 -> Mc.setScreen(new ModMenuScreen(null).editing(Feature.MEDIA_PLAYER));
            case 880 -> grab("lunaclient-media-option.png");
            // Đo FPS: 6 giây bình thường rồi 6 giây giữ zoom + cuộn chỉnh mức zoom liên tục (trước đây mỗi nấc cuộn ghi file).
            case 882 -> Mc.setScreen(null);
            case 1010 -> Features.zoomKey.setDown(true);
            case 1150 -> {
                Features.zoomKey.setDown(false);
                LunaClientMod.LOGGER.info("DevShot: FPS bình thường {} (mẫu {}), khi zoom + cuộn {} (mẫu {})",
                        String.format(java.util.Locale.ROOT, "%.1f", avg(fpsNormal)), fpsNormal,
                        String.format(java.util.Locale.ROOT, "%.1f", avg(fpsZoom)), fpsZoom);
                // Đối chứng: kiếm phù phép với ánh gốc của game trước khi bật pack.
                cmd(mc, "item replace entity @s weapon.mainhand with diamond_sword[enchantments={sharpness:1}]");
                ModSettings.get().setEnabled(Feature.CHUNK_BORDERS, false);
            }
            case 1170 -> grab("lunaclient-glint-vanilla.png");
            case 1172 -> {
                // Màu ánh phù phép + Bầu trời Luna (tải lại tài nguyên): cầm kiếm phù phép, ban đêm, nhìn lên trời.
                ModSettings.get().setEnabled(Feature.GLINT_COLOR, true);
                ModSettings.get().setEnabled(Feature.LUNA_SKY, true);
                ModSettings.get().setEnabled(Feature.TIME_CHANGER, false);
                cmd(mc, "item replace entity @s weapon.mainhand with diamond_sword[enchantments={sharpness:1}]");
                cmd(mc, "time set 18000");
            }
            case 1300 -> mc.player.setXRot(-85f);
            case 1310 -> grab("lunaclient-sky.png");
            case 1312 -> mc.player.setXRot(10f);
            case 1320 -> grab("lunaclient-glint.png");
            // Motion blur: quay nhanh camera rồi chụp giữa lúc quay.
            case 1322 -> ModSettings.get().setEnabled(Feature.MOTION_BLUR, true);
            case 1342 -> grab("lunaclient-motionblur.png");
            // Skin 3D: nhìn mặt trước nhân vật, bật rồi tắt module.
            case 1344 -> {
                ModSettings.get().setEnabled(Feature.MOTION_BLUR, false);
                cmd(mc, "time set 6000");
                mc.options.setCameraType(CameraType.THIRD_PERSON_FRONT);
                mc.player.setXRot(15f);
                LunaClientMod.LOGGER.info("DevShot: 3D Skin Layers {}", net.asgmc.lunaclient.features.Skin3D.available() ? "có" : "KHÔNG có");
            }
            case 1360 -> grab("lunaclient-skin3d-on.png");
            case 1362 -> ModSettings.get().setEnabled(Feature.SKIN_3D, false);
            case 1372 -> grab("lunaclient-skin3d-off.png");
            // Giảm hạt hiệu ứng (features/Lod): "bão hạt" ép hiện như MythicMobs — 3000 hạt trước mặt ở 30 khối +
            // 3000 hạt sau lưng ở 30 khối; ghi số hạt sống/bị bỏ và chụp ô Chẩn đoán FPS.
            case 1374 -> {
                mc.options.setCameraType(CameraType.FIRST_PERSON);
                mc.player.setXRot(0f);
                ModSettings.get().setEnabled(Feature.FPS_DIAG, true);
                net.minecraft.world.phys.Vec3 look = mc.player.getViewVector(1f);
                cmd(mc, "particle minecraft:flame ^ ^1 ^30 2 2 2 0.02 3000 force");
                cmd(mc, "particle minecraft:crit ^ ^1 ^-30 2 2 2 0.02 3000 force");
                cmd(mc, "particle minecraft:end_rod ^ ^1 ^5 1 1 1 0.01 400 force");
                LunaClientMod.LOGGER.info("DevShot: bão hạt — hướng nhìn {}", look);
            }
            case 1380 -> LunaClientMod.LOGGER.info("DevShot: hạt sau bão — {}", net.asgmc.lunaclient.features.Lod.diagnostics(mc));
            case 1384 -> grab("lunaclient-particles-lod.png");
            // Cosmetics từ máy chủ (RemoteCosmetics): cần --badge trỏ tới badge-api có tài khoản đang mặc cape cho người chơi thử.
            case 1385 -> {
                // Thế giới thử ban đêm có quái: hồi sinh nếu đã chết, chế độ sáng tạo, dọn quái, chỉnh ban ngày.
                if (mc.player.isDeadOrDying()) {
                    mc.player.respawn();
                }
                Mc.setScreen(null);
                cmd(mc, "gamemode creative");
                cmd(mc, "kill @e[type=!player]");
                cmd(mc, "time set 6000");
                mc.options.pauseOnLostFocus = false;
            }
            case 1386 -> {
                ModSettings.get().setEnabled(Feature.FPS_DIAG, false);
                Capes.select(null);
                mc.options.setCameraType(CameraType.THIRD_PERSON_BACK);
                mc.player.setXRot(10f);
                // Ảnh cận, không HUD: ẩn giao diện + giữ phím zoom của mod.
                Mc.setHudHidden(true);
                Features.zoomKey.setDown(true);
            }
            case 1393 -> Mc.setScreen(null);
            case 1394 -> {
                LunaClientMod.LOGGER.info("DevShot: cosmetics — {}", RemoteCosmetics.debugState());
                grab("lunaclient-cosmetic-cape-a.png");
            }
            case 1399 -> {
                LunaClientMod.LOGGER.info("DevShot: cosmetics — {}", RemoteCosmetics.debugState());
                grab("lunaclient-cosmetic-cape-b.png");
            }
            // Mô hình Blockbench (ô đầu): nhìn chính diện.
            case 1401 -> mc.options.setCameraType(CameraType.THIRD_PERSON_FRONT);
            case 1404 -> Mc.setScreen(null); // cửa sổ mất focus có thể đã mở menu tạm dừng
            case 1405 -> grab("lunaclient-cosmetic-head.png");
            // Nhìn nghiêng: camera sau lưng, xoay THÂN 90° (đầu vẫn nhìn theo camera).
            case 1406 -> mc.options.setCameraType(CameraType.THIRD_PERSON_BACK);
            case 1407, 1408 -> mc.player.setYBodyRot(mc.player.getYRot() + 90f);
            case 1409 -> {
                mc.player.setYBodyRot(mc.player.getYRot() + 90f);
                grab("lunaclient-cosmetic-side.png");
            }
            case 1410 -> {
                Features.zoomKey.setDown(false);
                Mc.setHudHidden(false);
                LunaClientMod.LOGGER.info("DevShot: xong (đã chụp module mới), thoát game");
                mc.stop();
            }
            default -> {}
        }
    }
}
