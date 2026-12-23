"""Usage: python -m unittest discover -s scripts -p test_smoke_asi.py"""

import io
import sys
import tempfile
import tomllib
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path
from unittest.mock import patch

import smoke_asi as smoke

VERSION = tomllib.loads((smoke.ROOT / "Cargo.toml").read_text("utf-8"))["workspace"][
    "package"
]["version"]
BOOT = f"[   0.000s] ViceHook: hook=0x304 game=0x1 layer=test anchors=25/25 LeonidaSub={VERSION}\n"
START = "[   0.720s] [M3_START] W=0 via=Phrase wave=A978FF02 clock=audio elapsed_ms=882 wait_s=0.00\n"
HIT = f"[   0.721s] {smoke.PHASE.hit(0)} sound_ms=2940\n"
DRAW = "[   0.722s] [M3_DRAW] card=false banner=false caption=true preview=false\n"
LIVE = START + HIT + DRAW


class ProbeLogTests(unittest.TestCase):
    def invoke(self, *args, fails=False):
        output = io.StringIO()
        with (
            patch.object(sys, "argv", ["smoke_asi.py", *args]),
            redirect_stdout(output),
            redirect_stderr(output),
        ):
            if fails:
                with self.assertRaises(SystemExit) as error:
                    smoke.main()
                self.assertNotEqual(error.exception.code, 0)
            else:
                smoke.main()
        return output.getvalue()

    def test_quiet_interval_only_applies_to_a_running_fixture(self):
        for args in [
            ("--quiet-seconds", "-1"),
            ("--quiet-seconds", "65", "--verify-log", "probe.log"),
        ]:
            with self.subTest(args=args):
                self.assertIn(
                    "--quiet-seconds requires", self.invoke(*args, fails=True)
                )

    def test_latest_startup_and_optional_dispatch(self):
        with tempfile.TemporaryDirectory() as tmp:
            log = Path(tmp) / "private.log"
            args = ["--verify-log", str(log)]
            log.write_text(BOOT + LIVE + BOOT, encoding="utf-8")
            self.assertIn("anchors=25/25", self.invoke(*args))
            self.assertIn(
                "No audio-clock dispatch",
                self.invoke(*args, "--require-dispatch", fails=True),
            )
            log.write_text(BOOT + LIVE, encoding="utf-8")
            self.assertIn("live dispatch", self.invoke(*args, "--require-dispatch"))
            log.write_text(
                BOOT
                + LIVE
                + BOOT.replace("25/25", "24/25").replace("layer=test", "layer=PRIVATE"),
                encoding="utf-8",
            )
            self.assertNotIn("PRIVATE", self.invoke(*args, fails=True))
            for previous in ("19/19", "21/21", "23/23", "24/24"):
                log.write_text(BOOT.replace("25/25", previous), encoding="utf-8")
                self.assertIn("Expected anchors=25/25", self.invoke(*args, fails=True))

    def test_dispatch_needs_a_log(self):
        self.assertIn(
            "requires --verify-log", self.invoke("--require-dispatch", fails=True)
        )
        with tempfile.TemporaryDirectory() as tmp:
            missing = Path(tmp) / "PRIVATE.log"
            output = self.invoke("--verify-log", str(missing), fails=True)
            self.assertNotIn("PRIVATE", output)

    def test_audio_clock_must_have_started(self):
        for value in (
            "0",
            "-1",
            "1.2",
            "1ms",
            "",
            "2940",
            "2941",
            "4294967295",
            "4294967296",
        ):
            with self.subTest(value=value):
                self.assertFalse(smoke.has_dispatch(LIVE.replace("882", value)))
        self.assertFalse(smoke.has_dispatch(LIVE.replace("clock=audio", "clock=local")))
        self.assertTrue(smoke.has_dispatch(LIVE.replace("sound_ms=2940", "sound_ms=0")))
        self.assertFalse(
            smoke.has_dispatch(
                LIVE.replace("882", "4294967295").replace("sound_ms=2940", "sound_ms=0")
            )
        )

    def test_draw_must_follow_a_matching_caption_outside_preview(self):
        for events in (
            START + DRAW,
            HIT + DRAW,
            START + HIT,
            DRAW + START + HIT,
            START + HIT.replace("A978FF02", "9CE70DA3") + DRAW,
            START + HIT.replace("caption=true", "caption=false") + DRAW,
            START + HIT + DRAW.replace("preview=false", "preview=true"),
            START + HIT + DRAW.replace("caption=true", "caption=false"),
            START + HIT + START.replace("clock=audio", "clock=local") + DRAW,
            START + HIT + DRAW.replace("preview=false", "preview=true") + DRAW,
        ):
            self.assertFalse(smoke.has_dispatch(events))


if __name__ == "__main__":
    unittest.main()
