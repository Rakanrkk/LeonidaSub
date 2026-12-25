"""Usage: python scripts/third_party_licenses.py > THIRD-PARTY-LICENSES.txt"""

import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TARGET = "x86_64-pc-windows-msvc"
REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"
LICENSE_MARKERS = {
    "MIT": ("permission is hereby granted", "warranty"),
    "ISC": ("permission to use", "warranties"),
    "BSD-2-Clause": ("redistribution and use", "disclaimer"),
    "BSD-3-Clause": ("redistribution and use", "neither the name"),
    "Unicode-3.0": ("unicode license v3", "copyright and permission notice"),
    "CDLA-Permissive-2.0": ("community data license agreement", "version 2.0"),
    "Apache-2.0": ("apache license", "end of terms and conditions"),
    "Zlib": ("this software is provided", "altered source versions"),
}
EXTRA_FILES = {
    "ring": {
        "LICENSE-BoringSSL": "Apache-2.0",
        "LICENSE-other-bits": "ISC",
        "src/polyfill/once_cell/LICENSE-APACHE": "Apache-2.0",
        "src/polyfill/once_cell/LICENSE-MIT": "MIT",
        "third_party/fiat/LICENSE": None,
    },
    "ureq": {"src/chunked/LICENSE-MIT": "MIT"},
}


def _dependencies(
    target: str = TARGET,
    packages: tuple[str, ...] = ("leonida-asi", "leonida-pack", "leonida-setup"),
) -> list[dict]:
    def cargo(*args: str) -> str:
        return subprocess.check_output(
            ["cargo", "--color", "never", *args], cwd=ROOT
        ).decode("utf-8")

    metadata = json.loads(
        cargo(
            "metadata", "--locked", "--format-version", "1", "--filter-platform", target
        )
    )
    # The workspace also enables features used only by tests. Ask Cargo which
    # dependencies the shipped binaries use, excluding dev and build edges.
    pkg_args: list[str] = []
    for pkg_name in packages:
        pkg_args.extend(["-p", pkg_name])
    tree = cargo(
        "tree",
        "--locked",
        "--offline",
        "--target",
        target,
        "--edges",
        "normal",
        "--prefix",
        "none",
        *pkg_args,
    )
    required = {line.partition(" (")[0] for line in tree.splitlines() if line}
    found = {}
    for pkg in metadata["packages"]:
        label = f"{pkg['name']} v{pkg['version']}"
        if label in required:
            if label in found:
                raise ValueError(f"Ambiguous Cargo source for {label}")
            found[label] = pkg
    if found.keys() != required:
        raise ValueError("Cargo dependency tree does not match package metadata")
    return [
        pkg for pkg in found.values() if pkg["id"] not in metadata["workspace_members"]
    ]


def _documents(pkg: dict) -> tuple[str, dict[str, str | None]]:
    name = pkg["name"]
    root = Path(pkg["manifest_path"]).parent
    paths = {f.name.casefold(): f.name for f in root.iterdir() if f.is_file()}
    declared = pkg["license"] or ""
    options = declared.replace("MIT/Apache-2.0", "MIT OR Apache-2.0").split(" OR ")
    selected = declared
    documents = {}
    stem = "license"
    if declared == "(MIT OR Apache-2.0) AND Unicode-3.0":
        selected = "MIT AND Unicode-3.0"
        documents["LICENSE-UNICODE"] = "Unicode-3.0"
        stem, marker = "license-mit", "MIT"
    elif "MIT" in options and all(re.fullmatch(r"[\w.-]+", opt) for opt in options):
        selected, marker = "MIT", "MIT"
        if len(options) > 1 or any(f.startswith("license-mit") for f in paths):
            stem = "license-mit"
    elif name == "ring" and declared == "Apache-2.0 AND ISC":
        marker = None
    elif declared in LICENSE_MARKERS:
        marker = declared
    else:
        raise ValueError(f"Review license for {name} {pkg['version']}")
    for suffix in ("", ".txt", ".md"):
        if stem + suffix in paths:
            documents[paths[stem + suffix]] = marker
            break
    else:
        raise ValueError(f"Missing {stem} for {name}")
    for key, path in paths.items():
        if re.fullmatch(r"(copyright|copying|notice)([.-].*)?", key):
            documents[path] = None
    documents.update(EXTRA_FILES.get(name, {}))
    return selected, documents


def _render(packages: list[dict], *, target: str = TARGET, header: str | None = None) -> bytes:
    if not packages:
        raise ValueError("Empty Cargo dependency list")
    lines = [
        "LeonidaSub | Third-party licenses",
        header or f"Windows x64 ({target}) | LeonidaSub.asi, leonidasub-pack.exe and Windows Setup",
        "",
        "Each number refers to a license or notice reproduced below.",
    ]
    numbers = {}
    for pkg in sorted(packages, key=lambda p: (p["name"], p["version"])):
        name, version = pkg["name"], pkg["version"]
        if (
            pkg["source"] != REGISTRY
            or not re.fullmatch(r"[\w.-]+", name)
            or not re.fullmatch(r"[\w.+-]+", version)
        ):
            raise ValueError("Expected a versioned crates.io dependency")
        selected, documents = _documents(pkg)
        lines += [
            "",
            f"{name} {version} | {selected}",
            f"https://crates.io/crates/{name}/{version}",
        ]
        root = Path(pkg["manifest_path"]).resolve().parent
        for file, marker in sorted(documents.items()):
            path = (root / file).resolve()
            if not path.is_relative_to(root) or not path.is_file():
                raise ValueError(f"Missing license file for {name}: {file}")
            body = path.read_text("utf-8-sig").strip("\n")
            flat = " ".join(body.lower().split())
            if (
                not flat
                or "\0" in body
                or (marker and not all(m in flat for m in LICENSE_MARKERS[marker]))
            ):
                raise ValueError(f"Invalid license text for {name}: {file}")
            number = numbers.setdefault(body, len(numbers) + 1)
            lines.append(f"    [{number}] {file}")
    for body, number in numbers.items():
        lines += ["", f"[{number}]", body]
    result = "\n".join(lines) + "\n"
    if re.search(
        r"(?i)(?<!\w)[a-z]:[\\/]|\\\\|file://|/(?:home|users|tmp|root)/", result
    ):
        raise ValueError("Private path in license data")
    return result.encode("utf-8")


def licenses(
    target: str = TARGET,
    packages: tuple[str, ...] = ("leonida-asi", "leonida-pack", "leonida-setup"),
    header: str | None = None,
) -> bytes:
    parts = [_render(_dependencies(target, packages), target=target, header=header)]
    for name, scope in (
        ("CC-BY-4.0", "GTA VI NativeDB"),
        ("CC-BY-SA-4.0", "Licensed community translation contributions only"),
    ):
        parts.append(
            f"\n{name} | {scope} | See NOTICE.md for scope and credits\n\n".encode()
        )
        parts.append((ROOT / "licenses" / f"{name}.txt").read_bytes())
    return b"".join(parts)


if __name__ == "__main__":
    sys.stdout.buffer.write(licenses())
