"""Usage: python scripts/smoke_asi.py <plugin> [GameSub-dir] [--quiet-seconds N] | --verify-log <probe.log> [--require-dispatch]"""

import argparse
import ctypes as c
import hashlib
import json
import os
import re
import shutil
import sqlite3
import struct
import subprocess
import sys
import tempfile
import time
import tomllib
from contextlib import closing
from ctypes import wintypes as w
from pathlib import Path
from typing import NamedTuple

ROOT = Path(__file__).resolve().parents[1]
ANCHORS = 25


class Dispatch(NamedTuple):
    wave: int
    audio_id: str
    duration_ms: int

    def hit(self, wanted: int, via: str = "Phrase") -> str:
        return (
            f"[M3_HIT] W={wanted} via={via} wave={self.wave:08X} id={self.audio_id}"
            f" t=0.88/{self.duration_ms / 1000:.2f} caption=true metadata=true"
        )


PHASE = Dispatch(0xA978FF02, "audio_68c21000_0978ff02", 2940)
VEHICLE = Dispatch(0x9CE70DA3, "audio_28960000_1ce70da3", 3120)
CHATTER = Dispatch(0xA0000101, "audio_10000000_00000101", 2000)
RETRACT = Dispatch(0xA0000102, "audio_10000000_00000102", 2000)
DEPLOY = Dispatch(0xA0000103, "audio_10000000_00000103", 2000)
WITHDRAW = Dispatch(0xA0000104, "audio_10000000_00000104", 2000)


def has_dispatch(log: str) -> bool:
    # Draw records have no wave ID. Never carry a match into another start or preview.
    started = None
    elapsed = 0
    matched = False
    events = re.finditer(
        r"^(?:\[\s*\d+(?:\.\d+)?s\] )?\[(M3_START|M3_HIT|M3_DRAW)\] ([^\r\n]*)",
        log,
        re.MULTILINE,
    )
    for event in events:
        kind, body = event.groups()
        fields = dict(re.findall(r"\b(\w+)=(\S+)", body))
        wave = fields.get("wave", "").upper()
        if kind == "M3_START":
            started, matched = None, False
            raw = fields.get("elapsed_ms", "")
            elapsed = int(raw) if re.fullmatch(r"[0-9]{1,10}", raw) else 0
            if (
                fields.get("clock") == "audio"
                and 0 < elapsed < 0xFFFFFFFF
                and re.fullmatch(r"[0-9A-F]{8}", wave)
                and wave not in {"00000000", "FFFFFFFF"}
            ):
                started = wave
        elif kind == "M3_HIT":
            duration = fields.get("sound_ms", "0")
            matched = (
                started == wave
                and bool(fields.get("id"))
                and fields.get("caption") == "true"
                and bool(re.fullmatch(r"[0-9]{1,10}", duration))
                and (duration == "0" or elapsed < int(duration))
            )
        elif fields.get("preview") != "false":
            started, matched = None, False
        elif matched and fields.get("caption") == "true":
            return True
    return False


def verify_startup(data: str, resolved: int, *, require_dispatch: bool = False) -> None:
    package = tomllib.loads((ROOT / "Cargo.toml").read_text("utf-8"))["workspace"][
        "package"
    ]
    expected = f"anchors={resolved}/{ANCHORS} LeonidaSub={package['version']}"
    _, marker, latest = data.rpartition("ViceHook: hook=")
    startup, _, events = latest.partition("\n")
    if not marker or not startup.rstrip().endswith(" " + expected):
        raise RuntimeError(f"Expected {expected} in the latest startup")
    if "Updater: failed" in latest:
        raise RuntimeError("Unexpected updater failure in the latest startup")
    if require_dispatch:
        if not has_dispatch(events):
            raise RuntimeError(
                "No audio-clock dispatch match and live caption since startup"
            )
        expected += " and live dispatch caption"
    print("Verified", expected, flush=True)


def run_on_private_desktop(profile, quiet_seconds, work):
    # The plugin creates its overlay on another thread. Both HWNDs must share a desktop.
    class StartupInfo(c.Structure):
        _fields_ = [
            ("cb", w.DWORD),
            ("lpReserved", w.LPWSTR),
            ("lpDesktop", w.LPWSTR),
            ("lpTitle", w.LPWSTR),
            ("position_size_and_flags", w.DWORD * 8),
            ("wShowWindow", w.WORD),
            ("cbReserved2", w.WORD),
            ("lpReserved2", w.LPVOID),
            ("std_handles", w.HANDLE * 3),
        ]

    class ProcessInfo(c.Structure):
        _fields_ = [
            ("process", w.HANDLE),
            ("thread", w.HANDLE),
            ("pid", w.DWORD),
            ("tid", w.DWORD),
        ]

    kernel = c.WinDLL("kernel32", use_last_error=True)
    user32 = c.WinDLL("user32", use_last_error=True)
    user32.CreateDesktopW.restype = w.HANDLE
    desktop = f"LeonidaTest{os.getpid()}"
    desk = user32.CreateDesktopW(desktop, None, None, 0, 0x1FF, None)
    if not desk:
        raise c.WinError(c.get_last_error())
    try:
        args = [
            sys.executable,
            str(Path(__file__).resolve()),
            "--host",
            profile,
            str(quiet_seconds),
        ]
        command = c.create_unicode_buffer(subprocess.list2cmdline(args))
        start = StartupInfo(cb=c.sizeof(StartupInfo), lpDesktop=desktop)
        child = ProcessInfo()
        if not kernel.CreateProcessW(
            sys.executable,
            command,
            None,
            None,
            False,
            0,
            None,
            str(work),
            c.byref(start),
            c.byref(child),
        ):
            raise c.WinError(c.get_last_error())
        process = w.HANDLE(child.process)
        kernel.CloseHandle(w.HANDLE(child.thread))
        try:
            timeout = 75 + quiet_seconds
            result = kernel.WaitForSingleObject(process, timeout * 1000)
            if result == 0x102:
                kernel.TerminateProcess(process, 1)
                kernel.WaitForSingleObject(process, 5000)
                raise subprocess.TimeoutExpired(args, timeout)
            code = w.DWORD()
            if result or not kernel.GetExitCodeProcess(process, c.byref(code)):
                raise c.WinError(c.get_last_error())
            if code.value:
                raise subprocess.CalledProcessError(code.value, args)
        finally:
            kernel.CloseHandle(process)
    finally:
        user32.CloseDesktop(w.HANDLE(desk))


def desktop_ui():
    user32 = c.WinDLL("user32", use_last_error=True)
    user32.SetThreadDpiAwarenessContext.restype = w.HANDLE
    if not user32.SetThreadDpiAwarenessContext(w.HANDLE(-4)):
        raise c.WinError(c.get_last_error())
    user32.FindWindowW.restype = w.HWND
    user32.GetWindow.restype = w.HWND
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
    return user32


def create_test_window(user32):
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
    user32.SetActiveWindow(w.HWND(window))
    user32.SetFocus(w.HWND(window))
    return window


def overlay_visible(ui, target, width, height):
    overlay = ui.FindWindowW("LeonidaSubDCompOverlay", None)
    if not overlay or ui.GetWindow(w.HWND(overlay), 4) != target:  # GW_OWNER
        return False
    rect = w.RECT()
    return (
        ui.IsWindowVisible(w.HWND(overlay))
        and ui.GetClientRect(w.HWND(overlay), c.byref(rect))
        and (rect.right, rect.bottom) == (width, height - 2)
    )


def scanner_fixture():
    """A non-executable PE buffer with scanner, speech and mixer targets."""
    image = c.create_string_buffer(0x130000)
    base = c.addressof(image)
    source = (ROOT / "crates/leonida-probe/src/anchors.rs").read_text(encoding="utf-8")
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

    manager, submixes = 0x108000, 0x110000
    pattern("RADIO_CLOCK_MGR", 0x1600)
    relative(0x1605, 0x2700)
    pattern("SCANNER_SUBMIXES", 0x1700)
    relative(0x1700, 0x2700)
    relative(0x1713, 0x2710)
    relative(0x172F, 0x2712)
    pattern("SUBMIX_REFCOUNT", 0x1800)
    relative(0x1800, 0x2700)
    ptr(0x2700, manager)
    put(0x2710, "hh", 2, 1)
    put(manager + 0x14, "I", 3)
    ptr(manager + 0x18, submixes)
    for index in range(3):
        put(submixes + index * 0x820 + 0x7D4, "i", index)

    report, sentence, phrase = 0x8800, 0x8A00, 0x9100
    active, player = 0x9800, 0x9C00
    array(scanner + 0x5390, 0x8600, report)
    put(report + 0x54, "I", 5)
    ptr(report + 0x70, sentence)
    array(sentence + 0x78, 0x8C00, 0x8D00, 2)
    put(sentence + 0x88, "ii", 1, 1)
    ptr(0x8C08, phrase)
    for item in (0x8D00, phrase):
        ptr(item, 0x2100)
    array(scanner + 0x258, 0x8700, active, 1, 4)
    ptr(active + 0x1C8, player)
    array(scanner + 0x55D0, 0x8780, active, 0, 4)
    entries = 0x8680
    put(scanner + 0x53A0, "IIQ", 3, 0, base + entries)
    # The first entry has expired. The second is still playing on the shared entity.
    put(entries + 0x18, "QQIB", base + active, 0, 1, 1)
    pool, flags = 0x2500, 0x2600
    ptr(pool, active)
    put(pool + 8, "III", 0x2C0, 1, 1)
    put(pool + 0x28, "QI", base + flags, 0x1FFFF)
    put(flags, "I", 0x1FFFF)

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
    put(sound + 0x128, "H", req)

    def emitter(kind, code, pool_slot, header):
        pattern(f"SCANNER_{kind}_POOL", code)
        relative(code + 0x35, pool_slot)
        ptr(pool_slot, header)
        # The first slot is free. Only the second has an allocated generation.
        ptr(header, header + 0x100)
        put(header + 8, "III", 0xA8, 2, 1)
        ptr(header + 0x28, header + 0x40)
        put(header + 0x30, "I", 0xFFFFFF)
        put(header + 0x40, "II", 1, 0x01FFFFFF)
        member = header + 0x100 + 0xA8
        ptr(member + 0x40, header + 0x400)
        ptr(member + 0x48, header + 0x600)
        put(header + 0x600 + 0x1E, "H", 0x208)
        put(member + 0x5C, "f", 1.0)
        ptr(member + 0x70, header + 0x800)
        ptr(member + 0x88, header + 0xA00)
        put(header + 0xA00 + 4, "f", 0.0)
        put(header + 0xA00 + 0x14, "f", 40.0)
        return member

    ped = emitter("PED", 0x1900, 0x2720, 0x114000)
    car = emitter("VEHICLE", 0x1A00, 0x2728, 0x118000)
    pattern("SCANNER_LISTENERS", 0x1B00)
    relative(0x1B08, 0x120000)
    listener = 0x120030
    put(listener + 0x1080, "f", 1.0)
    put(listener + 0x280, "I", 1)

    def bind(handle, index, enabled, stopped=False):
        sound_slot, req_slot = slot + index, req + index
        instance = 0x40000 + 608 * sound_slot
        params = 0xD0000 + 1600 * req_slot
        generation = 0x12000 + index
        put(handle, "IHH", generation if enabled else 0, sound_slot, 0)
        put(bucket + 0x6208 + sound_slot * 4, "I", generation)
        put(instance + 0x7E, "B", 0)
        put(instance + 0xD4, "H", req_slot)
        put(instance + 0xFE, "B", 0x1A)
        put(params + 0x3AA, "e", 0.0)
        put(params + 0x63A, "B", 5 if stopped else 1)

    def receivers(*, fe=None, pos=None, available=True, listener_x=0.0):
        if fe not in (None, "unbound", "ped", "car", "stopped") or pos not in (
            None,
            "ped",
            "car",
        ):
            raise ValueError((fe, pos))
        put(listener + 0x1A0, "fff", listener_x, 0.0, 0.0)
        put(0x2700, "Q", base + manager if available else 0)
        put(submixes + 2 * 0x820 + 0x7E0, "i", int(fe is not None))
        put(submixes + 0x820 + 0x7E0, "i", int(pos is not None))
        bind(ped + 0x80, 1, fe == "ped")
        bind(car + 0x80, 2, fe in ("car", "stopped"), fe == "stopped")
        bind(ped + 0x78, 3, pos == "ped")
        bind(car + 0x78, 4, pos == "car")

    receivers()

    def play(
        generation: int,
        clip: Dispatch,
        position_ms: int = 882,
        *,
        first: bool = False,
        preloading: bool = False,
        bound: bool = True,
        request_clip: Dispatch | None = None,
        via: str = "Phrase",
    ):
        shared = via in ("Shared", "OneShot")
        put(scanner + 0x5398, "H", int(not shared))
        put(scanner + 0x260, "H", int(not shared))
        put(scanner + 0x55D8, "H", int(shared))
        put(scanner + 0x53A4, "I", 2 if via == "OneShot" else 0)
        for item in (0x8D00, phrase):
            put(item + 0x260, "Q", 0 if shared else base + active)
        ptr(active + 0x1A8, scanner + (0x55C0 if shared else 0x248))
        put(0x2300, "Q", base + pool if shared else 0)
        current = int(not first)
        put(sentence + 0x88, "ii", current, current)
        put(0x8D54, "I", 5 if first else 6)
        put(phrase + 0x54, "I", 4 if first else 5)
        put(active + 0x214, "I", 4 if preloading else 5)
        put(player + 0x1C8, "IHH", generation, slot, 0)
        put(player + 0xA38, "I", clip.wave)
        put(sound + 0x114, "II", position_ms, clip.duration_ms)
        put(request, "I", (request_clip or clip).wave)
        put(bucket + 0x6208 + slot * 4, "I", generation if bound else generation - 1)

    def stop():
        put(active + 0x214, "I", 6)
        put(phrase + 0x54, "I", 6)
        put(0x8D54, "I", 6)

    return image, play, stop, receivers


def host(with_view: bool, quiet_seconds: int):
    kernel = c.WinDLL("kernel32", use_last_error=True)
    kernel.SetErrorMode(3)
    ui = desktop_ui()
    target = create_test_window(ui)
    image, play, stop, receivers = scanner_fixture()
    hook = c.CDLL(str(Path("ViceHook.dll").resolve()))
    if hasattr(hook, "gameInView") != with_view:
        raise RuntimeError("Unexpected gameInView binding in fixture")
    print("Testing gameInView", "present" if with_view else "absent", flush=True)
    log = Path("LeonidaSub.probe.log")
    cfg = Path("LeonidaSub.toml")
    original_config = cfg.read_text(encoding="utf-8")
    msg = w.MSG()
    hook.start.restype = hook.tick.restype = c.c_bool
    hook.start.argtypes = [c.c_void_p, w.HMODULE]
    hook.tick.argtypes = hook.purge.argtypes = [w.HMODULE]
    hook.purge.restype = None
    kernel.GetModuleHandleW.restype = w.HMODULE
    kernel.GetModuleHandleW.argtypes = [w.LPCWSTR]
    kernel.FreeLibrary.argtypes = [w.HMODULE]

    def pump():
        while ui.PeekMessageW(c.byref(msg), None, 0, 0, 1):
            ui.TranslateMessage(c.byref(msg))
            ui.DispatchMessageW(c.byref(msg))

    def step(plugin):
        pump()
        if not hook.tick(plugin._handle):
            raise RuntimeError("Script returned unexpectedly")
        pump()

    def wait_until(name, ready):
        start = time.monotonic()
        while True:
            pump()
            if ready():
                print("Verified", name, flush=True)
                return
            if time.monotonic() - start > 15:
                raise RuntimeError(f"Waiting for {name}")
            time.sleep(0.012)

    def load(name):
        plugin = c.WinDLL(str(Path(name).resolve()))
        if not hook.start(c.addressof(image), plugin._handle):
            raise RuntimeError("Failed to start plugin fiber")
        return plugin

    def unload(plugin):
        hook.purge(plugin._handle)
        if not kernel.FreeLibrary(plugin._handle):
            raise c.WinError(c.get_last_error())
        pump()

    # ViceHook deletes suspended fibers before freeing each shadow copy.
    early = load("LeonidaSub-early.asi")
    step(early)
    if "DB: loading" not in log.read_text(encoding="utf-8"):
        raise RuntimeError("The initial database request was not queued")
    unload(early)
    plugin = load("LeonidaSub.asi")
    step(plugin)
    same = c.WinDLL(str(Path("LeonidaSub.asi").resolve()))
    if same._handle != plugin._handle or not kernel.FreeLibrary(same._handle):
        raise RuntimeError("Extra reference did not share the active module")
    duplicate = load("LeonidaSub-copy.asi")
    if hook.tick(duplicate._handle):
        raise RuntimeError("Duplicate plugin started a second script")
    print("Verified duplicate module and alternate filename", flush=True)
    offset = 0

    def scenario():
        def presented(state):
            return state, lambda d: f"[M3_DRAW] {state}" in d

        def checkpoint(name, expected, *, hold=0.0, match=None, signal=None):
            # Pause requests a fresh sample and presentation log even if no layer changed.
            hook.hotkey(19)
            start = time.monotonic()

            def check(data):
                draws = re.findall(r"\[M3_DRAW\] ([^\r\n]+)", data)
                # A presentation queued before the hotkey can finish on the render thread.
                seen = False
                for draw in draws:
                    if draw.startswith(expected):
                        seen = True
                    elif seen:
                        raise RuntimeError(f"{name}: expected {expected}, saw {draws}")
                hits = data.count("[M3_HIT]")
                if hits and (hits != 1 or match is None or match not in data):
                    raise RuntimeError(
                        f"{name}: unexpected dispatch match\n{data[-800:]}"
                    )
                return (
                    seen
                    and hits == int(match is not None)
                    and (signal is None or signal in data)
                    and time.monotonic() - start >= hold
                )

            return name, check

        hidden = "card=false banner=false caption=false preview=false"
        caption = "card=false banner=false caption=true preview=false"
        intel = "card=true banner=false caption=true preview=false"
        board = "card=true banner=false caption=false preview=false"
        yield (
            "fresh loader and DComp host after early unload",
            lambda d: "DB Ready:" in d and "Overlay: host OK backend=dcomp" in d,
        )

        def settings():
            return tomllib.loads(cfg.read_text(encoding="utf-8"))

        def adjust(section, field, expected, *, down=True, key=187):
            if down:
                hook.hotkey(34)
            hook.hotkey(key)
            return (
                f"persist {section}.{field}={expected}",
                lambda _: settings().get(section, {}).get(field) == expected,
            )

        def backend(name, key=187):
            previous_backend = settings()["render"].get("backend")
            previous = ui.FindWindowW("LeonidaSubDCompOverlay", None)
            in_place = {previous_backend, name} == {"dcomp", "single_swapchain"}
            hook.hotkey(key)

            def switched(_):
                current = ui.FindWindowW("LeonidaSubDCompOverlay", None)
                if not current:
                    return False
                if in_place:
                    if current != previous:
                        return False
                elif current == previous:
                    return False
                style = ui.GetWindowLongW(w.HWND(current), -20)
                return (
                    settings()["render"].get("backend") == name
                    and bool(style & 0x00200000) == (name != "layered")
                    and overlay_visible(ui, target, 1920, 1080)
                )

            return f"switch live backend to {name}", switched

        def modified(key, *modifiers):
            state = (c.c_ubyte * 256)()
            if not ui.GetKeyboardState(state):
                raise c.WinError(c.get_last_error())
            updated = type(state).from_buffer_copy(state)
            for modifier in modifiers:
                updated[modifier] = 0x80
            if not ui.SetKeyboardState(updated):
                raise c.WinError(c.get_last_error())
            try:
                hook.hotkey(key)
            finally:
                if not ui.SetKeyboardState(state):
                    raise c.WinError(c.get_last_error())

        ui.SetFocus(None)
        hook.hotkey(33)
        ui.SetFocus(w.HWND(target))
        yield (
            "unfocused shortcut ignored",
            lambda _: "enabled" not in settings()["general"],
        )
        edit = ui.CreateWindowExW(
            0, "EDIT", "", 0x50000000, 0, 0, 110, 30, w.HWND(target), None, None, None
        )
        if not edit:
            raise c.WinError(c.get_last_error())
        ui.SetFocus(w.HWND(edit))
        hook.hotkey(33)
        ui.SetFocus(w.HWND(target))
        ui.DestroyWindow(w.HWND(edit))
        yield (
            "text input shortcut ignored",
            lambda _: "enabled" not in settings()["general"],
        )
        for modifier in (16, 17, 18):
            modified(33, modifier)
            yield (
                "modified shortcut ignored",
                lambda _: "enabled" not in settings()["general"],
            )
        if with_view:
            hook.set_in_view(0)
            hook.hotkey(33)
            yield (
                "game input suspended",
                lambda _: "enabled" not in settings()["general"],
            )
            hook.set_in_view(1)
        hook.hotkey(220)
        yield (
            "settings without active captions",
            lambda _: overlay_visible(ui, target, 1920, 1080),
        )
        yield adjust("general", "ui_language", "en")
        hook.hotkey(35)
        yield adjust("npc", "native_subtitle_size", "large", down=False)
        yield adjust("npc", "follow_native_subtitle_size", False)
        yield adjust("render", "ui_scale", 1.1)
        yield adjust("npc", "scale_multiplier", 1.1)
        yield adjust("render", "outline", False)
        yield adjust("render", "opacity", 0.9, key=189)
        yield adjust("music", "max_visible_lines", 6)
        yield adjust("music", "show_header_card", True)
        hook.hotkey(35)
        yield adjust("police", "show_caption", False, down=False)
        yield adjust("police", "caption_trigger", "wanted_only")
        yield adjust("police", "caption_trigger", "always", down=False)
        yield adjust("police", "show_status_card", False)
        yield adjust("police", "show_major_event_banner", False)
        yield adjust("police", "keep_intel_until_clear", False)
        yield adjust("police", "anchor", "top_right")
        yield adjust("police", "major_event_duration_sec", 7.0)
        yield adjust("police", "fact_expire_sec", 46.0 if quiet_seconds else 2.5)
        hook.hotkey(35)
        yield adjust("render", "backend", "dcomp", down=False)
        for name, key in (
            ("single_swapchain", 187),
            ("layered", 187),
            ("single_swapchain", 189),
            ("dcomp", 189),
        ):
            yield backend(name, key=key)
        yield adjust("general", "hide_when_unfocused", True)
        yield adjust("general", "hide_when_unfocused", False, down=False)
        yield adjust("npc", "require_line_of_sight", False)
        yield adjust("npc", "max_distance_m", 14.0, key=189)
        if settings()["npc"].get("fade_start_distance_m") != 14.0:
            raise RuntimeError("Shortening the NPC range left the fade beyond it")
        yield adjust("npc", "fade_start_distance_m", 13.0, key=189)
        yield adjust("npc", "max_simultaneous", 3, key=189)
        yield adjust("hotkeys", "require_alt", True)
        yield adjust("hotkeys", "require_alt", False, down=False)
        yield adjust("general", "probe_mode", True)
        hook.hotkey(34)
        hook.hotkey(187)
        yield (
            "export sanitized diagnostics from settings panel",
            lambda d: (
                "Diagnostics exported to LeonidaSub.diag.txt" in d
                and Path("LeonidaSub.diag.txt").is_file()
                and "https://github.com/Rakanrkk/LeonidaSub/issues"
                in Path("LeonidaSub.diag.txt").read_text(encoding="utf-8")
                and str(Path.cwd()).lower()
                not in Path("LeonidaSub.diag.txt").read_text(encoding="utf-8").lower()
            ),
        )
        hook.hotkey(35)
        hook.hotkey(187)
        hook.hotkey(33)
        yield (
            "shortcut collision rejected",
            lambda _: "panel_vk" not in settings()["hotkeys"],
        )
        modified(190, 17)
        yield (
            "change settings shortcut",
            lambda _: (
                settings()["hotkeys"].get("panel_vk") == 190
                and settings()["hotkeys"].get("panel_mods") == 1
            ),
        )
        hook.hotkey(190)
        yield (
            "unmodified key leaves settings open",
            lambda _: overlay_visible(ui, target, 1920, 1080),
        )
        modified(190, 17)
        hook.hotkey(35)
        yield (
            "close with new shortcut",
            lambda d: (
                "[M3_DRAW] card=false banner=false caption=false preview=true" in d
                and overlay_visible(ui, target, 1920, 1080)
            ),
        )
        hook.hotkey(35)
        yield presented(hidden)
        modified(190, 17)
        yield (
            "reopen with new shortcut",
            lambda _: overlay_visible(ui, target, 1920, 1080),
        )
        for _ in range(4):
            hook.hotkey(35)
        hook.hotkey(33)
        hook.hotkey(187)
        yield (
            "restore player defaults",
            lambda _: (
                settings()["hotkeys"].get("panel_vk") == 220
                and settings()["render"].get("ui_scale") == 1.0
                and settings()["general"].get("ui_language") == "auto"
                and settings()["police"].get("caption_trigger") == "auto"
                and settings()["police"].get("show_caption") is True
                and settings()["npc"].get("fade_start_distance_m") == 15.0
                and settings()["general"].get("probe_mode") is False
                and settings()["general"].get("hide_when_unfocused") is True
            ),
        )
        saved = cfg.read_text(encoding="utf-8")
        for line in original_config.splitlines():
            if "#" in line and line not in saved:
                raise RuntimeError(f"Settings lost a commented line: {line}")
        if settings()["general"].get("db_dir") != tomllib.loads(original_config)[
            "general"
        ].get("db_dir"):
            raise RuntimeError(
                "Restoring controls replaced the player's database directory"
            )
        # The private desktop cannot own the foreground window.
        for _ in range(5):
            hook.hotkey(35)
        yield adjust("general", "hide_when_unfocused", False)
        yield (
            "settings visible before focus loss",
            lambda _: overlay_visible(ui, target, 1920, 1080),
        )
        ui.SetFocus(None)
        step(plugin)
        ui.SetFocus(w.HWND(target))
        hook.hotkey(35)
        yield (
            "focus loss dismisses settings",
            lambda d: (
                "[M3_DRAW] card=true banner=true caption=true preview=true" in d
                and overlay_visible(ui, target, 1920, 1080)
            ),
        )
        hook.hotkey(35)
        yield presented(hidden)
        cfg.write_text(
            original_config.replace("[hotkeys]", "[hotkeys]\npanel_vk = 33"),
            encoding="utf-8",
        )
        hook.hotkey(117)
        yield "duplicate configuration rejected", lambda d: "PageUp already bound" in d
        hook.hotkey(117)
        yield "repeated warning suppressed", lambda d: "reload failed" not in d
        for invalid in (187, 189, 27, 16):
            cfg.write_text(
                original_config.replace(
                    "[hotkeys]", f"[hotkeys]\npanel_vk = {invalid}"
                ),
                encoding="utf-8",
            )
            hook.hotkey(117)
            yield (
                f"reject reserved panel key {invalid}",
                lambda d, key=invalid: f"(VK {key})" in d,
            )
        hook.key_event(220, 0, 0)
        yield (
            "last good key opens settings",
            lambda _: overlay_visible(ui, target, 1920, 1080),
        )
        hook.key_event(220, 1, 0)
        hook.key_event(220, 1, 1)
        yield (
            "held and released key ignored",
            lambda _: overlay_visible(ui, target, 1920, 1080),
        )
        hook.hotkey(220)
        hook.hotkey(35)
        yield (
            "next press closes settings",
            lambda d: (
                "[M3_DRAW] card=true banner=true caption=true preview=true" in d
                and overlay_visible(ui, target, 1920, 1080)
            ),
        )
        hook.hotkey(35)
        yield presented(hidden)
        cfg.write_text(original_config, encoding="utf-8")
        yield "external settings restored", lambda d: "Config: hot-reloaded" in d
        hook.hotkey(19)
        yield (
            "no duplicate wanted HUD",
            lambda d: (
                "[M3] W=2 reports=1 playing=0 db=true card=false banner=false caption=false"
                in d
            ),
        )
        play(2169254, PHASE, via="Shared")
        yield checkpoint(
            "unregistered shared speech stays hidden",
            hidden,
            signal="[M3] W=2 reports=0 playing=0 db=true",
        )
        play(2169254, PHASE, via="OneShot")
        yield checkpoint(
            "registered speech without a report or scanner entity",
            caption,
            match=PHASE.hit(2, "OneShot"),
            signal=f"[M3_START] W=2 via=OneShot wave={PHASE.wave:08X} clock=audio elapsed_ms=882",
        )
        play(2169254, PHASE, PHASE.duration_ms, via="OneShot")
        yield checkpoint("registered speech ends on the audio clock", hidden)
        play(2169255, PHASE, first=True, preloading=True)
        yield checkpoint("preloaded phrase stays hidden", hidden)
        play(2169255, PHASE, first=True, bound=False)
        yield checkpoint("old sound slot cannot start the next phrase", hidden)
        play(2169255, PHASE, first=True, request_clip=VEHICLE)
        yield checkpoint("stale wave request cannot start the next phrase", hidden)
        play(2169255, PHASE, 0xFFFFFFFF, first=True)
        yield checkpoint("uninitialized playback position", hidden)
        play(2169255, PHASE, 0, first=True)
        yield checkpoint(
            "silent lead-in longer than the whole phrase",
            hidden,
            hold=PHASE.duration_ms / 1000 + 0.25,
        )
        play(2169255, PHASE, first=True)
        yield (
            "phase report shows only a caption",
            lambda d: PHASE.hit(2) in d and f"[M3_DRAW] {caption}" in d,
        )
        play(2169256, VEHICLE)
        yield (
            "vehicle report opens the board",
            lambda d: VEHICLE.hit(2) in d and f"[M3_DRAW] {intel}" in d,
        )
        yield checkpoint(
            "stalled speech keeps caption and vehicle intel",
            intel,
            hold=(VEHICLE.duration_ms - 882) / 1000 + 0.25,
        )
        play(2169256, VEHICLE, bound=False)
        yield checkpoint("one missing clock sample", intel)
        play(2169256, VEHICLE, 1100)
        yield checkpoint("clock recovery without a duplicate hit", intel)
        if with_view:
            hook.set_in_view(0)
            yield presented(hidden)
            hook.set_in_view(1)
            yield presented(intel)
        play(2169256, VEHICLE, VEHICLE.duration_ms)
        yield checkpoint("end of speech leaves the board visible", board)
        if quiet_seconds:
            stop()
            for start in range(0, quiet_seconds, 10):
                end = min(start + 10, quiet_seconds)
                yield checkpoint(
                    f"board after {end}s without a report", board, hold=end - start
                )
            yield checkpoint("retained board before pursuit ends", board)
            if not overlay_visible(ui, target, 1920, 1080):
                raise RuntimeError("The board lost its window during radio silence")
        hook.set_wanted(0)
        yield presented(hidden)
        play(2169257, PHASE)
        yield checkpoint(
            "zero-star background calls stay hidden", hidden, signal="audible=none"
        )
        hook.set_wanted(2)
        yield checkpoint("old background calls stay out of the pursuit", hidden)
        play(2169267, PHASE)
        yield checkpoint("new pursuit call", caption, match=PHASE.hit(2))
        hook.hotkey(35)
        yield presented("card=true banner=true caption=true preview=true")
        hook.hotkey(35)
        yield presented(caption)
        hook.hotkey(33)
        yield presented(hidden)
        hook.hotkey(33)
        yield presented(caption)

        log_data = log.read_text(encoding="utf-8")
        verify_startup(log_data, 12, require_dispatch=True)
        if (
            log_data.count(PHASE.hit(2)) != 2
            or PHASE.hit(0) in log_data
            or log_data.count(VEHICLE.hit(2)) != 1
        ):
            raise RuntimeError("Unexpected number of phrase matches")
        queued = f"W=2 via=Phrase wave={PHASE.wave:08X}"
        signals = [
            f"[M3_WAIT] {queued}",
            f"[M3_START] {queued} clock=audio elapsed_ms=882",
            PHASE.hit(2),
        ]
        positions = [log_data.find(signal) for signal in signals]
        if not 0 <= positions[0] < positions[1] < positions[2]:
            raise RuntimeError("Expected a waiting phrase to start on its audio clock")

        hook.hotkey(19)
        yield (
            "new pursuit starts without stale intel",
            lambda d: "[M3] W=2 reports=1 playing=1 db=true card=false" in d,
        )
        play(2169258, VEHICLE)
        yield (
            "vehicle HUD",
            lambda d: (
                VEHICLE.hit(2) in d
                and f"[M3_DRAW] {intel}" in d
                and overlay_visible(ui, target, 1920, 1080)
            ),
        )
        if not ui.SetWindowPos(w.HWND(target), w.HWND(-1), 0, 0, 1280, 720, 0x12):
            raise c.WinError(c.get_last_error())
        yield "resize", lambda _: overlay_visible(ui, target, 1280, 720)
        hook.hotkey(19)
        yield "resized HUD", lambda d: "[M3_DRAW] card=true" in d
        ui.ShowWindow(w.HWND(target), 0)
        yield "hidden owner", lambda d: f"[M3_DRAW] {hidden}" in d
        if not ui.GetWindowLongW(w.HWND(target), -20) & 8:  # WS_EX_TOPMOST
            raise RuntimeError("Hiding the overlay demoted the owner")
        ui.ShowWindow(w.HWND(target), 4)
        ui.SetActiveWindow(w.HWND(target))
        ui.SetFocus(w.HWND(target))
        yield (
            "restored owner",
            lambda d: (
                "[M3_DRAW] card=true" in d and overlay_visible(ui, target, 1280, 720)
            ),
        )
        if not ui.DestroyWindow(w.HWND(target)):
            raise c.WinError(c.get_last_error())
        replacement = create_test_window(ui)
        yield (
            "replacement owner",
            lambda d: (
                "Overlay: host OK backend=dcomp" in d
                and "[M3_DRAW] card=true" in d
                and overlay_visible(ui, replacement, 1920, 1080)
            ),
        )
        receivers(pos="ped")
        hook.set_wanted(0)
        yield checkpoint(
            "pursuit ends while the current line finishes on the radio",
            caption,
            signal="audible=pos fe=0 pos=1",
        )
        play(2169258, VEHICLE, VEHICLE.duration_ms)
        yield checkpoint("finished call leaves no pursuit intel", hidden)
        receivers(fe="unbound")
        play(2169268, VEHICLE, 400)
        yield checkpoint(
            "persistent frontend mix without a receiver",
            hidden,
            signal=f"[M3_AMBIENT] W=0 via=Phrase wave={VEHICLE.wave:08X} audible=none",
        )
        receivers(fe="ped")
        play(2169268, VEHICLE, 500)
        yield checkpoint(
            "pedestrian frontend alone stays silent",
            hidden,
            signal="audible=none fe=1 pos=0",
        )
        hook.set_in_vehicle(1)
        receivers(fe="stopped")
        play(2169268, VEHICLE, 650)
        yield checkpoint(
            "stopping car frontend stays silent",
            hidden,
            signal="audible=none fe=1 pos=0",
        )
        hook.set_in_vehicle(0)
        spatial = (
            {"fe": "stopped", "pos": "ped"} if with_view else {"fe": "ped", "pos": "car"}
        )
        receivers(**spatial, listener_x=50.0)
        play(2169268, VEHICLE, 750)
        yield checkpoint(
            "active spatial receiver beyond its 40 m range stays silent",
            hidden,
            signal="audible=none fe=1 pos=1 reason=out_of_range",
        )
        receivers(**spatial)
        play(2169268, VEHICLE)
        yield checkpoint(
            "nearby receiver joins mid-call without pursuit intel",
            caption,
            match=VEHICLE.hit(0),
            signal="audible=pos fe=1 pos=1",
        )
        receivers(**spatial, listener_x=50.0)
        play(2169268, VEHICLE, 990)
        yield presented(hidden)
        yield checkpoint("out of range during speech", hidden, signal="audible=none")
        receivers(fe="car")
        play(2169268, VEHICLE, 1050)
        yield checkpoint(
            "active vehicle frontend stays hidden on foot",
            hidden,
            signal="audible=none fe=1 pos=0 reason=no_player",
        )
        hook.set_in_vehicle(1)
        play(2169268, VEHICLE, 1100)
        yield checkpoint(
            "vehicle occupancy alone cannot identify the receiver",
            hidden,
            signal="audible=none fe=1 pos=0 reason=no_player",
        )
        receivers(pos="car")
        play(2169268, VEHICLE, 1150)
        yield presented(caption)
        yield checkpoint(
            "same call resumes in spatial range", caption, signal="audible=pos"
        )
        if log.read_text(encoding="utf-8").count("[M3_HIT] W=0") != 1:
            raise RuntimeError("Changing receivers matched the same call twice")
        receivers(available=False)
        play(2169268, VEHICLE, 1200)
        yield checkpoint("unavailable mixer", hidden, signal="audible=unavailable")
        hook.set_in_vehicle(0)

        def trigger(mode):
            hook.hotkey(220)
            hook.hotkey(35)
            hook.hotkey(35)
            change = adjust("police", "caption_trigger", mode)
            hook.hotkey(220)
            return change

        stop()
        yield trigger("wanted_only")
        receivers(pos="car")
        play(2169269, PHASE)
        yield checkpoint("wanted only ignores an active radio at zero stars", hidden)
        stop()
        yield trigger("always")
        receivers()
        play(2169270, VEHICLE)
        yield checkpoint(
            "always shows only a caption at zero stars", caption, match=VEHICLE.hit(0)
        )
        stop()
        yield trigger("auto")
        play(2169271, VEHICLE, 0)
        yield checkpoint("silent queue before pursuit", hidden)
        hook.set_wanted(2)
        play(2169271, VEHICLE)
        yield checkpoint(
            "queued pursuit call without a receiver",
            intel,
            match=VEHICLE.hit(2),
        )
        hook.set_wanted(0)
        play(2169271, VEHICLE, 990)
        yield checkpoint(
            "losing stars without a receiver clears the active line",
            hidden,
            signal="db=true card=false banner=false caption=false",
        )
        hook.set_wanted(2)
        hook.hotkey(19)
        play(2169259, VEHICLE)
        yield (
            "new dispatch",
            lambda d: VEHICLE.hit(2) in d and f"[M3_DRAW] {intel}" in d,
        )
        if log.read_text(encoding="utf-8").count("Overlay: host OK backend=dcomp") != 2:
            raise RuntimeError("Unexpected number of overlay creations")

        for key in (27, 207, 9):  # Escape, controller Menu, Alt+Tab
            hook.hotkey(key)
            yield presented(hidden)
            yield (
                "menu recovery",
                lambda d: (
                    "[M3_DRAW] card=true" in d
                    and overlay_visible(ui, replacement, 1920, 1080)
                ),
            )
        for cycle in range(2):
            wait_until(
                "paused script hides without a key callback",
                lambda: not overlay_visible(ui, replacement, 1920, 1080),
            )
            hook.hotkey(33)
            if cycle:
                until = time.monotonic() + 2.5
                while time.monotonic() < until:
                    pump()
                    if overlay_visible(ui, replacement, 1920, 1080):
                        raise RuntimeError(
                            "Overlay returned while script was still paused"
                        )
                    time.sleep(0.02)
            yield (
                "resumed script",
                lambda _: overlay_visible(ui, replacement, 1920, 1080),
            )

        empty = Path("empty-db").resolve()
        empty.mkdir(exist_ok=True)
        cfg.write_text(
            f"[general]\ndb_dir = {json.dumps(empty.as_posix())}\n"
            "hide_when_unfocused = false\n[hotkeys]\nreload_config_vk = 117\n",
            encoding="utf-8",
        )
        hook.hotkey(117)
        yield "empty pack rejected", lambda d: "DB: load failed" in d
        play(2169260, PHASE)
        yield "old pack retained", lambda d: PHASE.hit(2) in d

        db = Path(
            tomllib.loads(original_config)["general"].get("db_dir", "db")
        ).resolve()
        same_pack = db / ".." / db.name
        alternate = original_config.replace(db.as_posix(), same_pack.as_posix())
        if (db / "music/subtitles.zh-Hant.sqlite").is_file():
            alternate = alternate.replace('"zh-Hans"', '"zh-Hant"')
        cfg.write_text(alternate, encoding="utf-8")
        hook.hotkey(117)
        yield "new loading request", lambda d: "DB: loading subtitles" in d
        invalid = original_config.replace('"zh-Hans"', '"missing-language"')
        cfg.write_text(invalid, encoding="utf-8")
        hook.hotkey(117)
        yield "latest invalid request rejected", lambda d: "DB: load failed:" in d
        if log.read_text(encoding="utf-8").count("DB Ready:") != 1:
            raise RuntimeError("An outdated database request became active")
        hook.hotkey(33)
        yield presented(hidden)
        play(2169261, VEHICLE)
        if settings()["general"].get("enabled") is not False:
            raise RuntimeError("Hidden subtitles did not persist")
        cfg.write_text(
            alternate.replace("[general]", "[general]\nenabled = false"),
            encoding="utf-8",
        )
        hook.hotkey(117)
        new_lang = tomllib.loads(alternate)["general"]["language"]
        yield "reload while hidden", lambda d: f"DB Ready: lang={new_lang} " in d
        if overlay_visible(ui, replacement, 1920, 1080):
            raise RuntimeError(
                "Database reload overrode the player's visibility setting"
            )
        hook.hotkey(33)
        yield (
            "database reloaded",
            lambda d: VEHICLE.hit(2) in d and f"[M3_DRAW] {intel}" in d,
        )
        play(2169262, PHASE, first=True)
        yield checkpoint(
            "phase-only call keeps existing vehicle intel", intel, match=PHASE.hit(2)
        )
        if db == Path("db").resolve():
            play(2169263, CHATTER)
            yield checkpoint(
                "speech-only call keeps existing vehicle intel",
                intel,
                match=CHATTER.hit(2),
            )
            play(2169263, CHATTER, 1200)
            yield checkpoint("silent interval between two cues", board)
            play(2169263, CHATTER, 1600)
            yield checkpoint("second cue in the same phrase", intel)
            play(2169264, RETRACT)
            yield checkpoint(
                "explicit vehicle retraction closes only the board",
                caption,
                match=RETRACT.hit(2),
            )
            play(2169265, DEPLOY)
            yield checkpoint("deployment opens the board", intel, match=DEPLOY.hit(2))
            play(2169265, DEPLOY, DEPLOY.duration_ms)
            yield checkpoint(
                "deployment remains during radio silence", board, hold=1.75
            )
            play(2169266, WITHDRAW)
            yield checkpoint(
                "withdrawal clears deployment", caption, match=WITHDRAW.hit(2)
            )
            hook.hotkey(186)
            yield (
                "cycle to English SDH subtitles",
                lambda d: (
                    "DB Ready: lang=en " in d
                    and settings()["general"].get("language") == "en"
                ),
            )
            hook.hotkey(186)
            yield (
                "cycle installed subtitle languages",
                lambda d: (
                    "DB Ready: lang=zh-Hans " in d
                    and settings()["general"].get("language") == "zh-Hans"
                ),
            )
            hook.hotkey(186)
            yield (
                "return to previous subtitle language",
                lambda d: (
                    "DB Ready: lang=zh-Hant " in d
                    and settings()["general"].get("language") == "zh-Hant"
                ),
            )

    for name, ready in scenario():
        started = time.monotonic()
        while True:
            step(plugin)
            data = log.read_text(encoding="utf-8")
            if (
                time.monotonic() - started > 20
                or "[OVERLAY_ERR]" in data
                or "init failed:" in data
                or "Updater: failed" in data
            ):
                raise RuntimeError(f"Waiting for {name}\n{data[-1100:]}")
            if ready(data[offset:]):
                print("Verified", name, flush=True)
                offset = len(data)
                break
            time.sleep(0.012)
    unload(duplicate)
    unload(plugin)
    wait_until(
        "all plugin generations unloaded",
        lambda: (
            not any(
                kernel.GetModuleHandleW(name)
                for name in [
                    "LeonidaSub.asi",
                    "LeonidaSub-early.asi",
                    "LeonidaSub-copy.asi",
                ]
            )
        ),
    )
    wait_until(
        "overlay closed on fiber deletion",
        lambda: not ui.FindWindowW("LeonidaSubDCompOverlay", None),
    )
    if "Updater: failed" in log.read_text(encoding="utf-8"):
        raise RuntimeError("Updater reported a failure during smoke run")


def synthetic_pack(root: Path) -> Path:
    music, police = root / "music", root / "police"
    music.mkdir(parents=True)
    police.mkdir()
    for path, sql in [
        (
            music / "tracks.sqlite",
            """CREATE TABLE tracks(n INTEGER,id TEXT,title TEXT,duration REAL,info TEXT);
               INSERT INTO tracks VALUES(1,'sample','Night Ferry',3,'{}');""",
        ),
        (
            music / "subtitles.zh-Hant.sqlite",
            """CREATE TABLE subtitle_cue(audio_id TEXT,a REAL,b REAL,src TEXT,zh TEXT,speaker TEXT);
               INSERT INTO subtitle_cue VALUES('sample',0,3,'Night Ferry','夜渡',NULL);""",
        ),
        (
            police / "unified.subtitles.zh-Hans.sqlite",
            f"""CREATE TABLE subtitle_sources(canonical_source_id TEXT PRIMARY KEY);
               INSERT INTO subtitle_sources VALUES('{PHASE.audio_id}'),('{VEHICLE.audio_id}'),
                 ('{CHATTER.audio_id}'),('{RETRACT.audio_id}'),
                 ('{DEPLOY.audio_id}'),('{WITHDRAW.audio_id}');
               CREATE TABLE subtitle_cue(audio_id TEXT,a REAL,b REAL,src TEXT,zh TEXT,speaker TEXT);
               INSERT INTO subtitle_cue VALUES
                 ('{PHASE.audio_id}',0,{PHASE.duration_ms / 1000},'Report received.','已接报。','Central/heli dispatch'),
                 ('{VEHICLE.audio_id}',0,{VEHICLE.duration_ms / 1000},'Muscle car.','肌肉车。','Central/heli dispatch'),
                 ('{CHATTER.audio_id}',0,1,'Copy.','收到。','Central/heli dispatch'),
                 ('{CHATTER.audio_id}',1.4,2,'Standing by.','待命。','Central/heli dispatch'),
                 ('{RETRACT.audio_id}',0,2,'Disregard the car.','撤回车辆通报。','Central/heli dispatch'),
                 ('{DEPLOY.audio_id}',0,2,'Unit six responding.','六号车已出发。','Central/heli dispatch'),
                 ('{WITHDRAW.audio_id}',0,2,'Unit six returning.','六号车撤回。','Central/heli dispatch');""",
        ),
    ]:
        with closing(sqlite3.connect(path)) as db:
            db.executescript(sql)
    phase = {
        "target": "wantedPhase",
        "operation": "set",
        "values": {"state": "reported"},
    }
    vehicle = {
        "metadata_status": "verified_event",
        "confirmed": {"events": [{"event_id": 1}], "native_rule_hashes": ["test"]},
        "ui_annotation": {
            "schema_version": 1,
            "application_scope": "composed_only",
            "ui_relevance": "update",
            "review_status": "accepted",
            "review_refs": ["native:fixture:test:0"],
            "native_association_verified": True,
            "issues": [],
            "effects": [],
            "contextual_effects": [
                {
                    "target": "mobility",
                    "operation": "replace",
                    "values": {"mode": "vehicle"},
                },
                {
                    "target": "mobility",
                    "operation": "set",
                    "values": {"mode": "car", "vehicleClass": "肌肉车"},
                },
            ],
        },
    }
    retract = {
        "target": "clear",
        "operation": "clear",
        "values": {"scope": ["suspect_vehicle"]},
    }

    def deployment(stage):
        return {
            "target": "deployment",
            "operation": "set",
            "values": {"unit": "六号车", "stage": stage},
        }

    def report(*effects):
        return json.dumps({"ui_annotation": {"effects": effects}})

    with closing(sqlite3.connect(police / "police-metadata.sqlite")) as db, db:
        db.execute(
            "CREATE TABLE audio_metadata(asset_id TEXT PRIMARY KEY, metadata_json TEXT)"
        )
        db.executemany(
            "INSERT INTO audio_metadata VALUES(?,?)",
            [
                (PHASE.audio_id, report(phase)),
                (VEHICLE.audio_id, json.dumps(vehicle)),
                (CHATTER.audio_id, report()),
                (RETRACT.audio_id, report(retract)),
                (DEPLOY.audio_id, report(deployment("dispatched"))),
                (WITHDRAW.audio_id, report(deployment("withdrawn"))),
            ],
        )
    return root


def main():
    parser = argparse.ArgumentParser(
        description="Run a police dispatch through the built ASI on a private Windows desktop."
    )
    parser.add_argument("plugin", nargs="?", type=Path)
    parser.add_argument(
        "db",
        nargs="?",
        type=Path,
        help="External GameSub folder. Omit for a temporary synthetic pack.",
    )
    parser.add_argument(
        "--verify-log", type=Path, help="Check the latest game startup record"
    )
    parser.add_argument(
        "--require-dispatch",
        action="store_true",
        help="Also require a live police caption matched to audio after startup",
    )
    parser.add_argument(
        "--pack",
        type=Path,
        help="Optional leonidasub-pack.exe path (defaults to sibling of plugin if present)",
    )
    parser.add_argument(
        "--quiet-seconds",
        type=int,
        default=0,
        help="Keep each test pursuit silent for N seconds using default police timers",
    )
    args = parser.parse_args()
    if args.quiet_seconds < 0 or (args.verify_log and args.quiet_seconds):
        parser.error("--quiet-seconds requires a plugin and a nonnegative interval")
    if args.require_dispatch and not args.verify_log:
        parser.error("--require-dispatch requires --verify-log")
    if args.verify_log:
        if args.plugin or args.db:
            parser.error("--verify-log only takes a probe log")
        try:
            log = args.verify_log.read_text(encoding="utf-8", errors="replace")
            verify_startup(log, ANCHORS, require_dispatch=args.require_dispatch)
        except OSError:
            parser.error("Could not read the probe log")
        except RuntimeError as error:
            parser.error(str(error))
        return
    if not args.plugin or not args.plugin.is_file():
        parser.error("Expected a built plugin")
    if args.db and not (args.db / "police/unified.subtitles.zh-Hans.sqlite").is_file():
        parser.error("Expected a GameSub folder with the zh-Hans police pack")
    with tempfile.TemporaryDirectory(prefix="leonida-smoke-") as tmp:
        work = Path(tmp)
        db = args.db.resolve() if args.db else synthetic_pack(work / "db")
        if not args.db:
            (work / "LeonidaSub/db").mkdir(parents=True)
        else:
            (work / "LeonidaSub").mkdir(parents=True, exist_ok=True)
        pack_bin = args.pack or args.plugin.with_name("leonidasub-pack.exe")
        if pack_bin.is_file():
            shutil.copyfile(pack_bin, work / "leonidasub-pack.exe")
            version = tomllib.loads((ROOT / "Cargo.toml").read_text("utf-8"))[
                "workspace"
            ]["package"]["version"]
            (work / "LeonidaSub" / ".update-state.json").write_text(
                json.dumps(
                    {
                        "last_checked_unix": int(time.time()),
                        "last_status": "up_to_date",
                        "current": version,
                        "latest": version,
                    }
                ),
                encoding="utf-8",
            )
        local = work / "LeonidaSub.asi"
        shutil.copyfile(args.plugin, local)
        shutil.copyfile(local, work / "LeonidaSub-early.asi")
        shutil.copyfile(local, work / "LeonidaSub-copy.asi")
        print("ASI SHA256", hashlib.sha256(local.read_bytes()).hexdigest(), flush=True)
        for profile, flags in [("stock", []), ("extended", ["--cfg", "game_in_view"])]:
            explicit = (
                f"db_dir = {json.dumps(db.as_posix(), ensure_ascii=False)}"
                if args.db or flags
                else ""
            )
            timers = (
                ""
                if args.quiet_seconds
                else "status_idle_timeout_sec = 1.0\nfact_expire_sec = 1.5\n"
                "deployment_duration_sec = 0.75\n"
            )
            (work / "LeonidaSub.toml").write_text(
                f'[general]\nlanguage = "zh-Hans"\nhide_when_unfocused = false\n{explicit}\n'
                "[hotkeys]\nreload_config_vk = 117\n"
                "[npc]\nmax_distance_m = 15.0\n"
                '[police]\ncaption_trigger = "auto" # listen near police\n'
                f"show_ambient_captions = false # legacy preference\n{timers}",
                encoding="utf-8",
            )
            subprocess.run(
                [
                    "rustc",
                    "--edition=2021",
                    "--crate-type=cdylib",
                    *flags,
                    str(ROOT / "scripts/fixtures/vicehook.rs"),
                    "-o",
                    "ViceHook.dll",
                ],
                cwd=work,
                check=True,
            )
            run_on_private_desktop(profile, args.quiet_seconds, work)


if __name__ == "__main__":
    if len(sys.argv) == 4 and sys.argv[1:3] in (
        ["--host", "stock"],
        ["--host", "extended"],
    ):
        host(sys.argv[2] == "extended", int(sys.argv[3]))
    else:
        main()
