"""Refresh the NativeDB constants in crates/leonida-probe/src/natives.rs.

Usage:
    python scripts/gen_natives.py
    python scripts/gen_natives.py --input path/to/natives-1794606036.json
"""

import argparse
import json
import re
import subprocess
from pathlib import Path

BUILD = 1794606036
VICEHOOK_REF = "496b2150291f2bfaa74271e2d0c8d391a270cc79"
OUTPUT = Path(__file__).resolve().parents[1] / "crates/leonida-probe/src/natives.rs"
BEGIN = "// BEGIN GENERATED NATIVE IDS"
END = "// END GENERATED NATIVE IDS"

TARGET_NATIVES = [
    # 玩家 / 实体 / 路人
    "PLAYER_PED_ID",
    "GET_PED_NEARBY_PEDS",
    "GET_CLOSEST_PED",
    "DOES_ENTITY_EXIST",
    "IS_ENTITY_DEAD",
    "GET_ENTITY_COORDS",
    "GET_PED_BONE_COORDS",
    "GET_WORLD_POSITION_OF_ENTITY_BONE",
    "GET_ENTITY_BONE_INDEX_BY_NAME",
    "IS_GAMEPLAY_CAM_RENDERING",
    "IS_CINEMATIC_CAM_RENDERING",
    "IS_PED_IN_ANY_VEHICLE",
    # 相机 / 投影 / 遮挡
    "GET_FINAL_RENDERED_CAM_COORD",
    "GET_SCREEN_COORD_FROM_WORLD_COORD",
    "HAS_ENTITY_CLEAR_LOS_TO_ENTITY",
    # 音频 / 电台 / 音乐
    "GET_PLAYER_RADIO_STATION_INDEX",
    "GET_RADIO_STATION_NAME",
    "GET_PLAYER_RADIO_STATION_GENRE",
    "AUDIO_IS_MUSIC_PLAYING",
    "GET_MUSIC_PLAYTIME",
    "DOES_PLAYER_VEH_HAVE_RADIO",
    "IS_RADIO_RETUNING",
    # 语音
    "IS_ANY_SPEECH_PLAYING",
    "IS_AMBIENT_SPEECH_PLAYING",
    "IS_SCRIPTED_SPEECH_PLAYING",
    "_GET_LAST_PLAYED_SPEECH_FOR_PED",
    "GET_AMBIENT_VOICE_NAME_HASH",
    # 通缉 / 警频
    "GET_PLAYER_WANTED_LEVEL",
    "GET_WANTED_SCORE",
    "_GET_CRIME_DISPATCH_TYPE_FOR_PLAYER",
    "CANCEL_ALL_POLICE_REPORTS",
    # 游戏设置 / UI 状态
    "IS_SCREEN_FADED_OUT",
    "IS_SCREEN_FADING_OUT",
    "ENABLE_MOVIE_SUBTITLES",
    "GET_GAME_TIMER",
]


def load_natives_json(path: Path | None) -> dict:
    if path:
        return json.loads(path.read_bytes())
    return json.loads(
        subprocess.check_output(
            [
                "gh",
                "api",
                f"repos/0x000NULL/vicehook/contents/data/natives-{BUILD}.json?ref={VICEHOOK_REF}",
                "-H",
                "Accept: application/vnd.github.raw",
            ]
        )
    )


def update_source(source: str, data: dict) -> str:
    if (
        source.count(BEGIN) != 1
        or source.count(END) != 1
        or source.index(BEGIN) > source.index(END)
    ):
        raise ValueError("Expected a single marked native ID block in natives.rs")
    if data.get("build", {}).get("pe_timestamp") != BUILD:
        raise ValueError(f"Expected NativeDB for build {BUILD}")

    head, _, rest = source.partition(BEGIN)
    block, _, tail = rest.partition(END)
    for line in block.splitlines():
        if line.strip() and not line.startswith(("/// ", "pub const HASH_")):
            raise ValueError("Unexpected code inside the generated native ID block")
    newline = "\r\n" if block.startswith("\r\n") else "\n"
    natives = data.get("natives", {})
    lines = [BEGIN]
    for name in TARGET_NATIVES:
        row = natives.get(name, {})
        native_id = row.get("id")
        namespace = row.get("namespace")
        confidence = row.get("confidence")
        if not (
            all(isinstance(v, str) for v in (native_id, namespace, confidence))
            and re.fullmatch(r"0x[0-9a-fA-F]{16}", native_id)
            and re.fullmatch(r"[A-Z0-9_]+", namespace)
            and re.fullmatch(r"[a-z0-9-]+", confidence)
        ):
            raise ValueError(f"Missing or invalid NativeDB record for {name}")
        lines.append(f"/// `{namespace}::{name}` (confidence `{confidence}`)")
        lines.append(f"pub const HASH_{name}: u64 = 0x{int(native_id, 16):016X};")
    lines.append(END)
    return head + newline.join(lines) + tail


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", type=Path, help="Use a local NativeDB JSON file")
    args = parser.parse_args()
    source = OUTPUT.read_bytes().decode("utf-8")
    try:
        updated = update_source(source, load_natives_json(args.input))
    except ValueError as error:
        parser.error(str(error))
    if updated != source:
        OUTPUT.write_bytes(updated.encode("utf-8"))
    print(f"{len(TARGET_NATIVES)} native IDs from build {BUILD}")


if __name__ == "__main__":
    main()
