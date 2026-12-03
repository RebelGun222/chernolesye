"""Предпросмотр скелетных поз без Godot.

cargo run -p navi_core --example dump_rig > /tmp/rig.txt
python3 tools/preview_rig.py /tmp/rig.txt /tmp/rig.png
"""
import os
import re
import sys
from collections import OrderedDict
from PIL import Image

ROOT = os.path.join(os.path.dirname(__file__), "..")
CHARS = os.path.join(ROOT, "godot", "art", "chars")
RIG_RS = os.path.join(ROOT, "rust", "navi_gd", "src", "rig_data.rs")

pivots = {k: (float(x), float(y)) for k, x, y in re.findall(r'\("([^"]+)", ([\d.\-]+), ([\d.\-]+)\)', open(RIG_RS).read())}
frames = OrderedDict()
for line in open(sys.argv[1]):
    f, key, ax, ay, bx, by, ox, oy, alpha = line.split()
    frames.setdefault(f, []).append((key, *map(float, (ax, ay, bx, by, ox, oy, alpha))))

CW, CH = 260, 300
cols = 6
rows = (len(frames) + cols - 1) // cols
sheet = Image.new("RGBA", (CW * cols, CH * rows), (52, 48, 52, 255))
for i, (name, parts) in enumerate(frames.items()):
    cell = Image.new("RGBA", (CW, CH), (52, 48, 52, 255))
    feet = (CW / 2, CH - 30)
    for key, ax, ay, bx, by, ox, oy, alpha in parts:
        path = os.path.join(CHARS, key + ".png")
        if not os.path.exists(path):
            continue
        img = Image.open(path).convert("RGBA")
        px, py = pivots[key]
        # экран = feet + M * (p - pivot);  PIL нужна обратная матрица
        det = ax * by - bx * ay
        ia, ib, ic, id_ = by / det, -bx / det, -ay / det, ax / det
        tx = feet[0] + ox - (ax * px + bx * py)
        ty = feet[1] + oy - (ay * px + by * py)
        # обратное: p = Minv*(s - t)
        coeffs = (ia, ib, -(ia * tx + ib * ty), ic, id_, -(ic * tx + id_ * ty))
        warped = img.transform((CW, CH), Image.AFFINE, coeffs, resample=Image.BILINEAR)
        if alpha < 1:
            warped.putalpha(warped.split()[3].point(lambda v: int(v * alpha)))
        cell.alpha_composite(warped)
    sheet.alpha_composite(cell, ((i % cols) * CW, (i // cols) * CH))
sheet.save(sys.argv[2])
print(sys.argv[2], len(frames), "кадров")
