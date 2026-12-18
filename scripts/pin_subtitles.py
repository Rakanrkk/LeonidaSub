"""Usage: python scripts/pin_subtitles.py 2026.12.7 [--cache DIR]"""

import argparse
import binascii
import hashlib
import io
import json
import struct
import time
import urllib.request
import zipfile
import zlib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MANIFEST = ROOT / "crates/leonida-pack/subtitles.json"
BASE = "https://github.com/liusihang/Veyra-LocalizationPlus/releases/download"
CHUNK = 4 * 1024 * 1024


def get(url, span):
    request = urllib.request.Request(
        url, headers={"Range": "bytes=" + span, "Accept-Encoding": "identity"}
    )
    with urllib.request.urlopen(request, timeout=30) as response:
        header = response.headers.get("Content-Range", "")
        if response.status != 206 or not response.url.startswith("https://"):
            raise ValueError(f"Invalid range response: HTTP {response.status}")
        positions, size = header.split("/")
        start, end = map(int, span.split("-"))
        if positions != f"bytes {span}" or end >= int(size):
            raise ValueError(header)
        data = response.read(end - start + 2)
        if len(data) != end - start + 1:
            raise ValueError(f"Truncated response: {span}")
        return data, response.url, int(size)


def archive_info(version, channel):
    name = f"LocalizationPlus-Database-{channel}-{version}.zip"
    url = f"{BASE}/localizationplus-db-{version}/{name}"
    _, redirect, size = get(url, "0-0")
    tail, _, _ = get(redirect, f"{size - 65536}-{size - 1}")
    with zipfile.ZipFile(io.BytesIO(tail)) as archive:
        entries = {}
        for entry in archive.infolist():
            if entry.filename not in TARGETS[channel]:
                continue
            offset = entry.header_offset + size - len(tail)
            header, _, _ = get(redirect, f"{offset}-{offset + 29}")
            if header[:4] != b"PK\x03\x04" or entry.compress_type not in (0, 8):
                raise ValueError(entry.filename)
            entries[entry.filename] = {
                "offset": offset + 30 + sum(struct.unpack_from("<HH", header, 26)),
                "method": entry.compress_type,
                "compressed": entry.compress_size,
                "size": entry.file_size,
                "crc32": entry.CRC,
                "sha256": [],
            }
    if entries.keys() != set(TARGETS[channel]):
        raise ValueError(f"Missing entries in {name}")
    return redirect, {"asset": name, "size": size, "entries": entries}


TARGETS = {
    channel: [
        f"GameSub/{channel.lower()}/{name}"
        for name in (
            "tracks.sqlite",
            "subtitles.zh-Hans.sqlite",
            "subtitles.zh-Hant.sqlite",
        )
    ]
    for channel in ("Music", "Radio")
}
TARGETS["NPC"] = [
    "GameSub/npc/fingerprints.sqlite",
    "GameSub/npc/subtitles.zh-Hans.sqlite",
    "GameSub/npc/conversations.json",
]
TARGETS["Police"] = [
    "GameSub/.distribution/police/unified.subtitles.zh-Hans.sqlite.zst",
    "GameSub/.distribution/police/police-metadata.sqlite.zst",
]


def pin(version, cache):
    start = time.monotonic()
    if cache:
        cache.mkdir(parents=True, exist_ok=True)
    api = f"https://api.github.com/repos/liusihang/Veyra-LocalizationPlus/releases/tags/localizationplus-db-{version}"
    with urllib.request.urlopen(api, timeout=30) as response:
        assets = {a["name"]: a for a in json.load(response)["assets"]}
    with ThreadPoolExecutor(max_workers=6) as pool:
        archives = list(pool.map(lambda c: archive_info(version, c), TARGETS))
        jobs = []
        for redirect, archive in archives:
            asset = assets[archive["asset"]]
            if archive["size"] != asset["size"]:
                raise ValueError(archive["asset"])
            archive["id"] = asset["id"]
            for name, entry in archive["entries"].items():
                decoder = zlib.decompressobj(-15) if entry["method"] == 8 else None
                entry["check"] = [decoder, 0, 0]
                for skip in range(0, entry["compressed"], CHUNK):
                    first = entry["offset"] + skip
                    count = min(CHUNK, entry["compressed"] - skip)
                    span = f"{first}-{first + count - 1}"
                    jobs.append((name, entry, pool.submit(get, redirect, span)))
        for name, entry, job in jobs:
            data, _, _ = job.result()
            decoder, size, crc = entry["check"]
            plain = decoder.decompress(data) if decoder else data
            entry["check"] = [decoder, size + len(plain), binascii.crc32(plain, crc)]
            digest = hashlib.sha256(data).hexdigest()
            if cache:
                (cache / digest).write_bytes(data)
            entry["sha256"].append(digest)
            print(f"{time.monotonic() - start:6.2f}s {name} {len(data)}", flush=True)
    for _, archive in archives:
        for name, entry in archive["entries"].items():
            decoder, size, crc = entry.pop("check")
            if (decoder and not decoder.eof) or (size, crc) != (
                entry["size"],
                entry["crc32"],
            ):
                raise ValueError(f"Incorrect size or CRC for {name}")
    manifest = {
        "version": version,
        "chunk": CHUNK,
        "archives": [archive for _, archive in archives],
    }
    MANIFEST.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("version")
    parser.add_argument("--cache", type=Path)
    args = parser.parse_args()
    pin(args.version, args.cache)
