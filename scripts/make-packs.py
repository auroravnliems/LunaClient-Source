"""Tạo resource pack dựng sẵn cho mod (nằm trong jar tài nguyên lunaclient_assets, bật/tắt từ menu mod):

- glint_<màu>: ánh phù phép đổi màu (module "Màu ánh phù phép"). Hoạ tiết tự vẽ (sóng chéo + nhiễu), không chép ảnh của game.
- luna_sky: mặt trời + mặt trăng kiểu Luna (module "Bầu trời Luna"); mặt trăng lấy từ logo moon_crystal của bộ asset.

Ghi cả đường dẫn cũ (≤1.21.10: environment/sun.png, moon_phases.png, misc/enchanted_glint_entity.png) và mới
(1.21.11+: environment/celestial/..., misc/enchanted_glint_armor.png) để một pack dùng được cho mọi bản.

Cách dùng (tại thư mục project):  python scripts/make-packs.py
"""

import json
import math
import random
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "mod" / "assets" / "src" / "main" / "resources" / "resourcepacks"
KIT = Path.home() / "OneDrive" / "Desktop" / "Assets" / "Luna_Tachyon_Asset_Kit"

GLINTS = {
    "red": ((255, 70, 70), "Đỏ"),
    "blue": ((80, 140, 255), "Xanh dương"),
    "green": ((90, 255, 120), "Xanh lá"),
    "gold": ((255, 200, 60), "Vàng"),
    "pink": ((255, 110, 210), "Hồng"),
    "white": ((235, 235, 255), "Trắng"),
}


def mcmeta(path: Path, description: str) -> None:
    # pack_format 34 = 1.21; min/max_format cho 1.21.9+ (định dạng mới), supported_formats cho bản cũ.
    meta = {
        "pack": {
            "description": description,
            "pack_format": 34,
            "supported_formats": [34, 1000],
            "min_format": 34,
            "max_format": 1000,
        }
    }
    path.write_text(json.dumps(meta, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def blur_meta(png: Path) -> None:
    png.with_name(png.name + ".mcmeta").write_text('{"texture": {"blur": true}}\n', encoding="utf-8")


def glint_texture(color: tuple[int, int, int], size: int = 64) -> Image.Image:
    """Sóng chéo lặp liền (tile) + nhiễu nhẹ; sáng = mạnh (game cộng màu ánh phù phép lên vật phẩm)."""
    rnd = random.Random(7)
    phases = [rnd.random() * math.tau for _ in range(4)]
    img = Image.new("RGB", (size, size))
    px = img.load()
    for y in range(size):
        for x in range(size):
            u, v = x / size, y / size
            s = (
                0.55 * math.sin(math.tau * (u + v) * 2 + phases[0])
                + 0.30 * math.sin(math.tau * (u * 3 - v) + phases[1])
                + 0.20 * math.sin(math.tau * (u - v * 2) * 2 + phases[2])
            )
            # Độ sáng trung bình ~0,5 như ánh phù phép gốc (game cộng màu lên vật phẩm, tối quá thì gần như không thấy).
            k = max(0.0, min(1.0, 0.5 + 0.5 * s + (rnd.random() - 0.5) * 0.03))
            px[x, y] = tuple(int(c * k) for c in color)
    return img


def make_glints() -> None:
    for name, (color, title) in GLINTS.items():
        pack = OUT / f"glint_{name}"
        misc = pack / "assets" / "minecraft" / "textures" / "misc"
        misc.mkdir(parents=True, exist_ok=True)
        mcmeta(pack / "pack.mcmeta", f"Ánh phù phép màu {title.lower()} (LunaClient)")
        tex = glint_texture(color)
        for f in ["enchanted_glint_item.png", "enchanted_glint_armor.png", "enchanted_glint_entity.png"]:
            tex.save(misc / f, optimize=True)
            blur_meta(misc / f)


def glow_disc(size: int, core: tuple[int, int, int], glow: tuple[int, int, int]) -> Image.Image:
    """Mặt trời: lõi tròn sáng + quầng mờ trên nền đen (game vẽ mặt trời kiểu cộng sáng, đen = trong suốt)."""
    big = size * 8
    img = Image.new("RGB", (big, big), (0, 0, 0))
    d = ImageDraw.Draw(img)
    c = big / 2
    d.ellipse([c - big * 0.30, c - big * 0.30, c + big * 0.30, c + big * 0.30], fill=glow)
    img = img.filter(ImageFilter.GaussianBlur(big * 0.08))
    d = ImageDraw.Draw(img)
    d.ellipse([c - big * 0.20, c - big * 0.20, c + big * 0.20, c + big * 0.20], fill=core)
    return img.resize((size, size), Image.LANCZOS)


# Thứ tự pha trăng của game (moon_phases.png: 4 cột × 2 hàng) và tên file từ 1.21.11.
PHASES = [
    ("full_moon", 1.0), ("waning_gibbous", 0.75), ("third_quarter", 0.5), ("waning_crescent", 0.25),
    ("new_moon", 0.0), ("waxing_crescent", -0.25), ("first_quarter", -0.5), ("waxing_gibbous", -0.75),
]


def moon_phase(base: Image.Image, lit: float) -> Image.Image:
    """Che bóng theo pha: lit > 0 là trăng khuyết dần (bóng bên phải), < 0 là trăng tròn dần (bóng bên trái)."""
    size = base.size[0]
    if lit == 1.0:
        return base
    shade = Image.new("L", (size * 4, size * 4), 255)
    d = ImageDraw.Draw(shade)
    s = size * 4
    if lit == 0.0:
        d.rectangle([0, 0, s, s], fill=40)
    else:
        frac = abs(lit)
        # Bóng = hình tròn lệch sang một bên, phần còn sáng ~ frac.
        off = s * frac * 1.1
        if lit > 0:
            d.ellipse([s * 0.5 + off - s * 0.55, -s * 0.05, s * 0.5 + off + s * 0.55, s * 1.05], fill=40)
        else:
            d.ellipse([s * 0.5 - off - s * 0.55, -s * 0.05, s * 0.5 - off + s * 0.55, s * 1.05], fill=40)
    shade = shade.filter(ImageFilter.GaussianBlur(s * 0.03)).resize((size, size), Image.LANCZOS)
    out = Image.new("RGB", (size, size))
    out.paste(Image.composite(base, Image.new("RGB", (size, size)), Image.new("L", (size, size), 255)))
    px, sp = out.load(), shade.load()
    for y in range(size):
        for x in range(size):
            k = sp[x, y] / 255
            r, g, b = px[x, y]
            px[x, y] = (int(r * k), int(g * k), int(b * k))
    return out


def make_sky() -> None:
    pack = OUT / "luna_sky"
    env = pack / "assets" / "minecraft" / "textures" / "environment"
    (env / "celestial" / "moon").mkdir(parents=True, exist_ok=True)
    mcmeta(pack / "pack.mcmeta", "Bầu trời Luna: mặt trời hồng, mặt trăng pha lê (LunaClient)")

    sun = glow_disc(32, (255, 236, 220), (255, 120, 170))
    sun.save(env / "sun.png", optimize=True)
    sun.save(env / "celestial" / "sun.png", optimize=True)

    # Mặt trăng: logo moon_crystal trên nền đen, chừa lề như mặt trăng gốc.
    logo = Image.open(KIT / "branding" / "masters" / "moon_crystal.png").convert("RGBA")
    canvas = Image.new("RGBA", (256, 256), (0, 0, 0, 255))
    inner = logo.resize((180, 180), Image.LANCZOS)
    canvas.alpha_composite(inner, (38, 38))
    base = canvas.convert("RGB").resize((32, 32), Image.LANCZOS)
    grid = Image.new("RGB", (128, 64))
    for i, (name, lit) in enumerate(PHASES):
        ph = moon_phase(base, lit)
        ph.save(env / "celestial" / "moon" / f"{name}.png", optimize=True)
        grid.paste(ph, ((i % 4) * 32, (i // 4) * 32))
    grid.save(env / "moon_phases.png", optimize=True)


def main() -> None:
    import sys
    sys.stdout.reconfigure(encoding="utf-8")
    make_glints()
    make_sky()
    total = sum(f.stat().st_size for f in OUT.rglob("*") if f.is_file())
    print(f"Đã tạo pack ở {OUT} — {total / 1024:.1f} KB")


if __name__ == "__main__":
    main()
