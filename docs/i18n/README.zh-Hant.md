<div align="center">

<img src="../assets/cover.svg" alt="LeonidaSub" width="100%">

<br/>

<a href="../../README.md">English</a> &nbsp;&middot;&nbsp;
<a href="../../README.zh-CN.md">简体中文</a> &nbsp;&middot;&nbsp;
<b>繁體中文</b> &nbsp;&middot;&nbsp;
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

<a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe"><b>下載 Windows 安裝程式</b></a> &nbsp;&middot;&nbsp;
<a href="#install">安裝</a> &nbsp;&middot;&nbsp;
<a href="#auto-update">自動更新</a> &nbsp;&middot;&nbsp;
<a href="#supported-platforms">支援平台</a> &nbsp;&middot;&nbsp;
<a href="#languages">語言與字幕</a> &nbsp;&middot;&nbsp;
<a href="#controls">按鍵與手把</a> &nbsp;&middot;&nbsp;
<a href="#performance">效能開銷</a> &nbsp;&middot;&nbsp;
<a href="#feedback">實測回報</a> &nbsp;&middot;&nbsp;
<a href="#faq">常見問題</a>

</div>

---

> **[v1.2.3](https://github.com/Rakanrkk/LeonidaSub/releases/tag/v1.2.3)** — 修復電台／警用無線電間隙中 DLSS 5 Frame Generation 下的 `DComp` 閃爍，以及原生啟動器上的 `vicehook` / `single_swapchain` / `layered` 閃退（WARP `layered` 回退、`DComp <-> SingleSwapchain` 原地切換、紋理延遲釋放與 DLSS FG `presentRegister` 繞過），並改善頭頂字幕穩定度與 24 cm 穩定排序、`GET_GAME_TIMER` 暫停連續性及原生啟動器偵測。[版面設定](../settings.zh-CN.md#布局)

GTA VI 原版只替主線劇情和過場動畫配了字幕——開車時電台主持人的閒聊與新聞插播、數百首歌曲的歌詞、街邊路人擦肩而過的對話，還有追捕時警用無線電裡的調度播報，遊戲裡原本都沒有字幕。

**LeonidaSub** 直接在遊戲行程內讀取目前播放的音訊狀態與說話者位置，將這四路即時字幕連同一塊簡潔的左上角警情卡片補齊到畫面上。支援 **Windows x64**、**Linux / Steam Deck**（原生 `PengVIn` 外掛與 Wine / Proton）以及 **macOS Apple Silicon**（僅供離線單人模式使用，目標版本 `1.0.2.1`，PE 時間戳記 `1794606036`）。

<p align="center">
  <img src="../assets/overview-zh.png" alt="" width="100%">
</p>

![](../assets/pedestrians.jpg)

<table>
  <tr>
    <td width="50%"><img src="../assets/crowd.jpg" alt=""></td>
    <td width="50%"><img src="../assets/dispatch.png" alt=""></td>
  </tr>
</table>

https://github.com/user-attachments/assets/746176ee-dc66-49d2-8178-fb070ba08f34

| 頻道 | 畫面表現 |
| --- | --- |
| **路人頭頂對話** | 以 144 Hz 平滑跟隨說話者頭部移動，走遠後自然縮小淡出；多人同時開口會自動錯開位置，避開準星與底部劇情對白，隔牆或視線受阻時可自動隱藏 |
| **車載電台** | 主持人串場、新聞、訪談與廣告置中顯示在原生對白上方；透過本地 `audio.rpf` 錄音指紋索引區分時長相近的廣告與超過 2 小時的電台長節目 |
| **警用無線電 + 警情卡** | 調度字幕置中顯示在原生對白下方。預設僅在有星追捕、閃星搜尋，或無星但乘坐在警車內、走近執勤警車／警員可聽範圍內時才會出字，平時在室內或一般街道保持靜默。左上角警情卡即時整理目擊位置、車輛特徵、嫌疑人衣著與增援動向，撤回通報時局部清除，消星後自動收合 |
| **右側捲動歌詞** | 電台播歌時在畫面右側突顯目前唱句並平滑捲動，可單顯原文、譯文或雙語對照，亦可開關曲名歌手資訊卡 |

暫停遊戲、切換視窗或進入劇情過場時字幕自動收合，切換至電影視角（Cinematic Camera）時照常顯示。

---

<a id="install"></a>

## 安裝與自動更新

### Windows 圖形安裝程式

1. 安裝好 [ViceHook](https://github.com/0x000NULL/vicehook)（或 [VISE](https://github.com/letilav0/VISE)）並關閉遊戲，下載執行 [**LeonidaSub-Setup-windows-x64.exe**](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe)（[SHA-256 校驗值與發行說明](https://github.com/Rakanrkk/LeonidaSub/releases/latest)）。
2. 安裝程式會自動偵測本機啟動器與 `mods/` 資料夾（純 VISE 環境會指向 `plugins/`）。選擇字幕語言後點擊 **安裝**，安裝程式會優先複用本機既有的字幕資料庫；缺少時會自動分段下載並校驗（基準庫下載約 165 MiB，解壓縮後約佔 3 GiB），同時取得所選社群語言包並建立本地 `audio.rpf` 電台索引。
3. 進入遊戲後按 `End` 可預覽四路字幕版面（再按一次關閉），按 `\` 開啟 6 頁設定面板（共 59 項）。

> **離線與不穩定網路複用**：連線品質不佳時，可先將上游字幕 ZIP 保留原檔名放在安裝程式同資料夾，安裝程式會直接校驗複用本地檔案、只補齊缺少的區段（詳見[安裝指南](../installer.md#slow-or-interrupted-connections)）。

### Linux / Steam Deck（原生 `PengVIn` 與 Wine / Proton）

原生 Linux 工具與外掛於 Ubuntu 24.04（glibc 2.39）測試。若 v1.0.1 無法載入並提示缺少 `GLIBC_2.43`，請重新執行安裝指令碼原地升級。

在終端機執行一行指令即可（自動核對 `SHA256SUMS.txt` 並呼叫原生 Linux 安裝程式，不需透過 Wine 執行安裝程式）：

```bash
curl -fsSL https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/install.sh | sh
```

- 自動偵測原生 **`PengVIn 0.3.2`**（讀取 `~/.config/PengVIn/config.toml`，部署 `leonidasub/mod.toml` + `libleonidasub_pengvin.so` 並啟用 `.pengvin/state.toml`）以及 **Steam Proton、Flatpak、Lutris、Heroic、Bottles、umu 與 AmericasLauncher** 等 Wine 前綴（部署 `LeonidaSub.asi` 並在 `ViceHook.ini` 設定 `[overlay] in_frame=1`）。
- 多個前綴共用同一份字幕資料庫，不重複佔用空間；無互動或指定目錄安裝可追加 `-- -s -- --yes --lang zh-Hans` 或 `-- -s -- --yes --mods-folder <路徑> --json`。

### macOS Apple Silicon（`Florida Driving Sim` 與 `WinMac`）

在終端機執行上方同一條 `install.sh` 指令，或下載 [`LeonidaSub-macos-arm64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-macos-arm64.zip)，解壓縮後雙擊 **`Install LeonidaSub.command`** 依引導完成安裝。

### 交給 AI 程式開發助理自動安裝

如果你使用 Claude Code、Codex、Antigravity、Cursor 或 OpenCode，把下面這句發給它即可——它會依照 [`llms.txt`](../../llms.txt) 自動尋找啟動器目錄、部署外掛、下載字幕庫並執行 `doctor --json` 完成驗證：

```text
Install or update LeonidaSub for my GTA VI setup by following https://raw.githubusercontent.com/Rakanrkk/LeonidaSub/main/llms.txt and verify it with leonidasub-pack doctor --json.
```

<a id="auto-update"></a>

### 自動更新

- **背景靜默檢查與熱替換**：Windows（`.asi`）與 Linux 原生 `PengVIn`（`.so`）預設會在啟動遊戲後於背景檢查 GitHub 最新發行版（每 6 小時最多檢查一次，不拖慢啟動速度），核對 `SHA256SUMS.txt` 後在遊戲執行期間直接完成程式檔案替換並顯示遊戲內提示，按 `Insert` 重載外掛或下次啟動遊戲即生效。
- **社群語言包同步與設定保留**：檢查更新時也會一併比對並更新已安裝的社群翻譯包（如 `zh-Hans`、`zh-Hant`、`ko`、`ru` 等），同時完整保留你的 `LeonidaSub.toml`、基準 `db/` 以及啟動器裡設定的 `.off` / `.disabled` 停用狀態。
- **模式切換與手動更新**：可在遊戲內按 `\` → **進階** → **自動更新**（Linux 原生 `PengVIn` 下也可在 **Settings → PengVIn → Mods → LeonidaSub**）切換為 `自動`、`僅提示` 或 `關閉`（也可設定環境變數 `LEONIDASUB_DISABLE_AUTO_UPDATE=1`），或隨時點擊 **檢查更新**。Wine / Proton、macOS 及遊戲外環境可隨時在外掛目錄執行 `leonidasub-pack update`（Windows 下也可執行 `update-leonidasub.bat` 或新版安裝程式，Linux / macOS 也可重新執行 `install.sh`）。

<details>
<summary><b>啟動器標準包（ViceHook 拖放包 / VISE <code>.vmod</code>）與命令列工具 <code>leonidasub-pack</code></b></summary>

- **拖入 ViceHook `install.bat`**：將 [`LeonidaSub-vicehook-mod.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vicehook-mod.zip)（`vicemod.json` 格式）直接拖放至 ViceHook 的 `install.bat`，再執行一次 `leonidasub-pack fetch ./LeonidaSub/db` 下載字幕資料庫。
- **匯入 VISE**：下載 [`LeonidaSub-vise.vmod`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vise.vmod)（`vise.vmod.v1` 格式），透過 `vise-manage` 安裝至 `plugins/`。
- **手動解壓縮 Windows ZIP**：將 [`LeonidaSub-windows-x64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-windows-x64.zip) 解壓縮至 `ViceHook.dll` 旁邊，執行 `install-subtitles.bat`（選 `1` 安裝完整四路，選 `2` 跳過警頻僅約 30 MiB），日後也可執行 `update-leonidasub.bat` 手動更新。
- **`leonidasub-pack` 常用指令**（加上 `--help` 查看完整參數）：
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

## 支援平台與啟動器

目標遊戲主程式：**Xbox Series `1.0.2.1`**（`game_scarlett_master.exe`，PE 時間戳記 `1794606036`，Series X 與 Series S 設定檔共用同一主程式）。

### 相容層與啟動器

| 平台 | 執行環境 / 啟動器 | 自動偵測路徑 | 備註 | 預設後端 | 狀態 |
| --- | --- | --- | --- | --- | --- |
| **Windows x64** | **larp (LarpCity)** / **larp-more-better** / **CNF-Larp-Community** | `bin/` 上層或 `larp.exe` 同層 `mods/`、`%LOCALAPPDATA%\larp\mods` | 遊戲被強制關閉後，下次啟動會進入 Safe Mode（停用所有模組）；正常退出重開一次即可恢復 | `dcomp` (`auto`) | 已驗證 |
| **Windows x64** | **VODKA** / **Vodka-RDNA** | `launcher-config.json` 目錄、`%LOCALAPPDATA%\VODKA\mods`、`%APPDATA%\app.vglalala.vodka-rdna\mods` | 更新時會保留啟動器中設定的 `.off` / `.disabled` 停用狀態 | `dcomp` / `layered` | 已驗證 |
| **Windows x64** | **VIctory** / **VIctory-NVIDIA** / **Bogdy's VIctory** / **foxhound** | `%VICTORY_HOME%\mods`、`%LOCALAPPDATA%\victory\mods`、`victory-*.exe` 同層 `mods/` | 開啟 DLSS 幀生成並使用 OBS 遊戲擷取錄影時，可切換至 `vicehook` + `in_frame=1` | `dcomp` (`auto`) | 已驗證 |
| **Windows x64** | **VISE (`letilav0/VISE`)** | Runner 同層 `plugins/`（偵測到 `vise_core.dll` 時自動選用） | 請勿在 `mods/` 中重複放置 `ViceHook.dll`；直接支援 VISE `0.30.0-compat` 匯出介面 | `dcomp` / `vicehook` | 已支援，歡迎回報 |
| **Windows x64** | **AmericasLauncher** / **VILauncher** | 解析 `%LOCALAPPDATA%\AmericasLauncher\config.json` 與 `%APPDATA%\VILauncher\settings.json` | 可定位託管目錄與本地編譯 Runner 的 `mods/` 資料夾 | `dcomp` (`auto`) | 已支援，歡迎回報 |
| **Windows x64** | **ReVIctory** / **Nerr** | 遊戲目錄 `mods/`、`%LOCALAPPDATA%\revictory\mods`、`larp-nerr.exe` 同層 `mods/` | ReVIctory 需加上 `VICTORY_MODS=1`；Nerr 需啟用 **Load local DLL and ASI mods**（`LARP_LOAD_MODS=1`） | `dcomp` (`auto`) | 已支援，歡迎回報 |
| **Windows x64** | **darner** / **Kelvaroq** / **Kovak** / **MiniXS** | `%DARNER_HOME%\mods`、`%LOCALAPPDATA%\darner\mods` 或手動指定路徑 | Kelvaroq 需於 Mods 頁面加入 `ViceHookKelvaroq.dll`；原版 `CNF-Larp`/`GIMZZY` 需 `xinput1_4.dll` | `dcomp` (`auto`) | 已支援，歡迎回報 |
| **Linux / Steam Deck** | **原生 `PengVIn 0.3.2`**（RADV / Vulkan） | `~/.config/PengVIn/config.toml` 的 `[title].mods` 或 `~/.local/share/PengVIn/mods/leonidasub/` | 原生載入 `libleonidasub_pengvin.so`（`ABI 1.8`）；設定與熱鍵位於 `Pause → Settings → PengVIn → Mods` | 原生 Vulkan `Overlay` | 已支援，歡迎回報 |
| **Linux / Steam Deck** | **Wine / Proton / Gamescope**（Steam、Lutris、Heroic、Bottles、umu） | 自動掃描各啟動器與 Flatpak 的 Wine Prefix 目錄 | 安裝程式會自動在 `ViceHook.ini` 寫入 `[overlay] in_frame=1`，避開 Wine+DXVK D2D 當機與 Gamescope 黑視窗 | `vicehook` (`auto`) | 已支援，歡迎回報 |
| **macOS (M1–M5)** | **Florida Driving Sim (FDS)** | `~/Library/Application Support/Florida Driving Sim/mods/LeonidaSub/` | 需 `ViceHook 0.33.0+`（透過 `FdsGetModHostApi` Metal 橋接）；更新外掛後請重新啟動遊戲 | `vicehook` (`auto`) | 已支援，歡迎回報 |
| **macOS (M1–M5)** | **WinMac** | `$WINMAC_DIR` 或 `~/WinMac*/target/*/release/mods/` | 啟動需帶 `WINMAC_MODS=1`；上游原版需 `WINMAC_GPU=d3d12` + `in_frame=1`（`WinMac-flash` 支援 `metal`） | `vicehook` (`auto`) | 已支援，歡迎回報 |

> `ScarlettMac`、`Silvex`（macOS）與 `Vesper`（Windows）目前尚未公開外掛載入介面。

### 渲染後端（遊戲內 `\` → 進階 → 渲染後端可即時熱切換）

| 後端 | 運作方式 | 適用情境 | OBS 遊戲擷取 |
| --- | --- | --- | --- |
| **`auto`（預設）** | 依環境自動選擇並逐級回退 | 原生 Windows 預設使用 `dcomp`（異常時依序回退 `single_swapchain → layered → vicehook`）；Wine/Proton、macOS FDS 與 WinMac 自動選用 `vicehook` | 隨實際作用後端 |
| **`dcomp`** | 多圖層 DirectComposition | Windows 11 日常首選；路人頭頂與捲動歌詞使用獨立 144 Hz 圖層，支援 HDR 紙白亮度自動跟隨或固定尼特值 | 否（請用視窗／顯示器擷取） |
| **`single_swapchain`** | 單交換鏈 DirectComposition | 供多子圖層支援異常的顯示卡驅動程式備用 | 否 |
| **`layered`** | Win32 `UpdateLayeredWindow` | 繞過 DirectComposition 與 DWM Flip 管線，避開特定驅動造成的疊層泛白或閃爍 | 否 |
| **`vicehook`** | 離屏 WIC/D2D + 局部矩形紋理（`createTextureFromPixels` + `releaseTexture`） | 僅在文字或樣式變更時重建槽位（靜止、移動與淡入淡出零上傳）；專為 Wine/Proton/Gamescope、macOS Metal 與獨占全螢幕設計 | 是（在 `ViceHook.ini` 設定 `in_frame=1` 時） |
| **PengVIn Vulkan**（Linux `.so`） | `cosmic-text` 排版 + `Overlay::canvas_draw` | Linux 原生 `PengVIn` 渲染器，零 Windows 字型依賴；支援中日韓、泰文、西里爾與拉丁文字描邊繪製 | 是（直接合成於遊戲 Vulkan 畫面中） |

---

<a id="languages"></a>

## 多語言介面與字幕包

### 15 種介面與警情卡語言

全部 6 頁設定面板（59 項）、左上角警情卡（目擊狀態、移動方式、車輛與衣著顏色、車型分類、威脅標籤、增援單位與重大警報）、安裝程式對話框與診斷工具內建 15 種語言（預設跟隨作業系統語言，亦可於面板首行手動切換）：

`English (en)` · `简体中文 (zh-Hans)` · `繁體中文 (zh-Hant)` · `日本語 (ja)` · `한국어 (ko)` · `Русский (ru)` · `Français (fr)` · `Deutsch (de)` · `Italiano (it)` · `Polski (pl)` · `Português - Brasil (pt-BR)` · `Español (es)` · `Español - Latinoamérica (es-419)` · `ไทย (th)` · `Türkçe (tr)`

使用非中文語言時，任何缺少翻譯的頻道或單句都會自動後備顯示英文原文（雙語模式下自動合併為單行，不會上下重複兩行英文）；警情卡上的街道與車輛名稱保留英文。

### 字幕資料庫與社群語言包

相容於上游 [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) `SPEC.md v1` 語言包結構（`<db_root>/languages/<locale>/{music,radio,npc,police_unified}.sqlite`）與線上 `index.json` 目錄：

| 字幕語言 | 代碼 | 車載電台 (`radio`) | 路人對話 (`npc`) | 警用無線電 (`police`) | 歌曲歌詞 (`music`) | 說明 |
| --- | --- | --- | --- | --- | --- | --- |
| **English (SDH)** | `en` | 33,728 條 (100%) | 82,134 條 (100%) | 1,114,648 條 (100%) | 33,918 條 (100%) | 基準資料庫內建完整四路英文原文字幕 |
| **简体中文** | `zh-Hans` | 33,728 條 (100%) | 82,134 條 (100%) | 1,114,648 條 (100%) | 36,213 條 (830 首, 100%) | 4 路合計約 1,266,723 條；安裝程式預設下載 |
| **繁體中文** | `zh-Hant` | 33,728 條 (100%) | 82,134 條 (100%) | 1,114,648 條 (100%) | 36,213 條 (830 首, 100%) | 4 路合計約 1,266,723 條；可在安裝程式選擇，或執行 `leonidasub-pack fetch <db> --lang zh-Hant` |
| **한국어（韓語）** | `ko` | 33,728 條 (100%) | 82,134 條 (100%) | 1,114,648 條 (100%) | 後備為英文原文 | 3 路合計 1,230,510 條；可在安裝程式選擇，或執行 `leonidasub-pack fetch <db> --lang ko` |
| **Русский（俄語）** | `ru` | 33,728 條 | 81,631 條 | 1,114,590 條 | 36,213 條 | 4 路合計 1,266,162 條；執行 `leonidasub-pack fetch <db> --lang ru`（少量未譯項自動回退英文原文） |
| **自訂語言包** | 任意 BCP-47 | 視語言包而定 | 視語言包而定 | 視語言包而定 | 視語言包而定 | 放入 `LeonidaSub/db/languages/<locale>/` 即可自動識別，缺少的句子後備顯示英文 |

正在製作其他語言的翻譯包嗎？可於本地執行 `leonidasub-pack verify-pack <dir_or_zip>` 檢查 SQLite 資料表、`meta` 欄位、UTF-8 編碼與時間戳記——詳見 [CONTRIBUTING.zh-CN.md](../../CONTRIBUTING.zh-CN.md#数据与翻译)。

---

<a id="controls"></a>

## 按鍵與手把

<table>
  <tr>
    <td width="50%"><img src="../assets/settings-zh-Hans-subtitles.png" alt=""></td>
    <td width="50%"><img src="../assets/settings-zh-Hans-appearance.png" alt=""></td>
  </tr>
  <tr>
    <td width="50%"><img src="../assets/settings-zh-Hans-police.png" alt=""></td>
    <td width="50%"><img src="../assets/settings-zh-Hans-advanced.png" alt=""></td>
  </tr>
</table>

| 按鍵 / 輸入 | 功能 |
| --- | --- |
| `\`（反斜線） | 開啟或關閉 6 頁[遊戲內設定面板](../settings.zh-CN.md)（`End` 切換分頁、`PgUp` / `PgDn` 選擇項目、`-` / `=` 調整數值或綁定按鍵） |
| **手把開啟與操作** | **`LB + RB + 方向鍵下`**（PS `L1 + R1 + ↓`，「雙肩鍵 + 下／字幕區」；可於 **快捷鍵 → 手把開關面板** 更換預設或停用）隨時開啟或關閉設定面板；開啟期間使用 `方向鍵上/下` 選擇、`方向鍵左/右` 調整、`LB` / `RB` 切換分頁、`A`（×）確認、`B`（○）返回或關閉；面板關閉時完全不攔截任何手把輸入 |
| **PengVIn 選單整合** | 在 Linux 原生 `PengVIn` 環境下，亦可直接於 **Settings → PengVIn → Mods → LeonidaSub** 調整選項與熱鍵 |
| `End` | 切換四路字幕版面預覽。左鍵拖曳移動字幕框，右鍵單框復位，再按 `End` 退出 |
| `;`（分號） | 循環切換已安裝的字幕語言（含 `en` 英文 SDH） |
| `Page Up` | 顯示或隱藏所有字幕 |
| `Page Down` | 將車載電台、路人對話與警頻切換於「僅譯文」與「雙語」之間 |
| `Pause` | 將即時探測快照寫入 `LeonidaSub.probe.log` |
| `Insert` | ViceHook 熱重載所有外掛 |

所有變更立即生效並寫回 [`LeonidaSub.toml`](../../LeonidaSub.example.toml)，不會移除原有的註解。在支援 `inputOwnerPush` 的宿主（`ViceHook 0.21+`）上，開啟面板時會隔離輸入，避免操作同時觸發背景中的其他修改器選單。

---

<a id="performance"></a>

## 效能與資源開銷

專為人潮擁擠、五星追捕與高速跨區載入設計：音訊輪詢採用無鎖記憶體讀取，零星時跳過全域語音掃描，並將路人視線遮擋射線分散至多個畫格；111 萬條統一語音索引只在記憶體中保留精簡查詢表（RSS 增量約 90–110 MiB），命中時才隨需讀取 SQLite 資料列。架構細節詳見[架構設計](../design.zh-CN.md)。

Windows x64 同行程基準測試（`cargo test --release --locked -p leonida-probe scanner_poll_cost -- --nocapture`）：

| 測試情境 | 中位數 | P95 | 佔 60 FPS 單畫格比例（16,667 µs） |
| --- | ---: | ---: | ---: |
| 僅檢查警頻接收器可聽性（未綁定） | 0.76 µs | 0.81 µs | < 0.005% |
| 完整輪詢（0 星，無活躍接收器） | 1.05 µs | 1.12 µs | < 0.007% |
| 完整輪詢（通緝中，警員單發回覆） | 1.70 µs | 2.19 µs | 0.01% |
| 完整輪詢（0 星，附近警車／警員空間接收） | 4.80 µs | 4.86 µs | 0.03% |
| 完整輪詢（128 槽含 16 名行人 + 異車前台 + 末槽空間命中） | 12.03 µs | 12.90 µs | 0.07% |

常規輪詢間隔不低於 75 ms，渲染執行緒則獨立以 144 Hz 插值更新頭部跟隨與歌詞捲動。

---

<a id="feedback"></a>

## 實測招募與問題回報

主流 Windows 環境皆已完成充分測試，下列組合的硬體覆蓋率仍有限——若你正在使用以下環境，無論遇到錯誤或運作正常都歡迎回報：

- **Linux / Steam Deck**：原生 `PengVIn 0.3.2`（SteamOS / RADV）下的多語文字清晰度與畫格節奏；Proton / GE-Proton + Gamescope 全螢幕搭配 `vicehook`（`in_frame=1`）的穩定度。
- **macOS Apple Silicon**：`Florida Driving Sim`（`ViceHook 0.33.0+` Metal 橋接）與 `WinMac`（`WINMAC_MODS=1`）的縮放比例與手把選單操作。
- **顯示卡、超寬螢幕與錄影**：AMD RDNA、Intel Arc、雙顯卡筆電、21:9 與 32:9 超寬螢幕比例、HDR（含 RenoDX）、DLSS / FSR 幀生成，以及 OBS 遊戲擷取。
- **其他啟動器**：純 `VISE`（`plugins/` 配置）、`AmericasLauncher`、`VILauncher`、`Kelvaroq`、`ReVIctory`、`Nerr` 與 `Vodka-RDNA`。

### 匯出診斷資訊

1. 在遊戲內按 `\` → **進階** → 選擇 **匯出診斷資訊** 並按 `=`（也可於遊戲外執行安裝程式或 `leonidasub-pack diag`）。
2. 這會在外掛旁產生 `LeonidaSub.diag.txt`，記錄版本、宿主相容層、渲染後端、語言包狀態、全部 25 個記憶體錨點狀態以及近期錯誤，同時自動遮罩作業系統使用者名稱與個人路徑。
3. 將 `LeonidaSub.diag.txt`（若為畫面問題請附截圖）附加至 [GitHub Issue](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose) 或 [Discussion](https://github.com/Rakanrkk/LeonidaSub/discussions)。

- 歡迎對比對邏輯、HUD 微調與任何一種介面語言的文案提交 Pull Request——詳見 [CONTRIBUTING.zh-CN.md](../../CONTRIBUTING.zh-CN.md)。
- 外部字幕包內的翻譯錯字請回報至上游 [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/issues)。

---

<a id="faq"></a>

## 常見問題

<details>
<summary><b>1. Windows Defender 或防毒軟體將安裝程式或 <code>.asi</code> 標記為威脅？</b></summary>

`.asi` 外掛需要載入遊戲行程並讀取音訊記憶體，未進行商業簽章的開源模組二進位檔很容易觸發啟發式警告。每次發行都直接由 [GitHub Actions CI](../../.github/workflows/ci.yml) 從公開原始碼建置並附帶 `SHA256SUMS.txt`——請務必從官方 [GitHub Releases](https://github.com/Rakanrkk/LeonidaSub/releases) 下載。
</details>

<details>
<summary><b>2. 在遊戲內按 <code>\</code> 沒有反應，也完全沒有字幕？</b></summary>

可先執行 `leonidasub-pack doctor` 快速檢查，或依下列四個常見原因排查：
1. **`larp` 安全模式**：當機或強制關閉後，`larp` 會在下次啟動時停用所有外掛。請正常退出遊戲一次再重新啟動。
2. **啟動器模組開關未啟用**：`ReVIctory` 需要 `VICTORY_MODS=1`；`Nerr` 需要 **Load local DLL and ASI mods**（`LARP_LOAD_MODS=1`）；macOS `WinMac` 需要 `WINMAC_MODS=1`；Linux `PengVIn` 需要在 **Mods** 頁面啟用 `LeonidaSub`。
3. **純 `VISE` 資料夾位置錯誤**：目錄中存在 `vise_core.dll` 時，`LeonidaSub.asi` 必須放在 `plugins/`——請勿在 `mods/` 內另行放入 `ViceHook.dll`。
4. **非美式鍵盤配置**：部分歐洲鍵盤配置（例如義大利語）的 `\` 位於 `1` 的左側，會被 ViceHook 主控台按鍵攔截。請在 `LeonidaSub.toml` 中將 `[hotkeys] panel_vk` 設為 `0x79`（`F10`）。
</details>

<details>
<summary><b>3. OBS 遊戲擷取沒有字幕，或 Steam Deck 遊戲模式出現黑塊／閃爍？</b></summary>

1. 按 `\` → **進階** → 將 **渲染後端** 設為 `vicehook`（Linux 與 macOS 下的 `auto` 已預設選用此後端）。
2. 確認 `ViceHook.dll` 旁的 `ViceHook.ini` 包含以下設定：
   ```ini
   [overlay]
   in_frame=1
   ```
   開啟後字幕會直接繪製至呈現的遊戲畫格中，讓 OBS 遊戲擷取、Steam 遊戲錄製與 Gamescope 皆可原生擷取。
</details>

<details>
<summary><b>4. 歌曲有歌詞，但部分電台 DJ 串場、新聞或廣告沒有字幕？</b></summary>

GTA VI 會在時長相同的廣告、新聞與超過 2 小時的談話性節目間重複使用相同的電台串流，因此 LeonidaSub 需要建立本地 `audio.rpf` 的雜湊表才能區分。安裝程式與 `leonidasub-pack install / update` 會自動建立此索引；若之後移動過遊戲資料夾，請手動執行一次並重啟遊戲：
```text
leonidasub-pack index-radio "D:\Games\Example\audio.rpf" "./LeonidaSub/db"
```
</details>

<details>
<summary><b>5. 在 Windows 11 24H2 上透明疊層出現白塊或顏色泛白？</b></summary>

`v0.2.8+` 已修復雙顯卡跨介面卡合成與 Windows 自動色彩管理（ACM）泛白問題。若特定驅動程式仍有異常，請按 `\` → **進階** → 將 **渲染後端** 切換為 `layered` 或 `vicehook`（無需重啟立即生效）。
</details>

---

## 說明文件

- [遊戲內 6 頁設定與組態參考](../settings.zh-CN.md) · [English](../settings.md)
- [安裝程式、離線複用、修復與移除指南](../installer.md)
- [架構設計：從音訊狀態到畫面呈現](../design.zh-CN.md) · [English](../design.md)
- [四路播放比對分析](../m0-analysis.md) · [English](../m0-analysis.en.md)
- [Build 1.0.2.1 25 個記憶體錨點與偏移量](../m0-offsets.md) · [English](../m0-offsets.en.md)
- [警頻接收器驗證與日誌指南](../police.md) · [English](../police.en.md)
- [AI 助理無互動安裝指南 (`llms.txt`)](../../llms.txt)
- [建置與貢獻指南](../../CONTRIBUTING.zh-CN.md) · [English](../../CONTRIBUTING.md)
- [發布驗證](../releasing.zh-CN.md) · [路線圖](../../ROADMAP.md) · [更新紀錄](../../CHANGELOG.md)

---

## 來源、授權與致謝

LeonidaSub 僅供離線單人故事模式使用，以 [MIT 授權條款](../../LICENSE) 開源。**本儲存庫不包含任何遊戲二進位檔、音訊、對白文字、歌詞或字幕資料庫檔案**；生態系各元件均適用各自授權：

| 元件 | 作者 / 上游 | 授權條款 |
| --- | --- | --- |
| 早期電台與 Podcast 字幕資料 [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) | Richard Lew (`@liusihang`) | 見上游專案 |
| 四路字幕資料庫發行 [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) 與社群翻譯 [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) | LocalizationPlus 團隊（基於 Likely7 與社群打造的 [Veyra](https://github.com/Likely7/Veyra-NRVideo)）及社群譯者 | 軟體 GPL-3.0 / 社群翻譯 CC BY-SA 4.0；不隨本儲存庫散布，於安裝時按需下載 |
| 四路疊層版面參考 [GameSub Overlay (GSO)](https://github.com/jimokulou2-ops/gamesub-overlay) | `@jimokulou2-ops` | 見上游專案 |
| Rust 行程內探測器、4 後端渲染器、Linux `PengVIn` 外掛與 3 平台安裝程式 | LeonidaSub | [MIT](../../LICENSE) |

LeonidaSub 初期參考自 GSO 的資料庫準備、雙語顯示與警情面板配置。完整上游版本與第三方相依授權清單詳見 [NOTICE.md](../../NOTICE.md#简体中文)。

感謝 Ethan Aldrich 開發 [ViceHook](https://github.com/0x000NULL/vicehook)、維護 [GTA VI NativeDB](https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md)（CC BY 4.0）的 ScriptHook VI 貢獻者、`pengvin-mod`（MIT）作者、負責歌詞排版的 `@zeke-chin`、社群翻譯專案的所有成員，以及協助錯誤修復與診斷的 `@life2015`、`@rimu2222`、`@3035444613a-cmyk`、`@macjasontk` 與 `@hl1944059072-stack`。

[建置與貢獻](../../CONTRIBUTING.zh-CN.md) · [架構設計](../design.zh-CN.md) · [路線圖](../../ROADMAP.md) · [安全性](../../SECURITY.md#中文)
