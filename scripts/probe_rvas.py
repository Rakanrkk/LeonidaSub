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
from pathlib import Path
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


RUNTIME_AOBS = {
    "PAT_IS_RADIO_RETUNING_INNER": 0x4C064C0,
    "PAT_GET_PLAYER_RADIO_IDX_INNER": 0x4C07EA0,
    "PAT_AUDIO_IS_MUSIC_PLAYING_HASH": 0x4BF58BE,
    "PAT_RESOLVE_PED_HANDLE": 0x526E340,
    "PAT_GET_LAST_PLAYED_SPEECH_INNER": 0x5E8FF40,
    "PAT_CANCEL_ALL_POLICE_REPORTS_HASH": 0x4BF26EF,
    "PAT_PED_SPATIAL_GRID": 0x4BEB93B,
    "PAT_WAVE_SLOT_TABLE": 0x36497E,
    "PAT_SPEECH_EVENT_QUEUE": 0x17998DF,
    "PAT_GET_BONE_WORLD_POS": 0x5DAADAE,
    "PAT_GET_PED_WANTED_LEVEL": 0x53C100,
    "PAT_RADIO_CLOCK_MGR": 0x4DA4590,
    "PAT_SOUND_POOL_BUCKETS": 0x4DA31E2,
    "PAT_SCANNER_SPEECH_PHRASE": 0x172C20D,
    "PAT_SPEECH_SOUND": 0x20D7D0D,
    "PAT_ACTIVE_SPEECH_POOL": 0x5213461,
    "PAT_SCANNER_SUBMIXES": 0x5CB29B8,
    "PAT_SUBMIX_REFCOUNT": 0x13D554,
    "PAT_SCANNER_PED_POOL": 0x5B9BE24,
    "PAT_SCANNER_VEHICLE_POOL": 0x5BA1AF4,
    "PAT_PED_VEHICLE": 0x587BFF3,
    "PAT_SCANNER_LISTENERS": 0x4EA6020,
}

DIAGNOSTIC_AOBS = [
    ("GET_RADIO_STATION_NAME_inner (g_RadioManager)", 0x4C07DD0, "56 48 83 EC 20 48 89 CE 48 8B 0D ? ? ? ? E8 ? ? ? ? 48 85 C0 74 11 48 8B 80 ? ? ? ?"),
    ("IsMusicPlaying", 0x5DBCF0, "56 57 53 48 83 EC 20 48 8D B1 ? ? ? ? 48 89 CB 48 89 F1 E8 ? ? ? ? 48 89 D9"),
    ("IsSpeechPlaying", 0x5009150, "B8 58 00 00 00 45 84 C0 74 12 48 01 C1 89 D0 C1 E8 05 8B 04 81 0F A3 D0"),
    ("audPoliceScanner::CancelAllReports", 0x23FC580, "56 57 53 48 83 EC 20 48 8D B1 ? ? ? ? 48 89 CF 48 89 F1 E8 ? ? ? ? 0F B7 9F ? ? ? ?"),
    ("audPoliceScanner::CancelReportAt", 0x3658C0, "56 57 53 48 83 EC 20 48 8D B1 ? ? ? ? 48 89 CF 89 D3 48 89 F1 E8 ? ? ? ? 0F B7 87 ? ? ? ?"),
]


def scanner_submix_references(pe: PEBinary) -> dict[int, int]:
    """Return RIP-relative disp32 sites and the scanner indices they address."""
    text = next(section for section in pe.sections if section.name == ".text")
    base = text.virtual_address
    data = pe.read_rva(base, text.virtual_size)
    fe, pos = 0xAA3692E, 0xAA36930
    hits = {}
    # A disp32 can be followed by an immediate. Filter by its high byte before decoding.
    for start in range(3, len(data), 1 << 20):
        end = min(start + (1 << 20), len(data))
        for high in range((fe - base - end - 9) >> 24, ((pos - base - start) >> 24) + 1):
            byte = bytes([high])
            offset = data.find(byte, start, end)
            while offset >= 0:
                disp = offset - 3
                target = base + offset + 1 + struct.unpack_from("<i", data, disp)[0]
                if fe - 8 <= target <= pos:
                    for address in range(max(0, offset - 14), disp):
                        ins = next(pe._md.disasm(data[address:address + 15], base + address, 1), None)
                        if not ins or address + ins.disp_offset != disp or ins.disp_size != 4:
                            continue
                        _, _, rip = pe.format_insn(ins)
                        if rip in (fe, pos):
                            hits[base + disp] = rip
                            break
                offset = data.find(byte, offset + 1, end)
    return hits


def verify_scanner_layout(pe: PEBinary, scanner: int) -> int:
    """Check the 1.0.2.1 scanner layout against its constructors, writers and readers."""
    callers = (0x35E635, 0x2D5C7FC, 0x2F54C44, 0x2F55001, 0x4C0D844, 0x4C0DF33, 0x59196E6, 0x5919C5C)
    checks = {
        "Scanner submix creation and routes": [
            (0x5CB2CF0, "lea rdi, [0x67850e4]"),
            (0x5CB2D6A, "mov word ptr [r12 + rsi*2 + 0xc3b6], ax"),
            (0x5CB2E9C, "cmp rsi, 8"),
            (0x5CB2848, "lea rdx, [0x677b993]"),
            (0x5CB288F, "mov word ptr [0xaa36930], ax"),
            (0x5CB2994, "lea rdx, [0x6787dfd]"),
            (0x5CB29CB, "mov word ptr [0xaa3692e], ax"),
            (0x5CB29E7, "movsx edx, word ptr [0xaa36930]"),
            (0x5CB29EE, "call 0x180e2b0"),
            (0x5CB2D86, "movsx edx, word ptr [0xaa3692e]"),
            (0x5CB2D8D, "call 0x180e2b0"),
        ],
        "Scanner receiver pools": [
            (0x5B9BE41, "mov r8d, 0xa8"),
            (0x5BA1B11, "mov r8d, 0xa8"),
            *((base + offset, instruction)
              for base, slot in [(0x5486F90, 0x99FB0A0), (0xC03390, 0x9E2F3F0)]
              for offset, instruction in [
                  (0x13, f"mov rdi, qword ptr [{slot:#x}]"),
                  (0x23, "cmp dword ptr [rdi + 0x10], 0"),
                  (0x6D, "mov rcx, qword ptr [rdi + 0x28]"),
                  (0x73, "mov rsi, qword ptr [rdi]"),
                  (0x7B, "mov ecx, dword ptr [rcx + rax*4]"),
                  (0x7E, "andn ecx, ecx, dword ptr [rdi + 0x30]"),
                  (0x93, "cmp ebx, dword ptr [rdi + 0xc]"),
                  (0x9D, "imul eax, dword ptr [rdi + 8]"),
                  (0xD6, "call qword ptr [rax + 0x10]"),
              ]),
        ],
        "Player vehicle component and scanner position": [
            (0x587BFF3, "mov ecx, dword ptr [rdi + 0x9c]"),
            (0x587BFF9, "call 0x4dd7540"),
            (0x4DD7542, "and eax, 0x3e0000"),
            (0x4DD7547, "cmp eax, 0x60000"),
            (0x4DD754E, "and ecx, 0x1ffff"),
            (0x4DD7562, "add ecx, 0x47"),
            (0x4DD7565, "movzx eax, word ptr [rax + rcx*2]"),
            (0x4DD7569, "cmp rax, 0xffff"),
            (0x4DD7578, "imul rax, qword ptr [rcx + 0x478]"),
            (0x4DD7580, "add rax, qword ptr [rcx + 0x470]"),
            (0x587C003, "mov rcx, qword ptr [rax + 0x898]"),
            (0x587C00F, "test byte ptr [rax + 0x10], 0x20"),
            (0x587C015, "mov ecx, dword ptr [rcx + 0x9c]"),
            (0xB99FB7, "vmovaps xmm0, xmmword ptr [rax + 0x70]"),
            (0xB99FCD, "call 0x4dc3790"),
            (0x4DC3794, "vpunpckhwd xmm1, xmm0, xmm0"),
            (0x4DC3798, "vpsrad xmm1, xmm1, 0x10"),
            (0x4DC379D, "vcvtdq2ps xmm1, xmm1"),
            (0x4DC37A1, "vshufpd xmm1, xmm1, xmm1, 3"),
            (0x4DC37A6, "vfmadd132ps xmm1, xmm0, xmmword ptr [0x6159c90]"),
        ],
        "Scanner listener positions and minimum squared distance": [
            (0xB99FD5, "call 0x4ea5f40"),
            (0x4EA6020, "cmp cl, 2"),
            (0x4EA602F, "imul rax, rax, 0x10b0"),
            (0x4EA6036, "lea rax, [rax + rcx + 0x30]"),
            (0x4EA5F5A, "xor ecx, ecx"),
            (0x4EA5F5C, "call 0x4ea6020"),
            (0x4EA5F6E, "vmovss xmm0, dword ptr [rax + 0x1080]"),
            (0x4EA5F76, "vucomiss xmm0, dword ptr [0x5fc6f14]"),
            (0x4EA5F7E, "jbe 0x4ea5fac"),
            (0x4EA5F95, "call 0x4daf1a0"),
            (0x4EA5FAC, "mov cl, 1"),
            (0x4EA5FAE, "call 0x4ea6020"),
            (0x4EA5FB8, "vmovss xmm0, dword ptr [rax + 0x1080]"),
            (0x4EA5FC0, "vucomiss xmm0, dword ptr [0x5fc6f14]"),
            (0x4EA5FC8, "jbe 0x4ea5fee"),
            (0x4EA5FDF, "call 0x4daf1a0"),
            (0x4DAF1B4, "mov ebp, dword ptr [rcx + 0x280]"),
            (0x4DAF1E1, "add rdi, 0x160"),
            (0x4DAF1FB, "lea rax, [rax + rax*8]"),
            (0x4DAF1FF, "shl rax, 4"),
            (0x4DAF203, "vmovaps xmm1, xmmword ptr [rdi + rax + 0x40]"),
            (0x4DAF215, "call 0x4daf250"),
            (0x4DAF21A, "vminss xmm6, xmm6, xmm0"),
            (0x4DAF25C, "vmulps xmm0, xmm0, xmm0"),
            (0x4DAF260, "vblendps xmm0, xmm0, xmm1, 8"),
        ],
        "Scanner receiver selection and release": [
            (0xB99F49, "lea rdi, [rcx + 0x68]"),
            (0xB99F5C, "call 0x4da28f0"),
            (0xB99F74, "jmp 0xb99f80"),
            (0xC03505, "call 0x506c6b0"),
            (0x506C6D3, "jmp 0x4da28f0"),
            (0xC03527, "add rsi, 0x68"),
            (0xC03534, "jmp 0xb99f80"),
            (0xB99FDE, "vmovss xmm1, dword ptr [rax + 0x14]"),
            (0xB99FE3, "vmulss xmm1, xmm1, xmm1"),
            (0xB99FE7, "vucomiss xmm1, xmm0"),
            (0xB99FEB, "setb r13b"),
            (0xB99FEF, "lea rdi, [rsi + 0x10]"),
            (0xB99FF6, "call 0x4da31b0"),
            (0xB9A007, "je 0xb9a266"),
            (0xB9A00D, "lea r14, [rsi + 0x18]"),
            (0xB9A014, "call 0x4da31b0"),
            (0xB9A026, "je 0xb9a383"),
            (0xB9A155, "call 0x9519a0"),
            (0xB9A25C, "call 0x9519a0"),
            (0xB9A28C, "movzx ecx, word ptr [0xaa36930]"),
            (0xB9A2AA, "mov word ptr [r14 + 0x382], cx"),
            (0xB9A3B6, "movzx eax, word ptr [0xaa3692e]"),
            (0xB9A3BD, "mov word ptr [r12 + 0x382], ax"),
        ],
        "Scanner sound handles, start, stop and level": [
            (0x4DA31FE, "cmp dword ptr [r8 + rax*4 + 0x6208], ecx"),
            (0x4DA3229, "cmp dword ptr [r8 + rax*4 + 0x7608], ecx"),
            (0x4DA3216, "add rax, qword ptr [r9 + rcx + 0x8ab8]"),
            (0x4A75E0, "call 0x4a7680"),
            (0x4A7619, "call 0x4a78e0"),
            (0x4A7629, "call 0x513ccb0"),
            (0x4A7932, "movzx r10d, word ptr [rcx + 0xd4]"),
            (0x4A7947, "movzx r11d, byte ptr [rcx + 0x7e]"),
            (0x4A7953, "imul r10d, dword ptr [0xab73a8c]"),
            (0x4A795B, "imul r11, r11, 0x8ad0"),
            (0x4A7962, "add r10, qword ptr [rsi + r11 + 0x8ac0]"),
            (0x4A79AC, "or byte ptr [r10 + 0x63a], 1"),
            (0x4DDA781, "test byte ptr [rcx + rax + 0x63a], 1"),
            (0x4DDA796, "call 0x4de1410"),
            (0x951A2F, "or byte ptr [rcx + rax + 0x63a], 4"),
            (0x951A3A, "call 0x5f2360"),
            (0x951A92, "or byte ptr [rcx + rax + 0x63a], 0x20"),
            (0x5F23A5, "mov dword ptr [r8 + rax*4 + 0x6208], 0"),
            (0xB9A0B2, "vmovss xmm1, dword ptr [r15 + 4]"),
            (0xB9A0D1, "call 0x4e63040"),
            (0xB9A1D3, "call 0x4e63040"),
            (0x4E63050, "vucomiss xmm1, dword ptr [0x615f380]"),
            (0x4E6305A, "vmovss xmm0, dword ptr [0x615aec0]"),
            (0x4E6307C, "vpextrw word ptr [rcx + rax + 0x3aa], xmm0, 0"),
        ],
        "Submix table and sound reference count": [
            (0x180E38F, "mov r8d, dword ptr [rcx + 0x14]"),
            (0x180E396, "mov rdx, qword ptr [rcx + 0x18]"),
            (0x180E3AC, "imul r14, r8, 0x820"),
            (0x180E677, "mov dword ptr [rsi + 0x7d4], ebp"),
            (0x180E71C, "vmovaps xmm1, xmmword ptr [0x5fc1610]"),
            (0x180E746, "vmovups xmmword ptr [rsi + 0x7dc], xmm1"),
            (0x467655, "mov al, byte ptr [rsi + 0x382]"),
            (0x46765B, "mov byte ptr [rsp + 0xc5], al"),
            (0x4678B8, "lea r8, [rsp + 0x40]"),
            (0x43D2606, "call 0x50c1380"),
            (0x43D2613, "call 0x4ed3190"),
            (0x4ED31C8, "mov word ptr [rcx + rdx*2 + 0xb4], ax"),
            (0x50C1484, "call 0x203450"),
            (0x50C13B4, "mov ecx, 0x240"),
            (0x50C163F, "call 0x50c1890"),
            (0x50C1644, "lea rax, [0x65f7e20]"),
            (0x50C17CC, "mov word ptr [rsi + 0x234], 0xffff"),
            (0x20355E, "mov ecx, dword ptr [rcx + rax + 9]"),
            (0x203582, "cmp dword ptr [rax + rdx + 0x810], ecx"),
            (0x2035CD, "mov al, byte ptr [rax + rcx + 0x7d4]"),
            (0x2035D4, "mov byte ptr [rbx + 0x85], al"),
            (0x20363F, "call 0x4ff8080"),
            (0x4FF8637, "mov al, byte ptr [rdi + 0x85]"),
            (0x4FF86D3, "movsx edx, al"),
            (0x4FF86DC, "call 0x13d540"),
            (0x13D547, "mov word ptr [rcx + 0x234], dx"),
            (0x13D566, "inc dword ptr [rax + rcx + 0x7e0]"),
            (0x13D586, "call 0x4fffa50"),
            (0x13D58D, "je 0x13d5ec"),
            (0x13D5D6, "call 0x507bb30"),
            (0x4DE13EB, "call 0x4de2ae0"),
            (0x4DE2AE6, "lea rax, [0x65f7e20]"),
            (0x4DE2BE6, "movsx rax, word ptr [rsi + 0x234]"),
            (0x4DE2D1F, "mov rcx, qword ptr [0xa924088]"),
            (0x4DE2D26, "imul rax, rax, 0x820"),
            (0x4DE2D2D, "mov rcx, qword ptr [rcx + 0x18]"),
            (0x4DE2D31, "dec dword ptr [rcx + rax + 0x7e0]"),
            (0x25A258D, "or dword ptr [rcx + rdx*4 + 0x6000], eax"),
            (0x4DDE758, "and dword ptr [r14 + r8*4 + 0x6000], r9d"),
        ],
        "Scanner and adjacent speech entities": [
            (0x23FC484, "mov edx, 0x5428"),
            (0x5BA7534, f"lea rcx, [{scanner + 0x160:#x}]"),
            (0x5BA753B, "call 0x5ba75e0"),
            (0x1E78867, f"lea rsi, [{scanner + 0x5428:#x}]"),
            (0x1E7887D, f"lea rcx, [{scanner + 0x5428 + 0xB0:#x}]"),
            (0x1E7888B, "call 0x5ba75e0"),
            (0x5BA75F4, "lea rcx, [rsi + 0xe8]"),
            (0x5BA7604, "call 0x4ce240"),
        ],
        "Scanner speech registration": [
            *((rva, "call 0x2437ec0") for rva in callers),
            (0x2437FF5, f"lea rcx, [{scanner + 0x248:#x}]"),
            (0x2438004, "mov rcx, rbx"),
            (0x243800D, "call 0x3da4b0"),
            (0x2438015, "call 0x51dc190"),
            (0x243802B, f"lea rbx, [{scanner + 0x5408:#x}]"),
            (0x2438035, "call 0x4b40"),
            (0x243803A, "cmp ebp, 1"),
            (0x243804A, "sete byte ptr [r8]"),
            (0x243804E, "call 0x5bf43a0"),
            (0x2438056, "call 0x4d9dab0"),
        ],
        "Scanner speech list writer": [
            (0x5BA7564, f"vmovups ymmword ptr [{scanner + 0x53A0:#x}], ymm0"),
            (0x5BF43AA, f"mov eax, dword ptr [{scanner + 0x53A4:#x}]"),
            (0x5BF43B3, f"cmp eax, dword ptr [{scanner + 0x53A0:#x}]"),
            (0x5BF43B9, "je 0x5bf4419"),
            (0x5BF43BB, f"mov rcx, qword ptr [{scanner + 0x53A8:#x}]"),
            (0x5BF43C6, f"mov dword ptr [{scanner + 0x53A4:#x}], r9d"),
            (0x5BF43E2, "lea rax, [rax + rax*2]"),
            (0x5BF43E6, "lea rdi, [rcx + rax*8]"),
            (0x5BF43F8, "call 0x195b660"),
            (0x195B668, "jmp 0x195b690"),
            (0x195B6A9, "mov rdx, qword ptr [rdi]"),
            (0x195B6AF, "call 0x3222b0"),
            (0x3222B0, "mov qword ptr [rcx], rdx"),
            (0x5BF4400, "mov dword ptr [rdi + 0x10], r14d"),
            (0x5BF4404, "mov byte ptr [rdi + 0x14], bpl"),
            (0x5BF441C, "mov ecx, 1"),
            (0x5BF4427, "shr r9d, 1"),
            (0x5BF442A, "cmp eax, 2"),
            (0x5BF442D, "cmovae ecx, r9d"),
            (0x5BF4431, "add ecx, eax"),
            (0x5BF4433, "call 0x5bf4450"),
        ],
        "Scanner speech list reader": [
            (0x35B93A, f"mov eax, dword ptr [{scanner + 0x53A4:#x}]"),
            (0x35BAAF, f"mov rsi, qword ptr [{scanner + 0x53A8:#x}]"),
            (0x35BAC4, "mov rcx, qword ptr [rsi + rbx]"),
            (0x35BAC8, "call 0x51dc190"),
            (0x35BAD2, "add rbx, -0x18"),
            (0x51DC198, "cmp dword ptr [rcx + 0x214], 6"),
            (0x51DC19F, "cmovne rax, rcx"),
        ],
        "Scanner task and speech phrases": [
            (0x1A20789, "call 0x2aa4b90"),
            (0x2AA4B9D, "lea rax, [0x631d3b0]"),
            (0x1A20798, "call 0x172c200"),
            (0x127E23, "lea rdx, [rdi + 0x260]"),
            (0x127E34, "call 0x3da4b0"),
        ],
    }
    failures = 0
    expected_refs = {
        site + 3: index
        for index, sites in [(0xAA3692E, [0x5CB29CB, 0x5CB2D86, 0xB9A3B6]),
                             (0xAA36930, [0x5CB288F, 0x5CB29E7, 0xB9A28C])]
        for site in sites
    }
    actual_refs = scanner_submix_references(pe)
    if actual_refs != expected_refs:
        failures += 1
        print("[FAIL] Scanner submix references (disp32, index):",
              [(hex(d), hex(i)) for d, i in actual_refs.items()])
    else:
        print(f"[OK] Scanner submix RIP-relative references: {len(actual_refs)}")
    for rva, expected in [(0x677B993, b"ScannerPos\0"), (0x6787DFD, b"ScannerFE\0"),
                          (0x67850E4, b"SpchDsp_%d\0"), (0x5FC1614, bytes(4)),
                          (0x65AA3D0 + 0x10, struct.pack("<Q", pe.image_base + 0xB99F40)),
                          (0x662DC70 + 0x10, struct.pack("<Q", pe.image_base + 0xC034E0)),
                          (0x6159C90, struct.pack("<4f", 32.0, 32.0, 0.0, 0.0)),
                          (0x5FC6F14, struct.pack("<f", 1e-5)),
                          (0x615F380, struct.pack("<f", -300.0)),
                          (0x615AEC0, struct.pack("<f", 24.0))]:
        if pe.read_rva(rva, len(expected)) != expected:
            failures += 1
            print(f"[FAIL] Scanner constant at 0x{rva:X}: expected {expected!r}")
    for label, sites in checks.items():
        errors = []
        for rva, expected in sites:
            insns = pe.disasm_func(rva, max_insns=1, max_bytes=15)
            actual = "<unreadable>"
            if insns:
                ins = insns[0]
                actual = f"{ins.mnemonic} {ins.op_str}"
                _, _, rip = pe.format_insn(ins)
                if rip is not None:
                    actual = re.sub(r"\[rip[^\]]*\]", f"[{rip:#x}]", actual)
            if actual != expected:
                errors.append(f"0x{rva:X}: expected {expected}, got {actual}")
        failures += len(errors)
        print(f"[{'FAIL' if errors else 'OK'}] {label:<54} sites={len(sites)}")
        for error in errors:
            print(f"  {error}")
    return failures


def cmd_verify_all(pe: PEBinary) -> None:
    source = Path(__file__).resolve().parents[1] / "crates/leonida-probe/src/anchors.rs"
    patterns = dict(re.findall(r'const (PAT_\w+): &str =\s*"([^"]+)"', source.read_text(encoding="utf-8")))
    missing = RUNTIME_AOBS.keys() ^ patterns.keys()
    if missing:
        sys.exit(f"Unverified or missing runtime signatures: {sorted(missing)}")
    checks = [(name, rva, patterns[name]) for name, rva in RUNTIME_AOBS.items()] + DIAGNOSTIC_AOBS
    failures = 0
    for name, rva, pattern in checks:
        hits = pe.scan_aob(pattern)
        status = "OK" if hits == [rva] else f"FAIL hits={[hex(h) for h in hits[:5]]}"
        failures += hits != [rva]
        print(f"[{status}] {name:<54} expected=0x{rva:08X}")

    def target(address: int, offset: int = 3, size: int = 7) -> int:
        return address + size + struct.unpack("<i", pe.read_rva(address + offset, 4))[0]

    scanner = target(RUNTIME_AOBS["PAT_CANCEL_ALL_POLICE_REPORTS_HASH"] - 0x15, 1, 5)
    pool = RUNTIME_AOBS["PAT_SOUND_POOL_BUCKETS"]
    init = RUNTIME_AOBS["PAT_SCANNER_SUBMIXES"]
    vehicle = target(RUNTIME_AOBS["PAT_PED_VEHICLE"] + 6, 1, 5)
    targets = [
        ("PoliceScanner", scanner, 0xA9F69E0),
        ("SoundPoolBuckets", pool, 0xAB73AA0),
        ("SoundSlotStride", pool + 0x2D, 0xAB73A88),
        ("ScannerSpeechPhrase", RUNTIME_AOBS["PAT_SCANNER_SPEECH_PHRASE"], 0x631D310),
        ("SpeechSound", RUNTIME_AOBS["PAT_SPEECH_SOUND"], 0x65F93A0),
        ("ActiveSpeechPool", RUNTIME_AOBS["PAT_ACTIVE_SPEECH_POOL"], 0x7BC85C8),
        ("RadioClockManager", RUNTIME_AOBS["PAT_RADIO_CLOCK_MGR"] + 5, 0xA924088),
        ("ScannerMixer", init, 0xA924088),
        ("SubmixRefcountManager", RUNTIME_AOBS["PAT_SUBMIX_REFCOUNT"], 0xA924088),
        ("ScannerFE", init + 0x13, 0xAA3692E),
        ("ScannerPos", init + 0x2F, 0xAA36930),
        ("ScannerPedPool", RUNTIME_AOBS["PAT_SCANNER_PED_POOL"] + 0x35, 0x99FB0A0),
        ("ScannerVehiclePool", RUNTIME_AOBS["PAT_SCANNER_VEHICLE_POOL"] + 0x35, 0x9E2F3F0),
        ("PedComponentStride", vehicle + 0x14, 0xABBEECC),
        ("PedComponentIndices", vehicle + 0x1B, 0xABBEED8),
        ("PedComponentPools", vehicle + 0x31, 0xABBEEE8),
        ("ScannerListeners", RUNTIME_AOBS["PAT_SCANNER_LISTENERS"] + 8, 0xAB73C10),
    ]
    for label, address, expected in targets:
        resolved = target(address)
        failures += resolved != expected
        status = "OK" if resolved == expected else f"FAIL expected=0x{expected:X}"
        print(f"[{status}] {label:<54} resolved=0x{resolved:08X}")
    failures += verify_scanner_layout(pe, target(scanner))
    if failures:
        sys.exit(f"Failed {failures} checks.")
    print(f"Verified {len(patterns)} runtime signatures, {len(DIAGNOSTIC_AOBS)} diagnostic signatures, "
          f"{len(targets)} audio references and the 1.0.2.1 scanner layout.")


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
