import struct
import tempfile
import unittest
import zlib
from pathlib import Path
from asset_contract import SIGNATURE, png_info, read_parts, validate


def chunk(kind, payload):
    return struct.pack(">I", len(payload)) + kind + payload + struct.pack(">I", zlib.crc32(kind + payload))


def png(w=4, h=6, color=6):
    channels = {2: 3, 6: 4}[color]
    return SIGNATURE + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, color, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(bytes(h * (1 + w * channels)))) + chunk(b"IEND", b"")


def table(entries):
    return 'pub const PARTS: &[(&str, f32, f32)] = &[\n' + entries + '\n];\n'


class AssetContractTest(unittest.TestCase):
    def test_png(self):
        self.assertEqual(png_info(png()), (4, 6, True))
        self.assertEqual(png_info(png(color=2)), (4, 6, False))
        corrupt = bytearray(png())
        corrupt[20] ^= 1
        for data in (b"", png()[:-1], bytes(corrupt), png()+b"x"):
            with self.subTest(data=data[:8]), self.assertRaises(ValueError):
                png_info(data)

    def test_table(self):
        row = '    ("hero/head", 1.0, 2.0),'
        self.assertEqual(read_parts(table(row)), {"hero/head": (1.0, 2.0)})
        for entries in (row+"\n"+row, '    ("../head", 1.0, 2.0),', ""):
            with self.assertRaises(ValueError):
                read_parts(table(entries))

    def test_validation(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            rig = root / "rust/navi_gd/src/rig_data.rs"
            rig.parent.mkdir(parents=True)
            img = root / "godot/art/chars/hero/head.png"
            img.parent.mkdir(parents=True)
            rig.write_text(table('    ("hero/head", 1.0, 2.0),'))
            with self.assertRaisesRegex(ValueError, "hero/head"):
                validate(root)
            img.write_bytes(png())
            self.assertEqual(validate(root), 1)
            img.write_bytes(png(color=2))
            with self.assertRaisesRegex(ValueError, "alpha"):
                validate(root)
            img.write_bytes(png())
            rig.write_text(table('    ("hero/head", 4.0, 2.0),'))
            with self.assertRaisesRegex(ValueError, "pivot"):
                validate(root)


if __name__ == "__main__":
    unittest.main()
