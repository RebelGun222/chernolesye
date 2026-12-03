"""Общие инструменты процедурной «живописи» для Чернолесья.

Принцип: форма → маска → объём (светлее к центру и к свету сверху-слева) → шум мазков →
тёмный контур. Всё детерминировано сидом, перегенерация даёт те же картинки.
"""
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageChops

# Палитра (совпадает с rust/navi_core/src/style.rs)
VOID = (11, 9, 11)
SOOT = (26, 21, 23)
OAK_BLACK = (42, 29, 23)
OAK = (74, 51, 37)
BIRCH = (184, 174, 152)
STONE = (52, 51, 58)
STONE_LIGHT = (76, 74, 82)
MOSS = (46, 58, 36)
PEAT = (35, 28, 21)
BOG = (28, 42, 34)
IRON = (85, 85, 92)
RUST = (107, 58, 34)
BONE = (201, 191, 164)
EMBER = (217, 130, 43)
EMBER_HOT = (255, 196, 107)
BLOOD = (142, 27, 27)
NAV = (122, 79, 184)
WISP = (143, 227, 196)
FROST = (157, 195, 230)
GOLD = (201, 162, 39)
BRASS = (176, 128, 52)
SKIN = (176, 128, 104)
SKIN_PALE = (178, 176, 160)
LINEN = (196, 184, 166)  # рубаха
EMBROID = (140, 34, 30)  # красная вышивка
TROUSERS = (48, 36, 32)
LEATHER = (86, 56, 36)
HAIR = (28, 22, 20)
CLOAK_BLUE = (44, 52, 78)
RUNE = (110, 170, 255)


def clamp(a):
    return np.clip(a, 0, 255).astype(np.uint8)


def value_noise(w, h, cell, rng, octaves=3):
    """Многослойный «значимый» шум 0..1."""
    acc = np.zeros((h, w), np.float32)
    amp, total = 1.0, 0.0
    c = cell
    for _ in range(octaves):
        gw, gh = max(2, w // c + 2), max(2, h // c + 2)
        g = rng.random((gh, gw)).astype(np.float32)
        im = Image.fromarray((g * 255).astype(np.uint8)).resize((gw * c, gh * c), Image.BICUBIC)
        acc += np.asarray(im, np.float32)[:h, :w] / 255.0 * amp
        total += amp
        amp *= 0.5
        c = max(2, c // 2)
    return acc / total


def mask_from(size, draw_fn):
    m = Image.new("L", size, 0)
    draw_fn(ImageDraw.Draw(m))
    return m


def paint(mask, base, rng, light=0.45, noise_amt=0.18, cell=6, hi=None, top_light=True, grain=None):
    """Заливка маски материалом с объёмом и шумом. Возвращает RGBA."""
    w, h = mask.size
    m = np.asarray(mask, np.float32) / 255.0
    # объём: размытая маска → центр светлее краёв
    vol = np.asarray(mask.filter(ImageFilter.GaussianBlur(max(2, min(w, h) / 10))), np.float32) / 255.0
    shade = 0.55 + light * vol
    if top_light:
        ys = np.linspace(1.15, 0.8, h)[:, None]
        xs = np.linspace(1.06, 0.94, w)[None, :]
        shade = shade * ys * xs
    n = value_noise(w, h, cell, rng)
    shade = shade * (1 - noise_amt / 2 + noise_amt * n)
    if grain is not None:
        shade = shade * grain
    rgb = np.stack([np.full((h, w), c, np.float32) for c in base], -1) * shade[..., None]
    if hi is not None:
        k = np.clip((vol - 0.75) * 3, 0, 1)[..., None] * 0.35
        rgb = rgb * (1 - k) + np.array(hi, np.float32) * k
    a = (m * 255).astype(np.uint8)
    return Image.fromarray(np.dstack([clamp(rgb), a]), "RGBA")


def outline(img, color=(12, 9, 10), width=2):
    a = img.split()[3]
    grown = a.filter(ImageFilter.MaxFilter(width * 2 + 1))
    out = Image.new("RGBA", img.size, color + (0,))
    out.putalpha(grown)
    out.alpha_composite(img)
    return out


def layer(base, top):
    base.alpha_composite(top)
    return base


def glow(size, center, radius, color, strength=1.0):
    w, h = size
    yy, xx = np.mgrid[0:h, 0:w]
    d = np.sqrt((xx - center[0]) ** 2 + (yy - center[1]) ** 2) / radius
    a = np.clip(1 - d, 0, 1) ** 2 * 255 * strength
    rgb = np.zeros((h, w, 3), np.uint8)
    rgb[...] = color
    return Image.fromarray(np.dstack([rgb, clamp(a)]), "RGBA")


def lines(img, pts_list, color, width=1):
    d = ImageDraw.Draw(img)
    for pts in pts_list:
        d.line(pts, fill=color, width=width)
    return img


def clip_to(img, mask):
    """Обрезать альфу картинки по маске (для деталей поверх формы)."""
    a = ImageChops.multiply(img.split()[3], mask)
    img.putalpha(a)
    return img


def shadow_ellipse(w, h):
    m = mask_from((w, h), lambda d: d.ellipse((0, 0, w - 1, h - 1), fill=255)).filter(ImageFilter.GaussianBlur(h / 5))
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    img.putalpha(m.point(lambda v: int(v * 0.55)))
    return img


def tint(color, rng, lo, hi):
    """Тот же цвет светлее/темнее — один множитель на все каналы."""
    k = rng.uniform(lo, hi)
    return tuple(int(min(255, c * k)) for c in color)
