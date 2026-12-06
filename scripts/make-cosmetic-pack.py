"""Đóng gói một cosmetic cho máy chủ (services/badge-api/src/cosmetics.rs, đọc đầu tệp đó để biết định dạng gói).

Cape tĩnh:  python scripts/make-cosmetic-pack.py cape <id> "<Tên>" <ảnh.png> [--size 1024]
Cape động:  python scripts/make-cosmetic-pack.py cape <id> "<Tên>" <thư-mục-frames> --fps 20 [--size 512]
Mô hình:    python scripts/make-cosmetic-pack.py head|back|shoulder <id> "<Tên>" <mô-hình.bbmodel> [--texture ảnh.png]
Vật phẩm:   python scripts/make-cosmetic-pack.py head|back|shoulder|hip <id> "<Tên>" <mô-hình.json> --texture ảnh.png
                [--anim dải-khung.png --fps 10] [--placement head|custom] [--attach head|body]
                [--translation X Y Z] [--rotation X Y Z] [--scale S] [--no-glow]
Chung:      [--preview ảnh.png] [-o thư-mục]

Vật phẩm Java (Blockbench "Java Block/Item", như bộ ItemsAdder / Nexo): UV từng mặt, khối xoay, texture #0 (--texture) và
#1 động (--anim: dải dọc nhiều khung vuông, cắt thành frames/; mặt #1 phát sáng trừ khi --no-glow). --placement head = y
hệt game đặt vật phẩm ở ô đầu + display.head của mô hình (mũ; áo choàng thì thêm --attach body để bám theo thân);
--placement custom = Luna tự đặt bằng --translation (pixel) / --rotation (độ) / --scale (món vốn để cầm tay).

Cape: ảnh theo bố cục cape gốc Minecraft (64×32, phóng N lần — atlas Synth80-V2 là 1024×512). `--size` = chiều rộng đích
(tỉ lệ 2:1), mặc định 512 (cape động 120 khung ≈ 4,6 MB). Thiếu --preview thì lấy mặt ngoài của khung đầu.

Mô hình: tệp Blockbench kiểu "Modded Entity" / "Java Entity" với **Box UV** (per-face UV bị từ chối — mod dựng bằng hệ mô hình
gốc của game, chỉ hiểu Box UV). Toạ độ như đang dựng trên người chơi Blockbench: điểm (0, 24, 0) là cổ (gốc của đầu và thân).
Đầu (`head`) bám theo đầu; lưng / vai (`back`, `shoulder`) bám theo thân. Đổi toạ độ giống bộ xuất Java của Blockbench:
x và y đảo dấu, y tính từ gốc nhóm cha, xoay x/y đảo dấu. Texture lấy ảnh nhúng đầu tiên trong .bbmodel (hoặc --texture, được
phép to hơn độ phân giải UV — UV tính theo tỉ lệ).

Gói ra: <thư-mục>/<id>.zip (mặc định %LOCALAPPDATA%/LunaClientBuild/cosmetics) — rồi scripts/upload-cosmetics.ps1.
"""

import argparse
import base64
import io
import json
import math
import os
import sys
import zipfile
from pathlib import Path

from PIL import Image

MODEL_KINDS = ("head", "back", "shoulder", "hip")
MAX_CUBES = 512
NECK = (0.0, 24.0, 0.0)


def png_bytes(im: Image.Image) -> bytes:
    buf = io.BytesIO()
    im.save(buf, "PNG", optimize=True)
    return buf.getvalue()


# ----------------------------------------------------------------------------------------------- Cape

def fit(im: Image.Image, width: int) -> Image.Image:
    im = im.convert("RGBA")
    w, h = im.size
    if w != 2 * h:
        sys.exit(f"Ảnh cape phải tỉ lệ 2:1 (bố cục 64×32), đang là {w}×{h}")
    return im if w == width else im.resize((width, width // 2), Image.LANCZOS)


def outer_face(im: Image.Image) -> Image.Image:
    """Mặt ngoài cape (x1..11, y1..17 trên lưới 64×32) phóng lên 160×256 làm ảnh xem trước."""
    s = im.size[0] / 64
    face = im.crop((round(1 * s), round(1 * s), round(11 * s), round(17 * s)))
    return face.resize((160, 256), Image.LANCZOS)


def cape_files(a, files: dict, meta: dict) -> Image.Image:
    if a.size % 64 or not 64 <= a.size <= 2048:
        sys.exit("--size phải là bội của 64, từ 64 tới 2048")
    if a.source.is_dir():
        frames = sorted(p for p in a.source.iterdir() if p.suffix.lower() == ".png")
        if not frames:
            sys.exit(f"Không có PNG trong {a.source}")
        if not a.fps or not 1 <= a.fps <= 30:
            sys.exit("Cape động cần --fps 1–30")
        if len(frames) > 240:
            sys.exit("Tối đa 240 khung")
        first = None
        for i, p in enumerate(frames):
            im = fit(Image.open(p), a.size)
            first = first or im
            files[f"frames/{i:03}.png"] = png_bytes(im)
        meta["fps"] = a.fps
        print(f"{len(frames)} khung {a.size}×{a.size // 2}, {a.fps} fps ({len(frames) / a.fps:.1f} giây/vòng)")
    else:
        first = fit(Image.open(a.source), a.size)
        files["cape.png"] = png_bytes(first)
    return outer_face(first)


# --------------------------------------------------------------------------------------------- Mô hình

def mc_local(v, parent):
    """Điểm tuyệt đối Blockbench → toạ độ cục bộ Minecraft so với gốc cha (x, y đảo dấu)."""
    return [-(v[0] - parent[0]), -(v[1] - parent[1]), v[2] - parent[2]]


def rot(r):
    if not r:
        return [0.0, 0.0, 0.0]
    return [-math.radians(r[0]), -math.radians(r[1]), math.radians(r[2])]


def nonzero(r) -> bool:
    return bool(r) and any(abs(x) > 1e-6 for x in r)


def convert_model(path: Path):
    d = json.loads(path.read_text(encoding="utf-8"))
    meta = d.get("meta", {})
    if meta.get("box_uv") is False:
        sys.exit("Mô hình phải dùng Box UV (File → Project → bật Box UV). Per-face UV chưa hỗ trợ.")
    res = d.get("resolution") or {"width": 64, "height": 32}
    elements = {e["uuid"]: e for e in d.get("elements", [])}
    count = 0

    def cube(e, origin, mirror):
        nonlocal count
        if e.get("box_uv") is False:
            sys.exit(f"Khối '{e.get('name')}' dùng per-face UV — hãy bật Box UV cho cả mô hình")
        if e.get("type", "cube") != "cube":
            sys.exit(f"Chỉ hỗ trợ khối lập phương (gặp '{e.get('type')}' ở '{e.get('name')}')")
        f, t = e["from"], e["to"]
        size = [t[i] - f[i] for i in range(3)]
        if any(s < 0 or s > 64 for s in size):
            sys.exit(f"Khối '{e.get('name')}' có kích thước lạ {size}")
        count += 1
        return {
            "origin": [origin[0] - t[0], origin[1] - t[1], f[2] - origin[2]],
            "size": size,
            "uv": e.get("uv_offset") or [0, 0],
            "inflate": e.get("inflate") or 0,
            "mirror": bool(e.get("mirror_uv") or mirror),
        }

    def element_into(part, e, origin, mirror):
        if e.get("visibility") is False or e.get("export") is False:
            return
        if nonzero(e.get("rotation")):
            # Khối tự xoay → một phần con xoay quanh tâm của khối.
            o = e.get("origin") or origin
            part["children"].append(
                {"pivot": mc_local(o, origin), "rotation": rot(e["rotation"]), "cubes": [cube(e, o, mirror)], "children": []}
            )
        else:
            part["cubes"].append(cube(e, origin, mirror))

    def group(g, parent_origin, mirror):
        o = g.get("origin") or parent_origin
        mirror = bool(g.get("mirror_uv") or mirror)
        part = {"pivot": mc_local(o, parent_origin), "rotation": rot(g.get("rotation")), "cubes": [], "children": []}
        for c in g.get("children", []):
            if isinstance(c, str):
                if c in elements:
                    element_into(part, elements[c], o, mirror)
            elif c.get("visibility") is not False and c.get("export") is not False:
                part["children"].append(group(c, o, mirror))
        return part

    root = {"pivot": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0], "cubes": [], "children": []}
    for item in d.get("outliner", []):
        if isinstance(item, str):
            if item in elements:
                element_into(root, elements[item], NECK, False)
        elif item.get("visibility") is not False and item.get("export") is not False:
            root["children"].append(group(item, NECK, False))
    if count == 0:
        sys.exit("Mô hình không có khối nào")
    if count > MAX_CUBES:
        sys.exit(f"Tối đa {MAX_CUBES} khối (đang {count})")
    texture = None
    for t in d.get("textures", []):
        src = t.get("source", "")
        if src.startswith("data:image/png;base64,"):
            texture = Image.open(io.BytesIO(base64.b64decode(src.split(",", 1)[1])))
            break
    return root, [int(res["width"]), int(res["height"])], texture, count


def item_files(a, files: dict, meta: dict):
    """Mô hình vật phẩm Java (.json) → item.json (chỉ elements + display.head) + texture.png [+ frames/ từ --anim]."""
    d = json.loads(a.source.read_text(encoding="utf-8"))
    els = d.get("elements") or []
    if not els or len(els) > 1024:
        sys.exit("Mô hình vật phẩm cần 1–1024 elements")
    refs = set()
    for e in els:
        for face in (e.get("faces") or {}).values():
            refs.add(face.get("texture", "#0"))
    if not refs <= {"#0", "#1"}:
        sys.exit(f"Chỉ hỗ trợ texture #0 và #1 (gặp {sorted(refs)})")
    if "#1" in refs and not a.anim:
        sys.exit("Mô hình có mặt dùng #1 — truyền --anim <dải khung>.png")
    if not a.texture:
        sys.exit("Thiếu --texture (texture #0)")
    tex = Image.open(a.texture).convert("RGBA")
    if max(tex.size) > 2048:
        sys.exit("Texture tối đa 2048")
    item = {"elements": els}
    head = (d.get("display") or {}).get("head")
    if head:
        item["display"] = {"head": head}
    if a.placement == "head" and not head:
        sys.exit("Mô hình không có display.head — dùng --placement custom")
    files["item.json"] = json.dumps(item, separators=(",", ":")).encode("utf-8")
    files["texture.png"] = png_bytes(tex)
    placement = {"mode": a.placement, "attach": a.attach}
    if a.placement == "custom":
        placement.update({"translation": a.translation, "rotation": a.rotation, "scale": [a.scale] * 3})
    if a.no_glow:
        placement["glow"] = False
    meta["placement"] = placement
    if a.anim:
        strip = Image.open(a.anim).convert("RGBA")
        w, h = strip.size
        if h % w:
            sys.exit(f"Dải khung {w}×{h}: chiều cao phải là bội của chiều rộng (khung vuông)")
        n = h // w
        if not 1 <= n <= 240:
            sys.exit("1–240 khung")
        for i in range(n):
            files[f"frames/{i:03}.png"] = png_bytes(strip.crop((0, i * w, w, (i + 1) * w)))
        meta["fps"] = a.fps or 10
        print(f"Texture động: {n} khung {w}×{w}, {meta['fps']} fps ({n / meta['fps']:.1f} giây/vòng)")
    print(f"{len(els)} khối, {a.placement} → bám {a.attach}, texture {tex.size[0]}×{tex.size[1]}")
    return tex.resize((min(256, tex.size[0] * 4), min(256, tex.size[1] * 4)), Image.NEAREST)


def model_files(a, files: dict, meta: dict):
    if a.source.suffix.lower() == ".json":
        return item_files(a, files, meta)
    if a.source.suffix.lower() != ".bbmodel":
        sys.exit("Mô hình cần tệp .bbmodel (Box UV) hoặc .json (vật phẩm Java)")
    root, tex_size, embedded, count = convert_model(a.source)
    texture = Image.open(a.texture) if a.texture else embedded
    if texture is None:
        sys.exit("Không thấy texture nhúng trong .bbmodel — truyền --texture ảnh.png")
    texture = texture.convert("RGBA")
    tw, th = texture.size
    if tw * tex_size[1] != th * tex_size[0]:
        sys.exit(f"Texture {tw}×{th} không cùng tỉ lệ với độ phân giải UV {tex_size[0]}×{tex_size[1]}")
    if tw > 2048 or th > 2048:
        sys.exit("Texture tối đa 2048")
    attach = "head" if a.kind == "head" else "body"
    files["model.json"] = json.dumps({"format": 1, "attach": attach, "textureSize": tex_size, "root": root}).encode("utf-8")
    files["texture.png"] = png_bytes(texture)
    print(f"{count} khối, bám theo {attach}, texture {tw}×{th} (UV {tex_size[0]}×{tex_size[1]})")
    return texture.resize((min(320, tw), max(1, min(320, tw) * th // tw)), Image.NEAREST)


def main() -> None:
    sys.stdout.reconfigure(encoding="utf-8")
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("kind", choices=["cape", *MODEL_KINDS])
    ap.add_argument("id")
    ap.add_argument("name")
    ap.add_argument("source", type=Path)
    ap.add_argument("--fps", type=int)
    ap.add_argument("--size", type=int, default=512)
    ap.add_argument("--texture", type=Path)
    ap.add_argument("--anim", type=Path)
    ap.add_argument("--placement", choices=["head", "custom"], default="head")
    ap.add_argument("--attach", choices=["head", "body"], default="head")
    ap.add_argument("--translation", type=float, nargs=3, default=[0.0, 0.0, 0.0])
    ap.add_argument("--rotation", type=float, nargs=3, default=[0.0, 0.0, 0.0])
    ap.add_argument("--scale", type=float, default=1.0)
    ap.add_argument("--no-glow", action="store_true")
    ap.add_argument("--preview", type=Path)
    ap.add_argument("-o", "--out", type=Path, default=Path(os.environ.get("LOCALAPPDATA", ".")) / "LunaClientBuild" / "cosmetics")
    a = ap.parse_args()

    if not (a.id and all(c.islower() or c.isdigit() or c == "_" for c in a.id) and len(a.id) <= 40):
        sys.exit("id chỉ gồm a-z, 0-9, _ (tối đa 40)")
    if not a.name.strip() or len(a.name) > 48:
        sys.exit("Tên trống hoặc dài quá 48 ký tự")

    files: dict[str, bytes] = {}
    meta = {"format": 1, "id": a.id, "name": a.name, "kind": a.kind}
    fallback = cape_files(a, files, meta) if a.kind == "cape" else model_files(a, files, meta)
    preview = Image.open(a.preview).convert("RGBA") if a.preview else fallback
    preview.thumbnail((320, 512))
    files["preview.png"] = png_bytes(preview)
    files["cosmetic.json"] = json.dumps(meta, ensure_ascii=False).encode("utf-8")

    a.out.mkdir(parents=True, exist_ok=True)
    out = a.out / f"{a.id}.zip"
    # PNG đã nén sẵn: lưu nguyên (STORED) cho nhanh, chỉ nén json.
    with zipfile.ZipFile(out, "w") as z:
        for name, data in files.items():
            z.writestr(name, data, zipfile.ZIP_DEFLATED if name.endswith(".json") else zipfile.ZIP_STORED)
    print(f"Đã tạo {out} ({out.stat().st_size / 1024:.0f} KB)")


if __name__ == "__main__":
    main()
