"""Chép tập con bộ asset Luna/Tachyon vào mod và launcher (xem ASSET_KIT.md).

Cách dùng (tại thư mục project, cần Pillow):
    python scripts\\copy-asset-kit.py "<thư-mục-Assets>\\Luna_Tachyon_Asset_Kit"
    python scripts\\copy-asset-kit.py --launcher-only "<kit>"   # chỉ public/ui (không đụng jar mod)

Mod — ghi đè toàn bộ mod/assets/src/main/resources/assets/clientui/textures (jar lunaclient-assets dùng chung mọi bản game):
  ui/<cute|simple>/<thành phần>/<trạng thái>.png  widget nine-slice (Skin.java giữ bảng kích thước + viền)
  ui/glyph/<tên>.png                             glyph trắng (tô màu khi vẽ)
  capes/<moon|aurora>.png                        atlas cape 1024×512
  art/<tên>.png                                  Aurora, icon minh hoạ, banner (danh sách ART)
  mod_icons/<id>.png                             65 icon mod của kit (theme cute, 128px), id theo mod_icon_map.json
  Mỗi ảnh kèm .mcmeta blur + clamp để thu nhỏ mượt (ảnh xuất 4 pixel cho mỗi đơn vị GUI).

Launcher — ghi đè public/ui (WebP lossless, nhẹ hơn PNG mà không mất chi tiết):
  ui/glyph/<tên>.svg                             glyph SVG nét trắng (dùng làm mask, component Glyph)
  ui/art/<tên>.webp                              Aurora theo trạng thái (trống, đang tải, lỗi…) + icon minh hoạ
  ui/bg/<id>.webp                                20 nền banner 3:1 (trang chủ, chọn ở Giao diện)
  ui/brand/…                                     logo mặt trăng (tên client vẽ bằng chữ thật)
  và public/themes/cute/{hero,mascot}.webp

Không chép thành phần chưa dùng, minh hoạ lớn hay bộ Beach riêng tư — jar mod và frontend đều nằm trong bộ cài.
"""
import json
import shutil
import sys
from pathlib import Path

from PIL import Image

COMPONENTS = (
    "button icon_button tab chip nav_row profile_row mod_card status_bar text_field toggle panel "
    "scrollbar focus_ring keycap pattern"
).split()
CAPES = ("moon", "aurora")
# Minh hoạ dùng trong mod → textures/art/<tên>.png. (nhóm, cỡ xuất của kit, tên, cỡ thu lại (rộng, cao) hoặc None)
ART = [
    ("aurora", 256, "chibi_46_welcome", None),     # màn hình chính (cute)
    ("aurora", 256, "chibi_19_peace", None),       # cột hồ sơ của menu mod
    ("aurora", 256, "chibi_10_confused", None),    # tìm mod không thấy
    ("aurora", 128, "chibi_01_wave", None),        # thẻ Discord
    ("backgrounds", 768, "bg_08_aurora_canopy", (384, 128)),  # nền thẻ Discord (thu nhỏ cho jar gọn)
] + [("illustrated_icons", 128, n, None) for n in (
    # icon màu cho thẻ mod ở theme cute (thứ tự = Feature)
    "ui_46_fps", "ui_47_cps", "ui_52_compass", "ui_44_keyboard", "ui_27_shield", "ui_65_potion",
    "ui_04_servers", "ui_53_clock", "ui_48_sprint", "ui_11_search", "ui_32_sun", "ui_39_camera",
    # nhóm PvP
    "ui_63_chest", "ui_55_trophy", "ui_61_sword", "ui_49_crosshair", "ui_60_gem", "ui_29_star", "ui_30_favorite",
    # HUD thông tin / hình ảnh / chat / tiện ích
    "ui_42_monitor", "ui_54_calendar", "ui_66_book", "ui_56_crown", "ui_64_crafting", "ui_31_moon", "ui_33_cloud",
    "ui_09_chat", "ui_07_profile", "ui_50_waypoint", "ui_41_screenshot",
)]

# Launcher (từ 18/11/2026): nút / ô nhập / thẻ / công tắc vẽ bằng CSS theo ngôn ngữ miHoYo (globals.css),
# KHÔNG còn dùng ảnh widget của kit — chỉ lấy asset cơ bản (nền, logo, Aurora, icon minh hoạ). Asset Synth 80: copy-synth80.py.
# Aurora theo ngữ nghĩa của kit (CLAUDE_CODE_HANDOFF_VI.md §4).
LAUNCHER_ART = (
    "chibi_01_wave", "chibi_06_thinking", "chibi_07_curious", "chibi_18_thumbs_up", "chibi_29_worry",
    "chibi_35_gaming", "chibi_46_welcome", "chibi_48_loading",
)
# Icon minh hoạ cho thẻ/hàng trong launcher (vẽ 40–64px).
LAUNCHER_ICONS = (
    "ui_01_settings", "ui_02_home", "ui_04_servers", "ui_07_profile", "ui_12_download", "ui_23_folder", "ui_31_moon",
    "ui_32_sun", "ui_46_fps", "ui_62_pickaxe", "ui_63_chest", "ui_64_crafting", "ui_66_book", "ui_69_cape", "ui_70_shirt",
    # icon điều hướng / mục cài đặt của chế độ Cute (lib/art.ts ICONS)
    "ui_08_friends", "ui_14_refresh", "ui_27_shield", "ui_29_star", "ui_41_screenshot",
    "ui_42_monitor", "ui_43_gamepad",
)
BACKGROUNDS = (
    "bg_01_ribbon_clouds bg_02_paper_orbit bg_03_glass_bows bg_04_silk_heart bg_05_star_quilt bg_06_mochi_clouds "
    "bg_07_cherry_branch bg_08_aurora_canopy bg_09_sugar_glass bg_10_pearl_pond bg_11_cloud_cafe bg_12_ribbon_bridge "
    "bg_13_candy_observatory bg_14_bunny_garden bg_15_starlight_library bg_16_origami_flight bg_17_crystal_arch "
    "bg_18_moon_gate bg_19_pillow_fort bg_20_sakura_steps"
).split()


def main() -> None:
    sys.stdout.reconfigure(encoding="utf-8")  # console Windows mặc định cp1252
    args = [a for a in sys.argv[1:] if a != "--launcher-only"]
    launcher_only = "--launcher-only" in sys.argv[1:]
    if len(args) != 1:
        sys.exit(__doc__)
    kit_root = Path(args[0])
    kit = kit_root / "resources/assets/clientui/textures"
    if not kit.is_dir():
        sys.exit(f"Không thấy {kit}")
    project = Path(__file__).resolve().parent.parent
    if not launcher_only:
        mod_textures(kit, kit_root, project / "mod/assets/src/main/resources/assets/clientui/textures")
    launcher(kit, kit_root, project / "public")


def mod_textures(kit: Path, kit_root: Path, dst: Path) -> None:
    if dst.exists():
        shutil.rmtree(dst)
    count = 0

    def put(src: Path, out: Path) -> None:
        nonlocal count
        out.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(src, out)
        out.with_name(out.name + ".mcmeta").write_text(
            json.dumps({"texture": {"blur": True, "clamp": True}}), encoding="utf-8"
        )
        count += 1

    sprites = kit / "gui/sprites"
    for theme in ("cute", "simple"):
        for comp in COMPONENTS:
            for p in sorted((sprites / theme / comp).rglob("*.png")):
                put(p, dst / "ui" / theme / p.relative_to(sprites / theme))
    for p in sorted((sprites / "shared/glyph").glob("*.png")):
        put(p, dst / "ui/glyph" / p.name)
    for name in CAPES:
        put(kit / f"capes/{name}_1024x512.png", dst / f"capes/{name}.png")
    for group, size, name, shrink in ART:
        src = kit / group / str(size) / f"{name}.png"
        out = dst / "art" / f"{name}.png"
        put(src, out)
        if shrink:
            with Image.open(src) as im:
                im.convert("RGBA").resize(shrink, Image.LANCZOS).save(out, optimize=True)
    # Icon mod: tên file theo id (chữ thường) trong mod_icon_map.json; mod tra id → file (ModIcons.java).
    icon_map = json.loads((kit_root / "mod_icon_map.json").read_text(encoding="utf-8"))
    names = {Path(v).name for v in icon_map["exact"].values()}
    for name in sorted(names):
        put(kit / "mod_icons/cute/128" / name, dst / "mod_icons" / name)
    report("mod", count, dst)


def launcher(kit: Path, kit_root: Path, public: Path) -> None:
    dst = public / "ui"
    if dst.exists():
        shutil.rmtree(dst)
    count = 0

    def webp(src: Path, out: Path, size=None, lossless=True) -> None:
        nonlocal count
        out.parent.mkdir(parents=True, exist_ok=True)
        with Image.open(src) as im:
            im = im.convert("RGBA")
            if size:
                im = im.resize(size, Image.LANCZOS)
            if lossless:
                im.save(out, "WEBP", lossless=True, method=6)
            else:
                im.save(out, "WEBP", quality=86, method=6)
        count += 1

    for p in sorted((kit_root / "design_sources/svg/shared/glyph").glob("*.svg")):
        (dst / "glyph").mkdir(parents=True, exist_ok=True)
        shutil.copyfile(p, dst / "glyph" / p.name)
        count += 1
    for name in LAUNCHER_ART:
        webp(kit / "aurora/256" / f"{name}.png", dst / "art" / f"{name}.webp", lossless=False)
    for name in LAUNCHER_ICONS:
        webp(kit / "illustrated_icons/128" / f"{name}.png", dst / "art" / f"{name}.webp", lossless=False)
    for name in BACKGROUNDS:
        webp(kit / "backgrounds/1536" / f"{name}.png", dst / "bg" / f"{name}.webp", size=(1200, 400), lossless=False)
    for moon in ("crystal", "cute_pink_cyan"):
        webp(kit / f"branding/moon_{moon}_256.png", dst / "brand" / f"moon_{moon}.webp", lossless=False)
    # Aurora lớn ở banner trang chủ (Home.tsx).
    webp(kit / "aurora/512/chibi_01_wave.png", dst / "art" / "mascot.webp", lossless=False)
    report("launcher", count, dst)


def report(what: str, count: int, dst: Path) -> None:
    size = sum(f.stat().st_size for f in dst.rglob("*") if f.is_file())
    print(f"{what}: {count} file ({size / 1024 / 1024:.2f} MB) → {dst}")


if __name__ == "__main__":
    main()
