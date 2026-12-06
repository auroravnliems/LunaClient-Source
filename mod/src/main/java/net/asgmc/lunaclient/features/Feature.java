package net.asgmc.lunaclient.features;

import net.asgmc.lunaclient.screen.Ui;

/** Danh sách tính năng hiện trong menu mod (Right Shift). */
public enum Feature {
    FPS("fps", "FPS", "Số khung hình mỗi giây", true, true, Ui.I_FPS, "ui_46_fps"),
    CPS("cps", "CPS", "Số lần click mỗi giây (trái | phải)", false, true, Ui.I_CPS, "ui_47_cps"),
    COORDS("coords", "Toạ độ", "Vị trí, hướng nhìn và biome", true, true, Ui.I_COORDS, "ui_52_compass"),
    KEYSTROKES("keystrokes", "Keystrokes", "Hiện phím W A S D, chuột, Space", false, true, Ui.I_KEYS, "ui_44_keyboard"),
    ARMOR("armor", "Giáp", "Giáp đang mặc và độ bền", true, true, Ui.I_ARMOR, "ui_27_shield"),
    POTIONS("potions", "Hiệu ứng", "Hiệu ứng thuốc và thời gian còn lại", true, true, Ui.I_POTION, "ui_65_potion"),
    PING("ping", "Ping", "Độ trễ tới server", true, true, Ui.I_PING, "ui_04_servers"),
    CLOCK("clock", "Đồng hồ", "Giờ thực trên máy", false, true, Ui.I_CLOCK, "ui_53_clock"),
    SPRINT("sprint", "Trạng thái chạy", "Hiện khi đang chạy / ngồi bật sẵn", true, true, Ui.I_SPRINT, "ui_48_sprint"),
    ZOOM("zoom", "Zoom", "Giữ C để phóng to, cuộn chuột để chỉnh", true, false, Ui.I_ZOOM, "ui_11_search"),
    FULLBRIGHT("fullbright", "Fullbright", "Nhìn rõ trong bóng tối", false, false, Ui.I_SUN, "ui_32_sun"),
    FREELOOK("freelook", "Freelook", "Giữ Alt trái để nhìn quanh nhân vật", true, false, Ui.I_EYE, "ui_39_camera"),

    // --- PvP (tổng hợp từ các modpack PvP phổ biến: TotemCounter, PotionCounter, AppleSkin, BetterHurtCam, cpvp…)
    PVP_ITEMS("pvpitems", "Đếm vật phẩm", "Totem, táo vàng, ngọc ender, pha lê, thuốc… còn trong túi", true, true, Ui.I_POTION,
            "ui_63_chest", true),
    TOTEM_POPS("totempops", "Đếm Totem", "Đối thủ đã nổ bao nhiêu Totem (ô HUD, trên tên, báo trong chat)", true, true,
            Ui.I_FRIENDS, "ui_55_trophy", true),
    COMBO("combo", "Combo", "Số đòn trúng liên tiếp mà chưa bị đánh lại", false, true, Ui.I_CPS, "ui_61_sword", true),
    REACH("reach", "Khoảng cách đánh", "Khoảng cách tới đối thủ ở đòn vừa trúng (server xác nhận)", false, true, Ui.I_COORDS,
            "ui_49_crosshair", true),
    FOOD("food", "Độ no", "Độ no và độ bão hoà (game gốc giấu số bão hoà)", false, true, Ui.I_SUN, "ui_60_gem", true),
    HURT_CAM("hurtcam", "Giảm rung", "Giảm hoặc tắt rung màn hình khi trúng đòn", true, false, Ui.I_CAMERA, "ui_39_camera", true),
    LOW_FIRE("lowfire", "Lửa thấp", "Hạ lửa trên màn hình khi bị cháy để dễ nhìn", true, false, Ui.I_SUN, "ui_32_sun", true),
    SMALL_TOTEM("smalltotem", "Totem nhỏ", "Thu nhỏ hiệu ứng Totem giữa màn hình", false, false, Ui.I_EYE, "ui_29_star", true),
    NAMETAG_HEALTH("nametaghealth", "Máu trên tên", "Hiện máu người chơi cạnh tên trên đầu", false, false, Ui.I_FRIENDS,
            "ui_30_favorite", true),
    TAB_PING("tabping", "Ping dạng số", "Bảng Tab hiện ping bằng số thay cho cột sóng", true, false, Ui.I_PING, "ui_04_servers",
            true),

    // --- Ô HUD thông tin
    SERVER_IP("serverip", "Địa chỉ server", "Server đang chơi (hoặc Chơi đơn)", false, true, Ui.I_SERVER, "ui_04_servers"),
    SPEED("speed", "Tốc độ", "Tốc độ di chuyển (khối/giây)", false, true, Ui.I_SPRINT, "ui_48_sprint"),
    DIRECTION("direction", "La bàn", "Thanh la bàn hướng nhìn (Bắc, Đông, Nam, Tây)", false, true, Ui.I_COORDS, "ui_52_compass"),
    MEMORY("memory", "RAM", "Bộ nhớ game đang dùng", false, true, Ui.I_MONITOR, "ui_42_monitor"),
    STOPWATCH("stopwatch", "Bấm giờ", "Đồng hồ bấm giờ (gán phím trong Điều khiển)", false, true, Ui.I_CLOCK, "ui_53_clock"),
    DAY_COUNTER("daycounter", "Đếm ngày", "Ngày thứ bao nhiêu trong thế giới", false, true, Ui.I_SUN, "ui_54_calendar"),
    PACK_DISPLAY("packdisplay", "Resource pack", "Resource pack đang dùng", false, true, Ui.I_LAYOUT, "ui_66_book"),
    BOSS_BAR("bossbar", "Ẩn thanh boss", "Ẩn thanh máu boss / sự kiện trên đầu màn hình", false, false, Ui.I_EYE_OFF, "ui_56_crown"),

    // --- Hình ảnh
    CROSSHAIR("crosshair", "Tâm ngắm", "Tâm ngắm tự chỉnh kiểu, màu, cỡ, độ dày", false, false, Ui.I_SEARCH, "ui_49_crosshair"),
    HIT_COLOR("hitcolor", "Màu trúng đòn", "Đổi màu nhấp nháy khi thực thể bị đánh", false, false, Ui.I_ARMOR, "ui_60_gem"),
    BLOCK_OUTLINE("blockoutline", "Viền khối", "Màu và độ dày viền khối đang nhìn", false, false, Ui.I_LAYOUT, "ui_64_crafting"),
    HITBOX("hitbox", "Màu hitbox", "Màu hitbox khi bật F3 + B", false, false, Ui.I_EYE, "ui_49_crosshair"),
    TIME_CHANGER("timechanger", "Đổi giờ", "Đổi giờ trong ngày chỉ phía bạn thấy", false, false, Ui.I_CLOCK, "ui_31_moon"),
    WEATHER("weather", "Trời quang", "Tắt mưa / bão chỉ phía bạn thấy", false, false, Ui.I_SUN, "ui_33_cloud"),
    PARTICLES("particles", "Hạt khi đánh", "Nhân số hạt chí mạng khi bạn đánh trúng", false, false, Ui.I_PLAY, "ui_29_star"),

    // --- Chat & bảng điểm
    CHAT_TIMESTAMP("chattime", "Giờ trong chat", "Thêm giờ gửi trước mỗi tin nhắn", false, false, Ui.I_CHAT, "ui_09_chat"),
    CHAT_STACK("chatstack", "Gộp tin trùng", "Tin nhắn lặp lại gộp thành một dòng (x2, x3…)", true, false, Ui.I_CHAT, "ui_09_chat"),
    CHAT_HEADS("chatheads", "Mặt trong chat", "Mặt người chơi cạnh tin nhắn của họ", true, false, Ui.I_FRIENDS, "ui_07_profile"),
    SCOREBOARD("scoreboard", "Bảng điểm", "Ẩn số đỏ và chỉnh cỡ bảng điểm bên phải", false, false, Ui.I_LAYOUT, "ui_55_trophy"),

    // --- Tiện ích
    WAYPOINTS("waypoints", "Waypoint", "Đánh dấu điểm (phím B), hiện tên + khoảng cách trên màn hình", true, false, Ui.I_COORDS,
            "ui_50_waypoint"),
    SNAPLOOK("snaplook", "Nhìn ra sau", "Giữ phím để nhìn ra sau lưng (gán phím trong Điều khiển)", true, false, Ui.I_EYE, "ui_39_camera"),
    SCREENSHOT_COPY("screenshotcopy", "Copy ảnh chụp", "Chụp màn hình (F2) xong tự copy ảnh, dán thẳng vào Discord", true, false,
            Ui.I_CAMERA, "ui_41_screenshot"),
    OWN_NAMETAG("ownnametag", "Tên của mình", "Thấy tên mình trên đầu khi ở góc nhìn 3", false, false, Ui.I_PROFILE, "ui_07_profile"),

    // --- Đợt 28/10/2026 (dùng icon mod của kit)
    DAMAGE_TINT("damagetint", "Viền đỏ máu thấp", "Viền màn hình đỏ dần khi máu xuống thấp", false, false, Ui.I_ARMOR,
            "ui_30_favorite", true),
    SHINY_POTS("shinypots", "Thuốc phát sáng", "Bình thuốc lấp lánh như đồ phù phép, dễ thấy trong túi", false, false,
            Ui.I_POTION, "ui_65_potion", true),
    COOLDOWNS("cooldowns", "Hồi chiêu", "Thời gian hồi của ngọc ender, khiên, táo vàng… đang chờ", false, true, Ui.I_CLOCK,
            "ui_53_clock", true),
    KNOCKBACK("knockback", "Luyện knockback", "Đo độ văng mỗi lần trúng đòn, nhắc khi đánh mà không chạy (W-tap)", false, true,
            Ui.I_CPS, "ui_61_sword", true),
    TEAM_VIEW("teamview", "Đồng đội", "Máu và khoảng cách của người cùng đội", false, true, Ui.I_FRIENDS, "ui_07_profile", true),
    WAILA("waila", "Đang nhìn gì", "Tên khối / sinh vật trước tâm ngắm, kèm máu", false, true, Ui.I_SEARCH, "ui_11_search"),
    LIGHT_LEVEL("lightlevel", "Mức sáng", "Độ sáng chỗ đứng, báo đỏ khi quái có thể sinh ra", false, true, Ui.I_SUN, "ui_32_sun"),
    INVENTORY_HUD("inventoryhud", "Túi đồ trên HUD", "Hiện 27 ô túi đồ trên màn hình", false, true, Ui.I_LAYOUT, "ui_63_chest"),
    CHUNK_BORDERS("chunkborders", "Ranh giới chunk", "Hiện ranh giới chunk (như F3 + G)", false, false, Ui.I_LAYOUT,
            "ui_64_crafting"),
    MENU_BLUR("menublur", "Tắt mờ menu", "Bỏ làm mờ nền khi mở menu, nhẹ máy hơn", false, false, Ui.I_EYE_OFF, "ui_42_monitor"),
    TOGGLE_SNEAK("togglesneak", "Ngồi bật sẵn", "Bấm phím ngồi một lần để ngồi, bấm lại để đứng", false, false, Ui.I_SPRINT,
            "ui_48_sprint"),
    AUTO_TEXT("autotext", "Tin nhắn nhanh", "Gán phím gửi nhanh gg, gl hf… (gán phím trong Điều khiển)", false, false, Ui.I_CHAT,
            "ui_09_chat"),
    NICK_HIDER("nickhider", "Ẩn tên", "Tên bạn trong chat và bảng Tab hiện thành tên khác (quay video, stream)", false, false,
            Ui.I_PROFILE, "ui_07_profile"),
    FOG("fog", "Tắt sương mù", "Bỏ sương mù ở xa (cả dưới nước, dung nham), nhìn rõ hết tầm nhìn", false, false, Ui.I_EYE,
            "ui_33_cloud"),
    SHULKER_PREVIEW("shulkerpreview", "Xem trước shulker", "Rê chuột lên hộp shulker để thấy 27 ô bên trong", true, false,
            Ui.I_LAYOUT, "ui_63_chest"),
    ONE_SEVEN("oneseven", "Hình ảnh 1.7", "Tay không hạ xuống khi đổi đồ hay sau mỗi đòn, đổi đồ là hiện ngay như 1.7–1.8",
            false, false, Ui.I_CPS, "ui_61_sword", true),
    MINIMAP("minimap", "Bản đồ nhỏ", "Bản đồ 64×64 khối quanh bạn ở góc màn hình, có waypoint", false, true, Ui.I_COORDS,
            "ui_50_waypoint"),
    SCROLL_TOOLTIPS("scrolltooltips", "Tooltip cuộn được", "Tooltip dài hơn màn hình thì cuộn chuột để xem hết", true, false,
            Ui.I_LAYOUT, "ui_66_book"),
    ITEM_PHYSICS("itemphysics", "Vật lý vật phẩm", "Đồ rơi nằm phẳng trên đất, không xoay, không nhấp nhô", false, false,
            Ui.I_PLAY, "ui_60_gem"),
    ITEM_2D("item2d", "Vật phẩm 2D", "Đồ rơi luôn quay mặt về phía bạn như bản cũ", false, false, Ui.I_EYE, "ui_29_star"),
    RADIO("radio", "Radio", "Nghe đài online khi chơi: Việt Nam, Lofi, Pop… (launcher phát, chỉ Windows)", false, true,
            Ui.I_PLAY, "ui_29_star"),
    MEDIA_PLAYER("mediaplayer", "Media player", "Bài đang phát trên máy (Spotify, trình duyệt…) + phím phát / chuyển bài",
            false, true, Ui.I_PLAY, "ui_30_favorite"),
    REWIND("rewind", "Rewind", "Luôn giữ 30 giây vừa chơi; bấm F7 để lưu lại và xem lại ngay trong game", false, false, Ui.I_CAMERA,
            "ui_41_screenshot"),
    GLINT_COLOR("glintcolor", "Màu ánh phù phép", "Đổi màu ánh lấp lánh của đồ phù phép (đổi màu sẽ tải lại tài nguyên vài giây)",
            false, false, Ui.I_POTION, "ui_60_gem"),
    LUNA_SKY("lunasky", "Bầu trời Luna", "Mặt trời hồng và mặt trăng pha lê Luna trên bầu trời", false, false, Ui.I_SUN, "ui_31_moon"),
    MOTION_BLUR("motionblur", "Motion blur", "Làm mờ theo chuyển động khi quay camera (Minecraft 1.21.6 trở lên)", false, false,
            Ui.I_EYE, "ui_39_camera"),
    ENTITY_OPT("entityopt", "Tối ưu thực thể", "Bỏ vẽ cây trồng, nội thất, khung vật phẩm ở sau lưng hoặc quá xa — đỡ tụt FPS ở vườn"
            + " CustomCrops, khu nội thất Nexo", true, false, Ui.I_MONITOR, "ui_42_monitor"),
    PARTICLE_OPT("particleopt", "Giảm hạt hiệu ứng", "Giới hạn số hạt, hạt xa / sau lưng thưa dần rồi bỏ — đỡ tụt FPS khi đánh"
            + " nhau với quái nhiều hiệu ứng", true, false, Ui.I_MONITOR, "ui_42_monitor"),
    FPS_DIAG("fpsdiag", "Chẩn đoán FPS", "Đếm hạt, vật trang trí, thực thể đang vẽ và mức giảm chi tiết — đứng ở chỗ tụt FPS rồi"
            + " chụp màn hình gửi admin", false, true, Ui.I_FPS, "ui_46_fps"),
    SKIN_3D("skin3d", "Skin 3D", "Lớp ngoài của skin (mũ, áo khoác, tay áo, ống quần) nổi khối 3D", true, false, Ui.I_SHIRT,
            "ui_07_profile"),
    QUICKPLAY("quickplay", "Vào nhanh", "Phím mở danh sách server để vào thẳng (gán phím trong Điều khiển)", true, false,
            Ui.I_SERVER, "ui_04_servers"),
    LOADING_SCREEN("loadingscreen", "Màn hình tải Luna", "Thay màn hình logo Mojang lúc mở game và khi tải lại tài nguyên bằng"
            + " giao diện Luna theo chủ đề của launcher", true, false, Ui.I_LAYOUT, "ui_31_moon");

    public final String id;
    public final String title;
    public final String description;
    public final boolean defaultOn;
    /** Có phần hiển thị trên HUD (kéo được vị trí). */
    public final boolean hud;
    /** Chỉ số icon trong textures/gui/icons.png (xem {@link Ui}). */
    public final int icon;
    /** Icon minh hoạ màu của bộ asset (clientui:textures/art/<tên>.png), dùng ở theme cute. */
    public final String art;
    /** Thuộc nhóm PvP (chip "PVP" trong menu mod). */
    public final boolean pvp;

    /**
     * Icon mod của kit ({@code clientui:textures/mod_icons/<tên>.png}, theme cute), theo MOD_ICON_MAPPING.csv của kit;
     * null = không có ảnh đúng chức năng → dùng {@link #art}. Bí danh: PACK_DISPLAY → pack_organizer,
     * FULLBRIGHT → lighting, LIGHT_LEVEL → light_overlay, INVENTORY_HUD → inventory_mod, KNOCKBACK → knockback_trainer.
     */
    public String kit() {
        return switch (this) {
            case FPS -> "fps";
            case CPS -> "cps";
            case COORDS -> "coordinates";
            case KEYSTROKES -> "keystrokes";
            case ARMOR -> "armorstatus";
            case POTIONS -> "potion_effects";
            case PING -> "ping";
            case CLOCK -> "clock";
            case ZOOM -> "zoom";
            case FULLBRIGHT -> "lighting";
            case FREELOOK -> "freelook";
            case TOTEM_POPS -> "totem_counter";
            case COMBO -> "combo";
            case REACH -> "reach_display";
            case FOOD -> "saturation";
            case HURT_CAM -> "hurt_cam";
            case TAB_PING -> "tab";
            case DIRECTION -> "direction_hud";
            case MEMORY -> "memory";
            case PACK_DISPLAY -> "pack_organizer";
            case BOSS_BAR -> "bossbar";
            case HIT_COLOR -> "hit_color";
            case BLOCK_OUTLINE -> "block_outline";
            case HITBOX -> "hitbox";
            case TIME_CHANGER -> "time_changer";
            case WEATHER -> "weather_changer";
            case PARTICLES -> "particle_changer";
            case CHAT_TIMESTAMP, CHAT_STACK, CHAT_HEADS -> "chat";
            case SCOREBOARD -> "scoreboard";
            case WAYPOINTS -> "waypoints";
            case SNAPLOOK -> "snaplook";
            case SCREENSHOT_COPY -> "screenshot";
            case DAMAGE_TINT -> "damage_tint";
            case SHINY_POTS -> "shiny_pots";
            case COOLDOWNS -> "cooldowns";
            case KNOCKBACK -> "knockback_trainer";
            case TEAM_VIEW -> "team_view";
            case WAILA -> "waila";
            case LIGHT_LEVEL -> "light_overlay";
            case INVENTORY_HUD -> "inventory_mod";
            case CHUNK_BORDERS -> "chunk_borders";
            case MENU_BLUR -> "menu_blur";
            case TOGGLE_SNEAK -> "toggle_sneak";
            case AUTO_TEXT -> "auto_text";
            case NICK_HIDER -> "nick_hider";
            case QUICKPLAY -> "quickplay";
            case FOG -> "fog";
            case SKIN_3D -> "3d_skins";
            case MOTION_BLUR -> "motion_blur";
            case GLINT_COLOR -> "glint_colorizer";
            case LUNA_SKY -> "custom_skies";
            case REWIND -> "rewind";
            case RADIO -> "radio";
            case MEDIA_PLAYER -> "media_player";
            case ITEM_PHYSICS -> "item_physics";
            case ITEM_2D -> "2d_items";
            case SCROLL_TOOLTIPS -> "scrollable_tooltips";
            case MINIMAP -> "minimap";
            case ONE_SEVEN -> "one_seven_visuals";
            case SHULKER_PREVIEW -> "shulker_preview";
            default -> null;
        };
    }

    Feature(String id, String title, String description, boolean defaultOn, boolean hud, int icon, String art) {
        this(id, title, description, defaultOn, hud, icon, art, false);
    }

    Feature(String id, String title, String description, boolean defaultOn, boolean hud, int icon, String art, boolean pvp) {
        this.id = id;
        this.title = title;
        this.description = description;
        this.defaultOn = defaultOn;
        this.hud = hud;
        this.icon = icon;
        this.art = art;
        this.pvp = pvp;
    }
}
