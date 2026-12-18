"""Usage: python scripts/installer_library.py PATH_TO_PREPARED_GAMESUB [--verify-only]

Build a local, private LeonidaSub library from LocalizationPlus 2026.12.7.
"""

import argparse
import json
import sqlite3
import tempfile
import time
from contextlib import closing
from pathlib import Path

OUTPUT = Path(__file__).resolve().parents[1] / "build/installer-library/db"
TRACKS = {"music": 798, "radio": 5109, "npc": 35485}
CUES = {"music": 32172, "radio": 33728, "npc": 82134, "police": 1112704}
POLICE_METADATA = "police/police-metadata.sqlite"
POLICE_CUES = "police/unified.subtitles.zh-Hans.sqlite"
CONVERSATIONS = "npc/conversations.json"
COLUMNS = "audio_id, a, b, src, zh, speaker"
NPC_FIELDS = (
    "container_hash",
    "original_name",
    "stream_id",
    "bank",
    "take",
    "context_hash",
    "voice_hashes",
)


def encode(value):
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"))


def compact_metadata(raw):
    data = json.loads(raw)
    ui = data["ui_annotation"]
    for key in (
        "review_policy",
        "reviewers",
        "retained_facts",
        "speaker_role",
        "association_basis",
    ):
        ui.pop(key, None)
    result = {
        k: data[k] for k in ("category", "metadata_status", "event_system") if k in data
    }
    result["ui_annotation"] = ui
    confirmed = data.get("confirmed", {})
    if confirmed.get("events"):
        facts = {
            k: confirmed[k] for k in ("native_rule_hashes", "events") if k in confirmed
        }
        crimes = [
            p
            for p in confirmed.get("parameters", [])
            if p.get("slot_name") == "a crime"
        ]
        if crimes:
            facts["parameters"] = crimes
        result["confirmed"] = facts
    return result


def fragments(doc):
    ui = doc["ui_annotation"]
    field = "contextual_effects" if ui.get("contextual_effects") else "effects"
    actions = ui.pop(field)
    head, end = encode(doc).split(',"ui_annotation":', 1)
    start = head + ',"ui_annotation":{"' + field + '":['
    first = encode(actions[0]) if actions else ""
    rest = "".join("," + encode(action) for action in actions[1:])
    return start, first, rest, "]," + end[1:]


def metadata_rows(db):
    ids = {}

    def intern(value):
        if value not in ids:
            ids[value] = len(ids) + 1
            db.execute("INSERT INTO parts VALUES (?, ?)", (ids[value], value))
        return ids[value]

    rows = db.execute(
        "SELECT asset_id, metadata_json FROM upstream.audio_metadata ORDER BY rowid"
    )
    for asset, raw in rows:
        yield asset, *map(intern, fragments(compact_metadata(raw)))


def build_metadata(db):
    db.executescript("""
        CREATE TABLE parts(n INTEGER PRIMARY KEY, value TEXT NOT NULL);
        CREATE TABLE assets(asset_id TEXT PRIMARY KEY, head INTEGER, first INTEGER, rest INTEGER, tail INTEGER) WITHOUT ROWID;
        CREATE VIEW audio_metadata AS
            SELECT asset_id, h.value || f.value || r.value || t.value AS metadata_json
            FROM assets JOIN parts h ON h.n=head JOIN parts f ON f.n=first
                        JOIN parts r ON r.n=rest JOIN parts t ON t.n=tail;
    """)
    db.executemany("INSERT INTO assets VALUES (?, ?, ?, ?, ?)", metadata_rows(db))


def build_cues(db, channel):
    if channel == "police":
        db.executescript(f"""
            CREATE TABLE subtitle_cue(audio_id TEXT PRIMARY KEY, a REAL, b REAL, src TEXT,
                                      zh TEXT, speaker TEXT, canonical INTEGER) WITHOUT ROWID;
            INSERT INTO subtitle_cue
            SELECT {COLUMNS}, audio_id IN (SELECT canonical_source_id FROM upstream.subtitle_sources)
            FROM upstream.subtitle_cue ORDER BY audio_id;
            CREATE VIEW subtitle_sources AS
                SELECT audio_id AS canonical_source_id FROM subtitle_cue WHERE canonical;
        """)
    else:
        db.execute(
            f"CREATE TABLE subtitle_cue AS SELECT {COLUMNS} FROM upstream.subtitle_cue"
        )


def build_tracks(db, channel):
    info = "info"
    if channel == "npc":
        info = (
            "json_object("
            + ",".join(f"'{k}',json_extract(info,'$.{k}')" for k in NPC_FIELDS)
            + ")"
        )
    db.execute(
        f"CREATE TABLE tracks AS SELECT n,id,title,duration,{info} AS info FROM upstream.tracks ORDER BY n"
    )
    if channel == "radio":
        db.execute(
            "CREATE TABLE meta AS SELECT key,value FROM upstream.meta WHERE key='audio_revision'"
        )


def compare_rows(db, table, columns, order, expected, npc=False):
    def rows(schema):
        return db.execute(f"SELECT {columns} FROM {schema}.{table} ORDER BY {order}")

    count = 0
    for src, dst in zip(rows("upstream"), rows("main"), strict=True):
        if npc:
            original = json.loads(src[-1])
            src = (*src[:-1], {k: original.get(k) for k in NPC_FIELDS})
            dst = (*dst[:-1], json.loads(dst[-1]))
        if src != dst:
            raise ValueError(f"{table}: mismatch at {src[0]}")
        count += 1
    if count != expected:
        raise ValueError(f"{table}: expected {expected}, got {count}")


def verify(db, relative, channel):
    if db.execute("PRAGMA main.quick_check").fetchone() != ("ok",):
        raise ValueError(f"Invalid SQLite file: {relative}")
    if relative == POLICE_METADATA:
        count = 0
        for asset, src, dst in db.execute("""
            SELECT s.asset_id, s.metadata_json, d.metadata_json
            FROM upstream.audio_metadata s CROSS JOIN main.audio_metadata d USING(asset_id)
        """):
            if compact_metadata(src) != json.loads(dst):
                raise ValueError(f"Police metadata mismatch: {asset}")
            count += 1
        if (
            count != 1112209
            or db.execute("SELECT count(*) FROM main.assets").fetchone()[0] != count
        ):
            raise ValueError(f"Unexpected police metadata coverage: {count}")
    elif relative.endswith("tracks.sqlite"):
        compare_rows(
            db,
            "tracks",
            "n,id,title,duration,info",
            "n",
            TRACKS[channel],
            channel == "npc",
        )
        if channel == "radio":
            compare_rows(db, "meta WHERE key='audio_revision'", "value", "value", 1)
    else:
        compare_rows(db, "subtitle_cue", COLUMNS, "audio_id,a", CUES[channel])
        if relative == POLICE_CUES:
            compare_rows(
                db,
                "subtitle_sources",
                "canonical_source_id",
                "canonical_source_id",
                1112690,
            )


def entries():
    for channel in TRACKS:
        yield f"{channel}/tracks.sqlite"
        yield f"{channel}/subtitles.zh-Hans.sqlite"
        if channel != "npc":
            yield f"{channel}/subtitles.zh-Hant.sqlite"
    yield CONVERSATIONS
    yield POLICE_CUES
    yield POLICE_METADATA


def process(source, dest, relative, verify_only):
    channel = relative.split("/")[0]
    if relative == "npc/tracks.sqlite" and not source.is_file():
        source = source.with_name("fingerprints.sqlite")
    if not source.is_file():
        raise FileNotFoundError(source)
    if relative == CONVERSATIONS:
        data = source.read_bytes()
        if not json.loads(data) or (verify_only and dest.read_bytes() != data):
            raise ValueError(f"Invalid conversations: {source}")
        if not verify_only:
            dest.write_bytes(data)
        return
    uri = dest.as_uri() + ("?mode=ro" if verify_only else "")
    with closing(sqlite3.connect(uri, uri=True)) as db:
        db.execute("PRAGMA page_size=16384")
        db.execute("PRAGMA trusted_schema=OFF")
        db.execute("PRAGMA cache_size=-65536")
        db.execute(
            "ATTACH DATABASE ? AS upstream", (source.as_uri() + "?mode=ro&immutable=1",)
        )
        if not verify_only:
            if relative == POLICE_METADATA:
                build_metadata(db)
            elif relative.endswith("tracks.sqlite"):
                build_tracks(db, channel)
            else:
                build_cues(db, channel)
            db.commit()
        verify(db, relative, channel)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("--verify-only", action="store_true")
    args = parser.parse_args()
    root = args.source.resolve()
    if (root / "GameSub").is_dir():
        root /= "GameSub"
    if root == OUTPUT or root.is_relative_to(OUTPUT):
        parser.error("Source and output must be separate")
    started = time.monotonic()
    OUTPUT.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=OUTPUT.parent) as folder:
        stage = OUTPUT if args.verify_only else Path(folder)
        for relative in entries():
            dest = stage / relative
            if not args.verify_only:
                dest.parent.mkdir(exist_ok=True)
            process(root / relative, dest, relative, args.verify_only)
            print(
                f"{time.monotonic() - started:6.1f}s {dest.stat().st_size:12,d} {relative}",
                flush=True,
            )
        if not args.verify_only:
            for relative in entries():
                dest = OUTPUT / relative
                dest.parent.mkdir(parents=True, exist_ok=True)
                (stage / relative).replace(dest)


if __name__ == "__main__":
    main()
