"""Chép tập con bộ "LunaClient Synth 80 Crystal V2" vào launcher (giao diện miHoYo 18/11/2026).

Cách dùng (tại thư mục project, cần Pillow + fontTools + brotli):
    python scripts\\copy-synth80.py "<thư-mục-Assets>\\LunaClient-Synth80-V2"

Ghi ra (chỉ thứ launcher thật sự dùng — frontend nhúng trong bộ cài):
  src/app/fonts/be-vietnam-pro-<400|500|600>.woff2   Be Vietnam Pro, cắt còn Latin + tiếng Việt (chữ giao diện)
  src/app/fonts/luna-synth-display-<600|700>.woff2   Luna Synth Display (= Oxanium), chỉ ASCII — KHÔNG có dấu tiếng Việt,
                                                     chỉ dùng cho wordmark / chữ Latin / số (globals.css --font-display)
  src/app/fonts/LICENSE-Oxanium.txt                  giấy phép OFL (Be Vietnam Pro đã có LICENSE-BeVietnamPro.txt)
  public/synth/bg/horizon.webp                       nền chân trời synth 1920×1080 (hero chế độ Simple)
  public/synth/brand/crystal.webp                    logo trăng pha lê 320 px (chế độ Simple)
  public/synth/icons/<tên>.webp                      icon minh hoạ pha lê 128 px (danh sách ICONS, khớp lib/art.ts)
  public/synth/controls/<tên>.svg                    11 SVG điều khiển chuyển sắc

Không dùng public/ui (copy-asset-kit.py xoá và ghi lại thư mục đó). Không chép master, cape, ảnh 512/1024.
"""
import shutil
import sys
from pathlib import Path

from PIL import Image

# Khớp ICONS trong src/lib/art.ts (khoá "synth").
ICONS = (
    "ui_home ui_folder ui_crafting ui_servers inventory_mod pack_organizer ui_sun ui_shirt ui_profile ui_settings "
    "ui_monitor custom_skies fps ui_pickaxe ui_gamepad memory ui_shield ui_multiplayer ui_star rewind "
    "ui_search"  # ui_search: trạng thái trống của Simple (globals.css .empty)
).split()

# Latin cơ bản + Latin-1 + Latin mở rộng A/B (đ, ơ, ư…) + Latin mở rộng bổ sung (ạ…ỹ) + dấu câu, mũi tên, ký hiệu dùng trong giao diện.
TEXT_RANGES = [(0x20, 0x7E), (0xA0, 0xFF), (0x100, 0x17F), (0x1A0, 0x1B0), (0x300, 0x323), (0x1EA0, 0x1EF9),
               (0x2010, 0x2027), (0x2030, 0x203A), (0x2190, 0x2199), (0x2026, 0x2026), (0x20AB, 0x20AB),
               (0x2022, 0x2022), (0x2715, 0x2716), (0x2726, 0x2726), (0x263E, 0x263E), (0x00D7, 0x00D7)]
DISPLAY_RANGES = [(0x20, 0x7E), (0xB7, 0xB7), (0xD7, 0xD7), (0x2010, 0x2027), (0x2039, 0x203A), (0x2190, 0x2199)]


def subset(src: Path, out: Path, ranges) -> None:
    from fontTools import subset as fts

    opts = fts.Options()
    opts.flavor = "woff2"
    opts.layout_features = ["*"]
    opts.name_IDs = ["*"]
    opts.notdef_outline = True
    font = fts.load_font(str(src), opts)
    sub = fts.Subsetter(opts)
    sub.populate(unicodes=[c for a, b in ranges for c in range(a, b + 1)])
    sub.subset(font)
    out.parent.mkdir(parents=True, exist_ok=True)
    fts.save_font(font, str(out), opts)


def webp(src: Path, out: Path, size=None, quality=88) -> None:
    out.parent.mkdir(parents=True, exist_ok=True)
    with Image.open(src) as im:
        im = im.convert("RGBA") if im.mode in ("RGBA", "LA", "P") else im.convert("RGB")
        if size:
            im = im.resize(size, Image.LANCZOS)
        im.save(out, "WEBP", quality=quality, method=6)


def main() -> None:
    sys.stdout.reconfigure(encoding="utf-8")
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    pack = Path(sys.argv[1]) / "assets"
    if not pack.is_dir():
        sys.exit(f"Không thấy {pack}")
    project = Path(__file__).resolve().parent.parent
    fonts = project / "src/app/fonts"
    for w, name in ((400, "Regular"), (500, "Medium"), (600, "SemiBold")):
        subset(pack / f"fonts/BeVietnamPro-{name}.ttf", fonts / f"be-vietnam-pro-{w}.woff2", TEXT_RANGES)
    for w in (600, 700):
        subset(pack / f"fonts/LunaSynthDisplay-{w}.ttf", fonts / f"luna-synth-display-{w}.woff2", DISPLAY_RANGES)
    shutil.copyfile(pack / "fonts/OFL-Oxanium.txt", fonts / "LICENSE-Oxanium.txt")

    dst = project / "public/synth"
    if dst.exists():
        shutil.rmtree(dst)
    webp(pack / "backgrounds/synth-horizon-2560x1440.png", dst / "bg/horizon.webp", size=(1920, 1080), quality=80)
    webp(pack / "brand/luna-crystal-512.png", dst / "brand/crystal.webp", size=(320, 320), quality=90)
    for name in ICONS:
        webp(pack / f"illustrated/128/{name}.png", dst / f"icons/{name}.webp", quality=88)
    (dst / "controls").mkdir(parents=True, exist_ok=True)
    for p in sorted((pack / "controls").glob("*.svg")):
        shutil.copyfile(p, dst / "controls" / p.name)

    for d in (fonts, dst):
        files = [f for f in d.rglob("*") if f.is_file() and (d == dst or f.suffix == ".woff2")]
        size = sum(f.stat().st_size for f in files)
        print(f"{len(files)} file ({size / 1024:.0f} KB) → {d}")


if __name__ == "__main__":
    main()
