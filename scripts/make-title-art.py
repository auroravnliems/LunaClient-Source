"""Ảnh cho màn hình chính trong game (bản xuất Luna UI Studio 30–31/10/2026) → jar tài nguyên của mod.

Nằm ở assets/lunaclient/title/ (KHÔNG phải textures/): mod tự nạp bằng ExtTex (ImageIO) nên nền dùng được JPEG —
nhẹ hơn PNG nhiều lần.

    python scripts/make-title-art.py
"""

import sys
from pathlib import Path

from PIL import Image

KIT = Path.home() / "OneDrive" / "Desktop" / "Assets" / "Luna_Tachyon_Asset_Kit"
OUT = Path(__file__).resolve().parent.parent / "mod" / "assets" / "src" / "main" / "resources" / "assets" / "lunaclient" / "title"

# (nguồn, tên ra, cỡ (rộng, cao) hoặc None = giữ, định dạng, vùng cắt (trái, trên, phải, dưới) theo tỉ lệ hoặc None)
# Bản xuất Studio 31/10/2026 "man-hinh-chinh-lunanw-ban-ngay" (cute): ảnh hồ bơi đêm đặt x -894 rộng 2174 trong khung 1280
# → chỉ thấy 1280/2174 phần bên phải → cắt sẵn đúng phần đó. Ảnh này thuộc bộ Beach: người dùng đồng ý đưa vào jar (04/11).
# Simple ("…-nhap") dùng panorama của game, không có ảnh nền.
ITEMS = [
    ("illustrations/masters/beach_bg_12_night_pool.png", "beach_bg_12_night_pool.jpg", None, "JPEG", (894 / 2174, 0, 1, 1)),
    ("branding/masters/moon_crystal.png", "moon_crystal.png", (512, 512), "PNG", None),
    ("branding/masters/moon_cute_pink_cyan.png", "moon_cute_pink_cyan.png", (512, 512), "PNG", None),
]


def main() -> None:
    sys.stdout.reconfigure(encoding="utf-8")
    OUT.mkdir(parents=True, exist_ok=True)
    total = 0
    for old in OUT.iterdir():
        if old.name not in {it[1] for it in ITEMS}:
            old.unlink()
            print(f"  xoá {old.name} (không còn dùng)")
    for src, name, size, fmt, crop in ITEMS:
        im = Image.open(KIT / src)
        im = im.convert("RGB" if fmt == "JPEG" else "RGBA")
        if crop:
            w, h = im.size
            im = im.crop((round(crop[0] * w), round(crop[1] * h), round(crop[2] * w), round(crop[3] * h)))
        if size:
            im = im.resize(size, Image.LANCZOS)
        out = OUT / name
        if fmt == "JPEG":
            im.save(out, "JPEG", quality=88, optimize=True)
        else:
            im.save(out, "PNG", optimize=True)
        total += out.stat().st_size
        print(f"  {name:32} {im.size[0]}x{im.size[1]}  {out.stat().st_size / 1024:.0f} KB")
    print(f"Tổng {total / 1024:.0f} KB → {OUT}")


if __name__ == "__main__":
    main()
