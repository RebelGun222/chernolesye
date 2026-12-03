"""Validate the item catalog and synchronize the generated Rust item table."""
import argparse
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]
SECTIONS = {
    "Weapon": "    // --- Оружие ---------------------------------------------------------------",
    "Armor": "    // --- Доспехи --------------------------------------------------------------",
    "Amulet": "    // --- Обереги --------------------------------------------------------------",
    "Relic": "    // --- Реликвии (дают навык на F) -------------------------------------------",
}
WEAPONS = set("Sword Axe Mace Spear Bow Staff".split())
STATS = ("hp", "damage_pct", "speed_pct", "cdr_pct", "atk_speed_pct")
HEADER = "pub static ITEMS: &[Item] = &[\n"
TABLE = re.compile(re.escape(HEADER) + r".*?^\];", re.M | re.S)


def require(ok, message):
    if not ok:
        raise ValueError(message)


def enum_members(source, name):
    match = re.search(r"pub enum " + name + r"\s*\{(.*?)\n\}", source, re.S)
    require(match is not None, f"missing enum {name}")
    return set(re.findall(r"^\s*([A-Z][A-Za-z0-9_]*)\s*(?:,|=)", match[1], re.M))


def quote(value):
    require(type(value) is str and bool(value.strip()) and not any(ord(c) < 32 or ord(c) == 127 for c in value), "invalid string")
    return json.dumps(value, ensure_ascii=False)


def render(catalog, skills):
    require(type(catalog) is dict and set(catalog) == {"schema_version", "items"}, "invalid catalog keys")
    require(type(catalog["schema_version"]) is int and catalog["schema_version"] == 1, "unsupported schema")
    items = catalog["items"]
    require(type(items) is list and bool(items), "empty catalog")
    seen, lines = set(), [HEADER.rstrip()]
    prior = -1
    for it in items:
        require(type(it) is dict, "item must be object")
        required = {"id", "name", "slot", "aff", "lore"}
        require(required <= it.keys() <= required | {"weapon", "grants", *STATS}, "invalid item fields")
        ident = it["id"]
        require(type(ident) is str and re.fullmatch(r"[a-z][a-z0-9_]*", ident) and ident not in seen, f"invalid/duplicate id: {ident}")
        seen.add(ident)
        slot = it["slot"]
        require(type(slot) is str and slot in SECTIONS, f"{ident}: invalid slot")
        index = list(SECTIONS).index(slot)
        require(index >= prior, f"{ident}: keep catalog slot order")
        if index != prior:
            lines.append(SECTIONS[slot])
            prior = index
        aff = it["aff"]
        require(type(aff) is list and len(aff) == 4 and all(type(x) is int and 0 <= x <= 255 for x in aff) and 0 < sum(aff) <= 255, f"{ident}: invalid affinity")
        require(("weapon" in it) == (slot == "Weapon"), f"{ident}: weapon/slot mismatch")
        require(("grants" in it) == (slot == "Relic"), f"{ident}: skill/slot mismatch")
        name, lore = quote(it["name"]), quote(it["lore"])
        qid = quote(ident)
        a = str(aff)
        for k in STATS:
            if k in it:
                require(type(it[k]) is int and -(2**31) <= it[k] < 2**31, f"{ident}: invalid {k}")
        if slot == "Weapon":
            require(type(it["weapon"]) is str and it["weapon"] in WEAPONS, f"{ident}: unknown weapon")
            require(not any(k in it for k in STATS), f"{ident}: weapon stats not supported by existing constructor")
            lines.append(f'    weapon({qid}, {name}, WeaponKind::{it["weapon"]}, {a}, {lore}),')
        else:
            fields = [f"id: {qid}", f"name: {name}", f"slot: Slot::{slot}", f"aff: {a}"]
            fields += [f"{k}: {it[k]}" for k in STATS if k in it]
            if slot == "Relic":
                require(type(it["grants"]) is str and it["grants"] in skills, f"{ident}: unknown skill")
                fields.append(f'grants: Some(SkillId::{it["grants"]})')
            fields += [f"lore: {lore}", "..BASE"]
            lines.append("    Item { " + ", ".join(fields) + " },")
    return "\n".join(lines + ["];"])


def sync(root, write=False):
    catalog = json.loads((root / "content/items.json").read_text(encoding="utf-8"))
    path = root / "rust/navi_core/src/items.rs"
    source = path.read_text(encoding="utf-8")
    skills = enum_members((path.parent / "skills.rs").read_text(encoding="utf-8"), "SkillId")
    table = render(catalog, skills)
    matches = list(TABLE.finditer(source))
    require(len(matches) == 1, "expected exactly one Rust item table")
    match = matches[0]
    if match[0] != table:
        require(write, "catalog differs from Rust table; run with --write and review diff")
        path.write_text(source[:match.start()] + table + source[match.end():], encoding="utf-8")
    return len(catalog["items"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true", help="regenerate the Rust table; default checks only")
    args = parser.parse_args()
    try:
        print(f"Catalog OK: {sync(ROOT, args.write)} items")
    except (ValueError, OSError) as exc:
        parser.exit(1, f"Catalog error: {exc}\n")


if __name__ == "__main__":
    main()
