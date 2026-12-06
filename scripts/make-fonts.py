"""Tạo font giao diện cho mod LunaClient: DM Sans (font Lunar Client dùng) + dấu tiếng Việt ghép thêm + DejaVu Sans (ký hiệu).

DM Sans không có dấu hỏi (̉), chấm dưới (̣) và móc của ơ/ư, nên các ký tự tiếng Việt kép (ạ ả ấ ầ ẩ ẫ ậ … ơ ư ờ ự) bị thiếu.
Script lấy 3 dấu đó từ Be Vietnam Pro (cùng phong cách hình học, cùng UPM 1000, OFL) rồi ghép đủ bộ chữ tiếng Việt bằng
glyph tổ hợp, theo quy ước đặt dấu của Be Vietnam Pro: sắc/hỏi lệch phải dấu mũ, huyền lệch trái, ngã và dấu trên ă chồng lên.
Font ra đổi tên họ thành "Luna UI" (bản sửa đổi theo OFL; DM Sans không có Reserved Font Name).

Cách dùng: python scripts/make-fonts.py <thư-mục-nguồn> <thư-mục-ra>
  nguồn cần (google/fonts): DMSans-var.ttf (ofl/dmsans/DMSans[opsz,wght].ttf), BeVietnamPro-Regular.ttf,
  BeVietnamPro-SemiBold.ttf (ofl/bevietnampro), dejavu/DejaVuSans.ttf (bản 2.37)
  cần: pip install fonttools ttfautohint-py — script tự chạy ttfautohint cho 2 file chữ
  rồi chép 3 file .ttf vào mod/src/main/resources/lunaclient/fonts/ (kèm LICENSE-DMSans.txt / LICENSE-BeVietnamPro.txt)
"""
import subprocess
import sys
import unicodedata
from pathlib import Path

from fontTools import subset
from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

src, out = Path(sys.argv[1]), Path(sys.argv[2])
sys.stdout.reconfigure(encoding="utf-8")  # console Windows mặc định cp1252
out.mkdir(parents=True, exist_ok=True)

OPSZ = 12  # trục cỡ quang học của DM Sans (9–40): nhỏ = nét chắc, khoảng chữ rộng hơn, hợp chữ 9px của GUI
WEIGHTS = (("luna-regular.ttf", 400, "BeVietnamPro-Regular.ttf", "Regular"),
           ("luna-bold.ttf", 600, "BeVietnamPro-SemiBold.ttf", "SemiBold"))

LATIN = "U+0020-007E,U+00A0-024F,U+0300-036F,U+1E00-1EFF,U+2000-206F,U+20A0-20CF,U+2100-214F,U+2190-21FF"
SYMBOLS = "U+0370-03FF,U+0400-04FF,U+2190-21FF,U+2200-22FF,U+2300-23FF,U+2460-24FF,U+2500-25FF,U+2600-26FF,U+2700-27BF"

GRAVE, ACUTE, CIRC, TILDE, BREVE, HOOK, HORN, DOT = 0x300, 0x301, 0x302, 0x303, 0x306, 0x309, 0x31B, 0x323
TONES = (GRAVE, ACUTE, TILDE, HOOK)
VIETNAMESE = [chr(c) for c in range(0x1EA0, 0x1EFA)] + list("ƠơƯư")


def bounds(gs, name):
    p = BoundsPen(gs)
    gs[name].draw(p)
    return p.bounds or (0, 0, 0, 0)


def copy_outline(donor_gs, name, dx=0, dy=0):
    """Chép đường nét (đã phân rã component) của glyph font khác, dịch (dx, dy)."""
    rec = DecomposingRecordingPen(donor_gs)
    donor_gs[name].draw(rec)
    pen = TTGlyphPen(None)
    rec.replay(TransformPen(pen, (1, 0, 0, 1, dx, dy)))
    return pen.glyph()


def build(var_path, donor_path, wght, out_path, style):
    f = instancer.instantiateVariableFont(TTFont(var_path), {"wght": wght, "opsz": OPSZ}, updateFontNames=False)
    donor = TTFont(donor_path)
    dgs, dcmap = donor.getGlyphSet(), donor.getBestCmap()
    glyf, hmtx, cmap = f["glyf"], f["hmtx"], f.getBestCmap()
    order = list(f.getGlyphOrder())
    xh, cap = f["OS/2"].sxHeight, f["OS/2"].sCapHeight
    dxh, dcap = donor["OS/2"].sxHeight, donor["OS/2"].sCapHeight

    def add(name, glyph, advance, unicode=None):
        if name not in order:
            order.append(name)
        f.setGlyphOrder(order)
        glyf.glyphOrder = order
        glyf[name] = glyph
        glyph.recalcBounds(glyf)
        hmtx[name] = (advance, getattr(glyph, "xMin", 0))
        if unicode is not None:
            for t in f["cmap"].tables:
                if t.isUnicode():
                    t.cmap[unicode] = name
            cmap[unicode] = name

    gs = f.getGlyphSet()

    # 1) Ba dấu thiếu, lấy từ Be Vietnam Pro; dấu trên dời theo chênh lệch chiều cao chữ x / chữ hoa của hai font.
    add("hookabovecomb", copy_outline(dgs, dcmap[HOOK], dy=xh - dxh), 0, HOOK)
    add("hookabovecomb.case", copy_outline(dgs, dcmap[HOOK], dy=cap - dxh + 20), 0)
    add("dotbelowcomb", copy_outline(dgs, dcmap[DOT]), 0, DOT)
    add("horncomb", copy_outline(dgs, dcmap[HORN]), 0, HORN)
    gs = f.getGlyphSet()

    def mark_name(cp, upper):
        base = {GRAVE: "gravecomb", ACUTE: "acutecomb", TILDE: "tildecomb", HOOK: "hookabovecomb"}[cp]
        return base + ".case" if upper and base + ".case" in glyf else base

    # Khoảng hở giữa chữ và dấu: đo từ chữ có sẵn của DM Sans (á, Á).
    gap_lower = bounds(gs, cmap[ord("á")])[3] - (bounds(gs, "acutecomb")[3] - bounds(gs, "acutecomb")[1]) - bounds(gs, "a")[3]
    gap_upper = bounds(gs, cmap[ord("Á")])[3] - (bounds(gs, mark_name(ACUTE, True))[3] - bounds(gs, mark_name(ACUTE, True))[1]) - bounds(gs, "A")[3]

    def horn_letter(ch):
        """ơ ư Ơ Ư = chữ gốc + móc, đặt móc như Be Vietnam Pro (tính tương đối với mép phải chữ và chiều cao x/hoa)."""
        base = unicodedata.normalize("NFD", ch)[0]
        upper = base.isupper()
        bname, dname = cmap[ord(base)], dcmap[ord(base)]
        hb = bounds(dgs, dcmap[HORN])
        whole = bounds(dgs, dcmap[ord(ch)])
        ref_h = dcap if upper else dxh
        left_rel = (whole[2] - (hb[2] - hb[0])) - bounds(dgs, dname)[2]  # mép trái móc so với mép phải chữ (font mẫu)
        top_rel = whole[3] - ref_h                                         # đỉnh móc so với chiều cao x / chữ hoa
        bb = bounds(gs, bname)
        dx = bb[2] + left_rel - hb[0]
        dy = (cap if upper else xh) + top_rel - hb[3]
        pen = TTGlyphPen(glyf)
        pen.addComponent(bname, (1, 0, 0, 1, 0, 0))
        pen.addComponent("horncomb", (1, 0, 0, 1, round(dx), round(dy)))
        adv = max(hmtx[bname][0], round(bb[2] + left_rel + (hb[2] - hb[0]) + 20))
        return pen.glyph(), adv

    for ch in VIETNAMESE:
        if ord(ch) in cmap:
            continue
        nfd = unicodedata.normalize("NFD", ch)
        letter, marks = nfd[0], [ord(m) for m in nfd[1:]]
        upper = letter.isupper()
        if HORN in marks:
            horned = unicodedata.normalize("NFC", letter + "̛")
            if ord(horned) not in cmap:
                g, adv = horn_letter(horned)
                add(f"uni{ord(horned):04X}", g, adv, ord(horned))
                gs = f.getGlyphSet()
            base = cmap[ord(horned)]
            body = cmap[ord(letter)]
        else:
            seat = [m for m in marks if m in (CIRC, BREVE)]
            base = cmap[ord(unicodedata.normalize("NFC", letter + "".join(map(chr, seat))))]
            body = cmap[ord(letter)]
        tones = [m for m in marks if m in TONES]
        if letter == "i" and tones:
            base = body = cmap[0x131]  # dấu thanh đặt trên chữ i không chấm (ı), như í ì ĩ của DM Sans
        bb_body, bb_base = bounds(gs, body), bounds(gs, base)
        cx = (bb_body[0] + bb_body[2]) / 2
        top = bb_base[3]
        pen = TTGlyphPen(glyf)
        pen.addComponent(base, (1, 0, 0, 1, 0, 0))
        if tones:
            m = mark_name(tones[0], upper)
            mb = bounds(gs, m)
            mw, mh = mb[2] - mb[0], mb[3] - mb[1]
            gap = gap_upper if upper else gap_lower
            if CIRC in marks and tones[0] in (ACUTE, HOOK, GRAVE):
                # Dấu thanh cạnh dấu mũ: sắc/hỏi bên phải, huyền bên trái, cao ngang nửa trên dấu mũ.
                seat_bb = (bb_base[0], bb_body[3], bb_base[2], bb_base[3])
                circ_w = seat_bb[2] - seat_bb[0]
                y0 = seat_bb[1] + gap + (seat_bb[3] - seat_bb[1] - gap) * 0.55
                if tones[0] == GRAVE:
                    x0 = cx - circ_w * 0.18 - mw
                else:
                    x0 = cx + circ_w * 0.22
                dx, dy = x0 - mb[0], y0 - mb[1]
            else:
                dx = cx - (mb[0] + mb[2]) / 2
                dy = top + gap - mb[1]
            pen.addComponent(m, (1, 0, 0, 1, round(dx), round(dy)))
        if DOT in marks:
            db = bounds(gs, "dotbelowcomb")
            pen.addComponent("dotbelowcomb", (1, 0, 0, 1, round(cx - (db[0] + db[2]) / 2), 0))
        add(f"uni{ord(ch):04X}", pen.glyph(), hmtx[base][0], ord(ch))
        gs = f.getGlyphSet()

    missing = [c for c in VIETNAMESE if ord(c) not in cmap]
    if missing:
        raise SystemExit(f"Còn thiếu: {missing}")

    # Đổi tên họ font (bản sửa đổi theo OFL).
    for rec in f["name"].names:
        if rec.nameID in (1, 16):
            rec.string = "Luna UI"
        elif rec.nameID in (2, 17):
            rec.string = style
        elif rec.nameID == 4:
            rec.string = f"Luna UI {style}"
        elif rec.nameID == 6:
            rec.string = f"LunaUI-{style}"

    tmp = out_path.with_suffix(".raw.ttf")
    do_subset(f, LATIN, tmp)
    subprocess.run([sys.executable, "-m", "ttfautohint", "--no-info", "--stem-width-mode=nss", str(tmp), str(out_path)], check=True)
    tmp.unlink()
    print(out_path.name, out_path.stat().st_size, "byte,", len(VIETNAMESE), "chữ tiếng Việt có dấu")


def do_subset(font, unicodes, path):
    opts = subset.Options()
    opts.layout_features = ["kern", "liga", "ccmp", "locl", "mark", "mkmk"]
    opts.name_IDs = ["*"]
    opts.notdef_outline = True
    opts.hinting = True
    opts.glyph_names = True
    s = subset.Subsetter(opts)
    s.populate(unicodes=subset.parse_unicodes(unicodes))
    s.subset(font)
    font.save(path)


for name, wght, donor, style in WEIGHTS:
    build(src / "DMSans-var.ttf", src / donor, wght, out / name, style)

sym = TTFont(src / "dejavu" / "DejaVuSans.ttf")
do_subset(sym, SYMBOLS, out / "luna-symbols.ttf")
print("luna-symbols.ttf", (out / "luna-symbols.ttf").stat().st_size, "byte")
