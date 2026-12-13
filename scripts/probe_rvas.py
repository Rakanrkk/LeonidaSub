#!/usr/bin/env python3
"""
LeonidaSub M0 静态逆向与内存锚点探针 (probe_rvas.py)

用法:
  python scripts/probe_rvas.py sections
  python scripts/probe_rvas.py list-natives
  python scripts/probe_rvas.py disasm <NATIVE_NAME_OR_RVA> [--depth 2] [--max-insns 120]
  python scripts/probe_rvas.py scan-aob "<PATTERN>"
  python scripts/probe_rvas.py search-strings <SUBSTR> [--limit 50]
  python scripts/probe_rvas.py gen-aob <RVA> [--len 24]
  python scripts/probe_rvas.py verify-all

默认路径:
  --exe  %GTA6_EXE_PATH% 或当前目录下 game_scarlett_master.exe
  --db   %TEMP%\natives-1794606036.json
"""

from __future__ import annotations

import argparse
import json
import os
import re
import struct
import sys
from dataclasses import dataclass
from typing import Dict, List, Optional, Tuple

from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from capstone.x86 import X86_OP_IMM, X86_OP_MEM, X86_REG_RIP

DEFAULT_EXE = os.environ.get("GTA6_EXE_PATH", "game_scarlett_master.exe")
DEFAULT_DB = os.path.join(os.environ.get("TEMP", "."), "natives-1794606036.json")


@dataclass
class Section:
    name: str
    virtual_size: int
    virtual_address: int
    raw_size: int
    raw_offset: int
    characteristics: int

    @property
    def va_end(self) -> int:
        return self.virtual_address + max(self.virtual_size, self.raw_size)

    def contains_rva(self, rva: int) -> bool:
        return self.virtual_address <= rva < self.va_end

    def rva_to_file_offset(self, rva: int) -> Optional[int]:
        if not self.contains_rva(rva):
            return None
        delta = rva - self.virtual_address
        if delta >= self.raw_size:
            return None
        return self.raw_offset + delta

    def file_offset_to_rva(self, off: int) -> Optional[int]:
        if self.raw_offset <= off < self.raw_offset + self.raw_size:
            return self.virtual_address + (off - self.raw_offset)
        return None


class PEBinary:
    def __init__(self, path: str):
        self.path = path
        self.file_size = os.path.getsize(path)
        self._fp = open(path, "rb")
        self.image_base = 0x140000000
        self.sections: List[Section] = []
        self._parse_pe()
        self._md = Cs(CS_ARCH_X86, CS_MODE_64)
        self._md.detail = True

    def close(self) -> None:
        self._fp.close()

    def _parse_pe(self) -> None:
        self._fp.seek(0)
        dos = self._fp.read(0x40)
        if dos[:2] != b"MZ":
            raise ValueError("Not a PE file (missing MZ)")
        e_lfanew = struct.unpack_from("<I", dos, 0x3C)[0]
        self._fp.seek(e_lfanew)
        sig = self._fp.read(4)
        if sig != b"PE\x00\x00":
            raise ValueError("Not a PE file (missing PE signature)")
        coff = self._fp.read(20)
        machine, num_sections, _, _, _, opt_size, _ = struct.unpack("<HHIIIHH", coff)
        opt = self._fp.read(opt_size)
        magic = struct.unpack_from("<H", opt, 0)[0]
        if magic != 0x20B:
            raise ValueError(f"Expected PE32+ (0x20B), got 0x{magic:X}")
        self.image_base = struct.unpack_from("<Q", opt, 24)[0]
        self.size_of_image = struct.unpack_from("<I", opt, 56)[0]

        for _ in range(num_sections):
            hdr = self._fp.read(40)
            name = hdr[:8].split(b"\x00", 1)[0].decode("ascii", errors="replace")
            vsize, vaddr, rsize, roff, _, _, _, _, chars = struct.unpack_from("<IIIIIIHHI", hdr, 8)
            self.sections.append(Section(name, vsize, vaddr, rsize, roff, chars))

    def section_for_rva(self, rva: int) -> Optional[Section]:
        for s in self.sections:
            if s.contains_rva(rva):
                return s
        return None

    def rva_to_offset(self, rva: int) -> Optional[int]:
        s = self.section_for_rva(rva)
        return s.rva_to_file_offset(rva) if s else None

    def offset_to_rva(self, off: int) -> Optional[int]:
        for s in self.sections:
            rva = s.file_offset_to_rva(off)
            if rva is not None:
                return rva
        return None

    def read_rva(self, rva: int, size: int) -> bytes:
        off = self.rva_to_offset(rva)
        if off is None:
            return b""
        self._fp.seek(off)
        return self._fp.read(size)

    def try_read_cstring(self, rva: int, max_len: int = 96) -> Optional[str]:
        s = self.section_for_rva(rva)
        if s is None or (s.characteristics & 0x20000000):  # skip executable sections
            return None
        data = self.read_rva(rva, max_len)
        if not data:
            return None
        nul = data.find(b"\x00")
        if nul <= 1:
            return None
        raw = data[:nul]
        if all(32 <= b < 127 for b in raw):
            return raw.decode("ascii")
        return None

    def disasm_func(self, rva: int, max_insns: int = 120, max_bytes: int = 1024):
        code = self.read_rva(rva, max_bytes)
        if not code:
            return []
        insns = []
        for ins in self._md.disasm(code, rva):
            insns.append(ins)
            if len(insns) >= max_insns:
                break
            if ins.mnemonic in ("ret", "int3", "ud2"):
                # Stop at ret if we've passed a few instructions, or if next byte is cc/90
                break
        return insns

    def format_insn(self, ins) -> Tuple[str, Optional[int], Optional[int]]:
        """Returns (formatted_line, call_or_jmp_target_rva, rip_target_rva)"""
        call_target = None
        rip_target = None
        extra = []

        if ins.mnemonic in ("call", "jmp") and len(ins.operands) == 1:
            op = ins.operands[0]
            if op.type == X86_OP_IMM:
                call_target = op.imm
                extra.append(f"target=0x{call_target:X}")

        for op in ins.operands:
            if op.type == X86_OP_MEM and op.mem.base == X86_REG_RIP:
                rip_target = ins.address + ins.size + op.mem.disp
                sec = self.section_for_rva(rip_target)
                sec_name = sec.name if sec else "?"
                s = self.try_read_cstring(rip_target)
                if s:
                    extra.append(f"rip=0x{rip_target:X} ({sec_name}) \"{s}\"")
                else:
                    extra.append(f"rip=0x{rip_target:X} ({sec_name})")

        hex_bytes = ins.bytes.hex(" ")
        comment = f"  ; {', '.join(extra)}" if extra else ""
        line = f"  0x{ins.address:08X}  {hex_bytes:<26}  {ins.mnemonic:<8} {ins.op_str}{comment}"
        return line, call_target, rip_target

    def scan_aob(self, pattern: str) -> List[int]:
        """Scan all executable/readable sections for an IDA-style AOB pattern (e.g. '48 8B 05 ? ? ? ?'). Returns list of RVAs."""
        tokens = pattern.strip().split()
        regex_parts = []
        for tok in tokens:
            if tok in ("?", "??"):
                regex_parts.append(b".")
            else:
                bval = int(tok, 16)
                regex_parts.append(re.escape(bytes([bval])))
        rx = re.compile(b"".join(regex_parts), re.DOTALL)

        hits: List[int] = []
        chunk_size = 16 * 1024 * 1024
        overlap = len(tokens)
        self._fp.seek(0)
        offset = 0
        tail = b""
        while True:
            buf = self._fp.read(chunk_size)
            if not buf:
                break
            data = tail + buf
            base_off = offset - len(tail)
            for m in rx.finditer(data):
                file_off = base_off + m.start()
                rva = self.offset_to_rva(file_off)
                if rva is not None and (not hits or hits[-1] != rva):
                    hits.append(rva)
            offset += len(buf)
            tail = data[-(overlap - 1):] if overlap > 1 else b""
        return hits

    def gen_aob(self, rva: int, length: int = 24) -> str:
        """Generate a wildcarded AOB pattern starting at RVA by masking RIP-relative displacements and call/jmp rel32 immediates."""
        code = self.read_rva(rva, max(length + 16, 48))
        tokens: List[str] = []
        covered = 0
        for ins in self._md.disasm(code, rva):
            b = list(ins.bytes)
            mask = [False] * len(b)
            # Mask disp32 for RIP-relative or disp32 memory operands, and rel32 for call/jmp
            if ins.disp_offset > 0 and ins.disp_size == 4:
                for i in range(ins.disp_offset, ins.disp_offset + 4):
                    if i < len(mask):
                        mask[i] = True
            if ins.imm_offset > 0 and ins.imm_size == 4 and ins.mnemonic in ("call", "jmp", "je", "jne", "jz", "jnz", "ja", "jb", "jg", "jl", "jge", "jle", "jae", "jbe"):
                for i in range(ins.imm_offset, ins.imm_offset + 4):
                    if i < len(mask):
                        mask[i] = True
            for byte, is_wild in zip(b, mask):
                tokens.append("?" if is_wild else f"{byte:02X}")
            covered += len(b)
            if covered >= length:
                break
        return " ".join(tokens)


def load_natives(db_path: str) -> Dict[str, dict]:
    with open(db_path, "r", encoding="utf-8") as f:
        data = json.load(f)
    return data["natives"]


def filter_categories(natives: Dict[str, dict]) -> Dict[str, List[Tuple[str, dict]]]:
    cats: Dict[str, List[Tuple[str, dict]]] = {
        "1_radio_music": [],
        "2_ped_speech": [],
        "3_police_scanner": [],
        "4_subtitle_hud_setting": [],
    }
    radio_kw = ("RADIO", "MUSIC", "TRACK", "STATION", "SONG", "STREAM", "WAVE", "BANK")
    speech_kw = ("SPEECH", "VOICE", "DIALOGUE", "CONVERSATION", "AMBIENT_SPEECH")
    police_kw = ("POLICE", "SCANNER", "REPORT", "DISPATCH", "WANTED")
    sub_kw = ("SUBTITLE", "PROFILE_SETTING", "GET_PROFILE", "FONT", "TEXT_SCALE", "CAPTION")

    for name, info in sorted(natives.items()):
        ns = info.get("namespace", "")
        if ns == "AUDIO" and any(k in name for k in radio_kw):
            cats["1_radio_music"].append((name, info))
        if any(k in name for k in speech_kw):
            cats["2_ped_speech"].append((name, info))
        if any(k in name for k in police_kw):
            cats["3_police_scanner"].append((name, info))
        if any(k in name for k in sub_kw):
            cats["4_subtitle_hud_setting"].append((name, info))
    return cats


def cmd_sections(pe: PEBinary) -> None:
    print(f"ImageBase: 0x{pe.image_base:X}  SizeOfImage: 0x{pe.size_of_image:X}  FileSize: {pe.file_size}")
    print(f"{'Name':<10} {'VirtAddr':>10} {'VirtSize':>10} {'RawOff':>10} {'RawSize':>10} {'Chars':>10}")
    for s in pe.sections:
        print(f"{s.name:<10} 0x{s.virtual_address:08X} 0x{s.virtual_size:08X} 0x{s.raw_offset:08X} 0x{s.raw_size:08X} 0x{s.characteristics:08X}")


def cmd_list_natives(natives: Dict[str, dict]) -> None:
    cats = filter_categories(natives)
    for cat, items in cats.items():
        print(f"\n=== {cat} ({len(items)}) ===")
        for name, info in items:
            params = ", ".join(info.get("params") or [])
            ret = info.get("ret") or "void"
            print(f"  {info['rva']:>10}  {info['id']}  [{info['namespace']}] {name}({params}) -> {ret}  ({info.get('confidence')})")


def disasm_recursive(pe: PEBinary, rva: int, label: str, depth: int, max_insns: int, visited: set) -> None:
    if rva in visited:
        return
    visited.add(rva)
    print(f"\n--- {label} @ RVA 0x{rva:X} (FileOff 0x{pe.rva_to_offset(rva) or 0:X}) ---")
    insns = pe.disasm_func(rva, max_insns=max_insns)
    calls: List[int] = []
    for ins in insns:
        line, call_t, _ = pe.format_insn(ins)
        print(line)
        if call_t is not None and call_t not in visited:
            sec = pe.section_for_rva(call_t)
            if sec and (sec.characteristics & 0x20000000):
                calls.append(call_t)
    if depth > 0:
        for t in calls:
            disasm_recursive(pe, t, f"sub_{t:X}", depth - 1, min(max_insns, 80), visited)


def cmd_disasm(pe: PEBinary, natives: Dict[str, dict], target: str, depth: int, max_insns: int) -> None:
    if target.startswith("0x") or target.startswith("0X"):
        rva = int(target, 16)
        label = f"RVA_{rva:X}"
    elif target in natives:
        info = natives[target]
        rva = int(info["rva"], 16)
        label = f"{target} (id={info['id']}, conf={info.get('confidence')})"
    else:
        print(f"Unknown native or RVA: {target}", file=sys.stderr)
        sys.exit(1)
    disasm_recursive(pe, rva, label, depth, max_insns, set())


def cmd_search_strings(pe: PEBinary, substr: str, limit: int) -> None:
    needle = substr.encode("ascii")
    needle_lower = needle.lower()
    hits = 0
    for s in pe.sections:
        if s.characteristics & 0x20000000:
            continue
        if s.raw_size == 0:
            continue
        pe._fp.seek(s.raw_offset)
        data = pe._fp.read(s.raw_size)
        data_lower = data.lower()
        pos = 0
        while True:
            idx = data_lower.find(needle_lower, pos)
            if idx == -1:
                break
            # expand to printable string bounds
            start = idx
            while start > 0 and 32 <= data[start - 1] < 127:
                start -= 1
            end = idx + len(needle)
            while end < len(data) and 32 <= data[end] < 127:
                end += 1
            if end - start <= 200:
                rva = s.virtual_address + start
                text = data[start:end].decode("ascii", errors="replace")
                print(f"  0x{rva:08X} ({s.name}): {text}")
                hits += 1
                if hits >= limit:
                    return
            pos = end


CURATED_AOBS = [
    ("IS_RADIO_RETUNING_inner (g_RadioManager)", 0x4C064C0, "48 83 EC 28 48 8B 0D ? ? ? ? E8 ? ? ? ? 48 85 C0 74 0C 83 B8 ? ? ? ? 03"),
    ("GET_PLAYER_RADIO_STATION_INDEX_inner (g_RadioManager)", 0x4C07EA0, "48 83 EC 28 48 8B 0D ? ? ? ? E8 ? ? ? ? 48 85 C0 74 13 48 8B 0D ? ? ? ?"),
    ("GET_RADIO_STATION_NAME_inner (g_RadioManager)", 0x4C07DD0, "56 48 83 EC 20 48 89 CE 48 8B 0D ? ? ? ? E8 ? ? ? ? 48 85 C0 74 11 48 8B 80 ? ? ? ?"),
    ("AUDIO_IS_MUSIC_PLAYING_hash (g_InteractiveMusicManager)", 0x4BF58BE, "48 B9 C5 03 A0 7B C1 05 11 B0 48 89 08 EB C2"),
    ("IsMusicPlaying", 0x5DBCF0, "56 57 53 48 83 EC 20 48 8D B1 ? ? ? ? 48 89 CB 48 89 F1 E8 ? ? ? ? 48 89 D9"),
    ("ResolvePedHandle (CPed*)", 0x526E340, "56 48 83 EC 20 E8 ? ? ? ? 48 85 C0 74 1E 48 89 C6 48 8B 00 BA 59 16 82 94 48 89 F1"),
    ("GetLastPlayedSpeech_inner (GetSpeechAudioEntity)", 0x5E8FF40, "56 48 83 EC 20 31 F6 48 85 C9 74 27 8B 89 ? ? ? ? E8 ? ? ? ? 48 85 C0 74 17 8B 80 ? ? ? ?"),
    ("IsSpeechPlaying", 0x5009150, "B8 58 00 00 00 45 84 C0 74 12 48 01 C1 89 D0 C1 E8 05 8B 04 81 0F A3 D0"),
    ("CANCEL_ALL_POLICE_REPORTS_hash (g_PoliceScanner)", 0x4BF26EF, "48 B9 50 F0 06 4B 90 4E 8F 89 48 89 08 EB CD"),
    ("audPoliceScanner::CancelAllReports", 0x23FC580, "56 57 53 48 83 EC 20 48 8D B1 ? ? ? ? 48 89 CF 48 89 F1 E8 ? ? ? ? 0F B7 9F ? ? ? ?"),
    ("audPoliceScanner::CancelReportAt", 0x3658C0, "56 57 53 48 83 EC 20 48 8D B1 ? ? ? ? 48 89 CF 89 D3 48 89 F1 E8 ? ? ? ? 0F B7 87 ? ? ? ?"),
    ("GET_CLOSEST_PED_inner (g_PedSpatialGrid)", 0x4BEB93B, "C5 F8 28 01 48 8B 05 ? ? ? ? 48 8B B4 24 ? ? ? ? 44 89 CB 48 8D 54 24 50 4C 8D 4C 24 60"),
    ("audScannerSentence (g_WaveSlotTable)", 0x36497E, "48 8B 05 ? ? ? ? 48 8D 0D ? ? ? ? 8B 80 ? ? ? ? C4 E1 FA 2A C0 C5 FA 59 05 ? ? ? ?"),
    ("audSpeechSub (g_SpeechEventQueue)", 0x17998DF, "8B 35 ? ? ? ? 44 8B 35 ? ? ? ? 44 39 F6 74 35 8D 4E 01 89 F0 F0 0F B1 0D ? ? ? ?"),
    ("GET_WORLD_POSITION_OF_ENTITY_BONE_inner (GetBoneWorldPos)", 0x5DAADAE, "48 8B 03 48 89 D9 FF 90 ? ? ? ? 39 B0 ? ? ? ? 76 21 48 8B 03 48 89 D9 FF 90 ? ? ? ? 48 89 C1 48 89 FA"),
    ("GetPedWantedLevel (lock-free wanted)", 0x53C100, "56 57 48 83 EC 28 E8 ? ? ? ? 31 F6 48 85 C0 74 1B 8B 88 ? ? ? ?"),
    ("GetRadioClockMgr (g_RadioClockMgr_slot)", 0x4DA4590, "B8 60 16 00 00 48 03 05 ? ? ? ? C3"),
]


def cmd_verify_all(pe: PEBinary) -> None:
    ok = 0
    for name, expected_rva, pat in CURATED_AOBS:
        hits = pe.scan_aob(pat)
        status = "OK" if hits == [expected_rva] else f"FAIL (hits={[hex(h) for h in hits[:5]]})"
        if status == "OK":
            ok += 1
        print(f"[{status}] {name:<54} expected=0x{expected_rva:08X}")
    print(f"\nVerified {ok}/{len(CURATED_AOBS)} unique AOB signatures.")
    if ok != len(CURATED_AOBS):
        sys.exit(1)


def main() -> None:
    ap = argparse.ArgumentParser(description="LeonidaSub M0 static RVA/AOB probe")
    ap.add_argument("--exe", default=DEFAULT_EXE)
    ap.add_argument("--db", default=DEFAULT_DB)
    sub = ap.add_subparsers(dest="cmd", required=True)

    sub.add_parser("sections")
    sub.add_parser("list-natives")

    p_dis = sub.add_parser("disasm")
    p_dis.add_argument("target")
    p_dis.add_argument("--depth", type=int, default=1)
    p_dis.add_argument("--max-insns", type=int, default=100)

    p_aob = sub.add_parser("scan-aob")
    p_aob.add_argument("pattern")

    p_gen = sub.add_parser("gen-aob")
    p_gen.add_argument("rva")
    p_gen.add_argument("--len", type=int, default=24)

    p_str = sub.add_parser("search-strings")
    p_str.add_argument("substr")
    p_str.add_argument("--limit", type=int, default=50)

    sub.add_parser("verify-all")

    args = ap.parse_args()
    pe = PEBinary(args.exe)
    try:
        if args.cmd == "sections":
            cmd_sections(pe)
        elif args.cmd == "list-natives":
            cmd_list_natives(load_natives(args.db))
        elif args.cmd == "disasm":
            cmd_disasm(pe, load_natives(args.db), args.target, args.depth, args.max_insns)
        elif args.cmd == "scan-aob":
            hits = pe.scan_aob(args.pattern)
            print(f"Hits: {len(hits)}")
            for h in hits[:20]:
                print(f"  0x{h:08X}")
        elif args.cmd == "gen-aob":
            rva = int(args.rva, 16)
            pat = pe.gen_aob(rva, args.len)
            hits = pe.scan_aob(pat)
            print(f"RVA 0x{rva:X} -> {pat}")
            print(f"Hits ({len(hits)}): {[hex(h) for h in hits[:10]]}")
        elif args.cmd == "search-strings":
            cmd_search_strings(pe, args.substr, args.limit)
        elif args.cmd == "verify-all":
            cmd_verify_all(pe)
    finally:
        pe.close()


if __name__ == "__main__":
    main()
