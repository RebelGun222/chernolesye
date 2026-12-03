import copy
import json
from pathlib import Path
import tempfile
import unittest
from content_catalog import render, sync

CAT = {"schema_version": 1, "items": [
    {"id": "rune_axe", "name": "Рунный топор", "slot": "Weapon", "weapon": "Axe", "aff": [4, 4, 0, 0], "lore": "Резы"},
    {"id": "feather", "name": "Перо", "slot": "Relic", "aff": [0, 1, 0, 0], "grants": "SvarogFire", "lore": "Огонь"},
]}
SKILLS = {"SvarogFire"}


class CatalogTest(unittest.TestCase):
    def test_deterministic(self):
        self.assertEqual(render(CAT, SKILLS), render(copy.deepcopy(CAT), SKILLS))
        self.assertIn('WeaponKind::Axe, [4, 4, 0, 0]', render(CAT, SKILLS))

    def test_invalid_data(self):
        for change in ({"id": "bad id"}, {"aff": [0, 0, 0, 0]}, {"aff": [True, 1, 0, 0]}, {"aff": [255, 255, 0, 0]}, {"weapon": "Unknown"}, {"slot": "Armor"}, {"extra": 1}, {"name": "a\nb"}):
            with self.subTest(change=change):
                cat = copy.deepcopy(CAT)
                cat["items"][0].update(change)
                with self.assertRaises(ValueError):
                    render(cat, SKILLS)
        cat = copy.deepcopy(CAT)
        cat["items"].insert(1, copy.deepcopy(cat["items"][0]))
        with self.assertRaises(ValueError):
            render(cat, SKILLS)
        cat = copy.deepcopy(CAT)
        cat["items"][1]["grants"] = "Unknown"
        with self.assertRaises(ValueError):
            render(cat, SKILLS)

    def test_sync_check_and_write(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "content").mkdir()
            src = root / "rust/navi_core/src"
            src.mkdir(parents=True)
            (root / "content/items.json").write_text(json.dumps(CAT), encoding="utf-8")
            (src / "skills.rs").write_text("pub enum SkillId {\n    SvarogFire,\n}\n", encoding="utf-8")
            path = src / "items.rs"
            path.write_text("// prefix\npub static ITEMS: &[Item] = &[\n];\n// suffix\n", encoding="utf-8")
            before = path.read_text()
            with self.assertRaises(ValueError):
                sync(root)
            self.assertEqual(path.read_text(), before)
            self.assertEqual(sync(root, True), 2)
            self.assertEqual(sync(root), 2)
            self.assertEqual(path.read_text(), "// prefix\n" + render(CAT, SKILLS) + "\n// suffix\n")


if __name__ == "__main__":
    unittest.main()
