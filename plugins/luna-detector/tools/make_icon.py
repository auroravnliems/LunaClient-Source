"""Tạo icon.png cho resource pack mẫu từ badge.png của mod LunaClient.

Chạy:  python tools/make_icon.py
Ảnh nguồn là 32x32 RGBA; ở đây chép ra và đảm bảo kích thước 32x32 (nếu nguồn lớn hơn thì thu nhỏ bằng LANCZOS).
"""
import sys
from pathlib import Path
from PIL import Image

sys.stdout.reconfigure(encoding="utf-8")
GOC = Path(__file__).resolve().parent.parent
NGUON = GOC.parent.parent / "mod" / "assets" / "src" / "main" / "resources" / "assets" / "lunaclient" / "textures" / "font" / "badge.png"
DICH = GOC / "resourcepack" / "assets" / "lunaclient_icon" / "textures" / "font" / "icon.png"

anh = Image.open(NGUON).convert("RGBA")
if anh.size != (32, 32):
    anh = anh.resize((32, 32), Image.LANCZOS)
DICH.parent.mkdir(parents=True, exist_ok=True)
anh.save(DICH, optimize=True)
print("Đã ghi", DICH, anh.size, DICH.stat().st_size, "byte")
