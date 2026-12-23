"""Usage: python scripts/audit_officers.py ORIGINAL_GAMESUB_DB [WAVE_HEX ...]"""

import argparse
import json
import sqlite3
from collections import Counter, defaultdict
from contextlib import ExitStack, closing
from pathlib import Path


def stream(audio_id):
    return int(audio_id.split("_")[2], 16) & 0x1FFFFFFF


def audit(root, waves):
    with ExitStack() as stack:

        def read_db(name):
            uri = (root / name).resolve().as_uri() + "?mode=ro"
            return stack.enter_context(closing(sqlite3.connect(uri, uri=True)))

        npc = read_db("npc/fingerprints.sqlite")
        tracks = read_db("police/unified.tracks.sqlite")
        subs = read_db("police/unified.subtitles.zh-Hans.sqlite")
        meta = read_db("police/police-metadata.sqlite")
        npc_ids = {}
        banks = set()
        for audio, raw in npc.execute("SELECT id, info FROM tracks"):
            info = json.loads(raw)
            banks.add(info["bank"])
            npc_ids[audio] = info["samples"] / info["sample_rate"]
        npc_streams = Counter(map(stream, npc_ids))
        police_streams = Counter(
            stream(audio)
            for (audio,) in subs.execute(
                "SELECT canonical_source_id FROM subtitle_sources"
            )
        )
        variants = defaultdict(set)
        lengths = defaultdict(set)
        for family, audio, duration in tracks.execute(
            """SELECT variant, canonical_source_id, duration FROM reference_sources
               JOIN tracks USING(n) WHERE variant GLOB 'officers_*'"""
        ):
            variants[family].add(audio)
            lengths[audio].add(round(duration * 1000))

        rejected = set()
        details = Counter()
        mismatch = Counter()
        for audio in sorted(lengths):
            (raw,) = meta.execute(
                "SELECT metadata_json FROM audio_metadata WHERE asset_id=?", (audio,)
            ).fetchone()
            data = json.loads(raw)
            ui = data.get("ui_annotation", data)
            category = data.get("category")
            event = data.get("event_system")
            cues = subs.execute(
                "SELECT b, speaker FROM subtitle_cue WHERE audio_id=?", (audio,)
            ).fetchall()
            speakers = frozenset((speaker or "").strip() for _, speaker in cues)
            details[
                category, event, ui.get("speaker_role"), tuple(sorted(speakers))
            ] += 1
            if (
                not speakers.intersection(
                    {"Central/heli dispatch", "空中警用扩音", "机场塔台"}
                )
                and category != "dispatch_central"
                and event != "DispatchEvent"
                and not ui.get("effects")
            ):
                rejected.add(audio)
            end = max(b for b, _ in cues)
            if lengths[audio] != {round(end * 1000)}:
                mismatch["catalog"] += 1
            if audio in npc_ids and round((npc_ids[audio] - end) * 1000):
                mismatch["samples"] += 1

        variants["distinct"] = set(lengths)
        print(
            "variant  sources  rejected_by_is_dispatch  NPC_ids  NPC_banks  streams  singletons"
        )
        for family, ids in variants.items():
            streams = set(map(stream, ids))
            print(
                family,
                len(ids),
                len(ids & rejected),
                len(ids & npc_ids.keys()),
                len({audio.split("_")[1] for audio in ids} & banks),
                len(streams),
                sum(police_streams[s] == 1 for s in streams),
            )
        for key, count in details.most_common():
            print("category, event, role, speakers", key, count)
        print("Duration mismatches in ms", dict(mismatch))
        for wave in waves:
            key = wave & 0x1FFFFFFF
            print(
                f"{wave:08X} stream={key:08x} police={police_streams[key]} npc={npc_streams[key]}"
            )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("db", type=Path)
    parser.add_argument("waves", nargs="*", type=lambda value: int(value, 16))
    args = parser.parse_args()
    audit(args.db, args.waves)
