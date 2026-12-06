"""Tạo logo (simple/cute) + bộ icon trắng cho menu mod LunaClient."""
import json
import math
import os
import sys

from PIL import Image, ImageDraw, ImageFont

ROOT = sys.argv[1]
BLUE = r"D:\Downloads\5238d1ea-b709-4fda-ae79-00f669560bba.png"
PINK = r"D:\Downloads\e80beb5b-533c-4f81-a31e-f8fbc9fcc3ad.png"
OUT_TMP = sys.argv[2]


def square(path, pad=0.04):
    im = Image.open(path).convert("RGBA")
    im = im.crop(im.split()[-1].getbbox())
    side = int(max(im.size) * (1 + pad * 2))
    sq = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    sq.paste(im, ((side - im.width) // 2, (side - im.height) // 2), im)
    return sq


def save(im, rel, size):
    p = os.path.join(ROOT, rel)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    im.resize((size, size), Image.LANCZOS).save(p, optimize=True)
    print(rel, size)


def blur_meta(rel):
    with open(os.path.join(ROOT, rel + ".mcmeta"), "w") as f:
        json.dump({"texture": {"blur": True, "clamp": True}}, f)


blue, pink = square(BLUE), square(PINK)
gui = "mod/src/main/resources/assets/lunaclient/textures/gui/"
save(blue, gui + "logo.png", 256)
save(pink, gui + "logo_cute.png", 256)
blur_meta(gui + "logo.png")
blur_meta(gui + "logo_cute.png")
save(blue, "mod/src/main/resources/assets/lunaclient/icon.png", 128)
# Huy hiệu nhận diện người dùng client (bảng Tab + tên trên đầu): logo hồng, font bitmap cao 8 nên 32px là đủ nét.
save(square(PINK, 0), "mod/src/main/resources/assets/lunaclient/textures/font/badge.png", 32)
save(blue, "public/logo-simple.png", 256)
save(pink, "public/logo-cute.png", 256)
save(blue, "branding/discord/logo.png", 1024)
save(pink, "branding/discord/logo-cute.png", 1024)
# Nguồn cho `tauri icon` (cần ảnh vuông lớn).
blue.resize((1024, 1024), Image.LANCZOS).save(os.path.join(OUT_TMP, "app-icon.png"))

# ------------------------------------------------------------------ icon
S = 256  # vẽ to rồi thu nhỏ để khử răng cưa
W = 18  # độ dày nét
WHITE = (255, 255, 255, 255)
CLEAR = (0, 0, 0, 0)
BOLD = ImageFont.truetype(r"C:\Windows\Fonts\arialbd.ttf", 200)


def cell():
    im = Image.new("RGBA", (S, S), CLEAR)
    return im, ImageDraw.Draw(im)


def arc_pts(cx, cy, r, a0, a1, n=48):
    return [(cx + r * math.cos(math.radians(a)), cy + r * math.sin(math.radians(a)))
            for a in [a0 + (a1 - a0) * i / n for i in range(n + 1)]]


def line(d, pts, w=W):
    d.line(pts, fill=WHITE, width=w, joint="curve")
    for x, y in (pts[0], pts[-1]):
        d.ellipse((x - w / 2, y - w / 2, x + w / 2, y + w / 2), fill=WHITE)


def fps():
    im, d = cell()
    line(d, arc_pts(128, 150, 92, 180, 360))
    for a in (200, 235, 270, 305, 340):
        p = arc_pts(128, 150, 70, a, a, 1)[0]
        q = arc_pts(128, 150, 56, a, a, 1)[0]
        line(d, [p, q], 12)
    line(d, [(128, 150), arc_pts(128, 150, 62, 315, 315, 1)[0]], 16)
    d.ellipse((112, 134, 144, 166), fill=WHITE)
    return im


def cps():
    im, d = cell()
    d.rounded_rectangle((70, 36, 186, 222), radius=56, outline=WHITE, width=W)
    line(d, [(128, 40), (128, 104)])
    line(d, [(74, 104), (182, 104)])
    return im


def coords():
    im, d = cell()
    d.ellipse((60, 30, 196, 166), outline=WHITE, width=W)
    line(d, [(70, 128), (128, 226), (186, 128)])
    d.ellipse((104, 74, 152, 122), fill=WHITE)
    # che phần tròn dưới để đỉnh nhọn liền nét
    return im


def keystrokes():
    im, d = cell()
    k = 64
    for x, y in ((96, 40), (26, 120), (96, 120), (166, 120)):
        d.rounded_rectangle((x, y, x + k, y + k), radius=14, outline=WHITE, width=14)
    line(d, [(40, 214), (216, 214)], 14)
    return im


def armor():
    im, d = cell()
    pts = [(52, 60), (100, 40), (128, 70), (156, 40), (204, 60), (216, 120), (184, 128),
           (184, 222), (72, 222), (72, 128), (40, 120)]
    d.polygon(pts, outline=WHITE, width=W)
    line(d, [(128, 92), (128, 200)], 12)
    return im


def potions():
    im, d = cell()
    d.rectangle((104, 26, 152, 40), fill=WHITE)
    line(d, [(110, 40), (110, 92)])
    line(d, [(146, 40), (146, 92)])
    d.arc((48, 72, 208, 232), 290, 250, fill=WHITE, width=W)
    d.chord((66, 90, 190, 214), 10, 170, fill=WHITE)
    return im


def ping():
    im, d = cell()
    for i, h in enumerate((50, 90, 130, 170)):
        x = 40 + i * 48
        d.rounded_rectangle((x, 210 - h, x + 30, 210), radius=6, fill=WHITE)
    return im


def clock():
    im, d = cell()
    d.ellipse((34, 34, 222, 222), outline=WHITE, width=W)
    line(d, [(128, 128), (128, 72)])
    line(d, [(128, 128), (170, 150)])
    return im


def sprint():
    im, d = cell()
    line(d, [(110, 64), (170, 128), (110, 192)], 22)
    line(d, [(160, 64), (220, 128), (160, 192)], 22)
    for y, x0 in ((92, 30), (128, 16), (164, 30)):
        line(d, [(x0, y), (x0 + 58, y)], 14)
    return im


def magnifier(d, plus):
    d.ellipse((34, 34, 166, 166), outline=WHITE, width=W)
    line(d, [(152, 152), (220, 220)], 26)
    if plus:
        line(d, [(100, 72), (100, 128)], 14)
        line(d, [(72, 100), (128, 100)], 14)


def zoom():
    im, d = cell()
    magnifier(d, True)
    return im


def search():
    im, d = cell()
    magnifier(d, False)
    return im


def fullbright():
    im, d = cell()
    d.ellipse((84, 84, 172, 172), fill=WHITE)
    for a in range(0, 360, 45):
        p = arc_pts(128, 128, 70, a, a, 1)[0]
        q = arc_pts(128, 128, 104, a, a, 1)[0]
        line(d, [p, q], 16)
    return im


def eye(slash=False):
    im, d = cell()
    top = arc_pts(128, 228, 150, 222, 318)
    bot = arc_pts(128, 28, 150, 42, 138)
    line(d, top)
    line(d, bot)
    d.ellipse((96, 96, 160, 160), fill=WHITE)
    if slash:
        line(d, [(48, 48), (208, 208)], 20)
    return im


def gear():
    im, d = cell()
    pts = []
    for i in range(16):
        a = math.radians(i * 22.5 + 11.25)
        r = 104 if i % 2 == 0 else 80
        pts.append((128 + r * math.cos(a), 128 + r * math.sin(a)))
    d.polygon(pts, fill=WHITE)
    d.ellipse((76, 76, 180, 180), fill=WHITE)
    d.ellipse((100, 100, 156, 156), fill=CLEAR)
    return im


def layout():
    im, d = cell()
    d.rounded_rectangle((30, 30, 226, 226), radius=20, outline=WHITE, width=14)
    d.rectangle((58, 58, 118, 98), fill=WHITE)
    d.rectangle((150, 158, 198, 198), fill=WHITE)
    d.rectangle((58, 130, 100, 198), fill=WHITE)
    return im


def text_icon(ch):
    im, d = cell()
    d.text((128, 136), ch, font=BOLD, fill=WHITE, anchor="mm")
    return im


def close():
    im, d = cell()
    line(d, [(60, 60), (196, 196)], 26)
    line(d, [(196, 60), (60, 196)], 26)
    return im


def lock():
    im, d = cell()
    d.arc((76, 30, 180, 140), 180, 360, fill=WHITE, width=W)
    line(d, [(85, 84), (85, 112)])
    line(d, [(171, 84), (171, 112)])
    d.rounded_rectangle((52, 110, 204, 226), radius=16, fill=WHITE)
    d.ellipse((114, 146, 142, 174), fill=CLEAR)
    return im


def back():
    im, d = cell()
    line(d, [(160, 50), (88, 128), (160, 206)], 26)
    return im


def shirt():
    im, d = cell()
    pts = [(92, 36), (128, 56), (164, 36), (226, 78), (198, 124), (180, 114), (180, 222),
           (76, 222), (76, 114), (58, 124), (30, 78)]
    d.polygon(pts, outline=WHITE, width=W)
    return im


# Thứ tự = chỉ số icon trong Icons.java
ICONS = [fps, cps, coords, keystrokes, armor, potions, ping, clock,
         sprint, zoom, fullbright, eye, gear, layout, lambda: text_icon("?"), lambda: eye(True),
         close, search, lock, back, shirt]
COLS, CELL = 8, 64
rows = math.ceil(len(ICONS) / COLS)
sheet = Image.new("RGBA", (COLS * CELL, rows * CELL), CLEAR)
for i, fn in enumerate(ICONS):
    ic = fn().resize((CELL, CELL), Image.LANCZOS)
    sheet.paste(ic, ((i % COLS) * CELL, (i // COLS) * CELL))
rel = gui + "icons.png"
sheet.save(os.path.join(ROOT, rel), optimize=True)
blur_meta(rel)
print(rel, sheet.size)
