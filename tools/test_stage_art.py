from pathlib import Path
import tempfile
import unittest
from stage_art import stage


class StageArtTest(unittest.TestCase):
    def test_isolated_character_generation(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            live = root / "godot/art/chars/hero.png"
            live.parent.mkdir(parents=True)
            live.write_bytes(b"original")
            namespace = {}

            def generate():
                (Path(namespace["OUT"]) / "hero.png").write_bytes(b"draft")
                Path(namespace["RIG_RS"]).write_text("draft pivots")

            target = root / "draft"
            stage("chars", target, generate, namespace, root)
            self.assertEqual(live.read_bytes(), b"original")
            self.assertEqual((target / "godot/art/chars/hero.png").read_bytes(), b"draft")
            self.assertTrue((target / "rust/navi_gd/src/rig_data.rs").is_file())
            with self.assertRaises(FileExistsError):
                stage("chars", target, generate, namespace, root)
            for protected in (root / "godot/new", root / "rust/new", root / ".git/new"):
                with self.assertRaises(ValueError):
                    stage("chars", protected, generate, namespace, root)

    def test_environment_staging(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            namespace = {}
            stage("env", root / "draft", lambda: None, namespace, root)
            self.assertTrue(Path(namespace["OUT"]).is_dir())
            self.assertNotIn("RIG_RS", namespace)


if __name__ == "__main__":
    unittest.main()
