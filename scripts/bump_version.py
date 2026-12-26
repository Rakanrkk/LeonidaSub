"""Usage: python scripts/bump_version.py 1.1.0"""

import argparse
import re
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def bump(root: Path, target: str):
    if not re.fullmatch(r"(?:0|[1-9]\d*)(?:\.(?:0|[1-9]\d*)){2}", target):
        raise ValueError("Expected a stable major.minor.patch version")
    manifest = root / "Cargo.toml"
    workspace = tomllib.loads(manifest.read_text("utf-8"))["workspace"]
    current = workspace["package"]["version"]
    names = {
        tomllib.loads((root / member / "Cargo.toml").read_text("utf-8"))["package"]["name"]
        for member in workspace["members"]
    }
    edits = {}

    def replace(path, old, new):
        text = edits.get(path, path.read_text("utf-8"))
        if text.count(old) != 1:
            raise ValueError(f"Expected one {old!r} in {path.name}")
        edits[path] = text.replace(old, new)

    old = f'version = "{current}"'
    new = f'version = "{target}"'
    replace(manifest, old, new)
    replace(root / "crates/leonida-pengvin/mod.toml", old, new)
    replace(root / "docs/assets/cover.svg", f">v{current}<", f">v{target}<")
    for name in sorted(names):
        key = f'name = "{name}"\n'
        replace(root / "Cargo.lock", key + old, key + new)
    for path, text in edits.items():
        path.write_text(text, encoding="utf-8", newline="\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("version")
    bump(ROOT, parser.parse_args().version)
