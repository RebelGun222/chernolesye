"""Check sprite paths, PNG integrity and pivot bounds without Godot or third-party packages."""
import argparse
import re
import struct
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
EMPTY_PARTS = {"weapon/fists", "bolotnik/head", "bolotnik/hips", "bolotnik/leg_up", "bolotnik/leg_lo"}
SIGNATURE = b"\x89PNG\r\n\x1a\n"


def require(ok, message):
    if not ok:
        raise ValueError(message)


def read_parts(source):
    match = re.search(r"pub const PARTS:[^=]+?=\s*&\[(.*?)\];", source, re.S)
    require(match, "PARTS table not found")
    parts = {}
    for line in match[1].splitlines():
        line = line.split("//", 1)[0].strip()
        if not line:
            continue
        m = re.fullmatch(r'\("([a-z0-9_]+/[a-z0-9_]+)",\s*(-?\d+(?:\.\d+)?),\s*(-?\d+(?:\.\d+)?)\),', line)
        require(m, f"unrecognized PARTS entry: {line}")
        key = m[1]
        require(key not in parts, f"duplicate part: {key}")
        parts[key] = (float(m[2]), float(m[3]))
    require(parts, "empty PARTS table")
    return parts


def png_info(data):
    require(data.startswith(SIGNATURE), "invalid PNG signature")
    pos, info, end, alpha, idat = 8, None, False, False, False
    while pos < len(data):
        require(pos + 12 <= len(data), "truncated PNG chunk")
        size = struct.unpack_from(">I", data, pos)[0]
        stop = pos + 12 + size
        require(stop <= len(data), "truncated PNG payload")
        kind = data[pos+4:pos+8]
        payload = data[pos+8:stop-4]
        require(zlib.crc32(kind + payload) == struct.unpack_from(">I", data, stop-4)[0], "PNG CRC mismatch")
        if info is None:
            require(kind == b"IHDR" and size == 13, "missing PNG header")
            w, h, depth, color, comp, filt, interlace = struct.unpack(">IIBBBBB", payload)
            require(0 < w <= 8192 and 0 < h <= 8192, "invalid PNG dimensions")
            require(color in (0, 2, 3, 4, 6) and comp == filt == 0 and interlace in (0, 1), "invalid PNG header")
            info = (w, h)
            alpha = color in (4, 6)
        elif kind == b"IHDR":
            raise ValueError("duplicate PNG header")
        elif kind == b"tRNS":
            alpha = True
        elif kind == b"IDAT":
            idat = idat or size > 0
        elif kind == b"IEND":
            require(size == 0 and stop == len(data), "invalid PNG end")
            end = True
        pos = stop
    require(info and idat and end, "incomplete PNG")
    return (*info, alpha)


def validate(root):
    parts = read_parts((root / "rust/navi_gd/src/rig_data.rs").read_text(encoding="utf-8"))
    base = root / "godot/art/chars"
    errors = []
    for key, (x, y) in parts.items():
        try:
            w, h, alpha = png_info((base / (key + ".png")).read_bytes())
            require(0 <= x < w and 0 <= y < h, f"pivot ({x}, {y}) outside {w}x{h}")
            require(alpha, "no alpha channel or transparency table")
            require(key in EMPTY_PARTS or (w > 2 and h > 2), "unexpected placeholder")
        except (ValueError, OSError) as exc:
            errors.append(f"{key}: {exc}")
    if errors:
        raise ValueError("\n".join(errors))
    return len(parts)


def validate_environment(root):
    base = root / "godot/art/env"
    names = [f"tree_spruce_{i}" for i in range(4)] + [f"tree_oak_{i}" for i in range(3)] + ["prop_stump", "light_soft"]
    for name in names:
        w, h, alpha = png_info((base / (name + ".png")).read_bytes())
        require(alpha and w > 8 and h > 8, f"{name}: invalid environment sprite")
    return len(names)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=ROOT)
    args = parser.parse_args()
    try:
        print(f"Asset contract OK: {validate(args.root)} rig parts; {validate_environment(args.root)} forest/light sprites")
    except (ValueError, OSError) as exc:
        parser.exit(1, f"Asset contract error: {exc}\n")


if __name__ == "__main__":
    main()
