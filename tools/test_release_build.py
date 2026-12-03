import tempfile
import unittest
import zipfile
from pathlib import Path
from release_build import version_from_tag, stamp_text, stamp, windows_zip, check_macos

PROJECT = '[application]\nconfig/name="Game"\n[rendering]\n'
PRESETS = 'application/short_version="0.1.0"\napplication/version="0.1.0"\n'


class ReleaseBuildTest(unittest.TestCase):
    def test_strict_version(self):
        self.assertEqual(version_from_tag('v1.12.3'), '1.12.3')
        for tag in ('v1.0', '1.0.0', 'v01.0.0', 'v1.0.0-rc1', 'v1.0.0\n', 'v9999999999.1.0', 'v1.0.0/../x'):
            with self.subTest(tag=tag), self.assertRaises(ValueError):
                version_from_tag(tag)

    def test_stamp_idempotent(self):
        p, e = stamp_text(PROJECT, PRESETS, 'v1.2.3')
        self.assertIn('config/version="1.2.3"', p)
        self.assertEqual(e.count('"1.2.3"'), 2)
        self.assertEqual(stamp_text(p, e, 'v1.2.3'), (p, e))
        with self.assertRaises(ValueError):
            stamp_text(p, '', 'v1.2.3')

    def test_validation_precedes_write(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root/'godot').mkdir()
            p = root/'godot/project.godot'
            p.write_text(PROJECT)
            (root/'godot/export_presets.cfg').write_text('invalid')
            with self.assertRaises(ValueError):
                stamp(root, 'v1.2.3')
            self.assertEqual(p.read_text(), PROJECT)

    def test_windows_package(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            target = root/'release.zip'
            (root/'Chernolesye.exe').write_bytes(b'exe')
            with self.assertRaises(ValueError):
                windows_zip(root, target)
            self.assertFalse(target.exists())
            (root/'navi_gd.dll').write_bytes(b'dll')
            windows_zip(root, target)
            with zipfile.ZipFile(target) as z:
                self.assertEqual(set(z.namelist()), {'Chernolesye.exe','navi_gd.dll'})
                self.assertIsNone(z.testzip())
            before = target.read_bytes()
            with self.assertRaises(ValueError):
                windows_zip(root, target)
            self.assertEqual(target.read_bytes(), before)

    def test_macos_package(self):
        with tempfile.TemporaryDirectory() as tmp:
            target = Path(tmp)/'mac.zip'
            with zipfile.ZipFile(target, 'w') as z:
                z.writestr('Game.app/Contents/MacOS/Game', 'executable')
            with self.assertRaises(ValueError):
                check_macos(target)
            with zipfile.ZipFile(target, 'a') as z:
                z.writestr('Game.app/Contents/Frameworks/libnavi_gd.dylib', 'library')
            check_macos(target)


if __name__ == '__main__':
    unittest.main()
