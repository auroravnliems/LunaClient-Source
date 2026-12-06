"""Dựng resource pack ảnh của giao diện Luna trên Horizon (fork D:\\Others\\LunaHorizon, nhánh `luna`).

Mã giao diện nằm trong fork (công khai theo LGPL-3.0); ảnh thì KHÔNG — launcher cài pack này vào instance Horizon,
game đọc qua atlas với khoá `lunaclient:gui/...` (`crates/horizon-client/src/luna/`).

Nguồn: bộ asset của mod Java (`mod/assets/src/main/resources/assets`), cùng ảnh mod Java đang dùng.
Đích:  crates/luna-core/assets/horizon/lunaclient-horizon.zip  (launcher nhúng, nhớ báo dung lượng).

Chạy:  python -I scripts/make-horizon-pack.py
"""

from __future__ import annotations

import io
import json
import sys
import zipfile
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "mod" / "assets" / "src" / "main" / "resources" / "assets"
OUT = ROOT / "crates" / "luna-core" / "assets" / "horizon" / "lunaclient-horizon.zip"
GUI = "assets/lunaclient/textures/gui"

# Icon glyph trắng mà giao diện Horizon dùng (tô màu lúc vẽ). Thêm icon mới → thêm tên vào đây.
GLYPHS = [
    "server", "mods", "language", "accessibility", "settings", "logout", "profile", "friends", "chat",
    "chevron_right", "home", "hud", "cape", "image", "bell", "close", "check", "list",
    # Menu mod (luna/menu.rs).
    "chevron_left", "fps", "cps", "map", "gamepad", "shield", "bolt", "clock", "sprint", "sword", "view_angles",
    "plus", "grid", "heart", "star", "sun", "moon", "cloud", "eye", "book", "search", "refresh", "sort",
    "monitor", "calendar",
    # Radio / Media player (luna/media.rs).
    "music", "headphones",
]
# Icon mod của bộ asset cho thẻ menu mod ở chủ đề Cute (`kit` trong luna/menu.rs) → gui/mod/<tên>.png.
MOD_ICONS = [
    "fps", "cps", "coordinates", "keystrokes", "armorstatus", "potion_effects", "ping", "clock", "combo",
    "reach_display", "inventory_mod", "block_outline", "hit_color", "glint_colorizer", "totem_counter",
    "time_changer", "weather_changer", "lighting", "fog", "chat", "one_seven_visuals", "toggle_sneak",
    "direction_hud", "memory", "pack_organizer", "saturation", "zoom", "freelook",
    # Phần D (luna/extras.rs).
    "custom_skies", "motion_blur", "rewind",
    # Radio / Media player.
    "radio", "media_player",
]
# Bầu trời Luna: ảnh resource pack `luna_sky` của mod Java → gui/sky/... (luna/extras.rs::sky_sprite).
SKY = ROOT / "mod" / "assets" / "src" / "main" / "resources" / "resourcepacks" / "luna_sky" / "assets" / "minecraft"     / "textures" / "environment" / "celestial"
# Motion blur: post_effect + shader GLSL bản 26.3 ("c") của mod Java, chép nguyên (Horizon chạy chuỗi post_effect gốc).
BLUR_LEVELS = 5
MOD_ICON_SIZE = 64
# Aurora của menu mod (Cute): (nguồn trong clientui/textures/art, đích gui/mod, cạnh).
MOD_ART = [("chibi_19_peace", "chibi_peace", 256), ("chibi_10_confused", "chibi_confused", 128)]
GLYPH_SIZE = 64
BG_SIZE = (1280, 720)

# (nguồn, đích trong gui/title, cách xử lý)
TITLE = [
    ("lunaclient/title/synth_horizon.jpg", "synth_horizon", "bg"),
    ("lunaclient/title/beach_bg_12_night_pool.jpg", "night_pool", "bg"),
    ("lunaclient/title/synth_crystal.png", "synth_crystal", (128, 128)),
    ("lunaclient/textures/gui/logo.png", "logo", (128, 128)),
    ("lunaclient/textures/gui/logo_cute.png", "logo_cute", (128, 128)),
    ("clientui/textures/art/chibi_46_welcome.png", "chibi_welcome", None),
]


def cover(im: Image.Image, size: tuple[int, int]) -> Image.Image:
    """Thu ảnh phủ kín `size`, cắt phần thừa ở giữa (object-fit: cover)."""
    tw, th = size
    s = max(tw / im.width, th / im.height)
    im = im.resize((max(tw, round(im.width * s)), max(th, round(im.height * s))), Image.LANCZOS)
    x, y = (im.width - tw) // 2, (im.height - th) // 2
    return im.crop((x, y, x + tw, y + th))


def png(im: Image.Image) -> bytes:
    buf = io.BytesIO()
    im.save(buf, "PNG", optimize=True)
    return buf.getvalue()


def main() -> int:
    # Console Windows mặc định cp1252 không in được tiếng Việt.
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8", errors="replace")
    files: dict[str, bytes] = {}
    for name in GLYPHS:
        p = SRC / "clientui" / "textures" / "ui" / "glyph" / f"{name}.png"
        if not p.exists():
            print(f"THIẾU icon: {p}", file=sys.stderr)
            return 1
        im = Image.open(p).convert("RGBA").resize((GLYPH_SIZE, GLYPH_SIZE), Image.LANCZOS)
        files[f"{GUI}/glyph/{name}.png"] = png(im)
    for name in MOD_ICONS:
        p = SRC / "clientui" / "textures" / "mod_icons" / f"{name}.png"
        if not p.exists():
            print(f"THIẾU icon mod: {p}", file=sys.stderr)
            return 1
        im = Image.open(p).convert("RGBA").resize((MOD_ICON_SIZE, MOD_ICON_SIZE), Image.LANCZOS)
        files[f"{GUI}/mod/{name}.png"] = png(im)
    for src, dst, size in MOD_ART:
        p = SRC / "clientui" / "textures" / "art" / f"{src}.png"
        if not p.exists():
            print(f"THIẾU ảnh: {p}", file=sys.stderr)
            return 1
        im = Image.open(p).convert("RGBA")
        im.thumbnail((size, size), Image.LANCZOS)
        files[f"{GUI}/mod/{dst}.png"] = png(im)
    # Cape miễn phí (luna/capes.rs đọc thẳng từ zip này, không qua atlas): 512×256 = cỡ ô cape HD của fork (cape 64×32 ×8).
    for cape in ("moon", "aurora"):
        p = SRC / "clientui" / "textures" / "capes" / f"{cape}.png"
        if not p.exists():
            print(f"THIẾU cape: {p}", file=sys.stderr)
            return 1
        im = Image.open(p).convert("RGBA").resize((512, 256), Image.BOX)
        files[f"assets/lunaclient/capes/{cape}/cape.png"] = png(im)
    for src, dst, how in TITLE:
        p = SRC / src
        if not p.exists():
            print(f"THIẾU ảnh: {p}", file=sys.stderr)
            return 1
        im = Image.open(p)
        if how == "bg":
            im = cover(im.convert("RGB"), BG_SIZE)
        else:
            im = im.convert("RGBA")
            if how is not None:
                im = im.resize(how, Image.LANCZOS)
        files[f"{GUI}/title/{dst}.png"] = png(im)

    # Huy hiệu LunaClient trong Tab = đúng ảnh glyph `` của mod Java (logo hồng 32 px, giữ ở mọi chế độ — ASSET_KIT §2).
    badge = SRC / "lunaclient" / "textures" / "font" / "badge.png"
    if not badge.exists():
        print(f"THIẾU huy hiệu: {badge}", file=sys.stderr)
        return 1
    files[f"{GUI}/badge.png"] = badge.read_bytes()
    # Glyph U+E7C1 mà placeholder `%lunaclient_icon%` của plugin luna-detector trả về: mod Java vẽ nhờ
    # `minecraft:default` trong jar tài nguyên; Horizon gộp font/*.json giữa các pack như vanilla
    # (horizon-client-render packs.rs `merge_stacks`) → chép nguyên default.json + ảnh của nó, thiếu thì ra ô vuông.
    files["assets/lunaclient/textures/font/badge.png"] = badge.read_bytes()
    font = SRC / "minecraft" / "font" / "default.json"
    if not font.exists():
        print(f"THIẾU font glyph: {font}", file=sys.stderr)
        return 1
    if "" not in json.loads(font.read_text(encoding="utf-8"))["providers"][0]["chars"][0]:
        print(f"{font} không còn khai báo U+E7C1", file=sys.stderr)
        return 1

    sky = sorted(SKY.rglob("*.png"))
    if not sky:
        print(f"THIẾU ảnh bầu trời: {SKY}", file=sys.stderr)
        return 1
    for p in sky:
        files[f"{GUI}/sky/{p.relative_to(SKY).as_posix()}"] = p.read_bytes()
    texts: dict[str, bytes] = {"assets/minecraft/font/default.json": font.read_bytes()}
    for i in range(1, BLUR_LEVELS + 1):
        for rel in (f"post_effect/motion_blur_c{i}.json", f"shaders/post/motion_blur_c{i}.fsh"):
            p = SRC / "lunaclient" / rel
            if not p.exists():
                print(f"THIẾU motion blur: {p}", file=sys.stderr)
                return 1
            texts[f"assets/lunaclient/{rel}"] = p.read_bytes()

    meta = {
        "pack": {
            "description": "Ảnh giao diện LunaClient cho Horizon",
            # 26.3 dùng min/max_format; pack_format giữ cho bản đọc kiểu cũ.
            "pack_format": 80,
            "min_format": 0,
            "max_format": 999,
        }
    }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(OUT, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("pack.mcmeta", json.dumps(meta, ensure_ascii=False, indent=2))
        for name in sorted(files):
            # PNG đã nén sẵn → lưu thẳng, khỏi nén lại.
            z.writestr(zipfile.ZipInfo(name), files[name], compress_type=zipfile.ZIP_STORED)
        for name in sorted(texts):
            z.writestr(name, texts[name])
    print(f"{OUT}  {OUT.stat().st_size:,} byte  ({len(files)} ảnh)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
