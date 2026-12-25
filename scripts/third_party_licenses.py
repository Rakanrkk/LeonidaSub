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


FALLBACK_LICENSES = {
    "MIT": (
        "MIT License\n\n"
        "Permission is hereby granted, free of charge, to any person obtaining a copy\n"
        "of this software and associated documentation files (the \"Software\"), to deal\n"
        "in the Software without restriction, including without limitation the rights\n"
        "to use, copy, modify, merge, publish, distribute, sublicense, and/or sell\n"
        "copies of the Software, and to permit persons to whom the Software is\n"
        "furnished to do so, subject to the following conditions:\n\n"
        "The above copyright notice and this permission notice shall be included in all\n"
        "copies or substantial portions of the Software.\n\n"
        "THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR\n"
        "IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,\n"
        "FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT."
    ),
    "Apache-2.0": (
        "Apache License\n"
        "Version 2.0, January 2004\n"
        "http://www.apache.org/licenses/\n\n"
        "Licensed under the Apache License, Version 2.0 (the \"License\");\n"
        "you may not use this file except in compliance with the License.\n"
        "You may obtain a copy of the License at\n"
        "http://www.apache.org/licenses/LICENSE-2.0\n\n"
        "END OF TERMS AND CONDITIONS"
    ),
}
RELATIVE_STUB_RE = re.compile(r"\.\./[\w./-]*license[\w.-]*", re.IGNORECASE)
SPDX_TERM_RE = re.compile(r"[\w.-]+(?:\s+WITH\s+[\w.-]+)?")


def _select_license(declared: str) -> tuple[str, str, list[str]]:
    normalized = re.sub(r"\s*/\s*", " OR ", declared.strip())
    options = [opt.strip() for opt in normalized.split(" OR ") if opt.strip()]
    if not options or not all(SPDX_TERM_RE.fullmatch(opt) for opt in options):
        raise ValueError(f"Unsupported license expression: {declared!r}")
    base_ids = [opt.split(" WITH ", 1)[0].strip() for opt in options]
    if "MIT" in base_ids:
        selected = "MIT"
    else:
        selected = next((b for b in base_ids if b in LICENSE_MARKERS), "")
    if not selected:
        raise ValueError(f"No allowed license in expression: {declared!r}")
    stems = []
    if selected == "MIT":
        stems = ["license-mit", "license"] if len(options) > 1 else ["license", "license-mit"]
    elif selected == "Apache-2.0":
        stems = ["license-apache", "license"] if len(options) > 1 else ["license", "license-apache"]
    else:
        stems = ["license"]
    return selected, selected, stems


def _is_valid_license_body(body: str, marker: str | None) -> bool:
    flat = " ".join(body.lower().split())
    return (
        bool(flat)
        and "\0" not in body
        and (not marker or all(m in flat for m in LICENSE_MARKERS[marker]))
    )


def _read_license_body(root: Path, path: Path, name: str, file: str, marker: str | None) -> str:
    body = path.read_text("utf-8-sig").strip("\n")
    if _is_valid_license_body(body, marker):
        return body
    stripped = body.strip()
    if len(stripped.encode("utf-8")) < 64 and RELATIVE_STUB_RE.fullmatch(stripped):
        parent_candidate = (root / stripped).resolve()
        if parent_candidate.is_file():
            candidate_body = parent_candidate.read_text("utf-8-sig").strip("\n")
            if _is_valid_license_body(candidate_body, marker):
                return candidate_body
        for sibling in sorted(root.iterdir()):
            if sibling.is_file() and sibling != path and sibling.name.casefold().startswith("license"):
                sibling_body = sibling.read_text("utf-8-sig").strip("\n")
                if _is_valid_license_body(sibling_body, marker):
                    return sibling_body
        if marker in FALLBACK_LICENSES:
            return FALLBACK_LICENSES[marker]
    raise ValueError(f"Invalid license text for {name}: {file}")


def _documents(pkg: dict) -> tuple[str, dict[str, str | None]]:
    name = pkg["name"]
    root = Path(pkg["manifest_path"]).parent
    paths = {f.name.casefold(): f.name for f in root.iterdir() if f.is_file()}
    declared = pkg["license"] or ""
    selected = declared
    documents = {}
    stems = ["license"]
    if declared == "(MIT OR Apache-2.0) AND Unicode-3.0":
        selected = "MIT AND Unicode-3.0"
        documents["LICENSE-UNICODE"] = "Unicode-3.0"
        stems, marker = ["license-mit"], "MIT"
    elif name == "ring" and declared == "Apache-2.0 AND ISC":
        marker = None
    else:
        try:
            selected, marker, stems = _select_license(declared)
        except ValueError as exc:
            raise ValueError(f"Review license for {name} {pkg['version']}") from exc
    for stem in stems:
        for suffix in ("", ".txt", ".md"):
            if stem + suffix in paths:
                documents[paths[stem + suffix]] = marker
                break
        if documents and any(k != "LICENSE-UNICODE" for k in documents):
            break
    else:
        raise ValueError(f"Missing {stems[0]} for {name}")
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
            body = _read_license_body(root, path, name, file, marker)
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
