"""Generate placeholder art in a new directory, never in the live game tree."""
import argparse
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def stage(kind, destination, generate, namespace, root=ROOT):
    if kind not in {"chars", "env"}:
        raise ValueError(f"unknown art kind: {kind}")
    root = root.resolve()
    destination = Path(destination).resolve()
    for protected in (root / "godot", root / "rust", root / ".git"):
        if destination == protected or destination.is_relative_to(protected):
            raise ValueError(f"refusing to write into {protected}")
    destination.mkdir(exist_ok=False)
    art = destination / "godot/art" / kind
    art.mkdir(parents=True)
    namespace["OUT"] = str(art)
    if kind == "chars":
        rig = destination / "rust/navi_gd/src/rig_data.rs"
        rig.parent.mkdir(parents=True)
        namespace["RIG_RS"] = str(rig)
    generate()
    return destination


def stage_cli(kind, generate, namespace):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True, help="new staging directory (parent must exist)")
    args = parser.parse_args()
    try:
        destination = stage(kind, args.output, generate, namespace)
    except (ValueError, OSError) as exc:
        parser.exit(1, f"Art staging error: {exc}\n")
    print(f"Staged in {destination}; review and copy selected assets explicitly.")
