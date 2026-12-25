<div align="center">

<img src="docs/assets/cover.svg" alt="LeonidaSub" width="100%">

<br/>

<b>简体中文</b> &nbsp;&middot;&nbsp; <a href="README.en.md">English</a>

<br/>

<a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest"><img alt="最新发行版" src="https://img.shields.io/github/v/release/Rakanrkk/LeonidaSub?style=flat-square&amp;color=ce5578&amp;label=Release"></a>
<a href="https://github.com/Rakanrkk/LeonidaSub/releases"><img alt="总下载量" src="https://img.shields.io/github/downloads/Rakanrkk/LeonidaSub/total?style=flat-square&amp;color=2ab7a9&amp;label=Downloads"></a>
<a href="https://github.com/Rakanrkk/LeonidaSub/actions/workflows/ci.yml"><img alt="三端构建状态" src="https://img.shields.io/github/actions/workflow/status/Rakanrkk/LeonidaSub/ci.yml?branch=main&amp;style=flat-square&amp;label=Win%20%7C%20Linux%20%7C%20macOS%20CI"></a>
<img alt="GTA VI 1.0.2.1" src="https://img.shields.io/badge/GTA%20VI-1.0.2.1%20(1794606036)-3c3c3c?style=flat-square">
<img alt="四路字幕" src="https://img.shields.io/badge/Cues-1.26M%2B%20%C2%B7%204%20Channels-0ea5e9?style=flat-square">
<img alt="15 种界面语言" src="https://img.shields.io/badge/i18n-15%20UI%20Languages%20%2B%20English%20SDH-6366f1?style=flat-square">
<a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/License-MIT-10b981?style=flat-square"></a>

<br/>

<a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe"><b>下载 Windows 安装器</b></a> &nbsp;&middot;&nbsp;
<a href="#安装">安装</a> &nbsp;&middot;&nbsp;
<a href="#支持平台与启动器">支持平台</a> &nbsp;&middot;&nbsp;
<a href="#多语言界面与字幕包">语言与字幕</a> &nbsp;&middot;&nbsp;
<a href="#按键与手柄">按键与手柄</a> &nbsp;&middot;&nbsp;
<a href="#运行开销">运行开销</a> &nbsp;&middot;&nbsp;
<a href="#实测反馈与问题报告">反馈</a> &nbsp;&middot;&nbsp;
<a href="#常见问题">常见问题</a>

</div>

---

原版 GTA VI 只为主线任务和剧情过场做了字幕，车载电台闲聊/新闻/广告、歌曲歌词、街头路人交谈和警用无线电调度都没有原生字幕。

**LeonidaSub** 在游戏进程内直接读取音频播放状态和说话人坐标，同屏渲染这四路实时字幕与警情摘要面板。适用于离线单人故事模式（Xbox Series 构建 `1.0.2.1`，PE 时间戳 `1794606036`），支持 **Windows x64**、**Linux / Steam Deck**（原生 `PengVIn` 插件与 Wine/Proton）和 **macOS Apple Silicon**。

<p align="center">
  <img src="docs/assets/overview-zh.png" alt="LeonidaSub 四路字幕与警情面板总览" width="100%">
</p>

![夜店门口四人聊天，坐在台阶上的路人头顶显示“你平时都是怎么举铁的？”](docs/assets/pedestrians.jpg)

<table>
  <tr>
    <td width="50%"><img src="docs/assets/crowd.jpg" alt="两组路人同时交谈，字幕分别出现在各自头顶"></td>
    <td width="50%"><img src="docs/assets/dispatch.png" alt="左侧战术情报卡，右侧车台与警频字幕"></td>
  </tr>
  <tr>
    <td align="center"><sub>多人同时交谈时，头顶字幕按说话人头部坐标跟随并自动错开</sub></td>
    <td align="center"><sub>左上角警情卡汇总目击、车辆、衣着与增援，车台与警频分居原生对白上下</sub></td>
  </tr>
</table>

https://github.com/user-attachments/assets/746176ee-dc66-49d2-8178-fb070ba08f34

| 频道 | 画面位置与行为 |
| --- | --- |
| **路人头顶对话** | 读取活跃语音实例与头部骨骼坐标，144 Hz 跟随说话人移动，随距离缩放淡出；多人同时开口自动错开并避让准星与底部原生对白，可选视线遮挡（LOS）判断 |
| **车载电台** | 匹配电台播放槽、流 ID 与本地 `audio.rpf` 录音哈希（区分同长度广告、新闻与超过 2 小时的长节目），居中显示在原生对白上方 |
| **警用无线电 + 警情卡** | 居中显示在原生对白下方；默认 `caption_trigger = "auto"` 仅在有星追捕、闪星逃脱，或无星但坐进警车 / 走近执勤警车与警员可听范围时出字（无星在室内或普通街道保持静默，附近执勤警员头顶字幕自动与警频去重）。左上角警情卡汇总目击状态、车辆颜色/车型、嫌疑人衣着与增援进度，撤回时局部清除，消星后清空 |
| **滚动歌词** | 位于画面右侧独立图层，高亮当前唱句并平滑滚动，支持原文、译文与双语显示及可选曲名歌手信息卡 |

暂停游戏、切出窗口或进入剧情过场时字幕自动隐藏，切换电影视角（Cinematic Camera）时保持显示。

---

## 安装

### Windows 图形安装器

1. 先安装 [ViceHook](https://github.com/0x000NULL/vicehook)（或 [VISE](https://github.com/letilav0/VISE)）并退出游戏，下载运行 [**LeonidaSub-Setup-windows-x64.exe**](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe)（[校验值与发行说明](https://github.com/Rakanrkk/LeonidaSub/releases/latest)）。
2. 安装器会自动查找本机启动器和 `mods/` 目录（纯 VISE 环境会指向 `plugins/`）。选择字幕语言后点击 **安装 / 更新**，安装器会优先复用本机已有的字幕库；缺少时自动分段下载并校验（基准库下载约 165 MiB，解压后约占 3 GiB），同时下载所选社区语言包并索引本地 `audio.rpf`。
3. 进入游戏后按 `End` 可预览四路位置（再按关闭），按 `\` 打开 5 页设置面板（共 42 项）。

> **自动更新、离线复用与卸载**：默认后台自动检查并静默下载校验更新（可在 `\` → **高级** → **自动更新** 切换为 `自动` / `仅提示` / `关闭`，或点 **检查更新** 立即执行；游戏运行中可在线完成热替换，重载或下次启动生效）。手动运行新版安装器同样保留 `LeonidaSub.toml` 和已有字幕库。网络较慢时，可把上游字幕 ZIP 保持原文件名放在安装器同目录，安装器会直接校验复用、只补缺失分块（详见[安装指南](docs/installer.md)）。安装器内也支持离线修复、导出诊断报告和卸载。

### Linux / Steam Deck（原生 `PengVIn` 与 Wine / Proton）

在终端运行：

```bash
curl -fsSL https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/install.sh | sh
```

- 自动校验 `SHA256SUMS.txt` 并运行原生 Linux 安装工具，不需要通过 Wine 启动安装程序。
- 支持原生 **`PengVIn 0.3.2`**（读取 `~/.config/PengVIn/config.toml`，部署 `leonidasub/mod.toml` + `libleonidasub_pengvin.so` 并写入 `.pengvin/state.toml`）以及 **Steam Proton / Flatpak / Lutris / Heroic / Bottles / umu / AmericasLauncher** 等 Wine 前缀（部署 `LeonidaSub.asi` 并在 `ViceHook.ini` 中补上 `[overlay] in_frame=1`）。
- 多个前缀共用同一份字幕库；无交互或指定目录可追加 `-- -s -- --yes --lang zh-Hans` 或 `-- -s -- --yes --mods-folder <路径> --json`。

### macOS Apple Silicon（`Florida Driving Sim` 与 `WinMac`）

在终端运行上方同一条 `install.sh` 命令，或下载 [`LeonidaSub-macos-arm64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-macos-arm64.zip) 解压后双击 **`Install LeonidaSub.command`** 按弹窗提示安装。

### 用 AI 编码助手安装

如果你平时用 Claude Code、Codex、Antigravity、Cursor 或 OpenCode，可以把下面这句话发给它，让它按仓库内的 [`llms.txt`](llms.txt) 自动探测目录、安装插件、拉取字幕库并执行 `doctor --json` 自检：

```text
Install or update LeonidaSub for my GTA VI setup by following https://raw.githubusercontent.com/Rakanrkk/LeonidaSub/main/llms.txt and verify it with leonidasub-pack doctor --json.
```

<details>
<summary><b>启动器包（ViceHook 拖拽包 / VISE <code>.vmod</code>）与命令行工具 <code>leonidasub-pack</code></b></summary>

- **ViceHook `install.bat` 拖拽安装**：下载 [`LeonidaSub-vicehook-mod.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vicehook-mod.zip)（`vicemod.json` 格式）拖到 ViceHook 的 `install.bat` 上，随后运行一次 `leonidasub-pack fetch` 拉取字幕库。
- **VISE 包导入**：下载 [`LeonidaSub-vise.vmod`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vise.vmod)（`vise.vmod.v1` 格式），通过 `vise-manage` 安装到 `plugins/`。
- **手动解压 ZIP**：将 [`LeonidaSub-windows-x64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-windows-x64.zip) 解压到 `ViceHook.dll` 同目录，运行 `install-subtitles.bat`（选 `1` 下载完整四路，选 `2` 跳过警频约 30 MiB），后续可用 `update-leonidasub.bat` 更新。
- **`leonidasub-pack` 常用子命令**（带 `--help` 查看完整参数）：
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

## 支持平台与启动器

目标游戏主程序：**Xbox Series `1.0.2.1`**（`game_scarlett_master.exe`，PE 时间戳 `1794606036`，Series X 与 Series S 配置共用同一主程序文件）。仅用于离线单人模式。

### 兼容层与启动器

| 平台 | 运行时 / 启动器 | 自动探测路径 | 注意事项 | 默认渲染后端 | 状态 |
| --- | --- | --- | --- | --- | --- |
| **Windows x64** | **larp (LarpCity)** / **larp-more-better** / **CNF-Larp-Community** | `bin/` 上级 `mods/`、`larp.exe` 同级 `mods/`、`%LOCALAPPDATA%\larp\mods` | 强杀游戏后下次启动会进 Safe Mode（不加载插件），正常退出重进即可恢复 | `dcomp` (`auto`) | 已验证 |
| **Windows x64** | **VODKA** / **Vodka-RDNA** | `launcher-config.json` 目录、`%LOCALAPPDATA%\VODKA\mods`、`%APPDATA%\app.vglalala.vodka-rdna\mods` | 更新时保留启动器设置的 `.off` / `.disabled` 禁用后缀 | `dcomp` / `layered` | 已验证 |
| **Windows x64** | **VIctory** / **VIctory-NVIDIA** / **Bogdy's VIctory** / **foxhound** | `%VICTORY_HOME%\mods`、`%LOCALAPPDATA%\victory\mods`、`victory-*.exe` 同级 `mods/` | 用 OBS 游戏源录制 DLSS 帧生成画面时，可切换为 `vicehook` + `in_frame=1` | `dcomp` (`auto`) | 已验证 |
| **Windows x64** | **VISE (`letilav0/VISE`)** | Runner 同级 `plugins/`（检测到 `vise_core.dll` 时选用） | 不要在 `mods/` 放第二个 `ViceHook.dll`；兼容 VISE `0.30.0-compat` 导出接口 | `dcomp` / `vicehook` | 已适配，征集实测 |
| **Windows x64** | **AmericasLauncher** / **VILauncher** | 读取 `%LOCALAPPDATA%\AmericasLauncher\config.json` 与 `%APPDATA%\VILauncher\settings.json` | 支持托管目录与本地构建目录的 `mods/` | `dcomp` (`auto`) | 已适配，征集实测 |
| **Windows x64** | **ReVIctory** / **Nerr** | 游戏目录 `mods/`、`%LOCALAPPDATA%\revictory\mods`、`larp-nerr.exe` 同级 `mods/` | ReVIctory 需设置 `VICTORY_MODS=1`；Nerr 需开启加载本地 ASI（`LARP_LOAD_MODS=1`） | `dcomp` (`auto`) | 已适配，征集实测 |
| **Windows x64** | **darner** / **Kelvaroq** / **Kovak** / **MiniXS** | `%DARNER_HOME%\mods`、`%LOCALAPPDATA%\darner\mods` 或手动指定目录 | Kelvaroq 需在 Mods 页添加 `ViceHookKelvaroq.dll`；原版 `CNF-Larp`/`GIMZZY` 需 `xinput1_4.dll` | `dcomp` (`auto`) | 已适配，征集实测 |
| **Linux / Steam Deck** | **原生 `PengVIn 0.3.2`**（RADV / Vulkan） | `~/.config/PengVIn/config.toml` 的 `[title].mods` 或 `~/.local/share/PengVIn/mods/leonidasub/` | 原生加载 `libleonidasub_pengvin.so`（ABI `1.8`），可在 `Pause → Settings → PengVIn → Mods` 调整设置与按键 | 原生 Vulkan `Overlay` | 已适配，征集实测 |
| **Linux / Steam Deck** | **Wine / Proton / Gamescope**（Steam、Lutris、Heroic、Bottles、umu） | 扫描各启动器与 Flatpak 的 Wine Prefix 内 `mods/` | 安装器自动在 `ViceHook.ini` 设置 `[overlay] in_frame=1`，避开 Wine+DXVK D2D 崩溃与 Gamescope 透明窗口黑屏 | `vicehook` (`auto`) | 已适配，征集实测 |
| **macOS (M1–M5)** | **Florida Driving Sim (FDS)** | `~/Library/Application Support/Florida Driving Sim/mods/LeonidaSub/` | 需 `ViceHook 0.33.0+`（通过 `FdsGetModHostApi` 桥接至 Metal 画面）；修改插件后需重启游戏 | `vicehook` (`auto`) | 已适配，征集实测 |
| **macOS (M1–M5)** | **WinMac** | `$WINMAC_DIR` 或 `~/WinMac*/target/*/release/mods/` | 启动需加 `WINMAC_MODS=1`；上游原版需 `WINMAC_GPU=d3d12` + `in_frame=1`（`WinMac-flash` 分支支持 `metal`） | `vicehook` (`auto`) | 已适配，征集实测 |

> `ScarlettMac`、`Silvex`（macOS）与 `Vesper`（Windows）目前没有公开插件加载接口，暂不支持。

### 渲染后端（可在游戏内 `\` → 高级 → 渲染后端实时切换）

| 后端 | 绘制方式 | 适用场景 | OBS「游戏源捕获」 |
| --- | --- | --- | --- |
| **`auto`（默认）** | 按运行环境选择并回退 | 原生 Windows 优先用 `dcomp`（初始化失败时依次尝试 `single_swapchain → layered → vicehook`）；Wine/Proton、macOS FDS 与 WinMac 下自动选用 `vicehook` | 随实际激活后端 |
| **`dcomp`** | DirectComposition 多图层合成 | Windows 11 默认路径；路人头顶与歌词使用独立 144 Hz 视觉层，支持 HDR 纸白亮度自动跟随或固定尼特值 | 否（用窗口或显示器捕获） |
| **`single_swapchain`** | DirectComposition 单交换链 | 供部分对多 `IDCompositionSurface` 子图层兼容性不佳的显卡驱动使用 | 否 |
| **`layered`** | Win32 `UpdateLayeredWindow` | 绕开 DirectComposition 与 DWM MPO/Flip 管线，用于排查驱动引起的透明层泛白或闪烁 | 否 |
| **`vicehook`** | WIC 离屏排版 + `setTexturePixels` 局部纹理缓存 | 按单条字幕/面板缓存子矩形纹理（仅文字变化时重传像素，位置跟随与淡入淡出不重传），由 ViceHook / VISE 绘制；适用于 Wine/Proton/Gamescope、macOS Metal 桥接与独占全屏 | 支持（`ViceHook.ini` 开启 `in_frame=1` 时画入游戏帧） |
| **PengVIn Vulkan**（Linux `.so`） | `cosmic-text` 排版 + `Overlay::canvas_draw` | Linux `PengVIn` 原生路径，不依赖 Windows GDI/DirectWrite，支持中日韩、泰文、西里尔与拉丁文字描边渲染 | 支持（直接合成在游戏 Vulkan 帧内） |

---

## 多语言界面与字幕包

### 15 种界面与警情卡语言

游戏内 5 页设置面板（42 项）、警情卡状态词（目击、出行方式、车身与衣着颜色、车型分类、威胁标签、增援单位与重大事件提示）、安装器与诊断输出内置以下 15 种语言（默认 `ui_language = "auto"` 跟随系统语言，也可在设置面板第一行手动指定）：

`English (en)` · `简体中文 (zh-Hans)` · `繁體中文 (zh-Hant)` · `日本語 (ja)` · `한국어 (ko)` · `Русский (ru)` · `Français (fr)` · `Deutsch (de)` · `Italiano (it)` · `Polski (pl)` · `Português - Brasil (pt-BR)` · `Español (es)` · `Español - Latinoamérica (es-419)` · `ไทย (th)` · `Türkçe (tr)`

在非中文语言下，未安装对应译文包的频道或未译句子会直接显示英文原文（双语模式下自动单行显示，不重复画两行英文）；警情卡上的具体街区地名和虚构车名保留英文原名。

### 字幕库与社区语言包

字幕加载器支持上游 [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) 的 `SPEC.md v1` 目录规范（`<db_root>/languages/<locale>/{music,radio,npc,police_unified}.sqlite`）与 `index.json` 在线目录：

| 字幕语言 | 代码 | 车载电台 (`radio`) | 路人对话 (`npc`) | 警用无线电 (`police`) | 歌曲歌词 (`music`) | 说明 |
| --- | --- | --- | --- | --- | --- | --- |
| **English (SDH)** | `en` | 33,728 条 (100%) | 82,134 条 (100%) | 1,114,648 条 (100%) | 33,918 条 (100%) | 基准库自带完整四路英文原文字幕 |
| **简体中文** | `zh-Hans` | 33,728 条 (100%) | 82,134 条 (100%) | 1,114,648 条 (100%) | 33,800+ 条 (99.6%) | 安装器默认下载 |
| **繁體中文** | `zh-Hant` | 33,728 条 (100%) | 82,134 条 (100%) | 1,114,648 条 (100%) | 33,800+ 条 (99.6%) | 安装器可选，或执行 `leonidasub-pack fetch <db> --lang zh-Hant` |
| **한국어（韩语）** | `ko` | 33,728 条 (100%) | 82,134 条 (100%) | 1,114,648 条 (100%) | 回退英文原文 | 安装器可选，或执行 `leonidasub-pack fetch <db> --lang ko` |
| **Русский（俄语）** | `ru` | 1,214 条（持续更新） | 回退英文原文 | 回退英文原文 | 回退英文原文 | 执行 `leonidasub-pack fetch <db> --lang ru`，未译条目自动显示英文原文 |
| **其他社区语言包** | 任意 BCP-47 | 视包内覆盖而定 | 视包内覆盖而定 | 视包内覆盖而定 | 视包内覆盖而定 | 放入 `LeonidaSub/db/languages/<locale>/` 即可识别，缺失频道或条目回退英文原文 |

制作第三方翻译包时，可用 `leonidasub-pack verify-pack <目录或.zip>` 本地检查 SQLite 表结构、`meta` 字段、UTF-8 编码与时间轴顺序，格式说明见 [CONTRIBUTING.zh-CN.md](CONTRIBUTING.zh-CN.md#数据与翻译)。

---

## 按键与手柄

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

| 按键 / 输入 | 作用 |
| --- | --- |
| `\`（反斜杠） | 打开或关闭 5 页[游戏内设置面板](docs/settings.zh-CN.md)（面板内 `End` 换页、`PgUp` / `PgDn` 选行、`-` / `=` 修改或绑键） |
| **暂停菜单入口** | 在原生 `PengVIn` 下，打开游戏暂停菜单可直接选择 **Settings → PengVIn → Mods → LeonidaSub** |
| **手柄操作（仅面板打开时生效）** | `方向键上/下` 选行、`方向键左/右` 修改、`LB` / `RB` 换页、`A`（×）切换、`B`（○）返回或关闭；面板关闭时不读取也不拦截手柄按键 |
| `End` | 开关四路字幕位置预览 |
| `;`（分号） | 循环切换已安装的字幕语言（含 `en` 英文原文） |
| `Page Up` | 显示或隐藏全部字幕 |
| `Page Down` | 在「仅译文」和「双语」之间切换车台、路人与警频 |
| `Pause` | 写入单次探测快照至 `LeonidaSub.probe.log` |
| `Insert` | ViceHook 热重载全部插件 |

修改会立即生效并保留原注释写回 [`LeonidaSub.toml`](LeonidaSub.example.toml)。在支持 `inputOwnerPush` 的宿主（`ViceHook 0.21+`）上，打开面板期间会暂停向后层修改器传递键盘与手柄输入。

---

## 运行开销

脚本侧轮询采用无锁内存读取（不每帧调用抢占 `g_AudioScriptLock` 的语音 native）、无星时跳过全局语音池遍历、路人遮挡射线分帧摊销（600 ms 缓存）以及 VAD 可读内存区间缓存；111 万条警频库在内存中只保留 `wave_hash -> bank` 索引，命中时按主键单行读取 SQLite（进程常驻内存增量约 90–110 MiB）。

Windows x64 内存基准（`cargo test --release --locked -p leonida-probe scanner_poll_cost -- --nocapture`）：

| 采样路径 | 中位数耗时 | P95 耗时 | 占 60 FPS 单帧（16,667 µs）比例 |
| --- | ---: | ---: | ---: |
| 仅警频接收器可听性检查（未绑定） | 0.76 µs | 0.81 µs | < 0.005% |
| 完整采样（无星，无活跃接收器） | 1.05 µs | 1.12 µs | < 0.007% |
| 完整采样（有星，警员单发回复） | 1.70 µs | 2.19 µs | 0.01% |
| 完整采样（无星，附近警车/警员空间接收） | 4.80 µs | 4.86 µs | 0.03% |
| 完整采样（128 槽含 16 名行人 + 异车前台 + 末槽空间命中） | 12.03 µs | 12.90 µs | 0.07% |

常规轮询间隔不低于 75 ms；两次轮询之间渲染线程按 144 Hz 独立插值更新路人头顶位置与歌词滚动。

---

## 实测反馈与问题报告

以下环境目前缺少足够的实机样本，如果你在这些配置上跑通或遇到问题，欢迎反馈：

- **Linux / Steam Deck**：原生 `PengVIn 0.3.2`（SteamOS / RADV）下的多语种字体渲染与帧率表现；Proton / GE-Proton + Gamescope 下 `vicehook`（`in_frame=1`）全屏表现。
- **macOS Apple Silicon**：`Florida Driving Sim`（`ViceHook 0.33.0+` Metal 桥接）与 `WinMac`（`WINMAC_MODS=1`）下的画面缩放与手柄面板操作。
- **显卡、显示与录屏**：AMD RDNA / Intel Arc / 双显卡笔记本、21:9 与 32:9 超宽屏、HDR（含 RenoDX）、DLSS / FSR 帧生成及 OBS 游戏源录制。
- **其他启动器**：纯 `VISE`（`plugins/` 目录）、`AmericasLauncher`、`VILauncher`、`Kelvaroq`、`ReVIctory`、`Nerr`、`Vodka-RDNA`。

### 导出诊断文件

1. 在游戏内按 `\` → **高级** → 选中 **导出诊断信息** 按 `=`（或在游戏外运行安装器 / `leonidasub-pack diag`）。
2. 同目录会生成 `LeonidaSub.diag.txt`（记录版本、宿主兼容层、渲染后端、语言包覆盖、25 个内存特征点状态及最近报错，自动脱敏系统用户名和本地路径）。
3. 在 [GitHub Issues](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose) 或 [Discussions](https://github.com/Rakanrkk/LeonidaSub/discussions) 附上 `LeonidaSub.diag.txt`（如有画面异常可附截图）。

- 代码与多语言界面改进欢迎直接提 PR（编译说明见 [CONTRIBUTING.zh-CN.md](CONTRIBUTING.zh-CN.md)）。
- 外部字幕包的译文错漏字请反馈至上游 [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/issues)。

---

## 常见问题

<details>
<summary><b>1. Windows Defender 或杀毒软件拦截安装器或 <code>.asi</code>？</b></summary>

`.asi` 插件会注入游戏进程并读取内存，没有商业代码签名的开源二进制文件常会触发启发式误报。所有发行文件均由 [GitHub Actions CI](.github/workflows/ci.yml) 从仓库源码自动构建并附带 `SHA256SUMS.txt`，请只从本仓库 [Releases](https://github.com/Rakanrkk/LeonidaSub/releases) 下载并核对哈希。
</details>

<details>
<summary><b>2. 进游戏按 <code>\</code> 没反应，也没有字幕？</b></summary>

先运行 `leonidasub-pack doctor` 自检，或依次排查：
1. **`larp` 安全模式**：上次游戏崩溃或被强杀后，`larp` 下次启动会禁用所有插件；正常退出游戏重开一次即可。
2. **启动器插件开关未开**：`ReVIctory` 需设 `VICTORY_MODS=1`；`Nerr` 需勾选 **Load local DLL and ASI mods**（`LARP_LOAD_MODS=1`）；macOS `WinMac` 需加 `WINMAC_MODS=1`；Linux `PengVIn` 需在启动器 **Mods** 页开启 `LeonidaSub`。
3. **纯 `VISE` 目录放错**：目录内有 `vise_core.dll` 时，`LeonidaSub.asi` 应放在 `plugins/`，且不要在 `mods/` 另放一份 `ViceHook.dll`。
4. **特殊键盘布局**：部分欧式键盘（如意大利语布局）上 `\` 位于 `1` 左侧，会被 ViceHook 当作控制台键拦截；可在 `LeonidaSub.toml` 将 `[hotkeys] panel_vk` 改为 `0x79`（`F10`）。
</details>

<details>
<summary><b>3. OBS「游戏源捕获」录不到字幕，或 Steam Deck 游戏模式下黑屏/闪烁？</b></summary>

1. 按 `\` → **高级** → 将 **渲染后端** 设为 `vicehook`（Linux 与 macOS 下 `auto` 已默认选用）。
2. 在 `ViceHook.dll` 同目录的 `ViceHook.ini` 中确认：
   ```ini
   [overlay]
   in_frame=1
   ```
   字幕会直接画入游戏呈现帧，OBS 游戏源、Steam 录屏和 Gamescope 均可正常采集与显示。
</details>

<details>
<summary><b>4. 歌曲有歌词，但部分电台主持人对话、新闻或广告没字幕？</b></summary>

游戏电台会在同一条流上复用等长广告、新闻或长节目，依赖本地 `audio.rpf` 的录音哈希表区分。安装器和 `leonidasub-pack install / update` 默认会自动生成该索引；若游戏本体移动过位置或放在未被扫到的目录，手动运行一次后重启游戏即可：
```text
leonidasub-pack index-radio "D:\Games\Example\audio.rpf" "./LeonidaSub/db"
```
</details>

<details>
<summary><b>5. 透明覆盖层出现白块或画面泛白（部分 Win11 24H2 / 双显卡环境）？</b></summary>

`v0.2.8+` 已修复双显卡跨卡合成与 Windows 自动颜色管理（ACM）泛白问题。若特定驱动仍有异常，按 `\` → **高级** → 将 **渲染后端** 改为 `layered` 或 `vicehook`，立即生效无需重启。
</details>

---

## 文档索引

- [游戏内 5 页设置与配置项说明](docs/settings.zh-CN.md) · [English](docs/settings.md)
- [安装、离线复用、修复与卸载说明](docs/installer.md)
- [架构设计：从音频状态到画面合成](docs/design.zh-CN.md) · [English](docs/design.md)
- [四路播放实例匹配分析](docs/m0-analysis.md) · [English](docs/m0-analysis.en.md)
- [1.0.2.1 25 个内存特征锚点与偏移表](docs/m0-offsets.md) · [English](docs/m0-offsets.en.md)
- [警频接收器判定与日志排查](docs/police.md) · [English](docs/police.en.md)
- [AI Agent 无交互安装规程 (`llms.txt`)](llms.txt)
- [构建与贡献指南](CONTRIBUTING.zh-CN.md) · [English](CONTRIBUTING.md)
- [发版校验](docs/releasing.zh-CN.md) · [路线图](ROADMAP.md) · [更新记录](CHANGELOG.md)

---

## 来源、许可与致谢

LeonidaSub 仅用于离线单人故事模式，代码按 [MIT 许可](LICENSE) 开源。**本仓库不包含任何游戏二进制、音频、台词、歌词或字幕数据库文件**；各部分来源与许可相互独立：

| 组成部分 | 作者 / 上游仓库 | 许可 |
| --- | --- | --- |
| 早期电台与播客字幕数据 [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) | Richard Lew（`@liusihang`） | 见原仓库 |
| 四路字幕数据库发行 [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) 与多语言社区翻译 [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) | LocalizationPlus 团队（基于 Likely7 与社区的 [Veyra](https://github.com/Likely7/Veyra-NRVideo)）及各语种译者 | 软件 GPL-3.0 / 社区原创译文 CC BY-SA 4.0；数据不随本仓分发，由用户安装时按需下载 |
| 四路浮层界面参考 [GameSub Overlay（GSO）](https://github.com/jimokulou2-ops/gamesub-overlay) | `@jimokulou2-ops` | 见原仓库 |
| Rust 进程内探测、四后端渲染、Linux `PengVIn` 插件与三端安装工具 | LeonidaSub | [MIT](LICENSE) |

LeonidaSub 早期参考了 GSO 的数据库组织方式、双语布局与警情面板思路。上游版本记录与第三方依赖许可详见 [NOTICE.md](NOTICE.md#简体中文)。

致谢：[ViceHook](https://github.com/0x000NULL/vicehook) 作者 Ethan Aldrich、[GTA VI NativeDB](https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md)（CC BY 4.0）与 ScriptHook VI 贡献者、`pengvin-mod`（MIT）SDK 作者、参与歌词排版的 `@zeke-chin`、社区翻译项目全体译者，以及协助排查问题与贡献修复的 `@life2015`、`@rimu2222`、`@3035444613a-cmyk`、`@macjasontk`、`@hl1944059072-stack`。

[构建与贡献](CONTRIBUTING.zh-CN.md) · [架构设计](docs/design.zh-CN.md) · [路线图](ROADMAP.md) · [安全报告](SECURITY.md#中文)
