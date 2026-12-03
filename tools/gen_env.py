"""Окружение: тайлы пола, стены в перспективе 3/4, деревья тёмного леса, реквизит.

Все картинки рисуются в 2× разрешении (тайл 112×88 → на экране 56×44).
Запуск: python3 tools/gen_env.py  (пишет в godot/art/env/)
"""
import math
import os
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
from artlib import *

OUT = os.path.join(os.path.dirname(__file__), "..", "godot", "art", "env")
os.makedirs(OUT, exist_ok=True)
TW, TH = 112, 88  # тайл, 2×
WALL_FACE = 96  # высота лицевой грани стены, 2×


def save(img, name):
    img.save(os.path.join(OUT, name + ".png"))


def full_mask(w=TW, h=TH):
    return Image.new("L", (w, h), 255)


def tileable(arr):
    """Смешиваем с отражённой копией, чтобы швы были мягче."""
    return arr


# ---------------------------------------------------------------- полы
def floor_dirt(seed):
    rng = np.random.default_rng(seed)
    img = paint(full_mask(), PEAT, rng, light=0.0, noise_amt=0.5, cell=10, top_light=False)
    d = ImageDraw.Draw(img)
    for _ in range(9):  # камешки и комья
        x, y, r = rng.integers(0, TW), rng.integers(0, TH), rng.integers(2, 6)
        c = tint(PEAT, rng, 0.9, 1.6)
        d.ellipse((x - r, y - r * 0.7, x + r, y + r * 0.7), fill=c + (255,))
    for _ in range(2):  # корешки
        x0, y0 = rng.integers(0, TW), rng.integers(0, TH)
        pts = [(x0, y0)]
        for _ in range(5):
            x0 += rng.integers(-14, 14)
            y0 += rng.integers(-6, 8)
            pts.append((x0, y0))
        d.line(pts, fill=OAK_BLACK + (255,), width=2)
    return img


def floor_moss(seed):
    rng = np.random.default_rng(seed)
    base = floor_dirt(seed)
    n = value_noise(TW, TH, 14, rng)
    a = np.clip((n - 0.35) * 3.5, 0, 1)
    moss = paint(full_mask(), MOSS, rng, light=0.0, noise_amt=0.6, cell=4, top_light=False)
    moss.putalpha(Image.fromarray((a * 255).astype(np.uint8)))
    base.alpha_composite(moss)
    return base


def floor_planks(seed):
    rng = np.random.default_rng(seed)
    img = Image.new("RGBA", (TW, TH), OAK_BLACK + (255,))
    rows = 3
    for i in range(rows):
        y0, y1 = i * TH // rows, (i + 1) * TH // rows - 3
        tone = tint(OAK, rng, 0.85, 1.15)
        grain = 0.85 + 0.3 * value_noise(TW, y1 - y0, 3, rng)
        board = paint(full_mask(TW, y1 - y0), tone, rng, light=0.15, noise_amt=0.2, cell=20, top_light=False, grain=grain)
        img.alpha_composite(board, (0, y0))
        d = ImageDraw.Draw(img)
        for _ in range(3):
            gy = rng.integers(y0 + 3, y1 - 2)
            d.line([(0, gy), (TW, gy + rng.integers(-2, 3))], fill=OAK_BLACK + (120,), width=1)
        sx = rng.integers(20, TW - 20)
        d.line([(sx, y0), (sx, y1)], fill=OAK_BLACK + (255,), width=2)
        d.ellipse((sx + 4, y0 + 6, sx + 8, y0 + 10), fill=IRON + (255,))
    return img


def floor_flagstone(seed):
    rng = np.random.default_rng(seed)
    img = Image.new("RGBA", (TW, TH), PEAT + (255,))
    cells = [(0, 0, 58, 44), (58, 0, TW, 40), (0, 44, 46, TH), (46, 40, TW, TH)]
    for x0, y0, x1, y1 in cells:
        j = lambda: int(rng.integers(1, 5))
        m = mask_from((TW, TH), lambda d: d.polygon([(x0 + j(), y0 + j()), (x1 - j(), y0 + j()), (x1 - j(), y1 - j()), (x0 + j(), y1 - j())], fill=255))
        tone = tint(STONE, rng, 0.9, 1.2)
        img.alpha_composite(paint(m, tone, rng, light=0.5, noise_amt=0.35, cell=6))
    # мох в щелях
    n = value_noise(TW, TH, 10, rng)
    moss = Image.new("RGBA", (TW, TH), MOSS + (0,))
    moss.putalpha(Image.fromarray((np.clip((n - 0.55) * 4, 0, 1) * 200).astype(np.uint8)))
    img.alpha_composite(moss)
    return img


def floor_gat(seed):
    rng = np.random.default_rng(seed)
    img = bog_tile(seed)
    for i in range(4):  # брёвна поперёк
        y = 6 + i * 21
        m = mask_from((TW, TH), lambda d: d.rounded_rectangle((-4, y, TW + 4, y + 18), radius=9, fill=255))
        img.alpha_composite(paint(m, tint(OAK, rng, 0.9, 1.2), rng, light=0.6, noise_amt=0.25, cell=8))
    return img


def bog_tile(seed, frame=0):
    rng = np.random.default_rng(seed)
    img = paint(full_mask(), BOG, rng, light=0.0, noise_amt=0.45, cell=16, top_light=False)
    d = ImageDraw.Draw(img)
    for _ in range(4):  # блики и ряска
        x, y = rng.integers(0, TW), rng.integers(0, TH)
        d.ellipse((x - 10, y - 2, x + 10, y + 2), outline=WISP + (40,))
    for _ in range(6):
        x, y = rng.integers(0, TW), rng.integers(0, TH)
        d.ellipse((x - 3, y - 2, x + 3, y + 2), fill=MOSS + (200,))
    return img


def hazard_stakes(seed):
    img = floor_dirt(seed)
    rng = np.random.default_rng(seed)
    for i in range(5):
        x = 14 + i * 20 + rng.integers(-4, 4)
        y = 70 - (i % 2) * 22
        m = mask_from((TW, TH), lambda d: d.polygon([(x - 5, y), (x + 5, y), (x + 1, y - 30), (x - 1, y - 30)], fill=255))
        img.alpha_composite(outline(paint(m, OAK, rng, light=0.6), width=1))
        ImageDraw.Draw(img).line([(x, y - 30), (x, y - 22)], fill=BLOOD + (255,), width=2)
    return img


def hazard_embers(seed):
    img = floor_dirt(seed)
    rng = np.random.default_rng(seed)
    for _ in range(14):
        x, y = int(rng.integers(8, TW - 8)), int(rng.integers(8, TH - 8))
        img.alpha_composite(glow((TW, TH), (x, y), rng.integers(6, 14), EMBER, 0.8))
        ImageDraw.Draw(img).ellipse((x - 3, y - 2, x + 3, y + 2), fill=EMBER_HOT + (255,))
    return img


# ---------------------------------------------------------------- стены (3/4)
def wall_palisade(seed):
    rng = np.random.default_rng(seed)
    H = TH // 2 + WALL_FACE
    img = Image.new("RGBA", (TW, H), (0, 0, 0, 0))
    n = 5
    for i in range(n):
        x0 = i * TW // n - 1
        x1 = (i + 1) * TW // n + 1
        top = int(rng.integers(0, 14))
        cx = (x0 + x1) // 2
        m = mask_from((TW, H), lambda d: d.polygon([(x0, H), (x0, top + 18), (cx, top), (x1, top + 18), (x1, H)], fill=255))
        tone = tint(OAK_BLACK, rng, 0.85, 1.25)
        grain = 0.9 + 0.2 * value_noise(TW, H, 2, rng)
        log = paint(m, tone, rng, light=0.8, noise_amt=0.25, cell=12, grain=grain, hi=OAK)
        img.alpha_composite(log)
    d = ImageDraw.Draw(img)
    for yy in (H - 30, H - 70):  # перевязь
        d.line([(0, yy), (TW, yy + 3)], fill=LEATHER + (255,), width=4)
    # мох у основания
    moss = paint(mask_from((TW, H), lambda d: d.ellipse((-10, H - 16, TW + 10, H + 10), fill=255)), MOSS, rng, light=0.3, noise_amt=0.6, cell=4)
    img.alpha_composite(moss)
    return outline(img, width=1)


def wall_log(seed):
    rng = np.random.default_rng(seed)
    H = TH // 2 + WALL_FACE
    img = Image.new("RGBA", (TW, H), (0, 0, 0, 0))
    # верх сруба
    top = paint(mask_from((TW, H), lambda d: d.rectangle((0, 0, TW, TH // 2), fill=255)), OAK_BLACK, rng, light=0.3, noise_amt=0.3, cell=8)
    img.alpha_composite(top)
    for i in range(5):
        y = TH // 2 + i * (WALL_FACE // 5)
        m = mask_from((TW, H), lambda d: d.rounded_rectangle((-6, y, TW + 6, y + WALL_FACE // 5 + 2), radius=10, fill=255))
        img.alpha_composite(paint(m, tint(OAK, rng, 0.85, 1.2), rng, light=0.7, noise_amt=0.25, cell=10, hi=BIRCH))
        ImageDraw.Draw(img).line([(0, y), (TW, y)], fill=MOSS + (200,), width=2)  # мох в пазах
    return outline(img, width=1)


def wall_fieldstone(seed):
    rng = np.random.default_rng(seed)
    H = TH // 2 + WALL_FACE
    img = Image.new("RGBA", (TW, H), (0, 0, 0, 0))
    y = H
    while y > 4:
        x = -int(rng.integers(0, 20))
        rh = int(rng.integers(20, 30))
        while x < TW:
            rw = int(rng.integers(26, 44))
            m = mask_from((TW, H), lambda d: d.ellipse((x, y - rh, x + rw, y), fill=255))
            img.alpha_composite(paint(m, tint(STONE, rng, 0.85, 1.3), rng, light=0.8, noise_amt=0.35, cell=5, hi=STONE_LIGHT))
            x += rw - 4
        y -= rh - 6
    n = value_noise(TW, H, 8, rng)
    moss = Image.new("RGBA", (TW, H), MOSS + (0,))
    moss.putalpha(Image.fromarray((np.clip((n - 0.5) * 3, 0, 1) * 170).astype(np.uint8)))
    moss = clip_to(moss, img.split()[3])
    img.alpha_composite(moss)
    return outline(img, width=1)


# ---------------------------------------------------------------- деревья
def spruce(seed, w=200, h=330):
    rng = np.random.default_rng(seed)
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    cx = w // 2
    trunk = paint(mask_from((w, h), lambda d: d.rectangle((cx - 8, h - 70, cx + 8, h - 4), fill=255)), OAK_BLACK, rng, light=0.5)
    img.alpha_composite(trunk)
    tiers = 6
    for i in range(tiers):
        t = i / (tiers - 1)
        y_bot = int(h - 40 - t * (h - 80))
        half = int((1 - t * 0.8) * w * 0.48)
        y_top = y_bot - int(80 - t * 20)
        pts = [(cx - half, y_bot)]
        for k in range(1, 7):  # рваный край лап
            px = cx - half + k * half * 2 // 7
            pts.append((px, y_bot - int(rng.integers(0, 12))))
        pts += [(cx + half, y_bot), (cx + int(rng.integers(-4, 4)), y_top)]
        m = mask_from((w, h), lambda d: d.polygon(pts, fill=255))
        tone = tuple(int(c * (0.7 + 0.5 * t)) for c in (30, 46, 40))
        img.alpha_composite(paint(m, tone, rng, light=0.6, noise_amt=0.5, cell=5, hi=(70, 92, 78)))
    # холодный болотный блик по краю
    rim = glow((w, h), (cx + w * 0.3, h * 0.35), w * 0.5, WISP, 0.12)
    img.alpha_composite(clip_to(rim, img.split()[3]))
    return outline(img, width=2)


def dead_oak(seed, w=240, h=300):
    rng = np.random.default_rng(seed)
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    m = Image.new("L", (w, h), 0)
    d = ImageDraw.Draw(m)

    def branch(x, y, ang, length, width, depth):
        if depth == 0 or width < 1.5:
            return
        x2 = x + math.cos(ang) * length
        y2 = y + math.sin(ang) * length
        d.line([(x, y), (x2, y2)], fill=255, width=int(width))
        d.ellipse((x2 - width / 2, y2 - width / 2, x2 + width / 2, y2 + width / 2), fill=255)
        for _ in range(2 + int(rng.integers(0, 2))):
            branch(x2, y2, ang + rng.uniform(-0.8, 0.8), length * rng.uniform(0.55, 0.8), width * 0.62, depth - 1)

    # ствол с расширением у корней
    d.polygon([(w / 2 - 26, h - 4), (w / 2 - 12, h - 120), (w / 2 + 12, h - 120), (w / 2 + 28, h - 4)], fill=255)
    branch(w / 2, h - 110, -math.pi / 2, 70, 22, 5)
    img = paint(m, (52, 42, 38), rng, light=0.6, noise_amt=0.4, cell=4, hi=(90, 80, 74))
    # дупло
    ImageDraw.Draw(img).ellipse((w / 2 - 6, h - 80, w / 2 + 6, h - 62), fill=VOID + (255,))
    return outline(img, width=2)


# ---------------------------------------------------------------- реквизит
def prop_canvas(w=112, h=150):
    return Image.new("RGBA", (w, h), (0, 0, 0, 0))


def idol(seed):
    rng = np.random.default_rng(seed)
    w, h = 112, 220
    img = prop_canvas(w, h)
    m = mask_from((w, h), lambda d: d.rounded_rectangle((34, 20, 78, h - 4), radius=16, fill=255))
    img.alpha_composite(paint(m, OAK, rng, light=0.7, noise_amt=0.35, cell=4, grain=0.9 + 0.2 * value_noise(w, h, 2, rng), hi=BIRCH))
    d = ImageDraw.Draw(img)
    # шапка и лик
    d.pieslice((28, 4, 84, 52), 180, 360, fill=OAK_BLACK + (255,))
    d.line([(44, 62), (52, 60)], fill=VOID + (255,), width=3)
    d.line([(60, 60), (68, 62)], fill=VOID + (255,), width=3)
    d.line([(56, 64), (56, 80)], fill=OAK_BLACK + (255,), width=3)
    d.line([(46, 92), (66, 92)], fill=VOID + (255,), width=3)
    for yy in (120, 150, 180):  # резные пояса
        d.line([(36, yy), (76, yy - 2)], fill=OAK_BLACK + (255,), width=2)
    d.line([(40, 135), (72, 135)], fill=EMBROID + (200,), width=3)  # ленты-обереги
    return outline(img)


def brazier(seed):
    rng = np.random.default_rng(seed)
    w, h = 112, 150
    img = prop_canvas(w, h)
    d = ImageDraw.Draw(img)
    for x0, x1 in ((30, 44), (82, 68), (56, 56)):
        d.line([(x0, h - 4), (x1, 62)], fill=IRON + (255,), width=5)
    bowl = mask_from((w, h), lambda d: d.pieslice((22, 30, 90, 80), 0, 180, fill=255))
    img.alpha_composite(paint(bowl, RUST, rng, light=0.7, noise_amt=0.4, cell=4, hi=IRON))
    img.alpha_composite(glow((w, h), (56, 52), 30, EMBER_HOT, 1.0))
    return outline(img, width=1)


def torch(seed):
    w, h = 60, 140
    img = prop_canvas(w, h)
    d = ImageDraw.Draw(img)
    d.line([(30, h - 4), (30, 40)], fill=IRON + (255,), width=4)
    d.line([(22, 44), (38, 36)], fill=OAK + (255,), width=5)
    img.alpha_composite(glow((w, h), (38, 34), 18, EMBER_HOT, 1.0))
    return outline(img, width=1)


def chest(seed):
    rng = np.random.default_rng(seed)
    w, h = 112, 110
    img = prop_canvas(w, h)
    body = mask_from((w, h), lambda d: d.rectangle((14, 44, 98, h - 6), fill=255))
    lid = mask_from((w, h), lambda d: d.rounded_rectangle((12, 22, 100, 56), radius=14, fill=255))
    img.alpha_composite(paint(body, OAK, rng, light=0.6, noise_amt=0.3, cell=8))
    img.alpha_composite(paint(lid, OAK, rng, light=0.8, noise_amt=0.3, cell=8, hi=BIRCH))
    d = ImageDraw.Draw(img)
    for x in (24, 88):
        d.rectangle((x - 4, 22, x + 4, h - 6), fill=IRON + (255,))
    d.rectangle((48, 52, 64, 70), fill=GOLD + (255,))
    d.rectangle((54, 58, 58, 66), fill=VOID + (255,))
    return outline(img)


def altar(seed):
    rng = np.random.default_rng(seed)
    w, h = 140, 120
    img = prop_canvas(w, h)
    m = mask_from((w, h), lambda d: d.polygon([(10, h - 6), (20, 40), (120, 34), (132, h - 6)], fill=255))
    img.alpha_composite(paint(m, STONE, rng, light=0.8, noise_amt=0.4, cell=5, hi=STONE_LIGHT))
    d = ImageDraw.Draw(img)
    for i, x in enumerate((40, 62, 84, 104)):  # резы
        d.line([(x, 60), (x + 6, 80), (x - 4, 96)], fill=NAV + (255,), width=3)
    img.alpha_composite(glow((w, h), (70, 70), 60, NAV, 0.35))
    d.ellipse((50, 36, 90, 48), fill=BLOOD + (230,))  # требная чаша
    return outline(img)


def well(seed):
    rng = np.random.default_rng(seed)
    w, h = 140, 200
    img = prop_canvas(w, h)
    d = ImageDraw.Draw(img)
    d.line([(30, h - 30), (100, 10)], fill=OAK + (255,), width=6)  # журавль
    d.line([(100, 10), (100, 70)], fill=LEATHER + (255,), width=2)
    ring = mask_from((w, h), lambda d: d.rounded_rectangle((20, h - 90, 120, h - 6), radius=10, fill=255))
    img.alpha_composite(paint(ring, OAK, rng, light=0.6, noise_amt=0.35, cell=6))
    ImageDraw.Draw(img).ellipse((30, h - 96, 110, h - 76), fill=VOID + (255,))
    return outline(img)


def cauldron(seed):
    rng = np.random.default_rng(seed)
    w, h = 112, 110
    img = prop_canvas(w, h)
    m = mask_from((w, h), lambda d: d.ellipse((14, 30, 98, h - 6), fill=255))
    img.alpha_composite(paint(m, (40, 40, 44), rng, light=0.7, noise_amt=0.3, cell=6, hi=IRON))
    ImageDraw.Draw(img).ellipse((22, 26, 90, 46), fill=(30, 70, 50, 255))
    img.alpha_composite(glow((w, h), (56, 30), 34, WISP, 0.6))
    return outline(img)


def skullpole(seed):
    rng = np.random.default_rng(seed)
    w, h = 70, 200
    img = prop_canvas(w, h)
    ImageDraw.Draw(img).line([(35, h - 4), (35, 40)], fill=OAK + (255,), width=6)
    skull = mask_from((w, h), lambda d: (d.ellipse((14, 14, 56, 54), fill=255), d.rectangle((22, 44, 48, 62), fill=255)))
    img.alpha_composite(paint(skull, BONE, rng, light=0.7, noise_amt=0.2, cell=4))
    d = ImageDraw.Draw(img)
    d.ellipse((22, 30, 31, 40), fill=VOID + (255,))
    d.ellipse((39, 30, 48, 40), fill=VOID + (255,))
    d.line([(26, 58), (44, 58)], fill=SOOT + (255,), width=2)
    d.line([(30, 80), (40, 120)], fill=EMBROID + (220,), width=3)
    return outline(img)


def runestone(seed):
    rng = np.random.default_rng(seed)
    w, h = 100, 180
    img = prop_canvas(w, h)
    m = mask_from((w, h), lambda d: d.polygon([(18, h - 4), (24, 30), (50, 6), (78, 26), (84, h - 4)], fill=255))
    img.alpha_composite(paint(m, STONE, rng, light=0.8, noise_amt=0.4, cell=5, hi=STONE_LIGHT))
    d = ImageDraw.Draw(img)
    for y in range(50, h - 30, 26):
        d.line([(42, y), (58, y + 10), (44, y + 20)], fill=NAV + (255,), width=3)
    img.alpha_composite(clip_to(glow((w, h), (50, 90), 50, NAV, 0.4), img.split()[3]))
    return outline(img)


def bones(seed):
    rng = np.random.default_rng(seed)
    w, h = 112, 60
    img = prop_canvas(w, h)
    d = ImageDraw.Draw(img)
    for _ in range(5):
        x, y = rng.integers(14, w - 14), rng.integers(14, h - 10)
        a = rng.uniform(0, math.pi)
        dx, dy = math.cos(a) * 14, math.sin(a) * 6
        d.line([(x - dx, y - dy), (x + dx, y + dy)], fill=BONE + (255,), width=4)
    d.ellipse((60, 20, 80, 38), fill=BONE + (255,))
    d.ellipse((64, 26, 68, 30), fill=VOID + (255,))
    d.ellipse((72, 26, 76, 30), fill=VOID + (255,))
    return outline(img, width=1)


def stump(seed):
    rng = np.random.default_rng(seed)
    w, h = 112, 100
    img = prop_canvas(w, h)
    m = mask_from((w, h), lambda d: d.rounded_rectangle((26, 34, 86, h - 6), radius=10, fill=255))
    img.alpha_composite(paint(m, OAK_BLACK, rng, light=0.6, noise_amt=0.4, cell=4, hi=OAK))
    d = ImageDraw.Draw(img)
    d.ellipse((26, 26, 86, 46), fill=OAK + (255,))
    d.ellipse((44, 31, 68, 41), outline=OAK_BLACK + (255,), width=2)
    for x in (30, 40, 80):  # опята
        d.line([(x, h - 20), (x, h - 30)], fill=BIRCH + (255,), width=2)
        d.ellipse((x - 6, h - 36, x + 6, h - 28), fill=(170, 120, 60, 255))
    return outline(img)


def barrels(seed):
    rng = np.random.default_rng(seed)
    w, h = 112, 120
    img = prop_canvas(w, h)
    for x0, y0 in ((10, 30), (52, 40)):
        m = mask_from((w, h), lambda d: d.rounded_rectangle((x0, y0, x0 + 48, h - 6), radius=14, fill=255))
        img.alpha_composite(paint(m, OAK, rng, light=0.7, noise_amt=0.3, cell=6, hi=BIRCH))
        d = ImageDraw.Draw(img)
        for yy in (y0 + 14, h - 22):
            d.line([(x0 + 2, yy), (x0 + 46, yy)], fill=IRON + (255,), width=3)
        d.ellipse((x0 + 2, y0 - 2, x0 + 46, y0 + 12), fill=OAK_BLACK + (255,))
    return outline(img)


def bench(seed):
    rng = np.random.default_rng(seed)
    w, h = 112, 70
    img = prop_canvas(w, h)
    d = ImageDraw.Draw(img)
    for x in (18, 94):
        d.line([(x, h - 4), (x, 30)], fill=OAK_BLACK + (255,), width=6)
    m = mask_from((w, h), lambda d: d.rectangle((6, 20, 106, 34), fill=255))
    img.alpha_composite(paint(m, OAK, rng, light=0.7, noise_amt=0.3, cell=8))
    return outline(img)


def web(seed):
    w, h = 112, 88
    img = prop_canvas(w, h)
    d = ImageDraw.Draw(img)
    c = BIRCH + (110,)
    for a in range(0, 91, 18):
        r = math.radians(a)
        d.line([(0, 0), (math.cos(r) * 100, math.sin(r) * 80)], fill=c, width=1)
    for k in range(1, 6):
        pts = [(math.cos(math.radians(a)) * k * 18, math.sin(math.radians(a)) * k * 14) for a in range(0, 91, 18)]
        d.line(pts, fill=c, width=1)
    return img


def peddler(seed):
    rng = np.random.default_rng(seed)
    w, h = 112, 140
    img = prop_canvas(w, h)
    m = mask_from((w, h), lambda d: d.rounded_rectangle((20, 40, 92, h - 6), radius=8, fill=255))
    grain = 0.85 + 0.3 * value_noise(w, h, 3, rng)
    img.alpha_composite(paint(m, BIRCH, rng, light=0.5, noise_amt=0.3, cell=6, grain=grain))
    d = ImageDraw.Draw(img)
    for yy in range(50, h - 10, 14):  # плетение
        d.line([(22, yy), (90, yy)], fill=OAK + (200,), width=2)
    d.rectangle((40, 20, 72, 42), fill=EMBROID + (255,))  # узел с товаром
    img.alpha_composite(glow((w, h), (56, 24), 26, EMBER_HOT, 0.5))  # фонарь
    return outline(img)


def main():
    floors = {"dirt": floor_dirt, "moss": floor_moss, "planks": floor_planks, "flagstone": floor_flagstone, "gat": floor_gat, "bog": bog_tile, "stakes": hazard_stakes, "embers": hazard_embers}
    for name, fn in floors.items():
        for v in range(3):
            save(fn(100 + v * 7 + sum(map(ord, name)) % 50), f"floor_{name}_{v}")
    walls = {"palisade": wall_palisade, "log": wall_log, "fieldstone": wall_fieldstone}
    for name, fn in walls.items():
        for v in range(3):
            save(fn(200 + v * 11), f"wall_{name}_{v}")
    for v in range(4):
        save(spruce(300 + v), f"tree_spruce_{v}")
    for v in range(3):
        save(dead_oak(400 + v), f"tree_oak_{v}")
    props = {"idol": idol, "brazier": brazier, "torch": torch, "chest": chest, "altar": altar, "well": well, "cauldron": cauldron, "skullpole": skullpole, "runestone": runestone, "bones": bones, "stump": stump, "barrels": barrels, "bench": bench, "web": web, "peddler": peddler}
    for name, fn in props.items():
        save(fn(500), f"prop_{name}")
    save(shadow_ellipse(96, 36), "shadow")
    print("окружение готово:", OUT)


if __name__ == "__main__":
    main()
