"""Ảnh màn hình chính trong game cho chủ đề Synth 80 (giao diện trong game 19/11/2026).

Cách dùng (tại thư mục project):
    python scripts\\make-title-synth.py "<thư-mục-Assets>\\LunaClient-Synth80-V2"

Sinh vào mod/assets/src/main/resources/assets/lunaclient/title/ (jar asset của mod, nạp bằng ExtTex):
  synth_horizon.jpg   nền chân trời synth 1600×900 (JPEG 84 — mod đọc bằng ImageIO, không đọc được webp)
  synth_crystal.png   logo trăng pha lê 384 px
"""

import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
DST = ROOT / "mod/assets/src/main/resources/assets/lunaclient/title"


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    pack = Path(sys.argv[1]) / "assets"
    DST.mkdir(parents=True, exist_ok=True)

    bg = Image.open(pack / "backgrounds/synth-horizon-2560x1440.png").convert("RGB")
    bg = bg.resize((1600, 900), Image.LANCZOS)
    bg.save(DST / "synth_horizon.jpg", "JPEG", quality=84, optimize=True, progressive=False)

    logo = Image.open(pack / "brand/luna-crystal-512.png").convert("RGBA")
    logo = logo.resize((384, 384), Image.LANCZOS)
    logo.save(DST / "synth_crystal.png", optimize=True)

    for f in ("synth_horizon.jpg", "synth_crystal.png"):
        print(f"{f}: {(DST / f).stat().st_size:,} byte")


if __name__ == "__main__":
    main()
