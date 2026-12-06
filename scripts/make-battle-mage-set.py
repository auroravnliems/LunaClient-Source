"""Đóng gói bộ cosmetics "Pháp sư chiến trận" (Assets/Cosmetics/sets — mô hình vật phẩm Java, 2 màu) thành 10 gói.

    python scripts/make-battle-mage-set.py [thư-mục-sets] [-o thư-mục-ra]

Màu 1 (texture gốc) = Ngọc bích, màu 2 (texture *_2) = Huyết ngọc. Vị trí:
- mũ, mũ nghiêng: ô đầu, đặt y như nhà thiết kế canh (display.head).
- áo choàng: ô lưng, bám THÂN (quay đầu không kéo áo theo), đỉnh áo ngang cổ.
- trượng: ô vai, đeo chéo sau lưng NGOÀI áo choàng (áo rủ ra sau ~7 px → z 8,5); mặt #1 = texture động 30 khung (tia lấp lánh, phát sáng), 10 khung/giây.
- sách phép: ô hông, treo bên hông.
LƯU Ý bản quyền: bộ này có mã giấy phép của người bán trong mô hình trượng — KHÔNG đưa gói / ảnh vào mã nguồn công khai.
"""

import os
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
TOOL = HERE / "make-cosmetic-pack.py"

COLORS = [("", "ngoc", "Ngọc bích"), ("_2", "huyet", "Huyết ngọc")]

# (tệp mô hình, ô, id, tên, tham số vị trí)
ITEMS = [
    ("battle_mage_hat", "head", "battle_mage_hat", "Mũ Pháp sư", ["--placement", "head", "--attach", "head"]),
    ("battle_mage_hat_light", "head", "battle_mage_hat_tilt", "Mũ Pháp sư nghiêng", ["--placement", "head", "--attach", "head"]),
    # display.head của áo đẩy nó xuống ~2,8 khối (làm cho kiểu armor stand cưỡi người chơi, không phải ô đầu vanilla) →
    # tự đặt: đỉnh áo (y 20) ngang cổ, áo dài 20 px tới đầu gối, tấm trước ngực ở z 4,85.
    ("battle_mage_robe", "back", "battle_mage_robe", "Áo choàng Pháp sư",
     ["--placement", "custom", "--attach", "body", "--translation", "0", "-12", "0"]),
    (
        "battle_mage_staff",
        "shoulder",
        "battle_mage_staff",
        "Trượng Pháp sư",
        ["--placement", "custom", "--attach", "body", "--translation", "0", "-5", "8.5", "--rotation", "0", "0", "35",
         "--scale", "0.9"],
    ),
    (
        "battle_mage_grimoire",
        "hip",
        "battle_mage_grimoire",
        "Sách phép",
        ["--placement", "custom", "--attach", "body", "--translation", "-4.6", "-10.5", "0", "--rotation", "0", "90", "0",
         "--scale", "1.4"],
    ),
]


def main() -> None:
    sys.stdout.reconfigure(encoding="utf-8")
    args = sys.argv[1:]
    out = None
    if "-o" in args:
        i = args.index("-o")
        out = args[i + 1]
        del args[i : i + 2]
    root = Path(args[0]) if args else Path.home() / "OneDrive" / "Desktop" / "Assets" / "Cosmetics" / "sets"
    models = root / "models" / "nazgul_wizard_cosmetics"
    textures = root / "textures" / "sets"
    for suffix, color_id, color_name in COLORS:
        for model, slot, cid, name, placement in ITEMS:
            cmd = [
                sys.executable, str(TOOL), slot, f"{cid}_{color_id}", f"{name} ({color_name})", str(models / f"{model}.json"),
                "--texture", str(textures / f"{model}{suffix}.png"), *placement,
            ]
            if model == "battle_mage_staff":
                cmd += ["--anim", str(textures / f"battle_mage_staff_anim{suffix}.png"), "--fps", "10"]
            if out:
                cmd += ["-o", out]
            r = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8")
            if r.returncode:
                sys.exit(f"Lỗi {cid}_{color_id}: {r.stderr or r.stdout}")
            print(r.stdout.strip().splitlines()[-1])


if __name__ == "__main__":
    os.environ.setdefault("PYTHONIOENCODING", "utf-8")
    main()
