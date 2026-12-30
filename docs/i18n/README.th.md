<div align="center">

<img src="../assets/cover.svg" alt="LeonidaSub" width="100%">

<br/>

<a href="../../README.md">English</a> &nbsp;&middot;&nbsp;
<a href="../../README.zh-CN.md">简体中文</a> &nbsp;&middot;&nbsp;
<a href="README.zh-Hant.md">繁體中文</a> &nbsp;&middot;&nbsp;
<a href="README.ja.md">日本語</a> &nbsp;&middot;&nbsp;
<a href="README.ko.md">한국어</a> &nbsp;&middot;&nbsp;
<a href="README.ru.md">Русский</a> &nbsp;&middot;&nbsp;
<a href="README.fr.md">Français</a> &nbsp;&middot;&nbsp;
<a href="README.de.md">Deutsch</a>
<br/>
<a href="README.it.md">Italiano</a> &nbsp;&middot;&nbsp;
<a href="README.pl.md">Polski</a> &nbsp;&middot;&nbsp;
<a href="README.pt-BR.md">Português (Brasil)</a> &nbsp;&middot;&nbsp;
<a href="README.es.md">Español</a> &nbsp;&middot;&nbsp;
<a href="README.es-419.md">Español (Latinoamérica)</a> &nbsp;&middot;&nbsp;
<b>ไทย</b> &nbsp;&middot;&nbsp;
<a href="README.tr.md">Türkçe</a>

<br/>
<br/>

<a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/Rakanrkk/LeonidaSub?style=flat-square&amp;color=ce5578&amp;label=Release"></a>
<a href="https://github.com/Rakanrkk/LeonidaSub/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/Rakanrkk/LeonidaSub/total?style=flat-square&amp;color=2ab7a9&amp;label=Downloads"></a>
<a href="https://github.com/Rakanrkk/LeonidaSub/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/Rakanrkk/LeonidaSub/ci.yml?branch=main&amp;style=flat-square&amp;label=Win%20%7C%20Linux%20%7C%20macOS%20CI"></a>
<img alt="GTA VI 1.0.2.1" src="https://img.shields.io/badge/GTA%20VI-1.0.2.1%20(1794606036)-3c3c3c?style=flat-square">
<img alt="Cues" src="https://img.shields.io/badge/Cues-1.26M%2B%20%C2%B7%204%20Channels-0ea5e9?style=flat-square">
<img alt="i18n" src="https://img.shields.io/badge/i18n-15%20UI%20Languages%20%2B%20English%20SDH-6366f1?style=flat-square">
<a href="../../LICENSE"><img alt="MIT" src="https://img.shields.io/badge/License-MIT-10b981?style=flat-square"></a>

<br/>

<a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe"><b>ดาวน์โหลดตัวติดตั้ง Windows</b></a> &nbsp;&middot;&nbsp;
<a href="#install">การติดตั้ง</a> &nbsp;&middot;&nbsp;
<a href="#auto-update">อัปเดตอัตโนมัติ</a> &nbsp;&middot;&nbsp;
<a href="#supported-platforms">แพลตฟอร์ม</a> &nbsp;&middot;&nbsp;
<a href="#languages">ภาษา</a> &nbsp;&middot;&nbsp;
<a href="#controls">การควบคุม</a> &nbsp;&middot;&nbsp;
<a href="#performance">ประสิทธิภาพ</a> &nbsp;&middot;&nbsp;
<a href="#feedback">แจ้งปัญหา</a> &nbsp;&middot;&nbsp;
<a href="#faq">FAQ</a>

</div>

---

> **[v1.2.3](https://github.com/Rakanrkk/LeonidaSub/releases/tag/v1.2.3)** — แก้ไขอาการกระพริบของ `DComp` เมื่อใช้ DLSS 5 Frame Generation ระหว่างช่วงเว้นจังหวะของวิทยุ/ตำรวจ และแก้ปัญหาแครชของ `vicehook` / `single_swapchain` / `layered` บนลันเชอร์เนทีฟ (สำรอง WARP `layered`, สลับ `DComp <-> SingleSwapchain` แบบทันที, หน่วงการปล่อยเท็กซ์เจอร์ และข้าม `presentRegister` เมื่อใช้ DLSS FG) พร้อมเพิ่มความเสถียรของซับไตเติลเหนือศีรษะและลำดับคงที่ระยะ 24 ซม. ความต่อเนื่องของ `GET_GAME_TIMER` ระหว่างหยุดเกม และการค้นหาลันเชอร์เนทีฟ [การตั้งค่าเลย์เอาต์](../settings.md#layout)

โดยค่าเริ่มต้น GTA VI จะแสดงซับไตเติลเฉพาะบทสนทนาเนื้อเรื่องหลักและคัตซีนเท่านั้น เสียงดีเจและข่าวทางวิทยุรถ เนื้อเพลงหลายร้อยเพลง บทสนทนาริมถนนที่คุณเดินผ่าน และวิทยุตำรวจระหว่างการไล่ล่าจะไม่มีซับไตเติล

**LeonidaSub** อ่านสถานะเสียงที่กำลังเล่นและตำแหน่งผู้พูดจากในโปรเซสเกมโดยตรง เพื่อแสดงซับไตเติลแบบเรียลไทม์ครบทั้ง 4 ช่องทาง พร้อมการ์ดสั่งการตำรวจขนาดกะทัดรัดที่มุมซ้ายบน ทำงานได้บน **Windows x64**, **Linux / Steam Deck** (ปลั๊กอินเนทีฟ `PengVIn` `.so` และ Wine / Proton) และ **macOS Apple Silicon** (เฉพาะโหมดผู้เล่นคนเดียวแบบออฟไลน์ สำหรับบิลด์ `1.0.2.1`, PE timestamp `1794606036`)

<p align="center">
  <img src="../assets/overview-en.png" alt="" width="100%">
</p>

![](../assets/pedestrians.jpg)

<table>
  <tr>
    <td width="50%"><img src="../assets/crowd.jpg" alt=""></td>
    <td width="50%"><img src="../assets/dispatch.png" alt=""></td>
  </tr>
</table>

https://github.com/user-attachments/assets/746176ee-dc66-49d2-8178-fb070ba08f34

| ช่องทาง | การทำงาน |
| --- | --- |
| **เหนือศีรษะคนเดินถนน** | ติดตามศีรษะผู้พูดอย่างลื่นไหลที่ 144 Hz ย่อขนาดและจางลงตามระยะทาง จัดเรียงบทสนทนาที่ซ้อนกันให้หลบเป้าเล็งและซับไตเติลหลัก และเลือกซ่อนเมื่อมีกำแพงบังได้ |
| **วิทยุรถ** | แสดงช่วงคุยของดีเจ ข่าว รายการทอล์กโชว์ และโฆษณากึ่งกลางเหนือซับไตเติลหลัก ใช้ดัชนีไฟล์เสียง `audio.rpf` ในเครื่องเพื่อแยกโฆษณาที่ยาวเท่ากันและรายการวิทยุที่ยาวกว่า 2 ชั่วโมง |
| **วิทยุตำรวจ + การ์ดสั่งการ** | แสดงกึ่งกลางใต้ซับไตเติลหลัก โดยค่าเริ่มต้นจะปรากฏเฉพาะระหว่างการไล่ล่า ดาวค้นหาที่กำลังกะพริบ หรือตอน 0 ดาวเมื่อคุณอยู่ในรถตำรวจหรืออยู่ใกล้รถสายตรวจ/เจ้าหน้าที่เท่านั้น ช่วยให้เงียบสงบในอาคารหรือถนนทั่วไป การ์ดมุมซ้ายบนสรุปสถานะการพบเห็น ข้อมูลรถ เสื้อผ้าผู้ต้องสงสัย และกำลังเสริม พร้อมล้างข้อมูลอัตโนมัติเมื่อดาวหาย |
| **เนื้อเพลงเลื่อน** | เน้นบรรทัดที่กำลังร้องทางด้านขวาของหน้าจอด้วยการเลื่อนอย่างนุ่มนวล รองรับต้นฉบับ คำแปล หรือสองภาษา พร้อมการ์ดชื่อเพลงและศิลปินแบบเลือกเปิดได้ |

ซับไตเติลจะซ่อนอัตโนมัติเมื่อหยุดเกม สลับหน้าต่าง (Alt-Tab) หรือเข้าคัตซีน และยังคงแสดงอยู่เมื่อเปิดโหมดกล้องภาพยนตร์

---

<a id="install"></a>

## การติดตั้งและอัปเดตอัตโนมัติ

### ตัวติดตั้ง Windows

1. ติดตั้ง [ViceHook](https://github.com/0x000NULL/vicehook) (หรือ [VISE](https://github.com/letilav0/VISE)) ปิดเกม แล้วเรียกใช้ [**LeonidaSub-Setup-windows-x64.exe**](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe) ([SHA-256 และรายละเอียดรุ่น](https://github.com/Rakanrkk/LeonidaSub/releases/latest))
2. Setup จะค้นหาลอนเชอร์และโฟลเดอร์ `mods/` ให้อัตโนมัติ (`plugins/` สำหรับ VISE แบบล้วน) เลือกภาษาซับไตเติลแล้วกด **Install** ตัวติดตั้งจะใช้ฐานข้อมูลที่มีอยู่แล้วหรือดาวน์โหลดและตรวจสอบใหม่ (ดาวน์โหลด ~165 MiB, แตกไฟล์ ~3 GiB) ดึงชุดภาษาชุมชนที่เลือก และสร้างดัชนี `audio.rpf` ในเครื่อง
3. ในเกม กด `End` เพื่อดูตัวอย่างพื้นที่ทั้ง 4 ช่องทาง (กดซ้ำเพื่อปิด) และกด `\` เพื่อเปิดแผงตั้งค่า 6 หน้า (59 ตัวเลือก)

> **ออฟไลน์และอินเทอร์เน็ตไม่เสถียร**: หากการเชื่อมต่อขาดบ่อย ให้นำไฟล์ ZIP ซับไตเติลต้นทางชื่อเดิมมาวางไว้ข้างตัวติดตั้ง Setup จะใช้ข้อมูลในเครื่องและดาวน์โหลดเฉพาะส่วนที่ขาด ([คู่มือ](../installer.md#slow-or-interrupted-connections))

### Linux / Steam Deck (เนทีฟ `PengVIn` และ Wine / Proton)

เครื่องมือและปลั๊กอินเนทีฟบน Linux ทดสอบแล้วบน Ubuntu 24.04 (glibc 2.39) หาก v1.0.1 โหลดไม่สำเร็จและแจ้งข้อผิดพลาด `GLIBC_2.43` ให้รันสคริปต์ติดตั้งซ้ำเพื่ออัปเกรดทับได้ทันที

รันคำสั่งเดียวในเทอร์มินัล (ตรวจสอบ `SHA256SUMS.txt` และเปิดใช้งานตัวติดตั้งเนทีฟบน Linux โดยไม่ต้องใช้ Wine):

```bash
curl -fsSL https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/install.sh | sh
```

- ตรวจพบทั้ง **`PengVIn 0.3.2`** แบบเนทีฟ (`~/.config/PengVIn/config.toml` → ติดตั้ง `leonidasub/mod.toml` + `libleonidasub_pengvin.so` และเปิดใช้งาน `.pengvin/state.toml`) และ Wine prefix ของ **Steam Proton, Flatpak, Lutris, Heroic, Bottles, umu และ AmericasLauncher** (ติดตั้ง `LeonidaSub.asi` และตั้งค่า `[overlay] in_frame=1` ใน `ViceHook.ini`)
- ใช้ฐานข้อมูลซับไตเติลชุดเดียวร่วมกันทุก prefix หากต้องการรันแบบอัตโนมัติ ให้ต่อท้าย `-- -s -- --yes --lang zh-Hans` หรือ `-- -s -- --yes --mods-folder <path> --json`

### macOS Apple Silicon (`Florida Driving Sim` และ `WinMac`)

รันคำสั่ง `install.sh` เดียวกันด้านบน หรือดาวน์โหลด [`LeonidaSub-macos-arm64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-macos-arm64.zip) แตกไฟล์ แล้วดับเบิลคลิก **`Install LeonidaSub.command`**

### ให้ AI Coding Agent ติดตั้งให้

หากคุณใช้ Claude Code, Codex, Antigravity, Cursor หรือ OpenCode ให้ส่งบรรทัดนี้ไป ระบบจะทำตาม [`llms.txt`](../../llms.txt) เพื่อค้นหาลอนเชอร์ ติดตั้งปลั๊กอิน ดาวน์โหลดฐานข้อมูล และตรวจสอบด้วย `doctor --json`:

```text
Install or update LeonidaSub for my GTA VI setup by following https://raw.githubusercontent.com/Rakanrkk/LeonidaSub/main/llms.txt and verify it with leonidasub-pack doctor --json.
```

<a id="auto-update"></a>

### อัปเดตอัตโนมัติ

- **ตรวจสอบเบื้องหลังและสลับไฟล์ทันที**: บน Windows (`.asi`) และ Linux `PengVIn` แบบเนทีฟ (`.so`) LeonidaSub จะตรวจสอบ GitHub Releases เบื้องหลังเงียบๆ หลังเปิดเกม (จำกัดไม่เกินทุก 6 ชั่วโมงเพื่อไม่ให้เปิดเกมช้าลง) ตรวจสอบ `SHA256SUMS.txt` สลับไฟล์โปรแกรมได้แม้เกมกำลังรันอยู่ และแจ้งเตือนในเกม โดยจะมีผลเมื่อรีโหลดด้วย `Insert` หรือเปิดเกมครั้งถัดไป
- **ซิงก์ชุดภาษาและคงค่าตั้งไว้**: การตรวจสอบอัปเดตจะอัปเดตชุดแปลชุมชนที่ติดตั้งไว้ (`zh-Hans`, `zh-Hant`, `ko`, `ru` ฯลฯ) เมื่อ checksum ต้นทางเปลี่ยน โดยไม่แตะต้อง `LeonidaSub.toml` ฐานข้อมูลหลัก `db/` และสถานะ `.off` / `.disabled` ของลอนเชอร์
- **โหมดและอัปเดตด้วยตนเอง**: สลับระหว่าง `Auto`, `Notify` และ `Off` ได้ที่ `\` → **Advanced** → **Auto update** (บน Linux อยู่ที่ **Settings → PengVIn → Mods → LeonidaSub** หรือกำหนด `LEONIDASUB_DISABLE_AUTO_UPDATE=1`) และกด **Check updates** ได้ทุกเมื่อ บน Wine / Proton, macOS หรือนอกเกม ให้รัน `leonidasub-pack update` ในโฟลเดอร์ mods (บน Windows ใช้ `update-leonidasub.bat` / Setup และบน Linux/macOS รัน `install.sh` ซ้ำได้)

<details>
<summary><b>แพ็กเกจสำหรับลอนเชอร์ (ViceHook ลากวาง / VISE <code>.vmod</code>) และ CLI <code>leonidasub-pack</code></b></summary>

- **ลากวางบน ViceHook `install.bat`**: ลาก [`LeonidaSub-vicehook-mod.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vicehook-mod.zip) (รูปแบบ `vicemod.json`) ไปวางบน `install.bat` ของ ViceHook แล้วรัน `leonidasub-pack fetch ./LeonidaSub/db` หนึ่งครั้งเพื่อโหลดฐานข้อมูลซับไตเติล
- **นำเข้า VISE**: ติดตั้ง [`LeonidaSub-vise.vmod`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vise.vmod) (รูปแบบ `vise.vmod.v1`) ลง `plugins/` ผ่าน `vise-manage`
- **ZIP Windows แบบแมนนวล**: แตก [`LeonidaSub-windows-x64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-windows-x64.zip) ไว้ข้าง `ViceHook.dll` แล้วรัน `install-subtitles.bat` (**1** ครบทั้ง 4 ช่องทาง, **2** ข้ามวิทยุตำรวจ ~30 MiB) และรัน `update-leonidasub.bat` เพื่ออัปเดตเองได้ตลอด
- **คำสั่ง `leonidasub-pack`** (ส่ง `--help` เพื่อดูตัวเลือกทั้งหมด):
  ```text
  leonidasub-pack discover --json
  leonidasub-pack install --yes --lang ko --json
  leonidasub-pack install "<mods_dir>" --yes --json
  leonidasub-pack doctor --json
  leonidasub-pack langs ./LeonidaSub/db
  leonidasub-pack fetch ./LeonidaSub/db --lang ko,ru
  leonidasub-pack verify-pack ./pack.ko.zip
  leonidasub-pack index-radio "D:\Games\Example\audio.rpf" "./LeonidaSub/db"
  leonidasub-pack update
  leonidasub-pack diag --out LeonidaSub.diag.txt
  ```

</details>

---

<a id="supported-platforms"></a>

## แพลตฟอร์มและลอนเชอร์ที่รองรับ

ไฟล์รันเกมเป้าหมาย: **Xbox Series `1.0.2.1`** (`game_scarlett_master.exe`, PE timestamp `1794606036`; โปรไฟล์ Series X และ Series S ใช้ไฟล์เดียวกัน)

### เลเยอร์ความเข้ากันได้และลอนเชอร์

| แพลตฟอร์ม | รันไทม์ / ลอนเชอร์ | เส้นทางที่ตรวจจับอัตโนมัติ | หมายเหตุ | แบ็กเอนด์เริ่มต้น | สถานะ |
| --- | --- | --- | --- | --- | --- |
| **Windows x64** | **larp (LarpCity)** / **larp-more-better** / **CNF-Larp-Community** | `mods/` ข้าง `bin/` หรือ `larp.exe`, `%LOCALAPPDATA%\larp\mods` | การบังคับปิดเกมจะทำให้รอบถัดไปเข้า Safe Mode (ปิดม็อด); ปิดเกมตามปกติหนึ่งครั้งเพื่อกลับสู่ปกติ | `dcomp` (`auto`) | ตรวจสอบแล้ว |
| **Windows x64** | **VODKA** / **Vodka-RDNA** | โฟลเดอร์ `launcher-config.json`, `%LOCALAPPDATA%\VODKA\mods`, `%APPDATA%\app.vglalala.vodka-rdna\mods` | รักษาสถานะปลั๊กอิน `.off` / `.disabled` ไว้เมื่ออัปเดต | `dcomp` / `layered` | ตรวจสอบแล้ว |
| **Windows x64** | **VIctory** / **VIctory-NVIDIA** / **Bogdy's VIctory** / **foxhound** | `%VICTORY_HOME%\mods`, `%LOCALAPPDATA%\victory\mods`, `mods/` ข้าง `victory-*.exe` | เมื่อบันทึก DLSS Frame Gen ผ่าน OBS Game Capture ให้เปลี่ยนเป็น `vicehook` + `in_frame=1` | `dcomp` (`auto`) | ตรวจสอบแล้ว |
| **Windows x64** | **VISE (`letilav0/VISE`)** | `plugins/` ข้าง `.exe` ของตัวรัน (เมื่อมี `vise_core.dll`) | อย่าวาง `ViceHook.dll` ตัวที่สองไว้ใน `mods/`; ทำงานร่วมกับเอ็กซ์พอร์ต VISE `0.30.0-compat` ได้โดยตรง | `dcomp` / `vicehook` | รองรับ ยินดีรับฟีดแบ็ก |
| **Windows x64** | **AmericasLauncher** / **VILauncher** | อ่าน `%LOCALAPPDATA%\AmericasLauncher\config.json` และ `%APPDATA%\VILauncher\settings.json` | ตรวจพบทั้งโฟลเดอร์ `mods/` แบบจัดการและแบบบิลด์เอง | `dcomp` (`auto`) | รองรับ ยินดีรับฟีดแบ็ก |
| **Windows x64** | **ReVIctory** / **Nerr** | `mods/` ในโฟลเดอร์เกม, `%LOCALAPPDATA%\revictory\mods`, `mods/` ข้าง `larp-nerr.exe` | ReVIctory ต้องเปิด `VICTORY_MODS=1`; Nerr ต้องเปิด **Load local DLL and ASI mods** (`LARP_LOAD_MODS=1`) | `dcomp` (`auto`) | รองรับ ยินดีรับฟีดแบ็ก |
| **Windows x64** | **darner** / **Kelvaroq** / **Kovak** / **MiniXS** | `%DARNER_HOME%\mods`, `%LOCALAPPDATA%\darner\mods` หรือระบุเส้นทางเอง | Kelvaroq ต้องเพิ่ม `ViceHookKelvaroq.dll` ใน Mods; `CNF-Larp`/`GIMZZY` มาตรฐานต้องใช้ `xinput1_4.dll` | `dcomp` (`auto`) | รองรับ ยินดีรับฟีดแบ็ก |
| **Linux / Steam Deck** | **เนทีฟ `PengVIn 0.3.2`** (RADV / Vulkan) | `[title].mods` ใน `~/.config/PengVIn/config.toml` หรือ `~/.local/share/PengVIn/mods/leonidasub/` | ไฟล์เนทีฟ `libleonidasub_pengvin.so` (`ABI 1.8`); ตั้งค่าและปุ่มลัดอยู่ที่ `Pause → Settings → PengVIn → Mods` | เนทีฟ Vulkan `Overlay` | รองรับ ยินดีรับฟีดแบ็ก |
| **Linux / Steam Deck** | **Wine / Proton / Gamescope** (Steam, Lutris, Heroic, Bottles, umu) | สแกน Wine prefix ของลอนเชอร์และ Flatpak | ตัวติดตั้งจะใส่ `[overlay] in_frame=1` ใน `ViceHook.ini` เพื่อหลีกเลี่ยงการแครชของ D2D บน Wine+DXVK และหน้าต่างดำบน Gamescope | `vicehook` (`auto`) | รองรับ ยินดีรับฟีดแบ็ก |
| **macOS (M1–M5)** | **Florida Driving Sim (FDS)** | `~/Library/Application Support/Florida Driving Sim/mods/LeonidaSub/` | ต้องใช้ `ViceHook 0.33.0+` (บริดจ์ Metal `FdsGetModHostApi`); รีสตาร์ตเกมหลังอัปเดตปลั๊กอิน | `vicehook` (`auto`) | รองรับ ยินดีรับฟีดแบ็ก |
| **macOS (M1–M5)** | **WinMac** | `$WINMAC_DIR` หรือ `~/WinMac*/target/*/release/mods/` | เปิดด้วย `WINMAC_MODS=1`; ต้นทางต้องใช้ `WINMAC_GPU=d3d12` + `in_frame=1` (`WinMac-flash` รองรับ `metal`) | `vicehook` (`auto`) | รองรับ ยินดีรับฟีดแบ็ก |

> `ScarlettMac`, `Silvex` (macOS) และ `Vesper` (Windows) ยังไม่มีอินเทอร์เฟซโหลดปลั๊กอินสาธารณะในขณะนี้

### แบ็กเอนด์การเรนเดอร์ (สลับทันทีได้ที่ `\` → Advanced → Renderer)

| แบ็กเอนด์ | หลักการทำงาน | เหมาะกับกรณีใด | OBS Game Capture |
| --- | --- | --- | --- |
| **`auto` (เริ่มต้น)** | เลือกตามสภาพแวดล้อมพร้อมสลับสำรองอัตโนมัติ | บน Windows เนทีฟจะใช้ `dcomp` (ถอยไป `single_swapchain → layered → vicehook` หากจำเป็น) และเลือก `vicehook` อัตโนมัติบน Wine/Proton, macOS FDS และ WinMac | ตามแบ็กเอนด์ที่ใช้งานจริง |
| **`dcomp`** | DirectComposition แบบหลายเลเยอร์ | ตัวเลือกหลักสำหรับ Windows 11 แยกเลเยอร์ 144 Hz สำหรับซับไตเติลเหนือศีรษะและเนื้อเพลงเลื่อน พร้อม HDR paper white แบบอัตโนมัติหรือคงที่ | ไม่ได้ (ใช้จับภาพหน้าต่างหรือหน้าจอ) |
| **`single_swapchain`** | DirectComposition แบบ swapchain เดียว | ตัวเลือกสำรองสำหรับไดรเวอร์ GPU ที่มีปัญหากับหลายเลเยอร์ย่อย | ไม่ได้ |
| **`layered`** | Win32 `UpdateLayeredWindow` | ข้าม DirectComposition และ DWM Flip เพื่อแก้ปัญหาภาพซีดหรือกะพริบบนบางไดรเวอร์ | ไม่ได้ |
| **`vicehook`** | Offscreen WIC/D2D + เท็กซ์เจอร์เฉพาะกรอบย่อย (`createTextureFromPixels` + `releaseTexture`) | สร้างสล็อตใหม่เฉพาะเมื่อข้อความหรือสไตล์เปลี่ยน (ไม่มีการอัปโหลดขณะนิ่ง เคลื่อนที่ หรือจาง); ออกแบบมาเพื่อ Wine/Proton/Gamescope, macOS Metal และเต็มจอแบบ exclusive | ได้ (เมื่อตั้ง `in_frame=1` ใน `ViceHook.ini`) |
| **PengVIn Vulkan** (Linux `.so`) | จัดรูปอักษรด้วย `cosmic-text` + `Overlay::canvas_draw` | ตัวเรนเดอร์เนทีฟ `PengVIn` บน Linux โดยไม่พึ่งฟอนต์ Windows แสดงผลอักษร CJK ไทย ซีริลลิก และละตินได้คมชัด | ได้ (รวมอยู่ในเฟรม Vulkan ของเกม) |

---

<a id="languages"></a>

## ภาษาและชุดซับไตเติล

### 15 ภาษาสำหรับ UI และการ์ดสั่งการ

หน้าตั้งค่าทั้ง 6 หน้า (59 ตัวเลือก) การ์ดสั่งการมุมซ้ายบน (สถานะการพบเห็น รูปแบบการเดินทาง สีรถและเสื้อผ้า ประเภทรถ แท็กภัยคุกคาม กำลังเสริม และแจ้งเตือนสำคัญ) หน้าต่างติดตั้ง และรายงานวินิจฉัยรองรับ 15 ภาษา (ใช้ตามภาษาของระบบโดยอัตโนมัติ หรือเลือกเองได้ที่แถวแรกของแผง):

`English (en)` · `简体中文 (zh-Hans)` · `繁體中文 (zh-Hant)` · `日本語 (ja)` · `한국어 (ko)` · `Русский (ru)` · `Français (fr)` · `Deutsch (de)` · `Italiano (it)` · `Polski (pl)` · `Português - Brasil (pt-BR)` · `Español (es)` · `Español - Latinoamérica (es-419)` · `ไทย (th)` · `Türkçe (tr)`

สำหรับภาษาที่ไม่ใช่ภาษาจีน ช่องทางหรือบรรทัดที่ยังไม่มีคำแปลจะแสดงข้อความอังกฤษต้นฉบับแทน (ในโหมดสองภาษาจะยุบเหลือบรรทัดเดียวเพื่อไม่ให้แสดงอังกฤษซ้ำ) และชื่อถนนกับรุ่นรถบนการ์ดสั่งการจะคงเป็นภาษาอังกฤษ

### ฐานข้อมูลซับไตเติลและชุดแปลชุมชน

รองรับชุดภาษา `SPEC.md v1` จากต้นทาง [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) (`<db_root>/languages/<locale>/{music,radio,npc,police_unified}.sqlite`) และแค็ตตาล็อกออนไลน์ `index.json`:

| ภาษาซับไตเติล | แท็ก | วิทยุรถ (`radio`) | คนเดินถนน (`npc`) | วิทยุตำรวจ (`police`) | เนื้อเพลง (`music`) | หมายเหตุ |
| --- | --- | --- | --- | --- | --- | --- |
| **English (SDH)** | `en` | 33,728 บรรทัด (100%) | 82,134 บรรทัด (100%) | 1,114,648 บรรทัด (100%) | 33,918 บรรทัด (100%) | รวมอยู่ในฐานข้อมูลหลักครบทั้ง 4 ช่องทาง |
| **จีนตัวย่อ** | `zh-Hans` | 33,728 บรรทัด (100%) | 82,134 บรรทัด (100%) | 1,114,648 บรรทัด (100%) | 36,213 บรรทัด (830 เพลง, 100%) | รวมประมาณ 1,266,723 บรรทัด; ดาวน์โหลดเป็นค่าเริ่มต้น |
| **จีนตัวเต็ม** | `zh-Hant` | 33,728 บรรทัด (100%) | 82,134 บรรทัด (100%) | 1,114,648 บรรทัด (100%) | 36,213 บรรทัด (830 เพลง, 100%) | รวมประมาณ 1,266,723 บรรทัด; เลือกใน Setup หรือรัน `leonidasub-pack fetch <db> --lang zh-Hant` |
| **เกาหลี (`한국어`)** | `ko` | 33,728 บรรทัด (100%) | 82,134 บรรทัด (100%) | 1,114,648 บรรทัด (100%) | แสดงอังกฤษแทน | รวม 1,230,510 บรรทัด (3 ช่องทาง); เลือกใน Setup หรือรัน `leonidasub-pack fetch <db> --lang ko` |
| **รัสเซีย (`Русский`)** | `ru` | 33,728 บรรทัด | 81,631 บรรทัด | 1,114,590 บรรทัด | 36,213 บรรทัด | รวม 1,266,162 บรรทัดครบ 4 ช่องทาง; `leonidasub-pack fetch <db> --lang ru` (บางบรรทัดที่ยังไม่แปลจะแสดงอังกฤษ) |
| **ชุดแปลกำหนดเอง** | BCP-47 ใดก็ได้ | ตามแพ็กเกจ | ตามแพ็กเกจ | ตามแพ็กเกจ | ตามแพ็กเกจ | วางใน `LeonidaSub/db/languages/<locale>/`; บรรทัดที่ขาดจะแสดงอังกฤษ |

กำลังทำชุดแปลภาษาอื่นอยู่หรือเปล่า? รัน `leonidasub-pack verify-pack <dir_or_zip>` ในเครื่องเพื่อตรวจสอบตาราง SQLite, คีย์ `meta`, การเข้ารหัส UTF-8 และไทม์โค้ด ดูรายละเอียดที่ [CONTRIBUTING.md](../../CONTRIBUTING.md#data-and-translation)

---

<a id="controls"></a>

## การควบคุมและจอยเกม

<table>
  <tr>
    <td width="50%"><img src="../assets/settings-en-subtitles.png" alt=""></td>
    <td width="50%"><img src="../assets/settings-en-appearance.png" alt=""></td>
  </tr>
  <tr>
    <td width="50%"><img src="../assets/settings-en-police.png" alt=""></td>
    <td width="50%"><img src="../assets/settings-en-advanced.png" alt=""></td>
  </tr>
</table>

| ปุ่ม / อินพุต | การทำงาน |
| --- | --- |
| `\` (Backslash) | เปิดหรือปิด[แผงตั้งค่าในเกม 6 หน้า](../settings.md) (`End` สลับแท็บ, `PgUp` / `PgDn` เลือกแถว, `-` / `=` ปรับค่าหรือผูกปุ่ม) |
| **เปิดและนำทางด้วยจอย** | **`LB + RB + D-Pad ลง`** (PS `L1 + R1 + ↓`; เปลี่ยนพรีเซ็ตหรือปิดได้ที่ **Shortcuts → Gamepad open**) เปิดหรือปิดแผงตั้งค่าได้ทุกเมื่อ ขณะเปิดอยู่ `D-Pad ขึ้น/ลง` เลือกแถว, `ซ้าย/ขวา` ปรับค่า, `LB` / `RB` สลับแท็บ, `A` (กากบาท) ยืนยัน และ `B` (วงกลม) ย้อนกลับ/ปิด เมื่อแผงปิดอยู่จะไม่รบกวนปุ่มจอยเลย |
| **เมนู PengVIn** | บน Linux `PengVIn` แบบเนทีฟ ตั้งค่าและผูกปุ่มได้ที่ **Settings → PengVIn → Mods → LeonidaSub** เช่นกัน |
| `End` | สลับโหมดดูตัวอย่างเลย์เอาต์ทั้ง 4 ช่องทาง ลากด้วยคลิกซ้ายเพื่อย้ายกรอบ คลิกขวาเพื่อคืนค่าเฉพาะกรอบ และกด `End` ซ้ำเพื่อออก |
| `;` (Semicolon) | สลับภาษาซับไตเติลที่ติดตั้งไว้ (รวม `en` อังกฤษ SDH) |
| `Page Up` | แสดงหรือซ่อนซับไตเติลทั้งหมด |
| `Page Down` | สลับวิทยุรถ คนเดินถนน และวิทยุตำรวจระหว่างภาษาปลายทางอย่างเดียวกับสองภาษา |
| `Pause` | บันทึกสแนปช็อตโพรบแบบสดลง `LeonidaSub.probe.log` |
| `Insert` | รีโหลดปลั๊กอิน ViceHook ทั้งหมดทันที |

การเปลี่ยนแปลงมีผลทันทีและบันทึกกลับไปยัง [`LeonidaSub.toml`](../../LeonidaSub.example.toml) โดยไม่ลบคอมเมนต์ของคุณ บนโฮสต์ที่รองรับ `inputOwnerPush` (`ViceHook 0.21+`) การเปิดแผงจะแยกอินพุตไม่ให้ปุ่มนำทางไปสั่งเมนูอื่นที่ซ้อนอยู่ข้างหลัง

---

<a id="performance"></a>

## ประสิทธิภาพและภาระระบบ

ออกแบบให้ไม่รบกวนเฟรมเรตแม้ในฝูงชนหนาแน่น การไล่ล่า 5 ดาว หรือตอนโหลดแผนที่ความเร็วสูง: การดึงสถานะเสียงอ่านหน่วยความจำแบบไร้ล็อก ข้ามการสแกนเสียงพูดทั้งแมพตอน 0 ดาว และกระจายการยิง raycast ตรวจสิ่งกีดขวางคนเดินถนนข้ามเฟรม ดัชนีรวม 1.11 ล้านแถวเก็บเฉพาะตารางค้นหาขนาดเล็กไว้ใน RAM (~90–110 MiB RSS) และอ่านแถว SQLite เฉพาะเมื่อตรงกัน ดูสถาปัตยกรรมได้ใน [Design](../design.md)

ผลเบนช์มาร์กในโปรเซส Windows x64 (`cargo test --release --locked -p leonida-probe scanner_poll_cost -- --nocapture`):

| สถานการณ์ | มัธยฐาน | P95 | สัดส่วนต่อเฟรม 60 FPS (16,667 µs) |
| --- | ---: | ---: | ---: |
| ตรวจเฉพาะการได้ยินวิทยุตำรวจ (ยังไม่ผูก) | 0.76 µs | 0.81 µs | < 0.005% |
| โพลเต็มรูปแบบ (0 ดาว ไม่มีตัวรับที่ทำงานอยู่) | 1.05 µs | 1.12 µs | < 0.007% |
| โพลเต็มรูปแบบ (ติดดาว เจ้าหน้าที่ตอบกลับครั้งเดียว) | 1.70 µs | 2.19 µs | 0.01% |
| โพลเต็มรูปแบบ (0 ดาว รับเสียงเชิงพื้นที่จากรถสายตรวจ/เจ้าหน้าที่ใกล้เคียง) | 4.80 µs | 4.86 µs | 0.03% |
| โพลเต็มรูปแบบ (128 สล็อต มีคนเดิน 16 คน + รถคันอื่น + เจอเสียงที่สล็อตสุดท้าย) | 12.03 µs | 12.90 µs | 0.07% |

การโพลปกติทำงานทุก ≥ 75 ms ขณะที่เธรดเรนเดอร์คำนวณการติดตามศีรษะและเลื่อนเนื้อเพลงที่ 144 Hz แยกต่างหาก

---

<a id="feedback"></a>

## การทดสอบและการแจ้งปัญหา

การตั้งค่า Windows ทั่วไปผ่านการทดสอบครบถ้วนแล้ว แต่ชุดค่าผสมด้านล่างยังมีข้อมูลฮาร์ดแวร์จำกัด หากคุณใช้งานอยู่ ยินดีรับทั้งรายงานบั๊กและการยืนยันว่าใช้งานได้ปกติ:

- **Linux / Steam Deck**: เนทีฟ `PengVIn 0.3.2` (SteamOS / RADV) ความคมชัดของฟอนต์หลายภาษาและจังหวะเฟรม; ความเสถียรแบบเต็มจอของ Proton / GE-Proton + Gamescope กับ `vicehook` (`in_frame=1`)
- **macOS Apple Silicon**: `Florida Driving Sim` (บริดจ์ Metal `ViceHook 0.33.0+`) และ `WinMac` (`WINMAC_MODS=1`) การสเกลภาพและการนำทางเมนูด้วยจอย
- **GPU จอกว้างพิเศษ และการบันทึก**: AMD RDNA, Intel Arc, โน้ตบุ๊กสอง GPU, อัตราส่วน 21:9 และ 32:9, HDR (รวมถึง RenoDX), DLSS / FSR Frame Generation และ OBS Game Capture
- **ลอนเชอร์อื่นๆ**: `VISE` แบบล้วน (`plugins/`), `AmericasLauncher`, `VILauncher`, `Kelvaroq`, `ReVIctory`, `Nerr` และ `Vodka-RDNA`

### การส่งออกข้อมูลวินิจฉัย

1. ในเกม กด `\` → **Advanced** → เลือก **Export diagnostics** แล้วกด `=` (หรือรัน Setup / `leonidasub-pack diag` นอกเกม)
2. ไฟล์ `LeonidaSub.diag.txt` จะถูกบันทึกไว้ข้างปลั๊กอิน โดยเก็บเวอร์ชัน โฮสต์ แบ็กเอนด์เรนเดอร์ ชุดภาษา สถานะหมุดหน่วยความจำทั้ง 25 จุด และข้อผิดพลาดล่าสุด พร้อมลบชื่อผู้ใช้ระบบและเส้นทางส่วนตัวให้อัตโนมัติ
3. แนบ `LeonidaSub.diag.txt` (และภาพหน้าจอหากเป็นปัญหาภาพ) ใน [GitHub Issue](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose) หรือ [Discussion](https://github.com/Rakanrkk/LeonidaSub/discussions)

- ยินดีรับ pull request ด้านการจับคู่ข้อความ การปรับแต่ง HUD และถ้อยคำ UI ในทั้ง 15 ภาษา — ดู [CONTRIBUTING.md](../../CONTRIBUTING.md)
- หากพบคำผิดในชุดซับไตเติลภายนอก กรุณาแจ้งที่ต้นทาง [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/issues)

---

<a id="faq"></a>

## FAQ

<details>
<summary><b>1. Windows Defender หรือแอนติไวรัสแจ้งเตือนตัวติดตั้งหรือไฟล์ <code>.asi</code>?</b></summary>

ปลั๊กอิน `.asi` โหลดเข้าสู่โปรเซสเกมและอ่านหน่วยความจำเสียง ซึ่งมักทำให้ไฟล์ม็อดโอเพนซอร์สที่ไม่ได้เซ็นใบรับรองถูกตรวจจับแบบฮิวริสติก ทุกรุ่นถูกบิลด์จากซอร์สโค้ดสาธารณะบน [GitHub Actions CI](../../.github/workflows/ci.yml) พร้อมไฟล์ `SHA256SUMS.txt` — แนะนำให้ดาวน์โหลดจากหน้า [GitHub Releases](https://github.com/Rakanrkk/LeonidaSub/releases) อย่างเป็นทางการเท่านั้น
</details>

<details>
<summary><b>2. กด <code>\</code> ในเกมแล้วไม่มีอะไรเกิดขึ้น และไม่เห็นซับไตเติลเลย?</b></summary>

รัน `leonidasub-pack doctor` เพื่อตรวจเช็กเร็วๆ หรือตรวจสอบ 4 สาเหตุยอดนิยมนี้:
1. **`larp` Safe Mode**: หลังเกมแครชหรือถูกบังคับปิด `larp` จะปิดปลั๊กอินทั้งหมดในรอบถัดไป ให้ปิดเกมตามปกติหนึ่งครั้งแล้วเปิดใหม่
2. **สวิตช์ม็อดในลอนเชอร์ปิดอยู่**: `ReVIctory` ต้องเปิด `VICTORY_MODS=1`; `Nerr` ต้องเปิด **Load local DLL and ASI mods** (`LARP_LOAD_MODS=1`); macOS `WinMac` ต้องเปิด `WINMAC_MODS=1`; Linux `PengVIn` ต้องเปิดสวิตช์ `LeonidaSub` ในหน้า **Mods**
3. **การวางไฟล์ใน `VISE` แบบล้วน**: เมื่อมี `vise_core.dll` ให้วาง `LeonidaSub.asi` ไว้ใน `plugins/` — อย่าวาง `ViceHook.dll` แยกไว้ใน `mods/`
4. **เลย์เอาต์คีย์บอร์ดไม่ใช่แบบ US**: บนเลย์เอาต์ยุโรปบางแบบ (เช่น อิตาลี) ปุ่ม `\` จะอยู่ซ้ายของเลข `1` และถูกคีย์คอนโซลของ ViceHook ดักไว้ ให้ตั้งค่า `[hotkeys] panel_vk` ใน `LeonidaSub.toml` เป็น `0x79` (`F10`)
</details>

<details>
<summary><b>3. OBS Game Capture จับซับไตเติลไม่ได้ หรือ Steam Deck Gaming Mode ขึ้นกล่องดำ/กะพริบ?</b></summary>

1. กด `\` → **Advanced** → ตั้งค่า **Renderer** เป็น `vicehook` (บน Linux และ macOS ค่า `auto` เลือกตัวนี้ให้อยู่แล้ว)
2. ในไฟล์ `ViceHook.ini` ที่อยู่ข้าง `ViceHook.dll` ตรวจสอบให้แน่ใจว่ามีค่านี้:
   ```ini
   [overlay]
   in_frame=1
   ```
   ซับไตเติลจะถูกวาดลงในเฟรมเกมโดยตรง ทำให้ OBS Game Capture, Steam Game Recording และ Gamescope จับภาพได้ตามปกติ
</details>

<details>
<summary><b>4. เนื้อเพลงขึ้นปกติ แต่ช่วงดีเจวิทยุ ข่าว หรือโฆษณาบางช่วงไม่มีซับไตเติล?</b></summary>

GTA VI ใช้สตรีมวิทยุชุดเดียวกันซ้ำระหว่างโฆษณาที่ยาวเท่ากัน ข่าว และรายการทอล์กโชว์ยาวกว่า 2 ชั่วโมง LeonidaSub จึงต้องใช้ตารางแฮชของ `audio.rpf` ในเครื่องเพื่อแยกความแตกต่าง ตัวติดตั้งและ `leonidasub-pack install / update` จะสร้างให้อัตโนมัติ แต่หากคุณย้ายโฟลเดอร์เกมในภายหลัง ให้รันคำสั่งนี้หนึ่งครั้งแล้วรีสตาร์ตเกม:
```text
leonidasub-pack index-radio "D:\Games\Example\audio.rpf" "./LeonidaSub/db"
```
</details>

<details>
<summary><b>5. บน Windows 11 24H2 โอเวอร์เลย์โปร่งใสขึ้นบล็อกสีขาวหรือสีซีด?</b></summary>

`v0.2.8+` แก้ปัญหาการผสมภาพข้าม GPU และสีซีดจาก Windows Auto Color Management (ACM) แล้ว หากไดรเวอร์บางรุ่นยังมีปัญหา ให้กด `\` → **Advanced** → สลับ **Renderer** เป็น `layered` หรือ `vicehook` (มีผลทันทีโดยไม่ต้องรีสตาร์ตเกม)
</details>

---

## เอกสารประกอบ

- [คู่มือการตั้งค่าในเกม 6 หน้าและไฟล์คอนฟิก](../settings.md) · [简体中文](../settings.zh-CN.md)
- [คู่มือตัวติดตั้ง การใช้ออฟไลน์ การซ่อมแซม และการถอนการติดตั้ง](../installer.md)
- [สถาปัตยกรรม: จากสถานะเสียงสู่การแสดงผล](../design.md) · [简体中文](../design.zh-CN.md)
- [การวิเคราะห์การจับคู่เสียงทั้ง 4 ช่องทาง](../m0-analysis.md) · [English](../m0-analysis.en.md)
- [หมุดหน่วยความจำและออฟเซ็ตทั้ง 25 จุดสำหรับบิลด์ 1.0.2.1](../m0-offsets.en.md) · [简体中文](../m0-offsets.md)
- [การตรวจสอบวิทยุตำรวจและคู่มือล็อก](../police.en.md) · [简体中文](../police.md)
- [คู่มือการติดตั้งอัตโนมัติสำหรับ AI Agent (`llms.txt`)](../../llms.txt)
- [คู่มือการบิลด์และการมีส่วนร่วม](../../CONTRIBUTING.md) · [简体中文](../../CONTRIBUTING.zh-CN.md)
- [การตรวจสอบรีลีส](../releasing.md) · [แผนงาน](../../ROADMAP.md) · [บันทึกการเปลี่ยนแปลง](../../CHANGELOG.md)

---

## ที่มา สัญญาอนุญาต และคำขอบคุณ

LeonidaSub ใช้สำหรับโหมดเนื้อเรื่องผู้เล่นคนเดียวแบบออฟไลน์เท่านั้น และเผยแพร่ภายใต้ [MIT License](../../LICENSE) **รีโพซิทอรีนี้ไม่มีไฟล์ไบนารีของเกม เสียง ข้อความบทสนทนา เนื้อเพลง หรือไฟล์ฐานข้อมูลซับไตเติลใดๆ** แต่ละส่วนในระบบนิเวศมีสัญญาอนุญาตของตนเอง:

| ส่วนประกอบ | ผู้พัฒนา / ต้นทาง | สัญญาอนุญาต |
| --- | --- | --- |
| ข้อมูลซับไตเติลวิทยุและพอดแคสต์ยุคแรก, [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) | Richard Lew (`@liusihang`) | ดูที่ต้นทาง |
| รุ่นฐานข้อมูลซับไตเติล 4 ช่องทาง [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) และคำแปลชุมชน [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) | ทีม LocalizationPlus (ต่อยอดจาก [Veyra](https://github.com/Likely7/Veyra-NRVideo) โดย Likely7 และชุมชน) และผู้แปลในชุมชน | ซอฟต์แวร์ GPL-3.0 / คำแปลชุมชน CC BY-SA 4.0; ไม่ได้แจกจ่ายในรีโพซิทอรีนี้และดาวน์โหลดเมื่อติดตั้ง |
| แนวทางเลย์เอาต์โอเวอร์เลย์ 4 ช่องทาง, [GameSub Overlay (GSO)](https://github.com/jimokulou2-ops/gamesub-overlay) | `@jimokulou2-ops` | ดูที่ต้นทาง |
| โพรบในโปรเซสด้วย Rust ตัวเรนเดอร์ 4 แบ็กเอนด์ ปลั๊กอิน Linux `PengVIn` และตัวติดตั้ง 3 ระบบปฏิบัติการ | LeonidaSub | [MIT](../../LICENSE) |

LeonidaSub เริ่มต้นจากการเตรียมฐานข้อมูล การแสดงผลสองภาษา และเลย์เอาต์แผงตำรวจของ GSO ดูรายการเวอร์ชันต้นทางและสัญญาอนุญาตของไลบรารีบุคคลที่สามทั้งหมดได้ที่ [NOTICE.md](../../NOTICE.md#english)

ขอขอบคุณ Ethan Aldrich สำหรับ [ViceHook](https://github.com/0x000NULL/vicehook), ผู้มีส่วนร่วมของ ScriptHook VI เบื้องหลัง [GTA VI NativeDB](https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md) (CC BY 4.0), ผู้เขียน `pengvin-mod` (MIT), `@zeke-chin` สำหรับการออกแบบตัวอักษรเนื้อเพลง ทุกคนในโครงการแปลชุมชน รวมถึง `@life2015`, `@rimu2222`, `@3035444613a-cmyk`, `@macjasontk` และ `@hl1944059072-stack` สำหรับการแก้บั๊กและข้อมูลวินิจฉัย

[บิลด์และมีส่วนร่วม](../../CONTRIBUTING.md) · [สถาปัตยกรรม](../design.md) · [แผนงาน](../../ROADMAP.md) · [ความปลอดภัย](../../SECURITY.md)
