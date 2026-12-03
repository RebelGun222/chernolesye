"""Персонажи по слоям для скелетной анимации (cut-out).

Каждая часть — отдельная PNG с точкой крепления (пивотом). Персонаж смотрит вправо,
в игре зеркалится. Масштаб 2×. Генератор также пишет rust/navi_gd/src/rig_data.rs —
таблицу «ключ части → пивот», чтобы картинки и скелет не расходились.

Запуск: python3 tools/gen_chars.py  (пишет в godot/art/chars/)
"""
import math
import os
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
from artlib import *

ROOT = os.path.join(os.path.dirname(__file__), "..")
OUT = os.path.join(ROOT, "godot", "art", "chars")
RIG_RS = os.path.join(ROOT, "rust", "navi_gd", "src", "rig_data.rs")

PARTS = []  # (ключ, пивот_x, пивот_y)


def save(img, key, pivot):
    path = os.path.join(OUT, key + ".png")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    img.save(path)
    PARTS.append((key, float(pivot[0]), float(pivot[1])))


def canvas(w, h):
    return Image.new("RGBA", (w, h), (0, 0, 0, 0))


def capsule(w, h, x0, y0, x1, y1, r):
    return mask_from((w, h), lambda d: d.rounded_rectangle((x0, y0, x1, y1), radius=r, fill=255))


def tapered(w, h, top_w, bot_w, y0, y1, cx=None):
    cx = w / 2 if cx is None else cx
    return mask_from((w, h), lambda d: (
        d.polygon([(cx - top_w / 2, y0 + top_w / 2), (cx + top_w / 2, y0 + top_w / 2), (cx + bot_w / 2, y1 - bot_w / 2), (cx - bot_w / 2, y1 - bot_w / 2)], fill=255),
        d.ellipse((cx - top_w / 2, y0, cx + top_w / 2, y0 + top_w), fill=255),
        d.ellipse((cx - bot_w / 2, y1 - bot_w, cx + bot_w / 2, y1), fill=255),
    ))


# ============================================================ ГЕРОЙ: база
def hero(rng):
    # голова: лицо в 3/4 вправо, тёмные лохматые волосы, борода
    w, h = 54, 58
    img = canvas(w, h)
    face = mask_from((w, h), lambda d: d.ellipse((12, 12, 44, 48), fill=255))
    img.alpha_composite(paint(face, SKIN, rng, light=0.6, noise_amt=0.15, cell=4))
    d = ImageDraw.Draw(img)
    beard = mask_from((w, h), lambda d: d.polygon([(22, 37), (43, 35), (41, 46), (32, 53), (23, 46)], fill=255))
    img.alpha_composite(paint(beard, HAIR, rng, light=0.4, noise_amt=0.5, cell=2))
    hair = mask_from((w, h), lambda d: d.polygon([(8, 26), (10, 10), (20, 2), (34, 0), (46, 6), (50, 18), (44, 14), (40, 22), (34, 12), (28, 20), (22, 12), (16, 30)], fill=255))
    img.alpha_composite(paint(hair, HAIR, rng, light=0.5, noise_amt=0.5, cell=2, hi=(60, 50, 46)))
    d = ImageDraw.Draw(img)
    d.line([(32, 25), (40, 24)], fill=HAIR + (255,), width=2)  # бровь, суровый взгляд
    d.ellipse((35, 27, 39, 30), fill=(20, 14, 12, 255))
    d.line([(42, 30), (45, 36)], fill=(140, 96, 80, 255), width=2)  # нос
    save(outline(img), "hero/head", (27, 52))

    # торс: льняная рубаха с красной вышивкой, пояс с круглой пряжкой
    w, h = 56, 62
    img = canvas(w, h)
    m = mask_from((w, h), lambda d: d.polygon([(10, 4), (46, 4), (50, 50), (48, 60), (8, 60), (6, 50)], fill=255))
    img.alpha_composite(paint(m, LINEN, rng, light=0.5, noise_amt=0.25, cell=5))
    d = ImageDraw.Draw(img)
    for y in (8, 12):  # ворот
        d.line([(20, y), (36, y)], fill=EMBROID + (255,), width=2)
    d.line([(28, 6), (28, 18)], fill=EMBROID + (200,), width=1)
    for x in range(12, 46, 6):  # вышивка-ромбы по подолу
        d.polygon([(x, 54), (x + 3, 51), (x + 6, 54), (x + 3, 57)], outline=EMBROID + (255,))
    d.rectangle((6, 42, 50, 48), fill=LEATHER + (255,))
    d.ellipse((24, 40, 32, 50), outline=GOLD + (255,), width=2)
    save(outline(img), "hero/torso", (28, 58))

    # таз: тёмные широкие штаны
    w, h = 50, 32
    img = canvas(w, h)
    img.alpha_composite(paint(capsule(w, h, 4, 2, 46, 30, 10), TROUSERS, rng, light=0.5, noise_amt=0.3, cell=4))
    save(outline(img), "hero/hips", (25, 8))

    # руки: рукав рубахи + кожаная обмотка и кисть
    w, h = 22, 36
    img = canvas(w, h)
    img.alpha_composite(paint(tapered(w, h, 18, 15, 1, 35), LINEN, rng, light=0.5, noise_amt=0.25, cell=4))
    save(outline(img), "hero/arm_up", (11, 7))
    w, h = 20, 40
    img = canvas(w, h)
    img.alpha_composite(paint(tapered(w, h, 15, 12, 1, 30), LEATHER, rng, light=0.6, noise_amt=0.3, cell=3))
    d = ImageDraw.Draw(img)
    for y in (8, 14, 20):  # перекрёстные ремни
        d.line([(4, y), (16, y + 4)], fill=OAK_BLACK + (255,), width=1)
    hand = mask_from((w, h), lambda d: d.ellipse((3, 27, 17, 39), fill=255))
    img.alpha_composite(paint(hand, SKIN, rng, light=0.5))
    save(outline(img), "hero/arm_lo", (10, 5))

    # ноги: штанина и сапог с обмотками
    w, h = 24, 40
    img = canvas(w, h)
    img.alpha_composite(paint(tapered(w, h, 21, 16, 1, 39), TROUSERS, rng, light=0.5, noise_amt=0.3, cell=4))
    save(outline(img), "hero/leg_up", (12, 7))
    w, h = 34, 44
    img = canvas(w, h)
    boot = mask_from((w, h), lambda d: (d.rounded_rectangle((4, 0, 20, 40), radius=6, fill=255), d.rounded_rectangle((4, 30, 32, 43), radius=5, fill=255)))
    img.alpha_composite(paint(boot, LEATHER, rng, light=0.6, noise_amt=0.3, cell=3, hi=(120, 84, 60)))
    d = ImageDraw.Draw(img)
    for y in range(6, 30, 7):
        d.line([(4, y), (20, y + 5)], fill=OAK_BLACK + (255,), width=2)
        d.line([(4, y + 5), (20, y)], fill=OAK_BLACK + (255,), width=1)
    save(outline(img), "hero/leg_lo", (12, 5))


# ============================================================ ГЕРОЙ: слои снаряжения по началам
def hero_gear(rng):
    # Сила 1: наплечник; Сила 1: красный рваный плащ; Сила 2: меховая накидка
    w, h = 30, 26
    img = canvas(w, h)
    m = mask_from((w, h), lambda d: d.pieslice((1, 1, 29, 44), 180, 360, fill=255))
    img.alpha_composite(paint(m, IRON, rng, light=0.9, noise_amt=0.35, cell=3, hi=(170, 170, 176)))
    d = ImageDraw.Draw(img)
    d.line([(4, 20), (26, 20)], fill=LEATHER + (255,), width=3)
    d.ellipse((12, 8, 18, 14), fill=RUST + (255,))
    save(outline(img), "gear/pauldron", (15, 16))

    w, h = 50, 80
    img = canvas(w, h)
    pts = [(14, 2), (40, 2), (46, 60)]
    for k in range(6):  # рваный край
        pts.append((46 - k * 8, 70 + (8 if k % 2 else -2) + int(rng.integers(-3, 4))))
    pts.append((2, 64))
    m = mask_from((w, h), lambda d: d.polygon(pts, fill=255))
    img.alpha_composite(paint(m, (110, 26, 24), rng, light=0.5, noise_amt=0.4, cell=4))
    save(outline(img), "gear/cape_red", (30, 6))

    w, h = 70, 40
    img = canvas(w, h)
    pts = [(2, 22)]
    for k in range(14):
        pts.append((4 + k * 5, 2 + int(rng.integers(0, 8))))
    pts += [(68, 22)]
    for k in range(14):
        pts.append((66 - k * 5, 30 + int(rng.integers(0, 10))))
    m = mask_from((w, h), lambda d: d.polygon(pts, fill=255))
    img.alpha_composite(paint(m, (120, 100, 80), rng, light=0.6, noise_amt=0.6, cell=2, hi=(170, 150, 120)))
    save(outline(img), "gear/fur_mantle", (35, 22))

    # Ведовство 1: рунный наруч со свечением; Ведовство 2: синий капюшон + плащ
    w, h = 20, 40
    img = canvas(w, h)
    img.alpha_composite(paint(capsule(w, h, 2, 6, 18, 24, 4), (40, 46, 70), rng, light=0.6))
    d = ImageDraw.Draw(img)
    d.line([(7, 9), (11, 15), (8, 21)], fill=RUNE + (255,), width=2)
    img.alpha_composite(clip_to(glow((w, h), (10, 15), 14, RUNE, 0.8), capsule(w, h, 0, 2, 20, 28, 6)))
    save(img, "gear/rune_bracer", (10, 5))

    w, h = 60, 62
    img = canvas(w, h)
    m = mask_from((w, h), lambda d: (d.ellipse((6, 2, 54, 50), fill=255), d.polygon([(4, 30), (56, 30), (52, 60), (8, 60)], fill=255)))
    hole = mask_from((w, h), lambda d: d.ellipse((24, 16, 52, 50), fill=255))
    m = Image.fromarray(np.clip(np.asarray(m, np.int16) - np.asarray(hole, np.int16), 0, 255).astype(np.uint8))
    img.alpha_composite(paint(m, CLOAK_BLUE, rng, light=0.6, noise_amt=0.4, cell=4))
    d = ImageDraw.Draw(img)
    for x in range(8, 54, 7):  # орнамент по краю
        d.line([(x, 56), (x + 3, 52), (x + 6, 56)], fill=(120, 140, 180, 255), width=1)
    save(outline(img), "gear/hood_blue", (30, 54))

    w, h = 64, 78
    img = canvas(w, h)
    pts = [(10, 2), (54, 2), (62, 70)]
    for k in range(7):
        pts.append((62 - k * 9, 74 + int(rng.integers(-4, 5))))
    pts.append((2, 70))
    m = mask_from((w, h), lambda d: d.polygon(pts, fill=255))
    img.alpha_composite(paint(m, CLOAK_BLUE, rng, light=0.5, noise_amt=0.45, cell=4))
    save(outline(img), "gear/cloak_blue", (32, 6))

    # Ловкость 1: ремни-перевязи и очки; Ловкость 2: латунный ранец с часами
    w, h = 56, 62
    img = canvas(w, h)
    d = ImageDraw.Draw(img)
    d.line([(10, 4), (46, 44)], fill=LEATHER + (255,), width=6)
    d.line([(46, 4), (14, 40)], fill=LEATHER + (255,), width=4)
    for x, y in ((18, 13), (38, 22)):
        d.rectangle((x - 3, y - 3, x + 3, y + 3), fill=BRASS + (255,))
    for x in (12, 22, 34, 44):  # подсумки на поясе
        d.rounded_rectangle((x - 4, 38, x + 4, 50), radius=2, fill=(70, 60, 50, 255))
    save(outline(img, width=1), "gear/harness", (28, 58))

    w, h = 54, 58
    img = canvas(w, h)
    d = ImageDraw.Draw(img)
    d.line([(10, 22), (46, 22)], fill=LEATHER + (255,), width=4)
    for cx in (30, 42):
        d.ellipse((cx - 6, 16, cx + 6, 28), fill=BRASS + (255,))
        d.ellipse((cx - 4, 18, cx + 4, 26), fill=(60, 50, 30, 255))
        d.ellipse((cx - 2, 19, cx + 1, 22), fill=(220, 200, 160, 255))
    save(img, "gear/goggles", (27, 52))

    w, h = 44, 70
    img = canvas(w, h)
    body = capsule(w, h, 4, 20, 40, 68, 8)
    img.alpha_composite(paint(body, BRASS, rng, light=0.9, noise_amt=0.3, cell=4, hi=(240, 200, 120)))
    d = ImageDraw.Draw(img)
    d.rectangle((6, 6, 12, 30), fill=BRASS + (255,))  # труба
    d.ellipse((18, 2, 38, 22), fill=(220, 200, 150, 255), outline=BRASS + (255,), width=3)  # часы
    d.line([(28, 12), (28, 6)], fill=VOID + (255,), width=1)
    d.line([(28, 12), (33, 12)], fill=VOID + (255,), width=1)
    for y in (36, 50):
        d.line([(4, y), (40, y)], fill=(120, 80, 30, 255), width=2)
    save(outline(img), "gear/brass_pack", (24, 60))

    # Навь 1: саван-лохмотья поверх штанов; Навь 2: навьи глаза
    w, h = 54, 56
    img = canvas(w, h)
    pts = [(4, 2), (50, 2)]
    for k in range(8):
        pts.append((50 - k * 6, 40 + int(rng.integers(0, 16))))
    m = mask_from((w, h), lambda d: d.polygon(pts, fill=255))
    t = paint(m, (90, 88, 96), rng, light=0.4, noise_amt=0.5, cell=3)
    t.putalpha(t.split()[3].point(lambda v: int(v * 0.85)))
    img.alpha_composite(t)
    save(outline(img, width=1), "gear/shroud", (27, 6))

    w, h = 54, 58
    img = canvas(w, h)
    img.alpha_composite(glow((w, h), (37, 28), 9, NAV, 1.0))
    ImageDraw.Draw(img).ellipse((35, 26, 40, 31), fill=(230, 200, 255, 255))
    save(img, "gear/nav_eyes", (27, 52))


# ============================================================ ОРУЖИЕ (смотрит вправо, пивот — рукоять)
def weapons(rng):
    def blade_img(w, h):
        return canvas(w, h)

    w, h = 96, 22  # меч
    img = blade_img(w, h)
    blade = mask_from((w, h), lambda d: d.polygon([(26, 8), (88, 9), (95, 11), (88, 13), (26, 14)], fill=255))
    img.alpha_composite(paint(blade, (150, 150, 156), rng, light=1.0, noise_amt=0.3, cell=3, hi=(230, 230, 235)))
    d = ImageDraw.Draw(img)
    d.rectangle((22, 2, 26, 20), fill=IRON + (255,))
    d.rectangle((4, 8, 22, 14), fill=LEATHER + (255,))
    d.ellipse((0, 7, 6, 15), fill=BRASS + (255,))
    d.line([(40, 11), (70, 11)], fill=RUST + (150,), width=1)
    save(outline(img, width=1), "weapon/sword", (12, 11))

    w, h = 92, 48  # бородовидная секира
    img = canvas(w, h)
    d = ImageDraw.Draw(img)
    d.line([(2, 24), (84, 24)], fill=OAK + (255,), width=6)
    head = mask_from((w, h), lambda d: d.polygon([(64, 18), (80, 18), (90, 2), (92, 46), (80, 40), (68, 30)], fill=255))
    img.alpha_composite(paint(head, IRON, rng, light=1.0, noise_amt=0.4, cell=3, hi=(200, 200, 206)))
    ImageDraw.Draw(img).line([(91, 4), (91, 44)], fill=(220, 220, 225, 255), width=1)
    save(outline(img, width=1), "weapon/axe", (14, 24))

    w, h = 86, 34  # шестопёр
    img = canvas(w, h)
    ImageDraw.Draw(img).line([(2, 17), (62, 17)], fill=LEATHER + (255,), width=6)
    head = mask_from((w, h), lambda d: [d.polygon([(60, 17), (70, 1 + i * 0), (84, 17), (70, 33)], fill=255) for i in range(1)])
    img.alpha_composite(paint(head, IRON, rng, light=1.0, noise_amt=0.4, cell=3, hi=(200, 200, 206)))
    d = ImageDraw.Draw(img)
    for dy in (-12, -6, 6, 12):
        d.line([(64, 17), (78, 17 + dy)], fill=(40, 40, 44, 255), width=1)
    save(outline(img, width=1), "weapon/mace", (14, 17))

    w, h = 140, 18  # рогатина
    img = canvas(w, h)
    ImageDraw.Draw(img).line([(2, 9), (112, 9)], fill=OAK + (255,), width=5)
    tip = mask_from((w, h), lambda d: d.polygon([(108, 3), (138, 9), (108, 15)], fill=255))
    img.alpha_composite(paint(tip, IRON, rng, light=1.0, hi=(210, 210, 214)))
    ImageDraw.Draw(img).line([(104, 2), (104, 16)], fill=IRON + (255,), width=3)  # перекладина
    save(outline(img, width=1), "weapon/spear", (34, 9))

    w, h = 40, 110  # лук (вертикальный)
    img = canvas(w, h)
    d = ImageDraw.Draw(img)
    d.arc((-40, 2, 30, 108), -70, 70, fill=OAK + (255,), width=6)
    d.line([(12, 8), (12, 102)], fill=BONE + (220,), width=1)
    save(outline(img, width=1), "weapon/bow", (24, 55))

    w, h = 128, 36  # посох с вороньим черепом
    img = canvas(w, h)
    ImageDraw.Draw(img).line([(2, 18), (104, 18)], fill=OAK_BLACK + (255,), width=6)
    skull = mask_from((w, h), lambda d: (d.ellipse((96, 6, 118, 28), fill=255), d.polygon([(112, 12), (128, 18), (112, 22)], fill=255)))
    img.alpha_composite(paint(skull, BONE, rng, light=0.8))
    d = ImageDraw.Draw(img)
    d.ellipse((104, 12, 109, 17), fill=VOID + (255,))
    for y in (8, 28):
        d.line([(98, 18), (90, y)], fill=(20, 20, 24, 255), width=2)  # перья
    img.alpha_composite(glow((w, h), (106, 16), 18, NAV, 0.6))
    save(outline(img, width=1), "weapon/staff", (30, 18))

    # кулак — без оружия: пустая картинка 1×1
    save(canvas(2, 2), "weapon/fists", (1, 1))


# ============================================================ ВРАГИ
def humanoid(rng, key, skin, rag, head_fn, arm_color=None, claw=False, leg_color=None, torso_fn=None):
    arm_color = arm_color or skin
    leg_color = leg_color or rag
    w, h = 56, 62
    img = canvas(w, h)
    if torso_fn:
        torso_fn(img)
    else:
        m = mask_from((w, h), lambda d: d.polygon([(12, 6), (44, 4), (48, 46), (40, 60), (14, 60), (8, 44)], fill=255))
        img.alpha_composite(paint(m, skin, rng, light=0.6, noise_amt=0.3, cell=4))
        d = ImageDraw.Draw(img)
        for y in (18, 26, 34):  # рёбра
            d.arc((14, y - 6, 42, y + 6), 20, 160, fill=tuple(int(c * 0.6) for c in skin) + (255,), width=2)
        rags = mask_from((w, h), lambda d: d.polygon([(8, 40), (48, 38), (46, 60), (40, 54), (32, 61), (24, 53), (16, 61), (10, 54)], fill=255))
        img.alpha_composite(paint(rags, rag, rng, light=0.4, noise_amt=0.5, cell=3))
    save(outline(img), f"{key}/torso", (28, 58))
    head_fn(rng, key)
    for part, (w, h, tw, bw, color, piv) in {
        "arm_up": (22, 36, 14, 11, arm_color, (11, 7)),
        "arm_lo": (22, 42, 11, 9, arm_color, (11, 5)),
        "leg_up": (24, 40, 17, 13, leg_color, (12, 7)),
        "leg_lo": (30, 44, 13, 10, skin, (12, 5)),
    }.items():
        img = canvas(w, h)
        img.alpha_composite(paint(tapered(w, h, tw, bw, 1, h - 3, cx=w / 2 if part != "leg_lo" else 12), color, rng, light=0.6, noise_amt=0.35, cell=3))
        d = ImageDraw.Draw(img)
        if part == "arm_lo" and claw:
            for k in range(3):
                d.line([(8 + k * 3, h - 6), (6 + k * 4, h)], fill=BONE + (255,), width=2)
        if part == "leg_lo":
            d.polygon([(6, h - 8), (26, h - 6), (26, h - 2), (6, h - 2)], fill=tuple(int(c * 0.8) for c in skin) + (255,))
        save(outline(img), f"{key}/{part}", piv)
    img = canvas(50, 32)
    img.alpha_composite(paint(capsule(50, 32, 6, 2, 44, 28, 10), rag, rng, light=0.4, noise_amt=0.5, cell=3))
    save(outline(img), f"{key}/hips", (25, 8))


def upyr_head(rng, key):
    w, h = 50, 54
    img = canvas(w, h)
    m = mask_from((w, h), lambda d: d.polygon([(14, 10), (34, 4), (46, 18), (44, 40), (34, 50), (18, 46), (10, 30)], fill=255))
    img.alpha_composite(paint(m, SKIN_PALE, rng, light=0.6, noise_amt=0.3, cell=3))
    d = ImageDraw.Draw(img)
    d.ellipse((30, 20, 38, 28), fill=VOID + (255,))
    d.ellipse((32, 22, 36, 26), fill=BLOOD + (255,))
    d.line([(30, 38), (44, 37)], fill=VOID + (255,), width=3)
    for x in (33, 38, 42):
        d.line([(x, 37), (x, 41)], fill=BONE + (255,), width=1)
    for k in range(5):  # редкие патлы
        d.line([(16 + k * 4, 8), (10 + k * 3, 30 + k * 3)], fill=HAIR + (255,), width=1)
    img.alpha_composite(glow((w, h), (34, 24), 10, BLOOD, 0.6))
    save(outline(img), f"{key}/head", (25, 50))


def wolf_head(rng, key):
    w, h = 70, 54
    img = canvas(w, h)
    m = mask_from((w, h), lambda d: (d.ellipse((6, 10, 40, 46), fill=255), d.polygon([(30, 18), (68, 30), (66, 38), (30, 44)], fill=255), d.polygon([(12, 14), (16, 0), (24, 12)], fill=255), d.polygon([(22, 12), (30, 0), (34, 14)], fill=255)))
    img.alpha_composite(paint(m, (78, 74, 76), rng, light=0.7, noise_amt=0.5, cell=2, hi=(130, 126, 128)))
    d = ImageDraw.Draw(img)
    d.ellipse((34, 22, 40, 28), fill=EMBER_HOT + (255,))
    d.line([(44, 40), (66, 37)], fill=VOID + (255,), width=2)
    for x in (48, 54, 60):
        d.line([(x, 38), (x, 43)], fill=BONE + (255,), width=1)
    d.ellipse((64, 29, 69, 34), fill=VOID + (255,))
    save(outline(img), f"{key}/head", (22, 50))


def likho_head(rng, key):
    w, h = 56, 58
    img = canvas(w, h)
    m = mask_from((w, h), lambda d: d.ellipse((6, 4, 50, 54), fill=255))
    img.alpha_composite(paint(m, (98, 94, 90), rng, light=0.6, noise_amt=0.4, cell=3))
    d = ImageDraw.Draw(img)
    d.ellipse((22, 14, 44, 32), fill=BONE + (255,))
    d.ellipse((29, 18, 39, 28), fill=BLOOD + (255,))
    d.ellipse((32, 21, 36, 25), fill=VOID + (255,))
    d.arc((16, 34, 48, 52), 200, 340, fill=VOID + (255,), width=3)
    for k in range(7):
        d.line([(10 + k * 5, 6), (4 + k * 6, 30)], fill=(50, 46, 44, 255), width=2)
    save(outline(img), f"{key}/head", (28, 54))


def navka_head(rng, key):
    w, h = 54, 80
    img = canvas(w, h)
    hair = mask_from((w, h), lambda d: d.polygon([(8, 10), (30, 0), (46, 10), (48, 78), (36, 70), (24, 79), (12, 70), (4, 76)], fill=255))
    img.alpha_composite(paint(hair, (24, 40, 34), rng, light=0.5, noise_amt=0.5, cell=2))
    face = mask_from((w, h), lambda d: d.ellipse((18, 10, 44, 42), fill=255))
    img.alpha_composite(paint(face, (190, 200, 190), rng, light=0.6, noise_amt=0.15))
    d = ImageDraw.Draw(img)
    d.ellipse((33, 22, 38, 27), fill=WISP + (255,))
    img.alpha_composite(glow((w, h), (35, 24), 10, WISP, 0.7))
    d.line([(32, 34), (39, 34)], fill=SOOT + (255,), width=1)
    save(outline(img), f"{key}/head", (30, 44))


def enemies(rng):
    humanoid(rng, "upyr", SKIN_PALE, (60, 52, 48), upyr_head, claw=True)
    humanoid(rng, "volkolak", (82, 78, 80), (60, 56, 58), wolf_head, claw=True, leg_color=(82, 78, 80))
    humanoid(rng, "likho", (98, 94, 90), (52, 44, 40), likho_head, claw=True)

    def navka_torso(img):
        w, h = img.size
        m = mask_from((w, h), lambda d: d.polygon([(16, 6), (40, 6), (44, 60), (12, 60)], fill=255))
        img.alpha_composite(paint(m, (176, 186, 178), rng, light=0.5, noise_amt=0.3))
        ImageDraw.Draw(img).line([(16, 40), (42, 40)], fill=(90, 120, 100, 255), width=2)

    humanoid(rng, "navka", (190, 200, 190), (150, 166, 156), navka_head, torso_fn=navka_torso)
    # у навки вместо ног — рваный подол (рисуем как «таз»)
    w, h = 60, 70
    img = canvas(w, h)
    pts = [(10, 2), (50, 2), (58, 50)]
    for k in range(7):
        pts.append((58 - k * 8, 60 + int(rng.integers(-6, 9))))
    pts.append((2, 50))
    m = mask_from((w, h), lambda d: d.polygon(pts, fill=255))
    t = paint(m, (150, 166, 156), rng, light=0.5, noise_amt=0.4, cell=3)
    t.putalpha(t.split()[3].point(lambda v: int(v * 0.8)))
    img.alpha_composite(t)
    PARTS[:] = [p for p in PARTS if p[0] != "navka/hips"]
    save(outline(img), "navka/hips", (30, 6))

    # Болотник: бесформенная кочка мха с руками
    w, h = 110, 100
    img = canvas(w, h)
    m = mask_from((w, h), lambda d: d.polygon([(10, 96), (4, 60), (20, 20), (50, 4), (84, 14), (104, 50), (100, 96)], fill=255))
    img.alpha_composite(paint(m, (52, 66, 40), rng, light=0.7, noise_amt=0.6, cell=3, hi=(90, 110, 60)))
    d = ImageDraw.Draw(img)
    for _ in range(10):
        x, y = int(rng.integers(14, 96)), int(rng.integers(20, 90))
        d.line([(x, y), (x + int(rng.integers(-6, 6)), y + 14)], fill=(30, 40, 26, 255), width=2)
    for cx in (60, 76):
        d.ellipse((cx - 4, 36, cx + 4, 44), fill=WISP + (255,))
    img.alpha_composite(glow((w, h), (68, 40), 22, WISP, 0.5))
    save(outline(img), "bolotnik/torso", (55, 96))
    for part, (w, h, tw, bw, piv) in {"arm_up": (30, 40, 22, 18, (15, 7)), "arm_lo": (30, 48, 20, 24, (15, 5))}.items():
        img = canvas(w, h)
        img.alpha_composite(paint(tapered(w, h, tw, bw, 1, h - 2), (48, 60, 38), rng, light=0.6, noise_amt=0.6, cell=3))
        save(outline(img), f"bolotnik/{part}", piv)
    for part in ("head", "hips", "leg_up", "leg_lo"):
        save(canvas(2, 2), f"bolotnik/{part}", (1, 1))


def write_rig_rs():
    lines_ = [
        "//! Сгенерировано tools/gen_chars.py — не править руками.",
        "//! Ключ части (путь в res://art/chars/ без .png) и её точка крепления в пикселях 2×.",
        "",
        "pub const PARTS: &[(&str, f32, f32)] = &[",
    ]
    for k, x, y in PARTS:
        lines_.append(f'    ("{k}", {x:.1f}, {y:.1f}),')
    lines_.append("];")
    with open(RIG_RS, "w") as f:
        f.write("\n".join(lines_) + "\n")


def main():
    rng = np.random.default_rng(7)
    hero(rng)
    hero_gear(rng)
    weapons(rng)
    enemies(rng)
    write_rig_rs()
    print(f"персонажи готовы: {len(PARTS)} частей →", OUT)


if __name__ == "__main__":
    main()
