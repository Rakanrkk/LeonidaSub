"""Usage: python -m unittest discover -s scripts -p test_package_setup.py"""

import io
import lzma
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path

import installer_library
import package_setup as setup


class SetupPackageTests(unittest.TestCase):
    def test_program_and_private_data_are_separate(self):
        program = setup.members("program")
        self.assertEqual(len(program), len(set(program)))
        self.assertEqual(
            set(program),
            {
                "LeonidaSub.asi",
                "LeonidaSub.example.toml",
                "install-subtitles.bat",
                "update-leonidasub.bat",
                "leonidasub-pack.exe",
                "LeonidaSub/LICENSE",
                "LeonidaSub/NOTICE.md",
                "LeonidaSub/THIRD-PARTY-LICENSES.txt",
            },
        )
        self.assertEqual(setup.members("library"), list(installer_library.entries()))

    def test_solid_stream_contains_only_fixed_members_and_recovers_bad_cache(self):
        with tempfile.TemporaryDirectory() as tmp, redirect_stdout(io.StringIO()):
            root = Path(tmp)
            paths = [root / Path(name).name for name in setup.members("program")]
            for path in paths:
                path.write_bytes(path.name.encode())
            payload = setup.compress(root, "program", paths)
            expected = payload.read_bytes()
            payload.write_bytes(b"broken cache")
            self.assertEqual(
                setup.compress(root, "program", paths).read_bytes(), expected
            )
            paths[0].write_bytes(b"new binary")
            with lzma.open(setup.compress(root, "program", paths)) as stream:
                for path in paths:
                    size = int.from_bytes(stream.read(8), "little")
                    self.assertEqual(stream.read(size), path.read_bytes())
                self.assertEqual(stream.read(), b"")

    def test_missing_file_stops_packaging(self):
        with self.assertRaisesRegex(ValueError, "Missing program"):
            setup.compress(Path(), "program", [])


if __name__ == "__main__":
    unittest.main()
