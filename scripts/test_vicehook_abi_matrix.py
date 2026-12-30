"""Cross-host ViceHook ABI matrix test harness on a private Windows desktop.

Profiles:
  - vise: Profile A (VISE 0.30-compat, scrambled ordinals, no 0.21..0.33 exports)
  - fds:  Profile B (Wine/macOS FDS Auto->Vicehook, zero external overlay HWND)
  - full: Profile C (Full ViceHook 0.33.0: pauseRowAdd, inputOwner, holdGamePad, gamepad nav, ExportDiag)
  - hotswitch: Profile D (Live backend hotswitch: dcomp -> single_swapchain -> layered -> vicehook -> dcomp -> auto)

Usage:
  python scripts/test_vicehook_abi_matrix.py <path-to-LeonidaSub.dll>
"""

import ctypes as c
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import tomllib
from ctypes import wintypes as w
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
import smoke_asi  # noqa: E402


VISE_SCRAMBLED_DEF = """LIBRARY ViceHook
EXPORTS
    start @901
    tick @902
    purge @903
    set_wanted @904
    set_in_vehicle @905
    hotkey @906
    key_event @907
    get_tex_stats @908
    scriptRegister @411
    scriptUnregister @412
    scriptWait @413
    nativeInit @414
    nativePush64 @415
    nativeCall @416
    nativeExists @417
    keyboardHandlerRegister @418
    keyboardHandlerUnregister @419
    blockGameInput @420
    drawRect @421
    drawText @422
    createTexture @423
    drawImage @842
    showNotification @424
    getGameVersion @425
    getHookVersion @426
    logLine @427
    getGameBase @428
    createTextureFromPixels @517
    setTexturePixels @623
    releaseTexture @731
"""


def run_child_on_private_desktop(profile: str, work: Path, extra_env: dict | None = None):
    class StartupInfo(c.Structure):
        _fields_ = [
            ("cb", w.DWORD),
            ("lpReserved", w.LPWSTR),
            ("lpDesktop", w.LPWSTR),
            ("lpTitle", w.LPWSTR),
            ("position_size_and_flags", w.DWORD * 8),
            ("wShowWindow", w.WORD),
            ("cbReserved2", w.LPVOID),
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
    desktop = f"LeonidaAbiTest{os.getpid()}_{profile}"
    desk = user32.CreateDesktopW(desktop, None, None, 0, 0x1FF, None)
    if not desk:
        raise c.WinError(c.get_last_error())
    old_env = {}
    if extra_env:
        for k, v in extra_env.items():
            old_env[k] = os.environ.get(k)
            os.environ[k] = v
    try:
        args = [
            sys.executable,
            str(Path(__file__).resolve()),
            "--child",
            profile,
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
            timeout = 90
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
        if extra_env:
            for k, old in old_env.items():
                if old is None:
                    os.environ.pop(k, None)
                else:
                    os.environ[k] = old
        user32.CloseDesktop(w.HANDLE(desk))


def setup_host():
    kernel = c.WinDLL("kernel32", use_last_error=True)
    kernel.SetErrorMode(3)
    ui = smoke_asi.desktop_ui()
    target = smoke_asi.create_test_window(ui)
    image, play, stop, receivers = smoke_asi.scanner_fixture()
    hook = c.CDLL(str(Path("ViceHook.dll").resolve()))
    hook.start.restype = hook.tick.restype = c.c_bool
    hook.start.argtypes = [c.c_void_p, w.HMODULE]
    hook.tick.argtypes = hook.purge.argtypes = [w.HMODULE]
    hook.purge.restype = None
    kernel.GetModuleHandleW.restype = w.HMODULE
    kernel.GetModuleHandleW.argtypes = [w.LPCWSTR]
    kernel.FreeLibrary.argtypes = [w.HMODULE]

    msg = w.MSG()

    def pump():
        while ui.PeekMessageW(c.byref(msg), None, 0, 0, 1):
            ui.TranslateMessage(c.byref(msg))
            ui.DispatchMessageW(c.byref(msg))

    def step(plugin):
        pump()
        if not hook.tick(plugin._handle):
            raise RuntimeError("Script returned unexpectedly")
        pump()

    def load(name="LeonidaSub.asi"):
        plugin = c.WinDLL(str(Path(name).resolve()))
        if not hook.start(c.addressof(image), plugin._handle):
            raise RuntimeError("Failed to start plugin fiber")
        return plugin

    def unload(plugin):
        hook.purge(plugin._handle)
        if not kernel.FreeLibrary(plugin._handle):
            raise c.WinError(c.get_last_error())
        pump()

    def tex_stats():
        vals = [c.c_size_t(0) for _ in range(7)]
        hook.get_tex_stats(*[c.byref(v) for v in vals])
        return {
            "creates": vals[0].value,
            "sets": vals[1].value,
            "releases": vals[2].value,
            "draws": vals[3].value,
            "live": vals[4].value,
            "nonzero_creates": vals[5].value,
            "nonzero_sets": vals[6].value,
        }

    def run_until(plugin, desc, pred, timeout=15.0):
        t0 = time.monotonic()
        while True:
            step(plugin)
            if pred():
                print(f"  [PASS] {desc}", flush=True)
                return
            if time.monotonic() - t0 > timeout:
                log_tail = ""
                if Path("LeonidaSub.probe.log").is_file():
                    log_tail = Path("LeonidaSub.probe.log").read_text("utf-8", errors="replace")[-1200:]
                raise RuntimeError(f"Timeout waiting for: {desc}\nTex: {tex_stats()}\nLog:\n{log_tail}")
            time.sleep(0.012)

    return kernel, ui, target, image, play, stop, receivers, hook, pump, step, load, unload, tex_stats, run_until


def child_vise():
    print("=== Profile A: vise-0.30-compat (scrambled ordinals, no 0.21..0.33 exports) ===", flush=True)
    kernel, ui, target, image, play, stop, receivers, hook, pump, step, load, unload, tex_stats, run_until = setup_host()
    # Verify 0.21..0.33 exports are absent
    for absent in ("pauseRowAdd", "pauseRowRemove", "inputOwnerPush", "inputOwnerPop", "holdGamePad", "getPadState"):
        assert not hasattr(hook, absent), f"Unexpected export {absent} in vise profile"
    print("  [PASS] verified 0.21..0.33 symbols absent in ViceHook.dll", flush=True)

    mods = Path.cwd()
    game = mods / "game"
    game.mkdir()
    os.chdir(game)
    plugin = load(mods / "LeonidaSub.asi")
    log = mods / "LeonidaSub.probe.log"
    run_until(plugin, "plugin-relative DB ready & VicehookRenderer active", lambda: log.is_file() and "DB Ready:" in log.read_text("utf-8") and "Overlay: VicehookRenderer active" in log.read_text("utf-8"))
    assert not ui.FindWindowW("LeonidaSubDCompOverlay", None), "DComp overlay window should not exist in vicehook backend"

    # Trigger vehicle dispatch -> caption + tactical card
    play(2169301, smoke_asi.VEHICLE)
    run_until(plugin, "non-empty RGBA pixel textures created and drawn", lambda: tex_stats()["nonzero_creates"] >= 2 and tex_stats()["draws"] >= 4)
    st1 = tex_stats()
    # Step 10 more frames -> drawImage called every frame
    for _ in range(10):
        step(plugin)
        time.sleep(0.012)
    st2 = tex_stats()
    assert st2["draws"] >= st1["draws"] + 10, f"Expected drawImage every frame, got {st1['draws']} -> {st2['draws']}"
    print(f"  [PASS] drawImage called every frame ({st1['draws']} -> {st2['draws']}), live={st2['live']}, nonzero_creates={st2['nonzero_creates']}", flush=True)

    # Open settings panel
    hook.hotkey(220)
    run_until(plugin, "settings panel drawn via pixel texture", lambda: tex_stats()["live"] >= 3)
    hook.hotkey(220)
    run_until(plugin, "settings panel texture released on close", lambda: tex_stats()["releases"] >= 1)

    unload(plugin)
    st_end = tex_stats()
    assert st_end["live"] == 0, f"Texture leak on unload: live={st_end['live']}"
    print(f"  [PASS] clean unload, zero leaked textures (creates={st_end['creates']}, releases={st_end['releases']})", flush=True)


def child_fds():
    print("=== Profile B: wine-fds-auto (backend=auto -> VicehookRenderer, zero DComp HWND) ===", flush=True)
    kernel, ui, target, image, play, stop, receivers, hook, pump, step, load, unload, tex_stats, run_until = setup_host()
    assert hasattr(hook, "FdsGetModHostApi"), "FdsGetModHostApi missing in fds fixture"
    plugin = load()
    log = Path("LeonidaSub.probe.log")
    run_until(plugin, "Auto resolved to VicehookRenderer", lambda: log.is_file() and "DB Ready:" in log.read_text("utf-8") and "Overlay: VicehookRenderer active" in log.read_text("utf-8"))
    assert not ui.FindWindowW("LeonidaSubDCompOverlay", None), "External DComp overlay HWND must NOT be created in FDS/Wine Auto mode"
    print("  [PASS] zero LeonidaSubDCompOverlay HWND created", flush=True)

    # Police caption + tactical card
    play(2169310, smoke_asi.VEHICLE)
    run_until(plugin, "subtitle + tactical card rendered via pixel textures", lambda: tex_stats()["nonzero_creates"] >= 2 and tex_stats()["live"] >= 2)
    assert not ui.FindWindowW("LeonidaSubDCompOverlay", None)

    # Open settings panel & change selection to verify texture recreation without setTexturePixels
    hook.hotkey(220)
    run_until(plugin, "settings panel created", lambda: tex_stats()["live"] >= 3)
    before = tex_stats()
    hook.hotkey(34)  # PageDown to move selection
    run_until(
        plugin,
        "settings panel recreated on selection change",
        lambda: tex_stats()["creates"] > before["creates"]
        and tex_stats()["releases"] > before["releases"]
        and tex_stats()["nonzero_creates"] > before["nonzero_creates"],
    )
    assert tex_stats()["sets"] == before["sets"], f"expected no setTexturePixels calls: {tex_stats()}"
    before_close_releases = tex_stats()["releases"]
    hook.hotkey(220)
    run_until(plugin, "settings panel texture released", lambda: tex_stats()["releases"] > before_close_releases)

    # Clear wanted -> hide caption & card -> all textures released
    hook.set_wanted(0)
    play(2169310, smoke_asi.VEHICLE, smoke_asi.VEHICLE.duration_ms)
    run_until(plugin, "all active HUD textures released when hidden", lambda: tex_stats()["live"] == 0)
    assert not ui.FindWindowW("LeonidaSubDCompOverlay", None)

    unload(plugin)
    assert tex_stats()["live"] == 0
    print(f"  [PASS] FDS Auto complete: {tex_stats()}", flush=True)


def child_full():
    print("=== Profile C: full-0.33 (pauseRowAdd, inputOwner, holdGamePad, gamepad nav, ExportDiag) ===", flush=True)
    kernel, ui, target, image, play, stop, receivers, hook, pump, step, load, unload, tex_stats, run_until = setup_host()

    def full_stats():
        p = [c.c_size_t(0), c.c_size_t(0), c.c_size_t(0), c.c_size_t(0), c.c_uint32(0), c.c_size_t(0), c.c_size_t(0), c.c_size_t(0)]
        hook.get_full_stats(*[c.byref(v) for v in p])
        return {
            "owner_push": p[0].value,
            "owner_pop": p[1].value,
            "live_owners": p[2].value,
            "hold_pad": p[3].value,
            "last_hold_mask": p[4].value,
            "pause_add": p[5].value,
            "pause_remove": p[6].value,
            "live_pause": p[7].value,
        }

    def pad_tap(plugin, bit):
        hook.set_pad_buttons(bit)
        step(plugin)
        hook.set_pad_buttons(0)
        step(plugin)

    cfg = Path("LeonidaSub.toml")
    log = Path("LeonidaSub.probe.log")
    plugin = load()
    run_until(plugin, "DB ready & DComp host OK", lambda: log.is_file() and "DB Ready:" in log.read_text("utf-8") and "Overlay: host OK backend=dcomp" in log.read_text("utf-8"))

    def mouse(x, y, buttons=0):
        hook.set_mouse(c.c_float(x), c.c_float(y), c.c_uint32(buttons))
        step(plugin)

    def resume_after_escape():
        deadline = time.monotonic() + 0.45
        while time.monotonic() < deadline:
            step(plugin)
            time.sleep(0.015)

    def offsets(section):
        data = tomllib.loads(cfg.read_text("utf-8")).get(section, {})
        prefix = "caption_" if section == "police" else ""
        return data.get(prefix + "offset_x", 0), data.get(prefix + "offset_y", 0)

    hook.hotkey(0x23)
    run_until(plugin, "preview owns mouse", lambda: full_stats()["live_owners"] == 1)
    mouse(0.5, 0.74)
    before_drag = cfg.read_bytes()
    mouse(0.5, 0.74, 1)
    mouse(0.4, 0.54, 1)
    assert cfg.read_bytes() == before_drag
    mouse(0.4, 0.54)
    assert all(abs(a-b) < 1e-5 for a, b in zip(offsets("radio"), (-0.1, -0.2)))
    assert offsets("music") == (0, 0)
    mouse(0.5, 0.96, 1)
    mouse(0.6, 0.86)
    assert all(abs(a-b) < 1e-5 for a, b in zip(offsets("police"), (0.1, -0.1)))
    mouse(0.9, 0.45, 1)
    mouse(0.65, 0.35)
    assert all(abs(a-b) < 1e-5 for a, b in zip(offsets("music"), (-0.25, -0.1)))
    moved = cfg.read_bytes()
    mouse(0.65, 0.35, 1)
    mouse(0.35, 0.25, 1)
    owner = hook.inputOwnerPush(0, b"Other menu", 0)
    mouse(0.35, 0.25)
    assert cfg.read_bytes() == moved
    assert hook.inputOwnerPop(owner)
    mouse(0.65, 0.35)
    mouse(0.65, 0.35, 1)
    mouse(0.35, 0.25, 1)
    hook.set_in_view(0)
    step(plugin)
    assert full_stats()["live_owners"] == 0 and cfg.read_bytes() == moved
    hook.set_in_view(1)
    mouse(0.65, 0.35)
    mouse(0.65, 0.35, 2)
    assert offsets("music") == (0, 0) and offsets("radio") != (0, 0)
    mouse(0.4, 0.54)
    mouse(0.4, 0.54, 2)
    assert offsets("radio") == (0, 0)
    assert offsets("police") != (0, 0)
    mouse(0.6, 0.86)
    mouse(0.6, 0.86, 2)
    assert offsets("police") == (0, 0)
    hook.hotkey(0x23)
    run_until(plugin, "preview releases mouse", lambda: full_stats()["live_owners"] == 0)
    print("  [PASS] preview drag, independent save/reset and focus-loss cancellation", flush=True)

    hook.hotkey(220)
    step(plugin)
    pad_tap(plugin, 0x0100)
    pad_tap(plugin, 0x1000)
    mouse(0.5, 0.74)
    mouse(0.5, 0.74, 1)
    mouse(0.5, 0.64)
    assert abs(offsets("radio")[1] + 0.1) < 1e-5
    mouse(0.5, 0.64, 2)
    pad_tap(plugin, 0x2000)
    run_until(plugin, "gamepad layout entry and exit", lambda: full_stats()["live_owners"] == 0)
    hook.hotkey(0x23)
    run_until(plugin, "reopen layout before Esc", lambda: full_stats()["live_owners"] == 1)
    hook.hotkey(0x1B)
    run_until(plugin, "Esc releases mouse", lambda: full_stats()["live_owners"] == 0)
    resume_after_escape()
    assert full_stats()["live_owners"] == 0

    # 1. Open settings panel via hotkey -> inputOwnerPush + holdGamePad active
    hook.hotkey(220)
    run_until(plugin, "hotkey opens settings panel & pushes inputOwner", lambda: smoke_asi.overlay_visible(ui, target, 1920, 1080) and full_stats()["live_owners"] == 1 and full_stats()["hold_pad"] >= 1)
    st = full_stats()
    assert st["pause_add"] == 0 and st["live_pause"] == 0, f"Unexpected pauseRowAdd call: {st}"
    assert st["last_hold_mask"] == 0x330F, f"Expected holdGamePad mask 0x330F, got 0x{st['last_hold_mask']:X}"
    print(f"  [PASS] inputOwnerPush + holdGamePad(0x330F) active while panel open (no pauseRowAdd): {st}", flush=True)

    # 2. Gamepad navigation: RB (0x0200) -> page 1, LB (0x0100) -> page 0, DPAD_DOWN (0x0002), DPAD_RIGHT (0x0008), DPAD_LEFT (0x0004), A (0x1000)
    # Page 0: row 0 = ui_language (auto -> en), row 1 = ...
    pad_tap(plugin, 0x0002)  # DPAD_DOWN -> row 1 (ui_language)
    pad_tap(plugin, 0x0008)  # DPAD_RIGHT -> change ui_language to "en"
    run_until(plugin, "gamepad DPAD_DOWN + DPAD_RIGHT changed ui_language=en", lambda: tomllib.loads(cfg.read_text("utf-8")).get("general", {}).get("ui_language") == "en")
    pad_tap(plugin, 0x0004)  # DPAD_LEFT -> back to "auto"
    run_until(plugin, "gamepad DPAD_LEFT restored ui_language=auto", lambda: tomllib.loads(cfg.read_text("utf-8")).get("general", {}).get("ui_language") == "auto")

    # RB to page 1 (Subtitles), LB back to page 0, then 3x RB to page 3 (System/Advanced)
    pad_tap(plugin, 0x0200)  # RB -> page 1
    pad_tap(plugin, 0x0100)  # LB -> page 0
    for _ in range(3):
        pad_tap(plugin, 0x0200)  # RB -> page 3 (Advanced)
    # In page 3, navigate down to ExportDiag (last item) and press A (0x1000)
    # Page 3 has: backend, hide_when_unfocused, require_line_of_sight, max_distance_m, fade_start_distance_m, max_simultaneous, require_alt, probe_mode, export_diag (9 rows -> 8x DPAD_DOWN)
    for _ in range(8):
        pad_tap(plugin, 0x0002)  # DPAD_DOWN
    pad_tap(plugin, 0x1000)  # A -> ExportDiag
    diag_path = Path("LeonidaSub.diag.txt")
    run_until(plugin, "gamepad A triggered ExportDiag", lambda: diag_path.is_file() and "Diagnostics exported to LeonidaSub.diag.txt" in log.read_text("utf-8"))
    diag_text = diag_path.read_text("utf-8")
    current_user = (os.environ.get("USERNAME") or os.environ.get("USER") or Path.home().name).strip().lower()
    if current_user:
        assert current_user not in diag_text.lower(), f"Privacy leak: username found in LeonidaSub.diag.txt!"
    assert str(Path.cwd()).lower() not in diag_text.lower(), f"Privacy leak: raw cwd found in LeonidaSub.diag.txt!"
    print("  [PASS] ExportDiag generated & sanitized (no username, no raw cwd)", flush=True)

    # Close panel with B (0x2000) -> inputOwnerPop called
    pad_tap(plugin, 0x2000)  # B
    run_until(plugin, "gamepad B closes panel & pops inputOwner", lambda: full_stats()["live_owners"] == 0)

    # While closed, gamepad presses must NOT trigger panel actions or change config
    cfg_before = cfg.read_text("utf-8")
    for bit in (0x0001, 0x0002, 0x0004, 0x0008, 0x0100, 0x0200, 0x1000, 0x2000):
        pad_tap(plugin, bit)
    assert cfg.read_text("utf-8") == cfg_before, "Gamepad input while closed modified config!"
    assert full_stats()["live_owners"] == 0, "Gamepad input while closed opened panel!"
    print("  [PASS] gamepad presses ignored while panel closed", flush=True)

    # 2b. Default gamepad chord (0x0302 = LB + RB + D-Pad Down) opens/closes panel via getPadState
    st_before_chord = full_stats()
    hook.set_pad_buttons(0x0302)
    run_until(
        plugin,
        "gamepad chord 0x0302 opens settings panel & pushes inputOwner",
        lambda: smoke_asi.overlay_visible(ui, target, 1920, 1080)
        and full_stats()["live_owners"] == 1
        and full_stats()["owner_push"] == st_before_chord["owner_push"] + 1,
    )
    for _ in range(5):
        step(plugin)
        time.sleep(0.012)
    st_held = full_stats()
    assert smoke_asi.overlay_visible(ui, target, 1920, 1080), "Held gamepad chord closed settings panel!"
    assert (
        st_held["live_owners"] == 1
        and st_held["owner_push"] == st_before_chord["owner_push"] + 1
        and st_held["owner_pop"] == st_before_chord["owner_pop"]
    ), f"Held gamepad chord double-toggled inputOwner: {st_held}"
    print("  [PASS] held gamepad chord 0x0302 keeps panel open without double-toggling", flush=True)

    hook.set_pad_buttons(0)
    step(plugin)
    hook.set_pad_buttons(0x0302)
    run_until(
        plugin,
        "re-pressing gamepad chord 0x0302 closes panel & pops inputOwner",
        lambda: full_stats()["live_owners"] == 0
        and full_stats()["owner_pop"] == st_before_chord["owner_pop"] + 1,
    )
    hook.set_pad_buttons(0)
    step(plugin)

    pad_tap(plugin, 0x0302)
    run_until(
        plugin,
        "gamepad chord 0x0302 reopens panel",
        lambda: smoke_asi.overlay_visible(ui, target, 1920, 1080)
        and full_stats()["live_owners"] == 1,
    )
    pad_tap(plugin, 0x2000)
    run_until(
        plugin,
        "gamepad B closes chord-opened panel & balances inputOwnerPop",
        lambda: full_stats()["live_owners"] == 0,
    )

    # 3. Abnormal close paths: Esc, hotkey, unload while open -> zero inputOwner leak
    # 3a. Esc close
    hook.hotkey(220)
    run_until(plugin, "reopen panel via hotkey", lambda: smoke_asi.overlay_visible(ui, target, 1920, 1080) and full_stats()["live_owners"] == 1)
    hook.hotkey(27)  # Esc
    run_until(plugin, "Esc closes panel & pops inputOwner", lambda: full_stats()["live_owners"] == 0)
    resume_after_escape()

    # 3b. Hotkey close
    hook.hotkey(220)
    run_until(plugin, "reopen panel for hotkey close", lambda: smoke_asi.overlay_visible(ui, target, 1920, 1080) and full_stats()["live_owners"] == 1)
    hook.hotkey(220)
    run_until(plugin, "hotkey closes panel & pops inputOwner", lambda: full_stats()["live_owners"] == 0)

    # 4. Unload while panel is STILL OPEN -> Session::drop must pop inputOwner
    hook.hotkey(220)
    run_until(plugin, "open panel before unload", lambda: smoke_asi.overlay_visible(ui, target, 1920, 1080) and full_stats()["live_owners"] == 1)
    unload(plugin)
    st_end = full_stats()
    assert st_end["live_owners"] == 0, f"inputOwner leaked on unload while panel open! {st_end}"
    assert st_end["live_pause"] == 0, f"pauseRow leaked on unload! {st_end}"
    print(f"  [PASS] unload while panel open cleanly popped inputOwner: {st_end}", flush=True)


def child_hotswitch():
    print("=== Profile D: live-backend-hotswitch (dcomp -> single_swapchain -> layered -> vicehook -> dcomp -> auto) ===", flush=True)
    kernel, ui, target, image, play, stop, receivers, hook, pump, step, load, unload, tex_stats, run_until = setup_host()
    cfg = Path("LeonidaSub.toml")
    log = Path("LeonidaSub.probe.log")
    plugin = load()
    run_until(plugin, "initial dcomp host ready", lambda: log.is_file() and "DB Ready:" in log.read_text("utf-8") and "Overlay: host OK backend=dcomp" in log.read_text("utf-8"))

    # Show active dispatch so every backend actually renders HUD content
    play(2169320, smoke_asi.VEHICLE)
    run_until(plugin, "initial dispatch visible on dcomp", lambda: smoke_asi.overlay_visible(ui, target, 1920, 1080))

    def set_backend(name: str):
        text = cfg.read_text("utf-8")
        if "[render]" in text:
            lines = [l for l in text.splitlines() if not l.strip().startswith("backend =")]
            idx = next(i for i, l in enumerate(lines) if l.strip() == "[render]")
            lines.insert(idx + 1, f'backend = "{name}"')
            text = "\n".join(lines) + "\n"
        else:
            text += f'\n[render]\nbackend = "{name}"\n'
        cfg.write_text(text, encoding="utf-8")
        hook.hotkey(117)  # F6 reload

    prev_hwnd = ui.FindWindowW("LeonidaSubDCompOverlay", None)
    assert prev_hwnd

    # 1. dcomp -> single_swapchain (in-place mode switch reuses the DComp HWND)
    reloads_before = log.read_text("utf-8").count("Config: hot-reloaded")
    set_backend("single_swapchain")
    run_until(plugin, "hotswitch -> single_swapchain (in-place)", lambda: (
        log.read_text("utf-8").count("Config: hot-reloaded") > reloads_before
        and ui.FindWindowW("LeonidaSubDCompOverlay", None) == prev_hwnd
        and bool(ui.GetWindowLongW(w.HWND(prev_hwnd), -20) & 0x00200000)
        and smoke_asi.overlay_visible(ui, target, 1920, 1080)
        and tex_stats()["live"] == 0
    ))
    prev_hwnd = ui.FindWindowW("LeonidaSubDCompOverlay", None)

    # 2. single_swapchain -> layered
    set_backend("layered")
    run_until(plugin, "hotswitch -> layered", lambda: (
        ui.FindWindowW("LeonidaSubDCompOverlay", None) not in (0, None, prev_hwnd)
        and not (ui.GetWindowLongW(w.HWND(ui.FindWindowW("LeonidaSubDCompOverlay", None)), -20) & 0x00200000)
        and smoke_asi.overlay_visible(ui, target, 1920, 1080)
        and tex_stats()["live"] == 0
    ))

    # 3. layered -> vicehook (external HWND must be destroyed, textures created)
    set_backend("vicehook")
    run_until(plugin, "hotswitch -> vicehook (HWND destroyed, pixel textures live)", lambda: (
        not ui.FindWindowW("LeonidaSubDCompOverlay", None)
        and tex_stats()["live"] >= 2
        and tex_stats()["draws"] >= 2
    ))

    # 4. vicehook -> dcomp (textures must be released, DComp HWND recreated)
    set_backend("dcomp")
    run_until(plugin, "hotswitch -> dcomp (pixel textures released, HWND recreated)", lambda: (
        tex_stats()["live"] == 0
        and smoke_asi.overlay_visible(ui, target, 1920, 1080)
    ))
    prev_hwnd = ui.FindWindowW("LeonidaSubDCompOverlay", None)

    # 5. dcomp -> auto (resolves to dcomp on Windows, no duplicate HWND or leak)
    set_backend("auto")
    run_until(plugin, "hotswitch -> auto (clean dcomp, zero leaked textures)", lambda: (
        tex_stats()["live"] == 0
        and smoke_asi.overlay_visible(ui, target, 1920, 1080)
    ))

    unload(plugin)
    assert tex_stats()["live"] == 0, f"Texture leak after hotswitch unload: {tex_stats()}"
    assert not ui.FindWindowW("LeonidaSubDCompOverlay", None), "Overlay HWND leaked after unload"
    print(f"  [PASS] Profile D complete, zero handle/texture leaks: {tex_stats()}", flush=True)


def main():
    if len(sys.argv) == 3 and sys.argv[1] == "--child":
        prof = sys.argv[2]
        {"vise": child_vise, "fds": child_fds, "full": child_full, "hotswitch": child_hotswitch}[prof]()
        return

    if len(sys.argv) != 2:
        print("Usage: python scripts/test_vicehook_abi_matrix.py <LeonidaSub.dll>", file=sys.stderr)
        sys.exit(2)
    dll = Path(sys.argv[1]).resolve()
    if not dll.is_file():
        print(f"DLL not found: {dll}", file=sys.stderr)
        sys.exit(2)

    profiles = [
        ("vise", ["--cfg", "profile_vise"], True, '[render]\nbackend = "vicehook"\n', None),
        ("fds", ["--cfg", "profile_fds"], False, '[render]\nbackend = "auto"\n', {"FDS_MOD_HOST_API": "1"}),
        ("full", ["--cfg", "profile_full"], False, '[render]\nbackend = "dcomp"\n', None),
        ("hotswitch", ["--cfg", "profile_full"], False, '[render]\nbackend = "dcomp"\n', None),
    ]

    for name, flags, use_def, render_cfg, extra_env in profiles:
        with tempfile.TemporaryDirectory(prefix=f"leonida-abi-{name}-") as tmp:
            work = Path(tmp)
            db = smoke_asi.synthetic_pack(work / "custom-library")
            if name == "vise":
                db = db.relative_to(work)
            shutil.copyfile(dll, work / "LeonidaSub.asi")
            (work / "LeonidaSub.toml").write_text(
                f'[general]\nlanguage = "zh-Hans"\nhide_when_unfocused = false\n'
                f'db_dir = {json.dumps(db.as_posix())}\n'
                f"[hotkeys]\nreload_config_vk = 117\n"
                f"[police]\ncaption_trigger = \"auto\"\n"
                f"status_idle_timeout_sec = 5.0\nfact_expire_sec = 10.0\n"
                f"{render_cfg}",
                encoding="utf-8",
            )
            cmd = [
                "rustc",
                "--edition=2021",
                "--crate-type=cdylib",
                *flags,
                str(ROOT / "scripts/fixtures/vicehook_abi.rs"),
                "-o",
                "ViceHook.dll",
            ]
            if use_def:
                def_path = work / "vicehook_vise.def"
                def_path.write_text(VISE_SCRAMBLED_DEF, encoding="utf-8")
                cmd.extend(["-C", f"link-arg=/DEF:{def_path}"])
            subprocess.run(cmd, cwd=work, check=True)
            run_child_on_private_desktop(name, work, extra_env=extra_env)
    print("\nALL 4 ABI MATRIX PROFILES COMPLETED.", flush=True)


if __name__ == "__main__":
    main()
