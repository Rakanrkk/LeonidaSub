<div align="center">

<img src="docs/assets/cover.svg" alt="LeonidaSub" width="100%">

<br/>

<b>简体中文</b> &nbsp;&middot;&nbsp; <a href="README.en.md">English</a>

<br/>

<a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest"><img alt="最新发行版" src="https://img.shields.io/github/v/release/Rakanrkk/LeonidaSub?style=flat-square&amp;color=ce5578&amp;label=Release"></a>
<a href="https://github.com/Rakanrkk/LeonidaSub/releases"><img alt="总下载量" src="https://img.shields.io/github/downloads/Rakanrkk/LeonidaSub/total?style=flat-square&amp;color=2ab7a9&amp;label=Downloads"></a>
<a href="https://github.com/Rakanrkk/LeonidaSub/actions/workflows/ci.yml"><img alt="三端构建状态" src="https://img.shields.io/github/actions/workflow/status/Rakanrkk/LeonidaSub/ci.yml?branch=main&amp;style=flat-square&amp;label=Win%20%7C%20Linux%20%7C%20macOS%20CI"></a>
<img alt="GTA VI 1.0.2.1" src="https://img.shields.io/badge/GTA%20VI-1.0.2.1%20(1794606036)-3c3c3c?style=flat-square">
<img alt="四路 126 万条字幕" src="https://img.shields.io/badge/Cues-1.26M%2B%20%C2%B7%204%20Channels-0ea5e9?style=flat-square">
<img alt="15 国语言与英文 SDH" src="https://img.shields.io/badge/i18n-15%20UI%20Languages%20%2B%20English%20SDH-6366f1?style=flat-square">
<a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/License-MIT-10b981?style=flat-square"></a>

<br/>

<a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe"><b>下载 Windows 安装器</b></a> &nbsp;&middot;&nbsp;
<a href="#安装30-秒上手">30 秒安装</a> &nbsp;&middot;&nbsp;
<a href="#复制一句话交给你的-ai-助手自动安装">AI 自动安装</a> &nbsp;&middot;&nbsp;
<a href="#全平台兼容与实测矩阵">兼容与实测矩阵</a> &nbsp;&middot;&nbsp;
<a href="#15-国界面与多语种字幕包">多语言生态</a> &nbsp;&middot;&nbsp;
<a href="#性能与开销实测">性能数据</a> &nbsp;&middot;&nbsp;
<a href="#默认按键与手柄操作">按键与手柄</a> &nbsp;&middot;&nbsp;
<a href="#欢迎实测打卡与问题反馈">欢迎实测</a> &nbsp;&middot;&nbsp;
<a href="#常见问题排障">排障 FAQ</a>

</div>

---

**LeonidaSub** 是面向离线单人故事模式 GTA VI（Xbox Series 构建 `1.0.2.1`，PE 时间戳 `1794606036`）的原生进程内实时四路字幕与警情 HUD 模组，支持 **Windows x64**、**Linux / Steam Deck（原生 `PengVIn` `.so` 与 Wine/Proton）** 及 **macOS Apple Silicon**。

原版游戏只为主线任务和剧情过场做了字幕；**车载电台主持人闲聊/新闻/播客、830 首歌曲歌词、街头路人擦肩交谈、警用无线电调度播报**均无原生字幕。LeonidaSub 直接在进程内读取 RAGE 音频播放状态与空间实体，同屏补齐全部四路字幕：

<p align="center">
  <img src="docs/assets/overview-zh.png" alt="LeonidaSub v1.0.0 四路同屏实时字幕功能总览" width="100%">
</p>

### 为什么直接读引擎状态，而不是外置语音识别（ASR）或屏幕 OCR？

- **0 毫秒语音识别延迟**：直接读取播放槽、声音实例句柄与毫秒级播放时钟，开口即同步，暂停、切出或进剧情过场自动隐藏，切换电影视角（Cinematic Camera）正常保留。
- **0 额外显存（VRAM）抢占**：不加载本地 Whisper / ONNX 模型，不占用 GPU 推理显存，8 GB 显存显卡开启 DLSS / FSR 帧生成同样毫无压力。
- **免录音环回、免外置抢焦点窗口**：无需配置虚拟声卡或 PipeWire 音频环回；Windows 11 默认走独立 144 Hz DirectComposition 点击穿透层，Linux `PengVIn`、Proton/Gamescope、macOS 与 OBS 游戏源录屏支持直接帧内合成。
- **警频真实可听性门控（`caption_trigger = "auto"`）**：核验游戏内警车与执勤警员身上的无线电接收器归属、玩家所乘车辆匹配及音频监听距离——无星待在室内或安静街道听不见后台警频时保持静默；无星坐进警车或走近执勤警车/警员可听范围时自动出字（支持半句中途接上、离开即隐藏）；有星通缉与闪星逃脱全程覆盖，附近执勤警员头顶字幕自动与警频去重。

![夜店门口四人聊天，坐在台阶上的路人头顶显示“你平时都是怎么举铁的？”](docs/assets/pedestrians.jpg)

<table>
  <tr>
    <td width="50%"><img src="docs/assets/crowd.jpg" alt="两组路人同时交谈，字幕分别出现在各自头顶"></td>
    <td width="50%"><img src="docs/assets/dispatch.png" alt="左侧战术情报卡，右侧车台与警频字幕"></td>
  </tr>
  <tr>
    <td align="center"><sub>街角与露台两拨人同时开口，头顶浮字自动错开不叠字</sub></td>
    <td align="center"><sub>左上角战术情报卡实时汇总目击/车辆/衣着/增援，车台与警频分居原生对白上下</sub></td>
  </tr>
</table>

https://github.com/user-attachments/assets/746176ee-dc66-49d2-8178-fb070ba08f34

| 频道 | 匹配与画面表现 |
| --- | --- |
| **路人头顶对话** | 读取活跃语音实例与骨骼世界坐标，144 Hz 速度前瞻亚像素跟随说话人头部；随距离缩放淡出，多人同时开口自动避让准星与原生对白区，可选视线遮挡（LOS）检查 |
| **车载电台** | 匹配电台播放槽、条目哈希、流 ID 与本地 `audio.rpf` 录音索引（区分同长度新闻、广告与超 2 小时电台长节目），居中位于原生对白上方 |
| **警用无线电 + 战术情报卡** | 核对警频短语与单发登记表（`OneShot`），按实际起播进度出字，居中位于原生对白下方；追捕中的目击状态、车辆颜色/车型、多嫌疑人衣着与增援阶段汇总至战术情报卡，撤回时局部清除，消星时整板清空 |
| **滚动双语歌词** | 位于画面右侧独立高刷图层，高亮当前句并平滑滚动，支持原文、译文与双语同显及可选歌名歌手信息卡 |

---

## 安装（30 秒上手）

### 复制一句话交给你的 AI 助手自动安装

如果你使用 Claude Code、Codex、Antigravity、Cursor 或 OpenCode，把下面这句话直接复制给它（也可直接用中文说“按仓库 `llms.txt` 帮我装好并用 `doctor --json` 验收”），Agent 会按仓库内置的 [`llms.txt`](llms.txt) 自动探测本机全部启动器、部署插件、拉取字幕库、生成电台索引并完成自检：

```text
Install or update LeonidaSub for my GTA VI setup by following https://raw.githubusercontent.com/Rakanrkk/LeonidaSub/main/llms.txt and verify it with leonidasub-pack doctor --json.
```

### Windows：图形安装器（推荐）

1. 装好 [ViceHook](https://github.com/0x000NULL/vicehook)（或 [VISE](https://github.com/letilav0/VISE)）并退出游戏，下载运行 [**LeonidaSub-Setup-windows-x64.exe**](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe)（[校验值与发行说明](https://github.com/Rakanrkk/LeonidaSub/releases/latest)）。
2. 安装器会自动扫描本机启动器及 `mods/`（纯 VISE 环境自动指向 `plugins/`），选好目标字幕语言后点 **安装 / 更新**。它优先复用本机已有的四路字幕库；缺库时自动从上游分段拉取并校验（基准库下载约 165 MiB，解压后请预留约 3 GiB 空间），同时按所选语言叠加下载社区语言包并自动索引本地 `audio.rpf`。
3. 进游戏按 `End` 预览四路排布（再按一次回到实况），按 `\` 打开 5 页毛玻璃设置面板（共 41 项，含高级页 10 项）。

> **升级、慢网续传与卸载**：升级时直接运行新版安装器选原目录，你的 `LeonidaSub.toml` 设置和已下载字幕库都会保留。网络不稳定时，可先把上游字幕 ZIP 保留原文件名放在安装器同级目录，安装器会自动校验复用本地数据、只补缺失分块（[详细说明](docs/installer.md)）。安装器内置 **离线修复**、**导出诊断信息** 与干净 **卸载**。

### Linux / Steam Deck（原生 `PengVIn` 与 Wine / Proton）

终端执行一行命令（自动校验 `SHA256SUMS.txt` 并启动原生安装工具，无需借助 Wine 运行安装器）：

```bash
curl -fsSL https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/install.sh | sh
```

- 自动识别原生 **`PengVIn 0.3.2`**（读取 `~/.config/PengVIn/config.toml` 部署 `leonidasub/mod.toml` + `libleonidasub_pengvin.so` 并启用 `.pengvin/state.toml`）以及 **Steam Proton / Flatpak / Lutris / Heroic / Bottles / umu / AmericasLauncher** 等全部 Wine 前缀（部署 `LeonidaSub.asi` 并非破坏性补齐 `ViceHook.ini` 的 `[overlay] in_frame=1`）。
- 多个前缀自动共享同一份字幕库，不重复占用磁盘；无交互或指定目录安装可追加 `-- -s -- --yes --lang zh-Hans` 或 `-- -s -- --yes --mods-folder <路径> --json`。

### macOS Apple Silicon（`Florida Driving Sim` 与 `WinMac`）

终端运行上方同一条 `install.sh` 命令，或下载 [`LeonidaSub-macos-arm64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-macos-arm64.zip) 解压后双击 **`Install LeonidaSub.command`**，通过 macOS 原生弹窗向导完成目录识别、插件部署与字幕库配置。

<details>
<summary><b>启动器标准包导入（ViceHook 拖拽安装 / VISE `.vmod`）与命令行工具 `leonidasub-pack`</b></summary>

- **拖入 ViceHook `install.bat`**：下载 [`LeonidaSub-vicehook-mod.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vicehook-mod.zip)（标准 `vicemod.json` 包），直接拖到 ViceHook 的 `install.bat` 上安装（之后再跑一次 `leonidasub-pack fetch` 拉取字幕库）。
- **导入 VISE 管理器**：下载 [`LeonidaSub-vise.vmod`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vise.vmod)（标准 `vise.vmod.v1` 包），用 `vise-manage` 安装到 runner 的 `plugins/` 目录。
- **手动 ZIP 部署**：下载 [`LeonidaSub-windows-x64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-windows-x64.zip) 解压到 `ViceHook.dll` 同目录，双击 `install-subtitles.bat`（选 `1` 装完整四路，选 `2` 跳过警频仅约 30 MiB），日后运行 `update-leonidasub.bat` 在线自更新。
- **`leonidasub-pack` 常用命令**（可带 `--help` 查看各子命令说明）：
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

## 全平台兼容与实测矩阵

目标游戏镜像：**Xbox Series `1.0.2.1`**（`game_scarlett_master.exe`，PE 时间戳 `1794606036`，Series X 与 Series S 档位共用同一主程序映像）。仅用于离线单人模式。

### 运行时与启动器支持表

| 平台 | 运行时 / 启动器 | 自动探测目标位置 | 必开前置条件 / 注意事项 | 推荐后端 | 当前状态 |
| --- | --- | --- | --- | --- | --- |
| **Windows x64** | **larp (LarpCity)** / **larp-more-better** / **CNF-Larp-Community** | `bin/` 上级 `mods/`、`larp.exe` 同级 `mods/`、`%LOCALAPPDATA%\larp\mods` | 强杀游戏后重启会进 Safe Mode（不加载插件），正常退出重进即可 | `dcomp` (`auto`) | ✅ 已实机验证 |
| **Windows x64** | **VODKA** / **Vodka-RDNA** | `launcher-config.json` 自定义目录、`%LOCALAPPDATA%\VODKA\mods`、`%APPDATA%\app.vglalala.vodka-rdna\mods` | 启动器内被设为 `.off` / `.disabled` 的插件更新时保持禁用态 | `dcomp` / `layered` | ✅ 已实机验证 |
| **Windows x64** | **VIctory** / **VIctory-NVIDIA** / **Bogdy's VIctory** / **foxhound** | `%VICTORY_HOME%\mods`、`%LOCALAPPDATA%\victory\mods`、`victory-*.exe` 同级 `mods/` | 开启 DLSS 帧生成 2x 时，若需帧内录制可切 `vicehook` + `in_frame=1` | `dcomp` (`auto`) | ✅ 已实机验证 |
| **Windows x64** | **VISE (`letilav0/VISE`)** | Runner `.exe` 同级 `plugins/`（检测到 `vise_core.dll` 时自动切换） | **勿**在 `mods/` 放第二个 `ViceHook.dll`；单 `.asi` 原生兼容 VISE `0.30.0-compat` 桥接 | `dcomp` / `vicehook` | 🧪 已适配待更多实测 |
| **Windows x64** | **AmericasLauncher** / **VILauncher** | 解析 `%LOCALAPPDATA%\AmericasLauncher\config.json` 与 `%APPDATA%\VILauncher\settings.json` | 自动定位源码构建或托管 runner 的 `mods/` | `dcomp` (`auto`) | 🧪 已适配待更多实测 |
| **Windows x64** | **ReVIctory** / **Nerr** | 游戏目录 `mods/`、`%LOCALAPPDATA%\revictory\mods`、`larp-nerr.exe` 同级 `mods/` | ReVIctory 需设 `VICTORY_MODS=1`；Nerr 需勾选加载本地 ASI 或 `LARP_LOAD_MODS=1` | `dcomp` (`auto`) | 🧪 已适配待更多实测 |
| **Windows x64** | **darner** / **Kelvaroq** / **Kovak** / **MiniXS** | `%DARNER_HOME%\mods`、`%LOCALAPPDATA%\darner\mods`、用户指定目录 | Kelvaroq 需在启动器 Mods 页手动添加 `ViceHookKelvaroq.dll`；原版 `CNF-Larp`/`GIMZZY` 需 `xinput1_4.dll` | `dcomp` (`auto`) | 🧪 已适配待更多实测 |
| **Linux / Steam Deck** | **原生 `PengVIn 0.3.2`**（RADV / Vulkan） | `~/.config/PengVIn/config.toml` 的 `[title].mods` 或 `~/.local/share/PengVIn/mods/leonidasub/` | 原生加载 `libleonidasub_pengvin.so`（ABI `1.8`），可在 `Pause → Settings → PengVIn → Mods` 直接调设置与热键 | 原生 Vulkan `Overlay` 画布 | 🧪 已适配欢迎打卡 |
| **Linux / Steam Deck** | **Wine / Proton / Gamescope**（Steam、Lutris、Heroic、Bottles、umu） | 自动扫描各大启动器与 Flatpak 的 Wine Prefix 内 `mods/` | 安装器自动在 `ViceHook.ini` 写入 `[overlay] in_frame=1`，规避 Wine+DXVK D2D 崩溃与 Gamescope 透明窗黑屏 | `vicehook` (`auto` 自动选定) | 🧪 已适配欢迎打卡 |
| **macOS (M1–M5)** | **Florida Driving Sim (FDS)** | `~/Library/Application Support/Florida Driving Sim/mods/LeonidaSub/` | 需 `ViceHook 0.33.0+`（通过 `FdsGetModHostApi` 将内存纹理桥接至 Metal 画面）；FDS 下 `Insert` 热重载不生效需重启 | `vicehook` (`auto` 自动选定) | 🧪 已适配欢迎打卡 |
| **macOS (M1–M5)** | **WinMac** | `$WINMAC_DIR` 或 `~/WinMac*/target/*/release/mods/` | 启动需带 `WINMAC_MODS=1`；上游原版需 `WINMAC_GPU=d3d12` + `in_frame=1`（`WinMac-flash` 分支支持 `metal`） | `vicehook` (`auto` 自动选定) | 🧪 已适配欢迎打卡 |

> 注：`ScarlettMac`、`Silvex`（macOS）与 `Vesper`（Windows）当前无公开 `.asi` / 原生插件加载接口，暂不支持。

### 渲染后端对比（游戏内按 `\` → 高级 → 渲染后端可实时热切换）

| 后端选项 | 绘制路径 | 适用场景与特点 | OBS「游戏源捕获」 |
| --- | --- | --- | --- |
| **`auto`（默认）** | 智能探测环境与故障自动降级 | Windows 10/11 原生优先用 `dcomp`（异常时按 `dcomp → single_swapchain → layered → vicehook` 自动降级）；检测到 Wine/Proton、macOS FDS 或 WinMac 自动选用 `vicehook` | 随实际激活后端 |
| **`dcomp`** | DirectComposition 多图层零拷贝合成 | Windows 11 原生首选；路人头顶与滚动歌词拥有独立 144 Hz 高刷视觉层，支持 HDR 纸白亮度自动跟随或固定尼特（匹配 RenoDX） | 否（需用窗口/显示器捕获） |
| **`single_swapchain`** | DirectComposition 单交换链 | 兼容部分对多 `IDCompositionSurface` 子图层敏感的显卡驱动 | 否 |
| **`layered`** | 经典 Win32 `UpdateLayeredWindow` | 完全绕过 DirectComposition 与 DWM MPO/Flip 管线，解决特定旧驱动或系统精简版下的透明层泛白问题 | 否 |
| **`vicehook`** | WIC 离屏排版 + `setTexturePixels` 紧凑包围盒纹理 | 按每句字幕/卡片独立缓存小纹理（位置移动与淡入淡出帧 **0 像素重传**），通过 ViceHook / VISE 合成；通吃 **Wine/Proton/Steam Deck Gamescope**、**macOS Metal 桥接**、**独占全屏**；配合 `ViceHook.ini` `[overlay] in_frame=1` 直接画进游戏帧内 | **支持**（开启 `in_frame=1` 时原生录入游戏帧） |
| **PengVIn Vulkan**（Linux `.so`） | `cosmic-text` 多语种塑形 + `Overlay::canvas_draw` & GPU 矢量 | Linux `PengVIn` 原生专用；不依赖任何 Windows GDI/DirectWrite 组件，完整渲染中日韩、泰文多层音标、西里尔与 15 国战术卡 | **支持**（原生游戏帧内 Vulkan 合成） |

---

## 15 国界面与多语种字幕包

### 内置 15 门界面与警频战术情报卡语言

面板页签（5 页共 41 项设置，含高级页 10 项）、警频战术卡动态合成词（目击状态、8 类出行方式、车身与衣着颜色、车型大类、威胁标签、增援单位与阶段、重大事件横幅）、安装器与诊断引导均已内置 **15 门语言**（默认 `ui_language = "auto"` 自动跟随系统，也可在面板首行手动切换）：

`English (en)` · `简体中文 (zh-Hans)` · `繁體中文 (zh-Hant)` · `日本語 (ja)` · `한국어 (ko)` · `Русский (ru)` · `Français (fr)` · `Deutsch (de)` · `Italiano (it)` · `Polski (pl)` · `Português - Brasil (pt-BR)` · `Español (es)` · `Español - Latinoamérica (es-419)` · `ไทย (th)` · `Türkçe (tr)`

> **零中文泄漏保证**：在全部 13 个非中文语言下，若某频道尚未安装该语种译文包，加载器自动开启 `subtitle_source_only` 模式输出干净的英文原文字幕（双语模式下自动单行去重，不画重复英文、不出空框）；战术情报卡中的具体街区地名与虚构车名在非中文界面下统一保留英文游戏原名，绝不混出中文字符。

### 四路字幕库与上游社区语言包实况

LeonidaSub 原生兼容上游 [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) 的 `SPEC.md v1` 语言包标准（`<db_root>/languages/<locale>/{music,radio,npc,police_unified}.sqlite`）与在线 `index.json` 索引：

| 字幕语言 | 代码 | 车载电台 (`radio`) | 路人对话 (`npc`) | 警用无线电 (`police`) | 歌曲歌词 (`music`) | 获取与回退方式 |
| --- | --- | --- | --- | --- | --- | --- |
| **English (Original / SDH)** | `en` | **33,728** 条 (100%) | **82,134** 条 (100%) | **1,114,648** 条 (100%) | **33,918** 条 (100%) | 装完基准库开箱即用，为英语母语与听障（HoH）玩家提供完整四路无障碍字幕 |
| **简体中文** | `zh-Hans` | **33,728** 条 (100%) | **82,134** 条 (100%) | **1,114,648** 条 (100%) | **33,800+** 条 (99.6%) | 安装器默认一键拉取（兼容基准库与 `pack.zh-Hans.zip`） |
| **繁體中文** | `zh-Hant` | **33,728** 条 (100%) | **82,134** 条 (100%) | **1,114,648** 条 (100%) | **33,800+** 条 (99.6%) | 安装器选繁中或执行 `leonidasub-pack fetch <db> --lang zh-Hant` 一键拉取 |
| **한국어（韩语）** | `ko` | **33,728** 条 (100%) | **82,134** 条 (100%) | **1,114,648** 条 (100%) | 自动回退英文原文 | 安装器选韩语或执行 `leonidasub-pack fetch <db> --lang ko` 一键拉取 123 万条韩语包 |
| **Русский（俄语）** | `ru` | **1,214** 条（持续扩充中） | 自动回退英文原文 | 自动回退英文原文 | 自动回退英文原文 | 执行 `leonidasub-pack fetch <db> --lang ru` 拉取；未译句子自动平滑显示英文原文 |
| **其他语种 / 自制社区包** | 任意 BCP-47 | 按包内实际翻译覆盖 | 按包内实际翻译覆盖 | 按包内实际翻译覆盖 | 按包内实际翻译覆盖 | 放入 `LeonidaSub/db/languages/<locale>/` 即自动识别，缺行/缺频道自动由英文原文兜底 |

正在为其他语种制作翻译包？用 `leonidasub-pack verify-pack <你的包路径或.zip>` 可在本地一键校验 SQLite 完整性、`meta` 字段、编码与时间戳单调性，详见 [社区翻译接入指南](CONTRIBUTING.zh-CN.md#数据与翻译)。

---

## 性能与开销实测

插件针对热闹街区、高星追捕和高速驾车流送做了专门的无锁化与摊销设计：

- **微秒级脚本线程采样**：移除每帧争抢 `g_AudioScriptLock` 的语音查询调用，无星（`W=0`）时跳过全局活动语音池全量扫描；路人 3D 视线射线（LOS）跨帧摊销并带 600 ms 结果缓存；可读内存探测采用 **64 槽 MRU + 2048 槽 4-way 组相联 VAD 区间缓存 + 负缓存**，消除高速开车跨区流送时的 `VirtualQuery` 帧毛刺。
- **按需查库低内存占用**：111 万条警频库在内存中仅维护紧凑的 `wave_hash -> bank` 映射，命中音频时按 B-tree 索引单条读取 SQLite，不把数 GB 文本塞入游戏进程内存。

Windows x64 同进程内存基准测试（`cargo test --release --locked -p leonida-probe scanner_poll_cost -- --nocapture`，每次完整采样含通缉读取、接收器核验、声音句柄与进度解析、状态机更新及 HUD 快照生成）：

| 采样场景 | 单次耗时中位数 | P95 耗时 | 占 60 FPS 单帧预算（16,667 µs）比例 |
| --- | ---: | ---: | ---: |
| 仅警频接收器可听性判定（无绑定） | **0.76 µs** | 0.81 µs | < 0.005% |
| 完整采样（无星，无活跃接收器） | **1.05 µs** | 1.12 µs | < 0.007% |
| 完整采样（有星，独立警员单发回应） | **1.70 µs** | 2.19 µs | 0.01% |
| 完整采样（无星，走近警车/警员空间接收） | **4.80 µs** | 4.86 µs | 0.03% |
| 完整采样（128 槽含 16 名行人 + 异车前台 + 末槽空间接收） | **12.03 µs** | 12.90 µs | **0.07%** |

（常规轮询间隔至少 75 ms；两次轮询之间渲染侧按 144 Hz 独立插值更新路人头顶投影与歌词滚动。）

---

## 默认按键与手柄操作

<table>
  <tr>
    <td width="50%"><img src="docs/assets/settings-zh-Hans-subtitles.png" alt="字幕设置页"></td>
    <td width="50%"><img src="docs/assets/settings-zh-Hans-appearance.png" alt="样式设置页"></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/assets/settings-zh-Hans-police.png" alt="警务设置页"></td>
    <td width="50%"><img src="docs/assets/settings-zh-Hans-advanced.png" alt="高级设置页"></td>
  </tr>
</table>

| 按键 / 输入 | 功能 |
| --- | --- |
| `\`（反斜杠） | 打开或关闭 5 页[游戏内毛玻璃设置面板](docs/settings.zh-CN.md)（面板内 `End` 换页、`PgUp` / `PgDn` 选行、`-` / `=` 调整或绑定） |
| **暂停菜单快捷入口** | 在 `ViceHook 0.28.1+` 或原生 `PengVIn` 下，按 `Esc` / 手柄 `Start` 打开游戏暂停菜单即可看到 **LeonidaSub** 入口（可在高级页关闭） |
| **手柄（仅面板打开时）** | `十字键上/下` 选行、`十字键左/右` 调整、`LB` / `RB` 换页、`A`（×）确认/切换、`B`（○）返回或关闭面板（面板关闭期间**完全不拦截任何手柄按键**，绝不干扰开车与瞄准） |
| `End` | 开关四路排布实时预览 |
| `;`（分号） | 循环切换已安装的字幕语言（含 `en` 纯英文 SDH） |
| `Page Up` | 一键显示或隐藏全部字幕 |
| `Page Down` | 车载电台、路人对话、警频在「仅译文」和「双语」之间切换 |
| `Pause` | 手动写入实时探测快照至 `LeonidaSub.probe.log` |
| `Insert` | ViceHook 默认热重载全部插件（由 ViceHook 宿主接管） |

所有改动实时生效并以保留原有注释的方式原子写回 [`LeonidaSub.toml`](LeonidaSub.example.toml)；当宿主支持 `inputOwnerPush`（`ViceHook 0.21+`）时，打开设置面板期间会自动隔离输入，避免按键同时触发其他修改器菜单。

---

## 欢迎实测打卡与问题反馈

GTA VI 目前横跨 Windows、Linux、Steam Deck 和 macOS 上二十多种不同的兼容层、显卡驱动和帧生成组合，单靠一台开发机不可能测完所有环境。**无论你是遇到了 Bug，还是在某套环境上顺利跑通了，都非常欢迎来告诉我们！**

### 当前特别期待社区帮忙实机打卡的场景

1. **Linux 与 Steam Deck 玩家**：
   - 原生 **`PengVIn 0.3.2`**（AMD RADV / RDNA 1–4 / SteamOS 游戏模式）下 `libleonidasub_pengvin.so` 的四路字幕、战术卡、中日韩/泰/俄文字描边清晰度与帧率表现；
   - **Proton / GE-Proton + Gamescope** 下 `vicehook` 内存纹理后端配合 `in_frame=1` 的全屏稳定性。
2. **macOS Apple Silicon（M1–M5）玩家**：
   - **`Florida Driving Sim`**（配合 `ViceHook 0.33.0+` Metal 画面桥接）与 **`WinMac`**（`WINMAC_MODS=1`）下的实际画面表现、字号比例与手柄操作设置面板体验。
3. **多显卡、HDR、超宽屏、帧生成与直播录屏玩家**：
   - AMD RDNA / Intel Arc / 双显卡笔记本、21:9 与 32:9 带鱼屏、HDR 开启（含配合 RenoDX 固定尼特纸白）下的原生对白留白与色彩表现；
   - 开启 DLSS / FSR 帧生成或使用 **OBS 游戏源捕获（Game Capture）** 录制 `vicehook`（`in_frame=1`）后端的实际效果。
4. **新兴启动器与纯 VISE 环境**：
   - `letilav0/VISE`（`plugins/` 模式）、`AmericasLauncher`、`VILauncher`、`Kelvaroq`、`ReVIctory`、`Nerr`、`Vodka-RDNA` 等环境下的一键探测与安装体验。
5. **多语种与长时游玩核验**：
   - 韩语（`ko`）、俄语（`ru`）、繁体中文（`zh-Hant`）、纯英文无障碍（`en` SDH）及其他 15 国界面语言在闹市人群、五星长追捕（多嫌疑人换车/直升机/路障撤回）、超 2 小时电台节目中的同步度与排版表现。

### 10 秒钟提交一份高质量实测 / 问题报告

1. 在游戏里按 `\` 打开设置 → 切到第 4 页 **高级** → 选中 **导出诊断信息** 按 `=`（或在游戏外运行安装器 / `leonidasub-pack diag`）。
2. 插件会在同目录生成 **`LeonidaSub.diag.txt`**——它包含版本号、宿主兼容层、当前渲染后端与回退记录、语言包状态、25 个内存签名解析结果及最近错误摘要，并**自动擦除你的系统用户名与私人路径**。
3. 打开 [**GitHub Issues**](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose)（或 [Discussions](https://github.com/Rakanrkk/LeonidaSub/discussions)），附上 `LeonidaSub.diag.txt` 和一张实机截图即可！确认跑通的新平台/启动器组合，我们会直接点亮上方兼容矩阵并把你的 ID 列入致谢名单。

- **提交想法或代码 PR**：无论是改进匹配消歧、微调 HUD 视觉、新增社区语言包还是优化某一门界面译文，欢迎直接提 PR（Windows MSVC 与 Linux/macOS 交叉编译步骤见 [CONTRIBUTING.zh-CN.md](CONTRIBUTING.zh-CN.md)）。
- **字幕译文本身的错漏字修饰**：请提交至上游社区翻译仓 [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/issues)。

---

## 常见问题排障

<details>
<summary><b>1. Windows Defender 或杀毒软件提示未知程序 / 报警？</b></summary>

`.asi` 插件会被兼容层加载进游戏进程并读取游戏音频内存，未购买商业 EV 代码签名的开源模组工具常会被启发式规则拦截。所有发行包均由 [GitHub Actions CI](.github/workflows/ci.yml) 从公开源码自动编译并附带 `SHA256SUMS.txt`，下载后可先核对哈希值；只从本仓库 [Releases](https://github.com/Rakanrkk/LeonidaSub/releases) 下载。
</details>

<details>
<summary><b>2. 装好进游戏按 <code>\</code> 没反应，也没有任何字幕？</b></summary>

按顺序检查以下四点（或直接运行 `leonidasub-pack doctor` 自动诊断）：
1. **`larp` 安全模式**：如果上一次游戏是崩溃或被强制结束的，`larp` 下次启动会自动进入不加载任何插件的 Safe Mode——正常退出游戏再重开一次即可恢复。
2. **启动器专属开关未开**：`ReVIctory` 需在启动参数加 `VICTORY_MODS=1`；`Nerr` 需勾选 **Load local DLL and ASI mods**（或 `LARP_LOAD_MODS=1`）；macOS `WinMac` 启动需带 `WINMAC_MODS=1`；Linux `PengVIn` 需在启动器 **Mods** 页确认 `LeonidaSub` 已开启（安装器默认已写入 `.pengvin/state.toml`）。
3. **纯 `VISE` 目录冲突**：如果你装的是 `VISE`（目录有 `vise_core.dll`），`LeonidaSub.asi` 应放在 `plugins/` 目录，且**不要**在 `mods/` 额外放一份独立的 `ViceHook.dll`。
4. **按键被意大利语等特殊键盘布局占用**：在部分欧式键盘上 `\` 位于数字 `1` 左侧，会被 ViceHook 当成控制台键拦截；编辑 `LeonidaSub.toml` 修改 `[hotkeys] panel_vk`（如改为 `0x79` 即 `F10`）或从游戏暂停菜单的 **LeonidaSub** 行进入面板重绑按键即可。
</details>

<details>
<summary><b>3. OBS「游戏源捕获」录不到字幕，或开启帧生成 / Steam Deck 游戏模式下画面黑块、闪烁？</b></summary>

1. 按 `\` 打开设置面板 → **高级** → 将 **渲染后端** 设为 `vicehook`（Linux/macOS 下 `auto` 已默认选定）。
2. 打开 `ViceHook.dll` 旁边的 `ViceHook.ini`，确保包含：
   ```ini
   [overlay]
   in_frame=1
   ```
   这样字幕会直接合成在游戏帧生成之后的呈现画面内，OBS Game Capture、Steam 录屏和 Gamescope 均可原生显示与录制。
</details>

<details>
<summary><b>4. 歌曲有滚动歌词，但部分电台主持人串场、新闻或广告没出字幕？</b></summary>

游戏电台会在同一音频流上复用播放等长的广告、新闻或超过 2 小时的完整节目，需要本地 `audio.rpf` 的录音哈希表才能唯一消歧。图形安装器和 `leonidasub-pack install / update` 已会自动扫描生成；若你的游戏本体放在其他盘未被扫到，手动执行一次即可（重启游戏生效）：
```text
leonidasub-pack index-radio "D:\Games\Example\audio.rpf" "./LeonidaSub/db"
```
</details>

<details>
<summary><b>5. 画面透明层出现白色块或整屏泛白（部分 Win11 24H2 / 特定驱动）？</b></summary>

`v0.2.8+` 已针对双显卡笔记本跨卡合成与 Windows 自动颜色管理（ACM）做了专门修复。若你的驱动仍有异常，按 `\` → **高级** → 将 **渲染后端** 切换为 `layered` 或 `vicehook`，保存即刻生效，无需重启游戏。
</details>

---

## 文档导航

- [游戏内 5 页设置与配置项说明](docs/settings.zh-CN.md) · [English](docs/settings.md)
- [安装、离线复用、修复与卸载指南](docs/installer.md)
- [整体架构：从声音状态到画面合成](docs/design.zh-CN.md) · [English](docs/design.md)
- [四路播放实例匹配分析](docs/m0-analysis.md) · [English](docs/m0-analysis.en.md)
- [1.0.2.1 25 个内存特征锚点与偏移手册](docs/m0-offsets.md) · [English](docs/m0-offsets.en.md)
- [警频接收器判定、日志读法与验证清单](docs/police.md) · [English](docs/police.en.md)
- [AI Agent 自动化安装与验收规程 (`llms.txt`)](llms.txt)
- [本地构建、跨平台编译与社区翻译贡献指南](CONTRIBUTING.zh-CN.md) · [English](CONTRIBUTING.md)
- [发版校验流程](docs/releasing.zh-CN.md) · [后续路线图](ROADMAP.md) · [更新记录](CHANGELOG.md)

---

## 来源、许可与致谢

LeonidaSub 仅面向离线单人故事模式，本代码仓库遵循 [MIT 许可](LICENSE)，**不包含任何受版权保护的游戏二进制文件、音频、台词文本、歌词或字幕数据库归档**。四部分工作来源与许可各自独立：

| 组成部分 | 作者 / 来源 | 许可说明 |
| --- | --- | --- |
| 早期电台与播客字幕数据 [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) | Richard Lew（`@liusihang`） | 见原仓库 |
| 四路字幕数据库发行 [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) 及多语言社区项目 [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) | LocalizationPlus 团队（基于 Likely7 与社区的 [Veyra](https://github.com/Likely7/Veyra-NRVideo)）及各语种社区译者 | 软件 GPL-3.0 / 社区原创译文 CC BY-SA 4.0；数据不随本仓分发，由玩家安装时按需拉取 |
| 独立四路浮层参考设计 [GameSub Overlay（GSO）](https://github.com/jimokulou2-ops/gamesub-overlay) | `@jimokulou2-ops` | 见原仓库 |
| 原生 Rust 跨平台探测、DirectComposition / ViceHook 四后端、原生 Linux `PengVIn` 插件与三端安装工具链 | LeonidaSub | [MIT](LICENSE) |

LeonidaSub 从 GSO 的数据库准备方式、双语显示和警情面板起步，沿用了其界面布局思路。完整上游版本、改编细节及第三方依赖许可详见 [NOTICE.md](NOTICE.md#简体中文)。

感谢 [ViceHook](https://github.com/0x000NULL/vicehook) 作者 Ethan Aldrich、整理 [GTA VI NativeDB](https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md)（CC BY 4.0）的 ScriptHook VI 贡献者、`pengvin-mod`（MIT）SDK 作者、参与歌词排版的 `@zeke-chin`，以及社区翻译项目的全体译者与校对者。

感谢社区伙伴的实机排查与代码贡献：`@life2015` 修复了等长广播的电台节目匹配，`@rimu2222` 修复了主 HUD 静止时路人头顶字幕不刷新的问题，`@3035444613a-cmyk`、`@macjasontk`、`@hl1944059072-stack` 协助在不同环境复现问题并采集诊断日志。

如果 LeonidaSub 让你的罪恶城之旅更有沉浸感，欢迎在右上角点一颗 **Star** 让更多玩家看到它！

[构建与贡献](CONTRIBUTING.zh-CN.md) · [项目设计](docs/design.zh-CN.md) · [后续方向](ROADMAP.md) · [安全报告](SECURITY.md#中文)
