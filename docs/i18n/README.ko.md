<div align="center">

<img src="../assets/cover.svg" alt="LeonidaSub" width="100%">

<br/>

<a href="../../README.md">English</a> &nbsp;&middot;&nbsp;
<a href="../../README.zh-CN.md">简体中文</a> &nbsp;&middot;&nbsp;
<a href="README.zh-Hant.md">繁體中文</a> &nbsp;&middot;&nbsp;
<a href="README.ja.md">日本語</a> &nbsp;&middot;&nbsp;
<b>한국어</b> &nbsp;&middot;&nbsp;
<a href="README.ru.md">Русский</a> &nbsp;&middot;&nbsp;
<a href="README.fr.md">Français</a> &nbsp;&middot;&nbsp;
<a href="README.de.md">Deutsch</a>
<br/>
<a href="README.it.md">Italiano</a> &nbsp;&middot;&nbsp;
<a href="README.pl.md">Polski</a> &nbsp;&middot;&nbsp;
<a href="README.pt-BR.md">Português (Brasil)</a> &nbsp;&middot;&nbsp;
<a href="README.es.md">Español</a> &nbsp;&middot;&nbsp;
<a href="README.es-419.md">Español (Latinoamérica)</a> &nbsp;&middot;&nbsp;
<a href="README.th.md">ไทย</a> &nbsp;&middot;&nbsp;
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

<a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe"><b>Windows 설치 프로그램 다운로드</b></a> &nbsp;&middot;&nbsp;
<a href="#install">설치</a> &nbsp;&middot;&nbsp;
<a href="#auto-update">자동 업데이트</a> &nbsp;&middot;&nbsp;
<a href="#supported-platforms">지원 플랫폼</a> &nbsp;&middot;&nbsp;
<a href="#languages">언어 및 자막</a> &nbsp;&middot;&nbsp;
<a href="#controls">조작 및 컨트롤러</a> &nbsp;&middot;&nbsp;
<a href="#performance">성능</a> &nbsp;&middot;&nbsp;
<a href="#feedback">피드백</a> &nbsp;&middot;&nbsp;
<a href="#faq">FAQ</a>

</div>

---

> **[v1.2.3](https://github.com/Rakanrkk/LeonidaSub/releases/tag/v1.2.3)** — 라디오/경찰 무전 공백 시 DLSS 5 Frame Generation 환경의 `DComp` 깜빡임과 네이티브 런처에서의 `vicehook` / `single_swapchain` / `layered` 충돌(WARP `layered` 폴백, `DComp <-> SingleSwapchain` 직접 전환, 지연 텍스처 해제, DLSS FG `presentRegister` 우회)을 수정하고, 머리 위 자막 안정성 및 24 cm 고정 정렬, `GET_GAME_TIMER` 일시정지 연속성, 네이티브 런처 탐색을 개선. [레이아웃 설정](../settings.md#layout)

GTA VI 기본 버전은 메인 스토리 대화와 컷신에만 자막을 제공합니다. 차량 라디오 DJ 토크와 뉴스, 수백 곡의 노래 가사, 거리를 지나치는 보행자의 대화, 추격전 중 경찰 무전은 모두 자막 없이 재생됩니다.

**LeonidaSub**는 게임 프로세스 내부에서 활성 오디오 상태와 화자 위치를 직접 읽어 4개 채널의 실시간 자막과 좌측 상단의 간결한 경찰 배차 카드를 화면에 표시합니다. **Windows x64**, **Linux / Steam Deck**(네이티브 `PengVIn` `.so` 플러그인 및 Wine / Proton), **macOS Apple Silicon**에서 실행됩니다(오프라인 싱글 플레이어 전용, 대상 빌드 `1.0.2.1`, PE 타임스탬프 `1794606036`).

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

| 채널 | 동작 방식 |
| --- | --- |
| **보행자 머리 위 자막** | 144 Hz로 각 화자의 머리를 부드럽게 추적하며 거리에 따라 크기를 줄이고 페이드아웃합니다. 겹치는 대화는 조준점과 기본 대사 자막을 피해 배치되며, 옵션으로 벽 뒤에서 숨길 수 있습니다 |
| **차량 라디오** | DJ 멘트, 뉴스, 토크 코너, 광고를 기본 자막 위 중앙에 표시합니다. 로컬 `audio.rpf` 녹음 인덱스를 사용해 길이가 같은 광고와 2시간 이상의 라디오 방송을 구분합니다 |
| **경찰 무전 + 배차 카드** | 기본 자막 아래 중앙에 표시됩니다. 기본적으로 추격전 중이거나 별이 깜빡이는 수색 중일 때, 또는 수배 레벨이 0이어도 경찰차에 탑승했거나 근처 순찰차/경찰관의 가청 범위 안에 있을 때만 나타나며 실내나 일반 거리에서는 조용히 유지됩니다. 좌측 상단 카드는 목격 상태, 차량 정보, 용의자 복장, 지원 병력을 요약해 보여 주며 수배가 해제되면 자동으로 사라집니다 |
| **스크롤 가사** | 화면 오른쪽에 현재 불리는 소절을 강조하고 부드럽게 스크롤합니다. 원문, 번역, 이중 언어 표시와 선택형 곡명/아티스트 카드를 지원합니다 |

일시정지, Alt+Tab, 컷신 중에는 자막이 자동으로 숨겨지며 시네마틱 카메라 모드에서는 계속 표시됩니다.

---

<a id="install"></a>

## 설치 및 자동 업데이트

### Windows 설치 프로그램

1. [ViceHook](https://github.com/0x000NULL/vicehook)(또는 [VISE](https://github.com/letilav0/VISE))를 설치하고 게임을 종료한 뒤 [**LeonidaSub-Setup-windows-x64.exe**](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe)([SHA-256 및 릴리스 노트](https://github.com/Rakanrkk/LeonidaSub/releases/latest))를 실행합니다.
2. 설치 프로그램이 런처와 `mods/` 폴더를 자동으로 찾습니다(순수 VISE 환경은 `plugins/`). 자막 언어를 선택하고 **Install**을 누르면 기존 데이터베이스를 재사용하거나 새로 다운로드 및 검증(약 165 MiB 다운로드, 압축 해제 후 약 3 GiB)하고, 선택한 커뮤니티 언어 팩을 내려받은 뒤 로컬 `audio.rpf`를 인덱싱합니다.
3. 게임에서 `End` 키를 눌러 4개 영역을 미리 보고(다시 누르면 닫힘), `\` 키를 눌러 6페이지 59개 옵션의 설정 패널을 엽니다.

> **오프라인 및 불안정한 네트워크 재사용**: 연결이 불안정할 때는 원본 파일명 그대로 업스트림 자막 ZIP을 설치 프로그램 옆에 두면 로컬 데이터를 재사용하고 누락된 구간만 받습니다([가이드](../installer.md#slow-or-interrupted-connections)).

### Linux / Steam Deck(네이티브 `PengVIn` 및 Wine / Proton)

네이티브 Linux 도구와 플러그인은 Ubuntu 24.04(glibc 2.39)에서 테스트되었습니다. v1.0.1이 `GLIBC_2.43` 오류로 로드되지 않으면 설치 스크립트를 다시 실행해 제자리에서 업그레이드하세요.

터미널에서 한 줄 명령을 실행하세요(`SHA256SUMS.txt`를 검증하고 네이티브 Linux 설치 프로그램을 실행하므로 Wine이 필요 없습니다):

```bash
curl -fsSL https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/install.sh | sh
```

- 네이티브 **`PengVIn 0.3.2`**(`~/.config/PengVIn/config.toml` → `leonidasub/mod.toml` + `libleonidasub_pengvin.so` 설치 및 `.pengvin/state.toml` 활성화)는 물론 **Steam Proton, Flatpak, Lutris, Heroic, Bottles, umu, AmericasLauncher** Wine 프리픽스를 모두 탐지합니다(`LeonidaSub.asi` 설치 및 `ViceHook.ini`에 `[overlay] in_frame=1` 설정).
- 여러 프리픽스 간에 단일 자막 데이터베이스를 공유합니다. 비대화형 실행 시 `-- -s -- --yes --lang zh-Hans` 또는 `-- -s -- --yes --mods-folder <경로> --json`을 뒤에 추가하세요.

### macOS Apple Silicon(`Florida Driving Sim` 및 `WinMac`)

위와 동일한 `install.sh` 명령을 실행하거나, [`LeonidaSub-macos-arm64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-macos-arm64.zip)을 내려받아 압축을 푼 뒤 **`Install LeonidaSub.command`**를 더블클릭하세요.

### AI 코딩 에이전트로 자동 설치

Claude Code, Codex, Antigravity, Cursor, OpenCode를 사용 중이라면 아래 문장을 보내세요. [`llms.txt`](../../llms.txt)에 따라 런처 탐색, 플러그인 설치, 데이터베이스 다운로드, `doctor --json` 검증까지 자동으로 수행합니다:

```text
Install or update LeonidaSub for my GTA VI setup by following https://raw.githubusercontent.com/Rakanrkk/LeonidaSub/main/llms.txt and verify it with leonidasub-pack doctor --json.
```

<a id="auto-update"></a>

### 자동 업데이트

- **백그라운드 확인 및 라이브 교체**: Windows(`.asi`)와 네이티브 Linux `PengVIn`(`.so`)에서는 게임 실행 후 백그라운드에서 GitHub Releases를 조용히 확인합니다(시작 속도 유지를 위해 6시간 간격 제한). `SHA256SUMS.txt` 검증 후 게임이 실행 중일 때도 프로그램 파일을 제자리에서 교체하고 게임 내 알림을 띄우며, `Insert` 리로드 또는 다음 실행 시 적용됩니다.
- **언어 팩 동기화 및 설정 보존**: 업데이트 확인 시 설치된 커뮤니티 번역 팩(`zh-Hans`, `zh-Hant`, `ko`, `ru` 등)의 업스트림 체크섬 변경도 함께 확인해 갱신하며, `LeonidaSub.toml`, 기본 `db/`, 런처의 `.off` / `.disabled` 토글 상태는 그대로 유지합니다.
- **모드 및 수동 업데이트**: `\` → **Advanced** → **Auto update**(Linux에서는 **Settings → PengVIn → Mods → LeonidaSub**, 또는 `LEONIDASUB_DISABLE_AUTO_UPDATE=1`)에서 `Auto`, `Notify`, `Off`를 전환하거나 언제든 **Check updates**를 실행할 수 있습니다. Wine / Proton, macOS 또는 게임 외부에서는 mods 폴더에서 `leonidasub-pack update`를 실행하세요(Windows는 `update-leonidasub.bat`/설치 프로그램, Linux·macOS는 `install.sh` 재실행 가능).

<details>
<summary><b>런처 패키지(ViceHook 드래그 앤 드롭 / VISE <code>.vmod</code>) 및 <code>leonidasub-pack</code> CLI</b></summary>

- **ViceHook `install.bat`에 드롭**: [`LeonidaSub-vicehook-mod.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vicehook-mod.zip)(`vicemod.json` 형식)을 ViceHook의 `install.bat` 위로 드래그한 뒤 자막 데이터베이스용으로 `leonidasub-pack fetch ./LeonidaSub/db`를 한 번 실행합니다.
- **VISE 가져오기**: [`LeonidaSub-vise.vmod`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vise.vmod)(`vise.vmod.v1` 형식)를 `vise-manage`로 `plugins/`에 설치합니다.
- **수동 Windows ZIP**: [`LeonidaSub-windows-x64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-windows-x64.zip)을 `ViceHook.dll` 옆에 압축 해제하고 `install-subtitles.bat`을 실행합니다(**1** 전체 4채널, **2** 경찰 무전 제외 약 30 MiB). `update-leonidasub.bat`으로 언제든 수동 업데이트할 수 있습니다.
- **`leonidasub-pack` 명령**(전체 플래그는 `--help`로 확인):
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

## 지원 플랫폼 및 런처

대상 게임 실행 파일: **Xbox Series `1.0.2.1`**(`game_scarlett_master.exe`, PE 타임스탬프 `1794606036`, Series X와 Series S 프로필이 동일한 실행 파일 사용).

### 호환 계층 및 런처

| 플랫폼 | 런타임 / 런처 | 자동 감지 경로 | 비고 | 기본 백엔드 | 상태 |
| --- | --- | --- | --- | --- | --- |
| **Windows x64** | **larp (LarpCity)** / **larp-more-better** / **CNF-Larp-Community** | `bin/` 또는 `larp.exe` 옆 `mods/`, `%LOCALAPPDATA%\larp\mods` | 강제 종료하면 다음 실행 시 안전 모드(모드 비활성화)로 진입합니다. 한 번 정상 종료하면 복구됩니다 | `dcomp` (`auto`) | 검증됨 |
| **Windows x64** | **VODKA** / **Vodka-RDNA** | `launcher-config.json` 경로, `%LOCALAPPDATA%\VODKA\mods`, `%APPDATA%\app.vglalala.vodka-rdna\mods` | 업데이트 시 `.off` / `.disabled` 플러그인 상태를 보존합니다 | `dcomp` / `layered` | 검증됨 |
| **Windows x64** | **VIctory** / **VIctory-NVIDIA** / **Bogdy's VIctory** / **foxhound** | `%VICTORY_HOME%\mods`, `%LOCALAPPDATA%\victory\mods`, `victory-*.exe` 옆 `mods/` | DLSS 프레임 생성을 OBS 게임 캡처로 녹화할 때는 `vicehook` + `in_frame=1`로 전환하세요 | `dcomp` (`auto`) | 검증됨 |
| **Windows x64** | **VISE (`letilav0/VISE`)** | runner `.exe` 옆 `plugins/`(`vise_core.dll` 존재 시) | `mods/`에 별도의 `ViceHook.dll`을 넣지 마세요. VISE `0.30.0-compat` 내보내기와 직접 호환됩니다 | `dcomp` / `vicehook` | 지원(피드백 환영) |
| **Windows x64** | **AmericasLauncher** / **VILauncher** | `%LOCALAPPDATA%\AmericasLauncher\config.json` 및 `%APPDATA%\VILauncher\settings.json` 분석 | 관리형 및 로컬 빌드 runner `mods/` 폴더를 모두 탐지합니다 | `dcomp` (`auto`) | 지원(피드백 환영) |
| **Windows x64** | **ReVIctory** / **Nerr** | 게임 폴더 `mods/`, `%LOCALAPPDATA%\revictory\mods`, `larp-nerr.exe` 옆 `mods/` | ReVIctory는 `VICTORY_MODS=1`, Nerr는 **Load local DLL and ASI mods**(`LARP_LOAD_MODS=1`) 필요 | `dcomp` (`auto`) | 지원(피드백 환영) |
| **Windows x64** | **darner** / **Kelvaroq** / **Kovak** / **MiniXS** | `%DARNER_HOME%\mods`, `%LOCALAPPDATA%\darner\mods` 또는 직접 지정 | Kelvaroq는 Mods에서 `ViceHookKelvaroq.dll` 추가 필요; 기본 `CNF-Larp`/`GIMZZY`는 `xinput1_4.dll` 필요 | `dcomp` (`auto`) | 지원(피드백 환영) |
| **Linux / Steam Deck** | **네이티브 `PengVIn 0.3.2`**(RADV / Vulkan) | `~/.config/PengVIn/config.toml`의 `[title].mods` 또는 `~/.local/share/PengVIn/mods/leonidasub/` | 네이티브 `libleonidasub_pengvin.so`(`ABI 1.8`). 설정과 키 바인딩은 `Pause → Settings → PengVIn → Mods` | 네이티브 Vulkan `Overlay` | 지원(피드백 환영) |
| **Linux / Steam Deck** | **Wine / Proton / Gamescope**(Steam, Lutris, Heroic, Bottles, umu) | 각 런처 및 Flatpak Wine 프리픽스 스캔 | 설치 프로그램이 `ViceHook.ini`에 `[overlay] in_frame=1`을 설정해 Wine+DXVK D2D 충돌과 Gamescope 검은 화면을 방지 | `vicehook` (`auto`) | 지원(피드백 환영) |
| **macOS (M1–M5)** | **Florida Driving Sim (FDS)** | `~/Library/Application Support/Florida Driving Sim/mods/LeonidaSub/` | `ViceHook 0.33.0+`(`FdsGetModHostApi` Metal 브리지) 필요; 플러그인 업데이트 후 게임 재시작 필요 | `vicehook` (`auto`) | 지원(피드백 환영) |
| **macOS (M1–M5)** | **WinMac** | `$WINMAC_DIR` 또는 `~/WinMac*/target/*/release/mods/` | `WINMAC_MODS=1`로 실행; 업스트림은 `WINMAC_GPU=d3d12` + `in_frame=1` 필요(`WinMac-flash`는 `metal` 지원) | `vicehook` (`auto`) | 지원(피드백 환영) |

> `ScarlettMac`, `Silvex`(macOS), `Vesper`(Windows)는 현재 공개 플러그인 로더 인터페이스를 제공하지 않습니다.

### 렌더링 백엔드(`\` → Advanced → Renderer에서 실시간 교체 가능)

| 백엔드 | 동작 방식 | 추천 상황 | OBS 게임 캡처 |
| --- | --- | --- | --- |
| **`auto`(기본값)** | 환경에 따라 선택 및 자동 폴백 | 네이티브 Windows는 `dcomp`(필요 시 `single_swapchain → layered → vicehook` 폴백), Wine/Proton·macOS FDS·WinMac은 `vicehook` 자동 선택 | 활성 백엔드 따름 |
| **`dcomp`** | 멀티 레이어 DirectComposition | Windows 11 기본 권장. 머리 위 자막과 스크롤 가사를 전용 144 Hz 레이어로 구동하며 자동/고정 nit HDR 페이퍼 화이트 지원 | 미지원(창/디스플레이 캡처 사용) |
| **`single_swapchain`** | 단일 스왑체인 DirectComposition | 멀티 서피스 하위 레이어 이슈가 있는 GPU 드라이버용 폴백 | 미지원 |
| **`layered`** | Win32 `UpdateLayeredWindow` | DirectComposition 및 DWM Flip 파이프라인을 우회해 드라이버별 오버레이 물빠짐이나 깜빡임 방지 | 미지원 |
| **`vicehook`** | 오프스크린 WIC/D2D + 부분 사각형 텍스처(`createTextureFromPixels` + `releaseTexture`) | 텍스트/스타일 변경 시에만 슬롯을 재생성(대기·이동·페이드 중 업로드 없음). Wine/Proton/Gamescope, macOS Metal, 독점 전체 화면용 | 지원(`ViceHook.ini`에 `in_frame=1` 설정 시) |
| **PengVIn Vulkan**(Linux `.so`) | `cosmic-text` 셰이핑 + `Overlay::canvas_draw` | Windows 폰트 의존성이 없는 Linux `PengVIn` 네이티브 렌더러. 한중일, 태국어, 키릴, 라틴 문자를 선명하게 렌더링 | 지원(게임 Vulkan 프레임 내 합성) |

---

<a id="languages"></a>

## 언어 및 자막 팩

### 15개 UI 및 배차 카드 언어

전체 6페이지 59개 설정, 좌측 상단 배차 카드(목격 상태, 이동 방식, 차량/복장 색상, 차종, 위협 태그, 지원 병력, 주요 경보), 설치 프로그램, 진단 출력이 15개 언어를 지원합니다(기본값은 OS 언어 따름, 패널 첫 행에서 직접 변경 가능):

`English (en)` · `简体中文 (zh-Hans)` · `繁體中文 (zh-Hant)` · `日本語 (ja)` · `한국어 (ko)` · `Русский (ru)` · `Français (fr)` · `Deutsch (de)` · `Italiano (it)` · `Polski (pl)` · `Português - Brasil (pt-BR)` · `Español (es)` · `Español - Latinoamérica (es-419)` · `ไทย (th)` · `Türkçe (tr)`

비중국어 언어를 사용할 때 번역이 없는 채널이나 대사는 영어 원문으로 폴백됩니다(이중 언어 모드에서도 영어가 두 줄 중복되지 않고 한 줄로 합쳐집니다). 배차 카드의 거리명과 차량명은 영문으로 유지됩니다.

### 자막 데이터베이스 및 커뮤니티 팩

업스트림 [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) `SPEC.md v1` 언어 팩(`<db_root>/languages/<locale>/{music,radio,npc,police_unified}.sqlite`) 및 온라인 `index.json` 카탈로그와 호환됩니다:

| 자막 언어 | 태그 | 차량 라디오 (`radio`) | 보행자 (`npc`) | 경찰 무전 (`police`) | 노래 가사 (`music`) | 비고 |
| --- | --- | --- | --- | --- | --- | --- |
| **English (SDH)** | `en` | 33,728행 (100%) | 82,134행 (100%) | 1,114,648행 (100%) | 33,918행 (100%) | 기본 데이터베이스에 4채널 전체 포함 |
| **简体中文** | `zh-Hans` | 33,728행 (100%) | 82,134행 (100%) | 1,114,648행 (100%) | 36,213행 (830곡, 100%) | 4채널 합계 약 1,266,723행; 기본 다운로드 |
| **繁體中文** | `zh-Hant` | 33,728행 (100%) | 82,134행 (100%) | 1,114,648행 (100%) | 36,213행 (830곡, 100%) | 4채널 합계 약 1,266,723행; 설치 시 선택 또는 `leonidasub-pack fetch <db> --lang zh-Hant` |
| **한국어** | `ko` | 33,728행 (100%) | 82,134행 (100%) | 1,114,648행 (100%) | 영어로 폴백 | 3채널 합계 1,230,510행; 설치 시 선택 또는 `leonidasub-pack fetch <db> --lang ko` |
| **Русский** | `ru` | 33,728행 | 81,631행 | 1,114,590행 | 36,213행 | 4채널 합계 1,266,162행; `leonidasub-pack fetch <db> --lang ru`(일부 미번역 줄은 영어로 표시) |
| **사용자 지정 팩** | 임의 BCP-47 | 팩에 따름 | 팩에 따름 | 팩에 따름 | 팩에 따름 | `LeonidaSub/db/languages/<locale>/`에 배치; 누락 줄은 영어로 폴백 |

다른 언어의 번역 팩을 제작 중이라면 로컬에서 `leonidasub-pack verify-pack <dir_or_zip>`으로 SQLite 테이블, `meta` 키, UTF-8 인코딩, 타임스탬프를 검사할 수 있습니다. 자세한 내용은 [CONTRIBUTING.md](../../CONTRIBUTING.md#data-and-translation)를 참조하세요.

---

<a id="controls"></a>

## 조작 및 컨트롤러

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

| 키 / 입력 | 동작 |
| --- | --- |
| `\`(백슬래시) | 6페이지 [게임 내 설정 패널](../settings.md) 열기/닫기(`End` 탭 전환, `PgUp` / `PgDn` 항목 선택, `-` / `=` 조정 또는 바인딩) |
| **컨트롤러 열기 및 탐색** | **`LB + RB + 방향키 아래`**(PS `L1 + R1 + ↓`, **Shortcuts → Gamepad open**에서 프리셋 변경/비활성화 가능)로 언제든 설정 패널을 열거나 닫습니다. 열려 있을 때 `방향키 위/아래` 선택, `방향키 좌/우` 조정, `LB` / `RB` 탭 전환, `A`(×) 확인, `B`(○) 뒤로/닫기이며 닫혀 있을 때는 게임 입력에 전혀 개입하지 않습니다 |
| **PengVIn 메뉴** | 네이티브 Linux `PengVIn`에서는 **Settings → PengVIn → Mods → LeonidaSub**에서도 옵션 및 단축키를 바꿀 수 있습니다 |
| `End` | 4채널 레이아웃 미리보기 전환. 좌클릭 드래그로 자막 창 이동, 우클릭으로 개별 창 초기화, 다시 `End`를 눌러 종료 |
| `;`(세미콜론) | 설치된 자막 언어 순환(`en` 영어 SDH 포함) |
| `Page Up` | 모든 자막 표시/숨기기 |
| `Page Down` | 차량 라디오·보행자·경찰 무전의 번역 단독/이중 언어 모드 전환 |
| `Pause` | 실시간 프로브 스냅샷을 `LeonidaSub.probe.log`에 저장 |
| `Insert` | ViceHook 전체 플러그인 핫 리로드 |

변경 사항은 즉시 적용되며 주석을 지우지 않고 [`LeonidaSub.toml`](../../LeonidaSub.example.toml)에 저장됩니다. `inputOwnerPush` 지원 호스트(`ViceHook 0.21+`)에서는 패널을 열면 입력이 격리되어 뒤쪽 트레이너 메뉴가 함께 조작되지 않습니다.

---

<a id="performance"></a>

## 성능 및 리소스 오버헤드

혼잡한 인파, 수배 5성 추격전, 고속 맵 스트리밍 중에도 부담이 없도록 설계되었습니다. 오디오 폴링은 락 없는 메모리 읽기를 사용하고 수배 레벨 0에서는 전역 음성 스캔을 건너뛰며, 보행자 시야 레이캐스트를 여러 프레임에 분산합니다. 111만 행 통합 음성 인덱스는 가벼운 검색 맵만 RAM에 유지하고(RSS 증가 약 90–110 MiB) 일치하는 SQLite 행만 필요할 때 읽습니다. 아키텍처 상세는 [설계 문서](../design.md)를 확인하세요.

Windows x64 프로세스 내 벤치마크(`cargo test --release --locked -p leonida-probe scanner_poll_cost -- --nocapture`):

| 시나리오 | 중앙값 | P95 | 60 FPS 프레임 비중(16,667 µs) |
| --- | ---: | ---: | ---: |
| 경찰 무전 수신기 가청성 확인만(미바인드) | 0.76 µs | 0.81 µs | < 0.005% |
| 전체 폴링(수배 0성, 활성 수신기 없음) | 1.05 µs | 1.12 µs | < 0.007% |
| 전체 폴링(수배 중, 경찰관 단발 응답) | 1.70 µs | 2.19 µs | 0.01% |
| 전체 폴링(수배 0성, 근처 순찰차/경찰관 공간 수신) | 4.80 µs | 4.86 µs | 0.03% |
| 전체 폴링(128 슬롯 중 보행자 16명 + 타 차량 프론트엔드 + 마지막 슬롯 공간 일치) | 12.03 µs | 12.90 µs | 0.07% |

일반 폴링 주기는 75 ms 이상이며 렌더링 스레드가 144 Hz 머리 추적과 가사 스크롤을 독립적으로 보간합니다.

---

<a id="feedback"></a>

## 테스트 및 버그 제보

주요 Windows 환경은 충분히 검증되었으나 아래 조합의 하드웨어 테스트 데이터가 아직 부족합니다. 해당 환경에서 사용 중이라면 버그 제보뿐 아니라 정상 작동 확인도 환영합니다:

- **Linux / Steam Deck**: 네이티브 `PengVIn 0.3.2`(SteamOS / RADV) 다국어 폰트 선명도와 프레임 페이싱, Proton / GE-Proton + Gamescope 전체 화면 `vicehook`(`in_frame=1`) 안정성.
- **macOS Apple Silicon**: `Florida Driving Sim`(`ViceHook 0.33.0+` Metal 브리지) 및 `WinMac`(`WINMAC_MODS=1`) 배율과 컨트롤러 메뉴 탐색.
- **GPU, 울트라와이드 및 녹화**: AMD RDNA, Intel Arc, 듀얼 GPU 노트북, 21:9 및 32:9 울트라와이드, HDR(RenoDX 포함), DLSS / FSR 프레임 생성, OBS 게임 캡처.
- **기타 런처**: 순수 `VISE`(`plugins/` 구성), `AmericasLauncher`, `VILauncher`, `Kelvaroq`, `ReVIctory`, `Nerr`, `Vodka-RDNA`.

### 진단 정보 내보내기

1. 게임 내에서 `\` → **Advanced** → **Export diagnostics** 선택 후 `=` 키를 누릅니다(게임 외에서는 설치 프로그램 또는 `leonidasub-pack diag` 실행).
2. 플러그인 옆에 `LeonidaSub.diag.txt`가 생성됩니다. 버전, 호스트 계층, 렌더링 백엔드, 언어 팩, 25개 메모리 앵커 상태, 최근 오류가 기록되며 OS 사용자 이름과 개인 경로는 자동으로 익명화됩니다.
3. [GitHub Issue](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose) 또는 [Discussion](https://github.com/Rakanrkk/LeonidaSub/discussions)에 `LeonidaSub.diag.txt`(화면 오류 시 스크린샷 포함)를 첨부하세요.

- 매칭 로직, HUD 개선, 15개 언어 UI 문구 수정 PR을 환영합니다([CONTRIBUTING.md](../../CONTRIBUTING.md)).
- 외부 자막 팩의 번역 오탈자는 업스트림 [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/issues)로 제보해 주세요.

---

<a id="faq"></a>

## FAQ

<details>
<summary><b>1. Windows Defender나 백신이 설치 프로그램 또는 <code>.asi</code>를 차단합니다.</b></summary>

`.asi` 플러그인은 게임 프로세스에 로드되어 오디오 메모리를 읽으므로 서명되지 않은 오픈소스 모드 바이너리는 휴리스틱 경고가 자주 발생합니다. 모든 릴리스는 [GitHub Actions CI](../../.github/workflows/ci.yml)에서 공개 소스로 직접 빌드되고 `SHA256SUMS.txt`가 제공되므로 공식 [GitHub Releases](https://github.com/Rakanrkk/LeonidaSub/releases)에서 받으세요.
</details>

<details>
<summary><b>2. 게임에서 <code>\</code>를 눌러도 반응이 없고 자막이 전혀 나오지 않습니다.</b></summary>

`leonidasub-pack doctor`로 빠르게 점검하거나 아래 4가지 원인을 확인하세요:
1. **`larp` 안전 모드**: 충돌이나 강제 종료 후 `larp`는 다음 실행 시 모든 플러그인을 비활성화합니다. 게임을 한 번 정상 종료한 뒤 다시 실행하세요.
2. **런처 모드 스위치 꺼짐**: `ReVIctory`는 `VICTORY_MODS=1`, `Nerr`는 **Load local DLL and ASI mods**(`LARP_LOAD_MODS=1`), macOS `WinMac`은 `WINMAC_MODS=1`, Linux `PengVIn`은 **Mods**에서 `LeonidaSub` 활성화가 필요합니다.
3. **순수 `VISE` 폴더 위치**: `vise_core.dll`이 있는 경우 `LeonidaSub.asi`는 `plugins/`에 있어야 하며, `mods/` 안에 별도의 `ViceHook.dll`을 넣지 마세요.
4. **비-US 키보드 배열**: 일부 유럽 배열(예: 이탈리아어)에서는 `\`가 `1` 왼쪽에 있어 ViceHook 콘솔 키에 가로채입니다. `LeonidaSub.toml`의 `[hotkeys] panel_vk`를 `0x79`(`F10`)로 설정하세요.
</details>

<details>
<summary><b>3. OBS 게임 캡처에 자막이 나오지 않거나 Steam Deck 게임 모드에서 검은 박스/깜빡임이 보입니다.</b></summary>

1. `\` → **Advanced** → **Renderer**를 `vicehook`으로 변경합니다(Linux 및 macOS에서는 `auto`가 이미 이 백엔드를 선택).
2. `ViceHook.dll` 옆 `ViceHook.ini`에 다음 설정이 있는지 확인하세요:
   ```ini
   [overlay]
   in_frame=1
   ```
   이제 자막이 출력 게임 프레임에 직접 그려져 OBS 게임 캡처, Steam 게임 녹화, Gamescope에 정상적으로 표시됩니다.
</details>

<details>
<summary><b>4. 노래 가사는 나오는데 일부 라디오 DJ 멘트, 뉴스, 광고 자막이 없습니다.</b></summary>

GTA VI는 길이가 같은 광고, 뉴스, 2시간 이상의 토크쇼에 동일한 라디오 스트림을 재사용하므로 구분을 위해 로컬 `audio.rpf` 해시 테이블이 필요합니다. 설치 프로그램과 `leonidasub-pack install / update`가 자동으로 생성하지만 이후 게임 폴더를 옮겼다면 한 번 실행하고 게임을 재시작하세요:
```text
leonidasub-pack index-radio "D:\Games\Example\audio.rpf" "./LeonidaSub/db"
```
</details>

<details>
<summary><b>5. Windows 11 24H2에서 투명 오버레이에 흰색 블록이나 물 빠진 색상이 나타납니다.</b></summary>

`v0.2.8+`에서 듀얼 GPU 크로스 어댑터 합성 및 Windows 자동 색상 관리(ACM) 물빠짐을 수정했습니다. 특정 드라이버에서 여전히 문제가 발생하면 `\` → **Advanced** → **Renderer**를 `layered` 또는 `vicehook`으로 바꾸세요(재시작 없이 즉시 적용).
</details>

---

## 문서

- [게임 내 6페이지 설정 및 구성 레퍼런스](../settings.md) · [简体中文](../settings.zh-CN.md)
- [설치 프로그램, 오프라인 재사용, 복구 및 제거 가이드](../installer.md)
- [아키텍처: 오디오 상태에서 화면 출력까지](../design.md) · [简体中文](../design.zh-CN.md)
- [4채널 재생 매칭 분석](../m0-analysis.en.md) · [简体中文](../m0-analysis.md)
- [Build 1.0.2.1 25개 메모리 앵커 및 오프셋](../m0-offsets.en.md) · [简体中文](../m0-offsets.md)
- [경찰 무전 수신기 검증 및 로그 가이드](../police.en.md) · [简体中文](../police.md)
- [AI 에이전트 헤드리스 설치 가이드 (`llms.txt`)](../../llms.txt)
- [빌드 및 기여 가이드](../../CONTRIBUTING.md) · [简体中文](../../CONTRIBUTING.zh-CN.md)
- [릴리스 검증](../releasing.md) · [로드맵](../../ROADMAP.md) · [변경 내역](../../CHANGELOG.md)

---

## 출처, 라이선스 및 감사 인사

LeonidaSub는 오프라인 싱글 플레이어 스토리 모드 전용이며 [MIT 라이선스](../../LICENSE)로 공개됩니다. **이 저장소에는 게임 바이너리, 오디오, 대사 텍스트, 가사 또는 자막 데이터베이스 파일이 포함되어 있지 않습니다.** 생태계의 각 구성 요소에는 고유한 라이선스가 적용됩니다:

| 구성 요소 | 작성자 / 업스트림 | 라이선스 |
| --- | --- | --- |
| 초기 라디오 및 팟캐스트 자막 데이터 [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) | Richard Lew (`@liusihang`) | 업스트림 참조 |
| 4채널 자막 데이터베이스 릴리스 [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) 및 커뮤니티 번역 [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) | LocalizationPlus 팀(Likely7과 커뮤니티의 [Veyra](https://github.com/Likely7/Veyra-NRVideo) 기반) 및 커뮤니티 번역가 | 소프트웨어 GPL-3.0 / 커뮤니티 번역 CC BY-SA 4.0(본 저장소에서 배포하지 않으며 설치 시 온디맨드 다운로드) |
| 4채널 오버레이 레이아웃 참조 [GameSub Overlay (GSO)](https://github.com/jimokulou2-ops/gamesub-overlay) | `@jimokulou2-ops` | 업스트림 참조 |
| Rust 프로세스 내 프로브, 4백엔드 렌더러, Linux `PengVIn` 플러그인 및 3 OS 설치 프로그램 | LeonidaSub | [MIT](../../LICENSE) |

LeonidaSub는 GSO의 데이터베이스 준비 방식, 이중 언어 표시 및 경찰 패널 레이아웃에서 출발했습니다. 전체 업스트림 버전과 서드파티 의존성 라이선스는 [NOTICE.md](../../NOTICE.md#english)에 정리되어 있습니다.

[ViceHook](https://github.com/0x000NULL/vicehook)의 Ethan Aldrich, [GTA VI NativeDB](https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md)(CC BY 4.0)의 ScriptHook VI 기여자분들, `pengvin-mod`(MIT) 제작자분들, 가사 타이포그래피를 도와주신 `@zeke-chin`, 커뮤니티 번역 프로젝트 참여자 여러분, 그리고 버그 수정과 진단을 도와주신 `@life2015`, `@rimu2222`, `@3035444613a-cmyk`, `@macjasontk`, `@hl1944059072-stack`님께 감사드립니다.

[빌드 및 기여](../../CONTRIBUTING.md) · [아키텍처](../design.md) · [로드맵](../../ROADMAP.md) · [보안](../../SECURITY.md)
