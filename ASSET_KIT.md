# Bộ asset Luna/Tachyon — cách dùng cho LunaClient

File này dành cho Claude Code (và người làm tiếp). Nó nối **bộ asset người dùng gửi** với **mã nguồn LunaClient hiện tại**.
Đặc tả gốc, chung chung của bộ asset nằm trong kit: `CLAUDE_CODE_INTEGRATION.md` — đọc nó cho các quy tắc chi tiết
(trạng thái widget, Mods screen, Right Shift, cape, quyền bộ Beach). File này chỉ ghi những gì **riêng cho repo này**:
đặt file vào đâu, map vào lớp nào, chỗ nào đã khớp, chỗ nào còn lệch, chỗ nào phải hỏi người dùng.

**Trạng thái (21/10/2026): đã tích hợp** — người dùng chốt: mod theo màu kit, launcher giữ token màu cũ và chỉ lấy ảnh,
màn hình vanilla giữ nguyên, có thêm cape. Đã làm:
- Mod: `screen/Skin.java` (nine-slice tự chia 9 vùng), `Ui.java` (bảng màu theo `tokens.json`, widget vẽ bằng ảnh kit, glyph),
  `LunaButton`, menu Right Shift, menu mod (+ tab **CAPE**), màn hình chính, chỉnh HUD. Ảnh chép bằng `scripts/copy-asset-kit.py`.
- Cape: `Capes.java` + `mixin/AvatarRendererMixin` (gắn cape) + `mixin/WingsLayerMixin` (Elytra không lấy ảnh cape);
  người dùng LunaClient khác thấy cape qua `services/badge-api` (trường `cape`). Xem §7.
- Launcher (21/10, đợt 2 — người dùng muốn phần ngoài game cũng theo kit): token màu kit, widget kit qua border-image, glyph kit (cột tab,
  thanh dưới), wordmark + logo kit, Aurora ở trạng thái trống, `hero.webp` (= `bg_13_candy_observatory`), `mascot.webp` (= `chibi_01_wave`).
  Ảnh ở `public/ui/`, sinh bằng cùng script `copy-asset-kit.py`. Nền app giữ màu + chấm bi.
- Mod đợt 2: font DM Sans "Luna UI" (font Lunar dùng, ghép dấu tiếng Việt), màn hình chính bố cục kiểu Lunar (khối trái + cột icon phải),
  Aurora (màn hình chính, cột hồ sơ, tìm không thấy, thẻ Discord), icon minh hoạ màu cho 12 thẻ mod ở theme cute, banner `bg_08` cho thẻ Discord.
- Asset CHƯA dùng: bộ Beach riêng tư (cần backend phân quyền — không phát hành công khai), `slider`/`checkbox`/`dropdown`/`progress`,
  phần lớn 50 chibi / 70 icon minh hoạ / 20 banner (chỉ lấy những ảnh có chỗ dùng, để bộ cài gọn).
- Kiểm chứng bằng devrun/devshot (cả simple và cute, ảnh lưu ở `screenshots/` của instance DevRun): các menu, cape moon/aurora sau lưng + trước mặt.
Phần dưới đây là bản đồ gốc lúc lập kế hoạch, đã sửa lại theo cách làm thật.

## 1. Kit nằm ở đâu, có gì

```
KIT = <thư mục Assets>\Luna_Tachyon_Asset_Kit   (378 MB, KHÔNG chép cả vào repo)
```

| Đường dẫn trong KIT | Nội dung | Dung lượng |
|---|---|---|
| `CLAUDE_CODE_INTEGRATION.md`, `README.md` | Đặc tả tích hợp (tiếng Việt) | — |
| `tokens.json` | Màu 2 theme `simple`/`cute`, màu 2 brand, spacing 4/8/12/16/24/32, motion 120/70/180 ms | — |
| `ui_manifest.json` | 477 sprite GUI: id, path, `logical_size`, `pixel_size`, `border`, `padding` (trái, trên, phải, dưới) | — |
| `illustration_manifest.json` | 190 minh hoạ: id, group, master, các bản xuất | — |
| `branding_manifest.json` | 8 wordmark (Luna/Tachyon × crystal/cute × chữ tối/sáng) | — |
| `cape_uv.json`, `input_bindings.json`, `collection_access.json` | UV cape, phím Right Shift, quyền bộ Beach | — |
| `resources/assets/clientui/textures/gui/sprites/` | `cute/` 299, `simple/` 299, `shared/` 77 file (PNG + `.png.mcmeta`) | 2,6 MB |
| `resources/assets/clientui/textures/branding/` | `moon_crystal_{64..1024}`, `moon_cute_pink_cyan_{64..1024}`, 8 wordmark PNG | 2,6 MB |
| `resources/.../textures/illustrated_icons/{128,256,512}/` | 70 icon minh hoạ `ui_01_settings` … `ui_70_shirt` | 22 MB |
| `resources/.../textures/aurora/{128,256,512}/` | 50 chibi Aurora `chibi_01_wave` … `chibi_50_cozy_blanket` | 18 MB |
| `resources/.../textures/backgrounds/{768,1536}/` | 20 banner **3:1** `bg_01` … `bg_20` | 28 MB |
| `resources/.../textures/beach_aurora/`, `beach_backgrounds/` | 35 chibi + 15 banner bộ biển — **bộ riêng tư**, xem §7 | 38 MB |
| `resources/.../textures/capes/` | `moon`, `aurora` × 64×32 / 256×128 / 1024×512 | 0,2 MB |
| `design_sources/svg/{cute,simple,shared}/…` | SVG nguồn của mọi widget + glyph (dùng thẳng được cho launcher web) | 0,7 MB |
| `illustrations/masters/`, `branding/masters/`, `capes/source_art/` | Ảnh gốc độ phân giải cao, chỉ để xuất lại | 260 MB |
| `previews/` | `quick_menu_themes.png`, `cute_mods.png`, `component_states.png`, `cape_panels_and_uv.png` — ảnh mẫu bố cục | 7 MB |
| `ASSET_CATALOG.html`, `docs/ASSET_INDEX.csv` | Tra ảnh theo tên/nhóm | — |
| `tools/build_ui.py`, `assemble.py`, `finalize_pack.py` | Xuất lại (Python 3 + Pillow + Inkscape CLI) | — |

Tra đường dẫn bằng manifest, đừng đoán từ ảnh preview.

### Bộ widget (theme `cute` và `simple` giống hệt nhau về id/kích thước)

`logical` = đơn vị GUI; PNG = logical × 4 (`source_scale`). `border` = nine-slice, tính theo đơn vị logical.

| Thành phần | Logical | Border | Trạng thái |
|---|---|---|---|
| `button/{primary,secondary,danger,ghost}` | 64×24 | 6 | default, hover, pressed, selected, disabled, focus |
| `icon_button` | 28×28 | 7 | như trên |
| `tab` | 64×26 | 7 | như trên |
| `chip` | 48×20 | 7 | như trên |
| `nav_row` / `profile_row` | 64×28 / 64×24 | 7 / 6 | như trên |
| `mod_card` | 96×80 | 9 | default, hover, enabled, disabled, locked, focus |
| `status_bar` | 64×20 | 6 | enabled, disabled, locked, enabled_hover, disabled_hover |
| `text_field`, `dropdown` | 96×28 | 7 | default, hover, focus, disabled, invalid |
| `toggle` | 40×22 | (giữ tỉ lệ) | off, on, off_hover, on_hover, disabled_off/on, focus_off/on |
| `checkbox` | 20×20 | (giữ tỉ lệ) | unchecked, checked, mixed, *_hover, disabled_*, focus_* |
| `slider/track`, `slider/fill` | 64×8 | 3 | default, hover, disabled |
| `slider/thumb` | 20×20 | (giữ tỉ lệ) | default, hover, pressed, disabled, focus |
| `panel/{window,modal,sidebar,card,popover,toast,canvas}` | 64×64 | 10 | default |
| `panel/{hud,tooltip}` | 64×64 | 7 | default |
| `scrollbar/thumb` / `scrollbar/track` | 8×32 | 3 / 2 | default, hover, pressed / default |
| `progress/track`, `progress/fill` | 64×8 | 3 | default |
| `keycap` | 28×22 | 5 | default, pressed |
| `focus_ring` | 64×24 | 8 | default (lớp phủ vẽ thêm) |
| `pattern` | 64×64 | lặp | dots, stars |
| `glyph/<tên>` | 32×32 | — | 77 glyph, dùng ở 14–24 đơn vị; `shared/glyph` = trắng để tint |

77 glyph: accessibility back bell bolt book calendar camera cape chat check chevron_down/left/right clock close cloud coins cps
crown diamond download edit eye folder fps friends gamepad gift grid headphones heart help home hud image info key language list
lock logout map microphone minus mods monitor moon music pause pickaxe play plus profile refresh replay save search server
settings shield shirt shop sort sound sprint star sun sword sync trash trophy unlock upload video view_angles warning waypoint.

## 2. Đối chiếu với code hiện tại

| Khái niệm trong kit | Chỗ tương ứng trong LunaClient | Tình trạng |
|---|---|---|
| `brand` luna/tachyon | `branding/brands.json` → `LunaConfig.brandId/brandName` (launcher ghi `config/lunaclient.json`, `crates/luna-core/src/ingame.rs`) | Khớp |
| `theme` simple/cute | `settings.uiMode` (launcher) → `LunaConfig.uiMode` → `Ui.cute()` | Khớp. Brand và theme đã độc lập |
| Logo `moon_crystal` | `public/logo-simple.png`, mod `textures/gui/logo.png`, icon app | **Cùng thiết kế** (đã so ảnh). Có thể thay bằng bản kit nếu muốn alpha sạch hơn |
| Logo `moon_cute_pink_cyan` | `public/logo-cute.png`, mod `textures/gui/logo_cute.png` | Cùng ý tưởng logo hồng; so ảnh trước khi thay |
| Huy hiệu Tab/trên đầu | `textures/font/badge.png` 32px | **Giữ logo hồng ở mọi chế độ** (người dùng chốt 21/10) — không đổi theo theme dù kit nói logo theo theme |
| Phím Right Shift | `features/Features.java`: `KeyMapping("key.lunaclient.menu", GLFW_KEY_RIGHT_SHIFT)` | Đã có, đổi phím được. Chỉ cần kiểm lại các yêu cầu §7 của kit (cạnh nhấn, không lặp, Left Shift không mở) |
| Quick menu (`previews/quick_menu_themes.png`) | `screen/LunaOverlayScreen.java` | Bố cục đã gần giống — chỉ thay lớp da |
| Mods screen (`previews/cute_mods.png`) | `screen/ModMenuScreen.java` (hồ sơ trái, chip, ô tìm, thẻ, thanh BẬT/TẮT/SERVER KHOÁ) | Bố cục đã gần giống — thay lớp da + glyph |
| Nút | `screen/LunaButton.java` (Style DARK/ACCENT/GHOST) | Map: DARK→`secondary`, ACCENT→`primary`, GHOST→`ghost`; thêm `danger` |
| Icon chức năng | `screen/Ui.java` `icons.png` 8×3 ô 64px, `Ui.I_*` | Thay dần bằng glyph kit (bảng §3.4) |
| Màu | `Ui.java` (`accent()`, `PANEL`, `TEXT`, `GREEN`, `RED`…) và `src/app/globals.css` | **Lệch** — xem §4 |
| Font tiếng Việt | `LunaFont` (mod), `--font` (launcher) | Đã đạt yêu cầu kit. Chữ luôn vẽ runtime, không nằm trong texture |
| Màn hình chính trong game | `screen/LunaTitleScreen.java` | Có thể dùng banner/Aurora của kit, xem §3.5 |
| Chỉnh HUD | `screen/HudEditorScreen.java`, ô HUD `hud/` | `panel/hud` cho nền ô HUD (tuỳ chọn, HUD nên nhẹ) |
| Cape `moon`/`aurora` | Chưa có renderer cape | **Chưa làm, phải hỏi người dùng** (§7) |
| Bộ Beach riêng tư | Chưa có hệ thống quyền/emote | **Không đưa vào bản phát hành** (§7) |
| Texture cute launcher | `public/themes/cute/{background,hero,mascot}.webp` (đang trống) | Lấy từ kit, xem §5.3 |

## 3. Mod trong game (Fabric 1.21.11, Mojang mappings)

### 3.1 Cách đã làm: adapter riêng, KHÔNG dùng atlas GUI

1.21.11 đọc được `.png.mcmeta` nine-slice của kit (hệ GUI sprite 23w31a + `stretch_inner` 24w36a), nhưng atlas GUI lọc nearest,
ảnh 4× thu nhỏ sẽ răng cưa. Nên ảnh được chép ra `assets/clientui/textures/ui/<theme>/…` (ngoài `gui/sprites`, không vào atlas),
mỗi file kèm `.mcmeta` `{"texture":{"blur":true,"clamp":true}}`, và `Skin.draw()` tự chia 9 vùng bằng `g.blit(...)`.
Bảng kích thước logic + viền của từng thành phần nằm trong `Skin.Part` (chép từ `ui_manifest.json`). Viền đích co theo cỡ nút thật
(`k = min(1, w/lw, h/lh)`, tối thiểu 0,5) để nút cao 14 không bị phồng. Mục dưới giữ lại để tham khảo nếu sau này muốn dùng atlas:

Metadata gốc của kit:

```json
{ "gui": { "scaling": { "type": "nine_slice", "width": 64, "height": 24, "border": 6, "stretch_inner": true } } }
```

`width/height/border` là đơn vị logical nên PNG 256×96 vẫn chia đúng (game coi ảnh như 64×24 phóng 4 lần).

### 3.2 Đặt file (kế hoạch ban đầu bằng atlas — thực tế dùng `textures/ui/…` + `Skin`, xem §3.1)

Chép **có chọn lọc** vào `mod/src/main/resources/assets/clientui/textures/...`, giữ namespace `clientui` như kit
(mod vẫn là `lunaclient`; một jar Fabric chứa nhiều namespace là bình thường). Sprite trong `textures/gui/sprites/` được ghép vào atlas GUI,
gọi bằng id **không** có `textures/` và `.png`:

```java
private static final Identifier BTN = Identifier.fromNamespaceAndPath("clientui", "cute/button/primary/default");
g.blitSprite(RenderPipelines.GUI_TEXTURED, BTN, x, y, w, h);   // w,h = đơn vị GUI, tự nine-slice
```

Ảnh **ngoài** `gui/sprites` (branding, aurora, backgrounds) không vào atlas → vẽ như logo hiện tại: `g.blit(RenderPipelines.GUI_TEXTURED, id, …)`
với id đầy đủ `clientui:textures/branding/moon_cute_pink_cyan_256.png`. Không nạp cùng một ảnh theo cả hai cách.

Xác minh sprite vào được atlas bằng devshot (§3.6) trước khi làm tiếp — nếu ra ô tím-đen nghĩa là id/đường dẫn sai.

### 3.3 Giới hạn dung lượng — QUAN TRỌNG

Jar mod được **nhúng vào launcher** (`include_bytes!` trong `ingame.rs`, hiện 452 KB; bộ cài ~2,75 MB). Mỗi MB thêm vào jar là thêm vào bộ cài.

- Chép: `gui/sprites/cute`, `gui/sprites/simple`, `gui/sprites/shared` (2,6 MB — có thể bỏ bớt thành phần không dùng, vd. `dropdown`, `keycap`, `progress`).
- Branding: chỉ `moon_crystal_256.png`, `moon_cute_pink_cyan_256.png` (logo hiện vẽ 56px ở GUI scale ≤3 → 256 là đủ). Wordmark PNG **không cần**:
  tên client vẽ bằng `Ui.brand()` + LunaFont vì `brandName` đến từ `brands.json`.
- Minh hoạ (Aurora/icon lớn/banner): tối đa vài ảnh bản **128/256**, chỉ khi màn hình thật sự dùng.
- **Không chép**: `masters`, bản 512/1024/1536 (trừ khi có lý do), `beach_*`, `previews`, `design_sources`, `docs`.
- Sau khi build, xem lại kích thước `crates/luna-core/assets/lunaclient-mod.jar` và báo người dùng.
- Thực tế 21/10: chép 15 thành phần × 2 theme + 77 glyph trắng + 2 cape 1024×512 = 271 ảnh, 1,9 MB → jar 452 KB → **1,58 MB**.
  Đợt 2 thêm 17 minh hoạ (Aurora 256, icon 128, banner thu 384×128) + font DM Sans → jar **2,23 MB**; launcher `public/ui` 0,32 MB.
  Không chép glyph màu theo theme (dùng glyph trắng + tint), `slider`, `checkbox`, `dropdown`, `progress`.

### 3.4 Map icon `Ui.I_*` → glyph kit

| `Ui.I_*` | Glyph kit | | `Ui.I_*` | Glyph kit |
|---|---|---|---|---|
| FPS | `fps` | | SUN (fullbright) | `sun` |
| CPS | `cps` | | EYE | `eye` |
| COORDS | `map` (hoặc `waypoint`) | | GEAR | `settings` |
| KEYS (keystrokes) | `key` | | LAYOUT | `hud` |
| ARMOR | `shield` | | HELP | `help` |
| POTION | — không có, giữ `icons.png` | | EYE_OFF | — không có, giữ `icons.png` |
| PING | — không có (`server` gần nhất) | | CLOSE | `close` |
| CLOCK | `clock` | | SEARCH | `search` |
| SPRINT | `sprint` | | LOCK | `lock` |
| ZOOM | — không có (`search`/`view_angles` gần nhất) | | BACK | `back` |
| | | | SHIRT | `shirt` |

Glyph `cute/glyph/*` và `simple/glyph/*` đã tô màu theo theme; `shared/glyph/*` trắng để tint (hợp với cách `Ui.icon(..., color)` đang tint).
Giữ `icons.png` cho các icon kit không có, đừng tự vẽ glyph mới trộn phong cách.

### 3.5 Thứ tự làm (theo kit, áp vào repo)

1. Resolver trong `Ui.java`: `Ui.sprite("button/primary", state)` → `clientui:{cute|simple}/button/primary/{state}`; màu lấy từ một bảng token theo theme (§4).
2. `LunaButton` → vẽ sprite thay cho fill màu; chữ vẫn LunaFont, màu chữ theo token. Thứ tự trạng thái: disabled → pressed → selected → hover → default,
   rồi phủ `focus_ring/default` khi focus bàn phím. Không đổi kích thước/hitbox khi hover/pressed.
3. `LunaOverlayScreen` (quick menu): `panel/window`, MOD = `button/primary`, 2 nút vuông = `icon_button` + glyph (`hud`, `settings`), `?` = `help`, mắt = `eye`.
4. `ModMenuScreen`: thanh trên `tab`, cột hồ sơ `profile_row`/`nav_row`, chip `chip`, ô tìm `text_field` (vẫn là EditBox thật), thẻ `mod_card`
   (enabled/disabled/locked), thanh BẬT/TẮT/SERVER KHOÁ = `status_bar` (enabled/disabled/locked), thanh cuộn `scrollbar`, tooltip `panel/tooltip`.
   Lưu ý kit: "disabled" của **widget** (không bấm được) khác "disabled" của **mod** (đang tắt, vẫn bấm để bật) — đừng dùng chung biến.
   Trang TUỲ CHỈNH: `toggle`, `slider`, `checkbox`, `keycap` cho phím tắt.
5. `HudEditorScreen`, `LunaTitleScreen` (có thể thêm banner `bg_*` 3:1 làm dải đầu — không kéo thành 16:9; Aurora `chibi_*` đặt cạnh, không đè chữ).
6. Màn hình vanilla (pause, options, server list…): kit muốn skin cả các màn này, nhưng HANDOFF ghi rõ "màn hình vanilla giữ nguyên font game".
   **Hỏi người dùng trước** khi skin màn vanilla.

### 3.6 Kiểm thử

```
.\scripts\build-mod.ps1
cargo run -p luna-core --example devrun -- <root> [--cute]  + -Dlunaclient.devshot=true
```

Devshot chụp màn hình chính, menu mod, cài đặt mod, overlay vào `screenshots/` (cửa sổ game bật lên — nhắc người dùng đừng bấm).
Chụp cả `--cute` và không `--cute`, ở 1280×720 (GUI scale 3 = khung 426×240). Danh sách nghiệm thu đầy đủ: §12 trong `CLAUDE_CODE_INTEGRATION.md`.
Chỉ tuyên bố "đã chạy trong game" cho những gì devshot thật sự chụp được — preview của kit không phải bằng chứng.

## 4. Màu: kit lệch với code hiện tại

| | Kit `simple` | Mod hiện tại | Launcher simple hiện tại | Kit `cute` | Mod cute | Launcher cute |
|---|---|---|---|---|---|---|
| Nền | `#0D1427` xanh đêm | `PANEL 0xB0101216` đen kính | `#1b1c1f` xám | `#FFF6FC` | (dùng chung panel tối) | `#fff3f8` |
| Nhấn | `#8DBBFF` | `0x3D86F0` | `--brand-accent` | `#DF4D94` | `0xEC6AAE` | `#ff7eb3` |
| Chữ | `#F2F6FF` | trắng | `#e3e5e8` | `#382A4D` plum | trắng | `#4b3453` |

Hệ quả lớn nhất: kit muốn cute trong game là **panel sáng hồng, chữ tối** — hiện mod vẽ panel tối ở cả hai chế độ, chỉ đổi màu nhấn.
Áp tokens kit = thay đổi giao diện người dùng đã duyệt (simple launcher đang xám kiểu ATLauncher/Lunar, kit là xanh đêm).
→ **Đã chốt 21/10: mod theo tokens kit (`Ui.Palette`), launcher giữ token cũ.** (Ghi chú cũ:) Hỏi người dùng: áp tokens kit cho **mod**, cho **launcher**, hay cả hai. Gợi ý: mod theo kit (kit vẽ cho trong game), launcher giữ token cũ
và chỉ lấy minh hoạ/texture. Màu brand trong `tokens.json` (`luna #A99AFF`, `tachyon #64D8FF`) cũng khác `brands.json` (`#8b7cff`, `#38c8ff`)
— `brands.json` là nguồn duy nhất, chỉ sửa ở đó nếu người dùng đồng ý.

Chữ: kiểm contrast ≥ 4.5:1 sau khi có blur/alpha; không dùng cyan nhạt làm chữ nhỏ trên nền trắng.

## 5. Launcher (Next.js 16 + CSS Modules)

Đọc `AGENTS.md` (Next bản mới có thay đổi API) trước khi sửa `src/`. Xem giao diện: `npm run dev` → `http://localhost:3000/?view=instances&mode=cute`.

### 5.1 Đặt file

Chép vào `public/ui/…` (ví dụ `public/ui/cute/button/primary/default.png`). Frontend xuất tĩnh vào `out/` và **được nhúng vào app Tauri** →
cũng tính vào bộ cài: chỉ chép thứ dùng, ảnh lớn đổi sang WebP (Pillow `save(..., "WEBP", quality=85)`).

Glyph cho web nên dùng **SVG** `KIT/design_sources/svg/{theme}/glyph/*.svg` (nét sắc ở mọi DPI, nhẹ hơn PNG).

### 5.2 Nine-slice bằng CSS `border-image`

Nguồn PNG = logical × 4, nên lát cắt nguồn = `border × 4` px, độ dày hiển thị = `border` px:

```css
html[data-mode="cute"] .btn-primary {
  border: 6px solid transparent;
  border-image: url("/ui/cute/button/primary/default.png") 24 fill / 6px stretch;
  background: none;
}
html[data-mode="cute"] .btn-primary:hover    { border-image-source: url("/ui/cute/button/primary/hover.png"); }
html[data-mode="cute"] .btn-primary:active   { border-image-source: url("/ui/cute/button/primary/pressed.png"); }
html[data-mode="cute"] .btn-primary:disabled { border-image-source: url("/ui/cute/button/primary/disabled.png"); }
```

Focus bàn phím: dùng `:focus-visible` + outline/`--ring` theo token `focus`, giữ `[aria-pressed="true"]` cho trạng thái selected.
Thời gian chuyển: 120 ms hover / 70 ms nhấn / 180 ms panel; tôn trọng `prefers-reduced-motion`.

### 5.3 Texture cute mode (mục "Texture cute mode" trong HANDOFF)

| File launcher đang chờ | Lấy từ kit | Ghi chú |
|---|---|---|
| `public/themes/cute/hero.webp` (~1600×600) | `backgrounds/1536/bg_XX_*.png` | Banner 3:1 khớp khung hero. Hỏi người dùng chọn bg nào (xem `ASSET_CATALOG.html`) |
| `public/themes/cute/background.webp` (1920×1080) | **Không** kéo banner 3:1 | Kit: toàn màn hình = màu nền + `pattern/dots`/`stars` lặp nhẹ. Có thể bỏ file này, dùng `--app-art` = pattern |
| `public/themes/cute/mascot.webp` (nền trong, cao ~600) | `aurora/512/chibi_XX_*.png` (vd. `chibi_01_wave`, mẫu chuẩn) | Contain, không cắt tai/mũ |
| `public/themes/simple/hero.webp` | Kit không có banner tối riêng | Để trống hoặc hỏi người dùng |
| Logo `BrandLogo.tsx` | `branding/moon_crystal_256.png`, `moon_cute_pink_cyan_256.png` | Chỉ thay nếu người dùng muốn |
| Trạng thái trống / thông báo | `aurora/256/chibi_*` (vd. `chibi_48_loading`, `chibi_27_cry` khi lỗi) | Đừng rải chibi lên nút nhỏ |

Animation (Rive/Lottie) kit **không** có — vẫn chờ người dùng.

## 6. Nhận diện (đừng vẽ lại)

- Aurora: mẫu chuẩn `chibi_01_wave` — tóc coral ngắn, kính tròn, mắt cyan đồng tử đầu thỏ, đúng 2 tai thỏ, phụ kiện bạc/vàng đúng phía (chi tiết §10 của kit).
  Sửa minh hoạ ở master rồi chạy `tools/assemble.py`, không đổi màu bằng code.
- Wordmark `dark` = chữ tối cho nền sáng, `light` = chữ trắng cho nền tối.
- Không dùng thương hiệu "Lunar Client" trong giao diện (ảnh Lunar người dùng gửi chỉ để tham khảo bố cục).

## 7. Phần cần người dùng quyết định — KHÔNG tự làm

- **Bộ Beach (`beach_aurora`, `beach_backgrounds`)**: kit ghi là bộ riêng tư, chỉ admin hoặc tài khoản được backend cấp entitlement `aurora_beach_private`
  mới thấy (`collection_access.json`, mặc định từ chối, mất mạng → fallback `chibi_01_wave`). Repo **chưa có** hệ thống quyền/emote, và HANDOFF
  đã loại cosmetics/emotes khỏi phạm vi. Không nhét ảnh Beach vào jar hay `public/` (PNG đóng sẵn trích ra được). Nếu người dùng muốn làm:
  quyền phải nằm ở backend (vd. mở rộng `services/badge-api` cấp entitlement theo UUID), tải bộ ảnh có xác thực — một dự án riêng.
- **Cape — ĐÃ LÀM 21/10** (người dùng muốn có, nói "đã nghĩ ra 1 cái gì đó cho server" — chưa kể ý tưởng, hỏi lại trước khi mở rộng):
  - Chọn ở menu mod → tab CAPE (hoặc nút áo trong menu Right Shift). Lưu `cape` trong `config/lunaclient-mods.json` (không theo hồ sơ).
  - `AvatarRendererMixin` thay `state.skin` bằng `PlayerSkin` mới có cape `ClientAsset.ResourceTexture(clientui:capes/<id>,
    clientui:textures/capes/<id>.png)`; vẫn tôn trọng tuỳ chọn Cape của game (`showCape`). Model cape của game dùng UV chuẩn hoá
    nên atlas 1024×512 hiện HD không cần sửa gì. `WingsLayerMixin`: đang đeo cape LunaClient mà không có Elytra riêng → Elytra dùng ảnh mặc định.
  - Người khác: heartbeat gửi `cape`, `lookup` trả `cape` (badge-api chỉ nhận id trong `CAPES` = moon, aurora). Mod cũ bỏ qua trường lạ.
    Như huy hiệu: ai cũng gửi heartbeat được cho UUID bất kỳ (chưa xác thực) — nếu cape thành phần thưởng/độc quyền thì phải thêm xác thực.
  - Thêm cape mới: thêm ảnh vào `copy-asset-kit.py` (`CAPES`), enum `Capes.Cape`, và `CAPES` trong badge-api.
  - Đã thử 21/10: 2 client trên cùng máy + server vanilla offline + badge-api local → client chính thấy Aurora01 đeo cape aurora (kèm huy hiệu).
    Chưa thử: Elytra thật, badge-api trên VPS (chưa deploy bản có cape), 2 máy khác nhau.
- **Áp tokens màu** (§4) và **skin màn hình vanilla** (§3.5 bước 6).

## 8. Xuất lại asset

Chạy trong KIT (cần Python 3 + Pillow, Inkscape CLI): `python tools/build_ui.py` → `python tools/assemble.py` → `python tools/finalize_pack.py`.
Không dùng `--allow-incomplete` cho bản hoàn chỉnh. Sau khi xuất lại, chép lại đúng tập con đã chọn vào repo.
