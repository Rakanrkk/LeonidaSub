"""Usage: python -m unittest discover -s scripts -p test_gen_natives.py"""

import re
import unittest

import gen_natives as gen


class NativeGenerationTests(unittest.TestCase):
    def setUp(self):
        self.data = {
            "build": {"pe_timestamp": 1794606036},
            "natives": {
                name: {
                    "namespace": "TEST",
                    "id": f"0x{i:016x}",
                    "confidence": "guide-order-conflict" if i == 1 else "corroborated",
                }
                for i, name in enumerate(gen.TARGET_NATIVES, 1)
            },
        }
        self.source = gen.OUTPUT.read_bytes().decode("utf-8")

    def test_checked_in_declarations_have_their_own_confidence(self):
        header = self.source.partition(gen.BEGIN)[0]
        for credit in ("ScriptHook VI", "ViceHook", "CC BY 4.0", "NOTICE.md"):
            self.assertIn(credit, header)
        annotated = re.findall(
            r"^/// `\w+::(\w+)` \(confidence `[a-z0-9-]+`\)\r?\npub const HASH_\1:",
            self.source,
            re.MULTILINE,
        )
        self.assertEqual(annotated, gen.TARGET_NATIVES)

    def test_refreshes_only_constants_and_preserves_line_endings(self):
        self.assertIn("GET_ENTITY_BONE_INDEX_BY_NAME", gen.TARGET_NATIVES)
        self.assertIn("IS_GAMEPLAY_CAM_RENDERING", gen.TARGET_NATIVES)
        self.assertIn("IS_CINEMATIC_CAM_RENDERING", gen.TARGET_NATIVES)
        names = re.findall(r"^pub const HASH_(\w+):", self.source, re.MULTILINE)
        self.assertEqual(names, gen.TARGET_NATIVES)
        source = self.source.replace("\r\n", "\n").replace("\n", "\r\n")
        updated = gen.update_source(source, self.data)
        self.assertEqual(gen.update_source(updated, self.data), updated)
        self.assertEqual(updated.split(gen.BEGIN)[0], source.split(gen.BEGIN)[0])
        self.assertEqual(updated.split(gen.END)[1], source.split(gen.END)[1])
        self.assertNotIn("\n", updated.replace("\r\n", ""))
        for name, row in self.data["natives"].items():
            self.assertIn(
                f"/// `TEST::{name}` (confidence `{row['confidence']}`)\r\n"
                f"pub const HASH_{name}: u64 = 0x{int(row['id'], 16):016X};",
                updated,
            )

    def test_invalid_data_does_not_generate_partial_bindings(self):
        for key in ("confidence", "id", "namespace"):
            row = self.data["natives"]["GET_PLAYER_WANTED_LEVEL"].copy()
            row.pop(key)
            data = dict(self.data)
            data["natives"] = dict(data["natives"], GET_PLAYER_WANTED_LEVEL=row)
            with (
                self.subTest(key=key),
                self.assertRaisesRegex(ValueError, "GET_PLAYER_WANTED_LEVEL"),
            ):
                gen.update_source(self.source, data)
        self.data["build"]["pe_timestamp"] = 0
        with self.assertRaises(ValueError):
            gen.update_source(self.source, self.data)

    def test_rejects_missing_duplicate_and_reversed_markers(self):
        for text in (gen.BEGIN, gen.END, gen.BEGIN + self.source, gen.END + gen.BEGIN):
            with self.assertRaises(ValueError):
                gen.update_source(text, self.data)

    def test_rejects_a_marker_that_includes_a_handwritten_function(self):
        source = self.source.replace(gen.END, "pub fn keep_me() {}\n" + gen.END)
        with self.assertRaises(ValueError):
            gen.update_source(source, self.data)
