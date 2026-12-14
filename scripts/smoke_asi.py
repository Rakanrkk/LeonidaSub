"""Usage: python scripts/smoke_asi.py <LeonidaSub.asi or .dll> <GameSub-dir>"""

import argparse
import ctypes as c
import hashlib
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import time
import traceback
from ctypes import wintypes as w
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def create_test_window():
    user32 = c.WinDLL("user32", use_last_error=True)
    user32.CreateDesktopW.restype = w.HANDLE
    desk = user32.CreateDesktopW(
        f"LeonidaTest{os.getpid()}", None, None, 0, 0x1FF, None
    )
    if not desk or not user32.SetThreadDesktop(w.HANDLE(desk)):
        raise c.WinError(c.get_last_error())
    user32.CreateWindowExW.restype = w.HWND
    user32.CreateWindowExW.argtypes = [
        w.DWORD,
        w.LPCWSTR,
        w.LPCWSTR,
        w.DWORD,
        c.c_int,
        c.c_int,
        c.c_int,
        c.c_int,
        w.HWND,
        w.HMENU,
        w.HINSTANCE,
        c.c_void_p,
    ]
    window = user32.CreateWindowExW(
        0x08000080,
        "STATIC",
        "LeonidaHudTest",
        0x80000000,
        -29000,
        -29000,
        1920,
        1080,
        None,
        None,
        None,
        None,
    )
    if not window:
        raise c.WinError(c.get_last_error())
    user32.ShowWindow(w.HWND(window), 4)
    return user32


def scanner_fixture():
    """A non-executable PE buffer with only the six scanner and speech targets."""
    image = c.create_string_buffer(0x130000)
    base = c.addressof(image)
    source = (ROOT / "crates/leonida-asi/src/anchors.rs").read_text(encoding="utf-8")
    patterns = dict(re.findall(r'const PAT_(\w+): &str =\s*"([^"]+)"', source))

    def put(offset, fmt, *values):
        struct.pack_into("<" + fmt, image, offset, *values)

    def ptr(offset, target):
        put(offset, "Q", base + target)

    def array(offset, entries, first, count=1, capacity=16):
        ptr(offset, entries)
        put(offset + 8, "HH", count, capacity)
        ptr(entries, first)

    def pattern(key, offset):
        raw = bytes(0 if x == "?" else int(x, 16) for x in patterns[key].split())
        image[offset : offset + len(raw)] = raw

    def relative(offset, target, size=7):
        put(offset + size - 4, "i", target - offset - size)

    put(0, "H", 0x5A4D)
    put(0x3C, "i", 0x80)
    put(0x80, "IHH", 0x4550, 0x8664, 1)
    put(0x94, "H", 0xF0)
    put(0x98, "H", 0x20B)
    put(0x98 + 56, "I", len(image))
    put(0x188, "8sII", b".text", 0x1000, 0x1000)
    scanner = 0x3000
    pattern("CANCEL_ALL_POLICE_REPORTS_HASH", 0x1120)
    put(0x1120 - 0x15, "B", 0xE8)
    relative(0x1120 - 0x15, 0x1180, 5)
    put(0x1180, "3s", b"\x48\x8d\x0d")
    relative(0x1180, scanner)
    for key, offset, target in [
        ("SCANNER_SPEECH_PHRASE", 0x1240, 0x2100),
        ("SPEECH_SOUND", 0x1380, 0x2200),
        ("ACTIVE_SPEECH_POOL", 0x1480, 0x2300),
        ("SOUND_POOL_BUCKETS", 0x1540, 0x2400),
    ]:
        pattern(key, offset)
        relative(offset, target)
    relative(0x1540 + 0x2D, 0x2420)

    report, sentence, phrase = 0x8800, 0x8A00, 0x9100
    active, player = 0x9800, 0x9C00
    array(scanner + 0x5390, 0x8600, report)
    put(report + 0x54, "I", 5)
    ptr(report + 0x70, sentence)
    array(sentence + 0x78, 0x8C00, 0x8D00, 2)
    put(sentence + 0x88, "ii", 1, 1)
    put(0x8D54, "I", 6)
    ptr(0x8C08, phrase)
    ptr(phrase, 0x2100)
    put(phrase + 0x54, "I", 5)
    ptr(phrase + 0x260, active)
    array(scanner + 0x258, 0x8700, active, 1, 4)
    ptr(active + 0x1A8, scanner + 0x248)
    ptr(active + 0x1C8, player)
    put(active + 0x214, "I", 5)
    put(player + 0xA38, "I", 0xA978FF02)

    slot, req = 582, 15
    bucket, sound, request = 0xB000, 0x40000 + 608 * slot, 0xD0000 + 1600 * req
    ptr(0x2400, bucket)
    put(0x2420, "III", 608, 1600, 6)
    put(bucket + 0x8AA8, "H", 806)
    put(bucket + 0x8AAE, "H", 140)
    ptr(bucket + 0x8AB8, 0x40000)
    ptr(bucket + 0x8AC0, 0xD0000)
    ptr(sound, 0x2200)
    put(sound + 0xFE, "B", 0x1A)
    put(sound + 0x114, "II", 882, 2940)
    put(sound + 0x128, "H", req)
    put(request, "I", 0xA978FF02)

    def play(generation):
        put(player + 0x1C8, "IHH", generation, slot, 0)
        put(bucket + 0x6208 + slot * 4, "I", generation)

    play(2169255)
    return image, play


def host():
    c.WinDLL("kernel32").SetErrorMode(3)
    ui = create_test_window()
    image, play = scanner_fixture()
    hook = c.CDLL(str(Path("ViceHook.dll").resolve()))
    plugin = c.WinDLL(str(Path("LeonidaSub.asi").resolve()))
    log = Path("LeonidaSub.probe.log")
    msg = w.MSG()
    started = time.monotonic()
    steps = [
        (
            "card=true banner=false caption=true preview=false",
            lambda: hook.set_wanted(0),
        ),
        ("card=false banner=false caption=false preview=false", lambda: play(2169256)),
        ("card=false banner=false caption=true preview=false", lambda: hook.hotkey(35)),
        ("card=true banner=true caption=true preview=true", lambda: hook.hotkey(35)),
        ("card=false banner=false caption=true preview=false", lambda: hook.hotkey(33)),
        (
            "card=false banner=false caption=false preview=false",
            lambda: hook.hotkey(33),
        ),
        ("card=false banner=false caption=true preview=false", None),
    ]

    @c.CFUNCTYPE(None)
    def tick():
        try:
            while ui.PeekMessageW(c.byref(msg), None, 0, 0, 1):
                ui.TranslateMessage(c.byref(msg))
                ui.DispatchMessageW(c.byref(msg))
            data = log.read_text(encoding="utf-8")
            if (
                time.monotonic() - started > 15
                or "[OVERLAY_ERR]" in data
                or "init failed:" in data
            ):
                raise RuntimeError(f"Waiting for {steps[0][0]}\n{data[-1400:]}")
            last = data.rpartition("[M3_DRAW]")[2].splitlines()
            expected, action = steps[0]
            if last and last[0].strip() == expected:
                print("Presented", expected, flush=True)
                if action is None:
                    if (
                        data.count(
                            "via=Phrase wave=A978FF02 id=audio_68c21000_0978ff02 t=0.88/2.94"
                        )
                        != 2
                    ):
                        raise RuntimeError("Unexpected number of phrase matches")
                    os._exit(0)
                steps.pop(0)
                action()
            time.sleep(0.012)
        except (OSError, RuntimeError, ValueError, IndexError, KeyboardInterrupt):
            traceback.print_exc()
            os._exit(1)

    if not plugin._handle:
        raise RuntimeError("Cannot load ASI")
    hook.run(c.c_void_p(c.addressof(image)), tick)
    raise RuntimeError("Script stopped before completing the fixture")


def main():
    parser = argparse.ArgumentParser(
        description="Run a police dispatch through the built ASI on a private Windows desktop."
    )
    parser.add_argument("plugin", type=Path)
    parser.add_argument("db", type=Path)
    args = parser.parse_args()
    db = args.db.resolve(strict=True)
    if not (db / "police/unified.subtitles.zh-Hans.sqlite").is_file():
        parser.error("Expected the full GameSub folder with the zh-Hans police pack")
    with tempfile.TemporaryDirectory(prefix="leonida-smoke-") as tmp:
        work = Path(tmp)
        subprocess.run(
            [
                "rustc",
                "--edition=2021",
                "--crate-type=cdylib",
                str(ROOT / "scripts/fixtures/vicehook.rs"),
                "-o",
                "ViceHook.dll",
            ],
            cwd=work,
            check=True,
        )
        local = work / "LeonidaSub.asi"
        shutil.copyfile(args.plugin, local)
        print("ASI SHA256", hashlib.sha256(local.read_bytes()).hexdigest(), flush=True)
        (work / "LeonidaSub.toml").write_text(
            f'[general]\nlanguage = "zh-Hans"\nhide_when_unfocused = false\ndb_dir = {json.dumps(db.as_posix(), ensure_ascii=False)}\n',
            encoding="utf-8",
        )
        subprocess.run(
            [sys.executable, str(Path(__file__).resolve()), "--host"],
            cwd=work,
            check=True,
            timeout=30,
        )


if __name__ == "__main__":
    if sys.argv[1:] == ["--host"]:
        host()
    else:
        main()
