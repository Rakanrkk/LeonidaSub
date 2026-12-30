<div align="center">

<img src="docs/assets/cover.svg" alt="LeonidaSub" width="100%">

<br/>

<a href="README.md">English</a> &nbsp;&middot;&nbsp;
<b>简体中文</b> &nbsp;&middot;&nbsp;
<a href="docs/i18n/README.zh-Hant.md">繁體中文</a> &nbsp;&middot;&nbsp;
<a href="docs/i18n/README.ja.md">日本語</a> &nbsp;&middot;&nbsp;
<a href="docs/i18n/README.ko.md">한국어</a> &nbsp;&middot;&nbsp;
<a href="docs/i18n/README.ru.md">Русский</a> &nbsp;&middot;&nbsp;
<a href="docs/i18n/README.fr.md">Français</a> &nbsp;&middot;&nbsp;
<a href="docs/i18n/README.de.md">Deutsch</a>
<br/>
<a href="docs/i18n/README.it.md">Italiano</a> &nbsp;&middot;&nbsp;
<a href="docs/i18n/README.pl.md">Polski</a> &nbsp;&middot;&nbsp;
<a href="docs/i18n/README.pt-BR.md">Português (Brasil)</a> &nbsp;&middot;&nbsp;
<a href="docs/i18n/README.es.md">Español</a> &nbsp;&middot;&nbsp;
<a href="docs/i18n/README.es-419.md">Español (Latinoamérica)</a> &nbsp;&middot;&nbsp;
<a href="docs/i18n/README.th.md">ไทย</a> &nbsp;&middot;&nbsp;
<a href="docs/i18n/README.tr.md">Türkçe</a>

<br/>
<br/>

<a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/Rakanrkk/LeonidaSub?style=flat-square&amp;color=ce5578&amp;label=Release"></a>
<a href="https://github.com/Rakanrkk/LeonidaSub/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/Rakanrkk/LeonidaSub/total?style=flat-square&amp;color=2ab7a9&amp;label=Downloads"></a>
<a href="https://github.com/Rakanrkk/LeonidaSub/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/Rakanrkk/LeonidaSub/ci.yml?branch=main&amp;style=flat-square&amp;label=Win%20%7C%20Linux%20%7C%20macOS%20CI"></a>
<img alt="GTA VI 1.0.2.1" src="https://img.shields.io/badge/GTA%20VI-1.0.2.1%20(1794606036)-3c3c3c?style=flat-square">
<img alt="Cues" src="https://img.shields.io/badge/Cues-1.26M%2B%20%C2%B7%204%20Channels-0ea5e9?style=flat-square">
<img alt="i18n" src="https://img.shields.io/badge/i18n-15%20UI%20Languages%20%2B%20English%20SDH-6366f1?style=flat-square">
<a href="LICENSE"><img alt="MIT" src="https://img.shields.io/badge/License-MIT-10b981?style=flat-square"></a>
<a href="https://qm.qq.com/q/NOtXjDYGAM"><img alt="QQ 群 1141623969" src="https://img.shields.io/badge/QQ%E7%BE%A4-1141623969-12b7f5?style=flat-square"></a>

<br/>

<a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe"><b>下载 Windows 安装器</b></a> &nbsp;&middot;&nbsp;
<a href="#安装">安装</a> &nbsp;&middot;&nbsp;
<a href="#自动更新">自动更新</a> &nbsp;&middot;&nbsp;
<a href="#支持平台与启动器">支持平台</a> &nbsp;&middot;&nbsp;
<a href="#多语言界面与字幕包">语言与字幕</a> &nbsp;&middot;&nbsp;
<a href="#按键与手柄">按键与手柄</a> &nbsp;&middot;&nbsp;
<a href="#性能与资源开销">性能开销</a> &nbsp;&middot;&nbsp;
<a href="#征集实测与问题反馈">实测反馈</a> &nbsp;&middot;&nbsp;
<a href="#常见问题">常见问题</a>

</div>

---

> **[v1.2.3](https://github.com/Rakanrkk/LeonidaSub/releases/tag/v1.2.3)** 消除 DLSS 5 帧生成下电台/警频间隙的 `DComp` 偶发闪屏，根治 Native 启动器切换 `vicehook` / `single_swapchain` / `layered` 易崩溃问题（DLSS FG 自动跳过 DX12 `presentRegister`、纹理延迟 8 帧释放、`DComp ↔ SingleSwapchain` 原地切换、`layered` 改用 WARP 软件光栅），并新增头顶字幕遮挡宽限与 24 cm 稳定排序、`GET_GAME_TIMER` 真暂停连续性及 `larp-game-dir.txt` / `DARNER_GAME_DIR` 识别。[布局设置](docs/settings.zh-CN.md#布局)

GTA VI 原版只给主线剧情和过场动画配了字幕——开车时电台主持人的闲聊与新闻插播、几百首歌的歌词、街边路人擦肩而过的对话，还有追捕时警用无线电里的调度播报，游戏里原本都没有字幕。

**LeonidaSub** 直接在游戏进程内读取当前播放的音频状态与说话人位置，把这四路实时字幕连同一块简洁的左上角警情卡片补齐到画面上。支持 **Windows x64**、**Linux / Steam Deck**（原生 `PengVIn` 插件与 Wine / Proton）和 **macOS Apple Silicon**（仅用于离线单人模式，适配 `1.0.2.1` 构建，PE 时间戳 `1794606036`）。

<p align="center">
  <img src="docs/assets/overview-zh.png" alt="" width="100%">
</p>

![](docs/assets/pedestrians.jpg)

<table>
  <tr>
    <td width="50%"><img src="docs/assets/crowd.jpg" alt=""></td>
    <td width="50%"><img src="docs/assets/dispatch.png" alt=""></td>
  </tr>
</table>

https://github.com/user-attachments/assets/746176ee-dc66-49d2-8178-fb070ba08f34

| 频道 | 画面表现 |
| --- | --- |
| **路人头顶对话** | 按 144 Hz 平滑跟随说话人头部移动，走远后自然缩小淡出；多人同时开口会自动错开位置，避开准星与底部剧情对白，隔墙或视线受阻时可自动隐藏 |
| **车载电台** | 主持人串场、新闻、访谈和广告居中显示在原生对白上方；通过本地 `audio.rpf` 录音指纹索引区分时长相近的广告与超 2 小时的电台长节目 |
| **警用无线电 + 警情卡** | 调度字幕居中显示在原生对白下方。默认仅在有星追捕、闪星搜寻，或无星但乘坐在警车内、走近执勤警车/警员可听范围时才出字，平时在室内或普通街道保持静默。左上角警情卡实时整理目击位置、车辆特征、嫌疑人衣着与增援动向，撤回通报时局部清除，消星后自动收起 |
| **右侧滚动歌词** | 电台播歌时在画面右侧高亮当前唱句并平滑滚动，可单显原文、译文或双语对照，也可开关曲名歌手信息卡 |

暂停游戏、切出窗口或进入剧情过场时字幕自动收起，切到电影视角（Cinematic Camera）时照常显示。

---

<a id="安装"></a>
<a id="installation"></a>

## 安装与自动更新

### Windows 图形安装器

如果 Windows 提示缺少 `VCRUNTIME140.dll`，请安装 [Microsoft Visual C++ x64 运行库](https://aka.ms/vc14/vc_redist.x64.exe)。

1. 装好 [ViceHook](https://github.com/0x000NULL/vicehook)（或 [VISE](https://github.com/letilav0/VISE)）并退出游戏，下载运行 [**LeonidaSub-Setup-windows-x64.exe**](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe)（[校验值与发行说明](https://github.com/Rakanrkk/LeonidaSub/releases/latest)）。
2. 安装器会自动定位本机启动器和 `mods/` 目录（纯 VISE 环境会指向 `plugins/`）。选择字幕语言后点击 **安装 / 更新**，安装器会优先复用本机已有字幕库；缺少时自动分段下载并校验（基准库下载约 165 MiB，解压后约占 3 GiB），同时拉取所选社区语言包并建立本地 `audio.rpf` 电台索引。
3. 按 `End` 打开布局预览，左键拖动字幕框，右键恢复该框位置，再按 `End` 退出。按 `\` 打开六页设置面板。

**VIctoryBogdy** 请选择当前版本的 `mods` 目录，例如 `v3.1.1\mods`。安装器会读取自定义版本目录。曾手动导入插件 ZIP 的玩家，请先停用导入项，启动并退出一次游戏，再运行安装器。预览正常但没有字幕时，检查该目录下的 `LeonidaSub.probe.log` 是否有 `DB Ready`。

> **离线与弱网复用**：网络不稳定时，可先把上游字幕 ZIP 保留原文件名放在安装器同目录，安装器会直接校验复用本地文件、只补缺失分块（详见[安装指南](docs/installer.md)）。

### Linux / Steam Deck（原生 `PengVIn` 与 Wine / Proton）

原生 Linux 工具和插件在 Ubuntu 24.04（glibc 2.39）上测试。若 v1.0.1 无法加载并提示缺少 `GLIBC_2.43`，请重新运行安装脚本直接升级。

在终端执行一行命令即可（自动核对 `SHA256SUMS.txt` 并调用原生 Linux 安装工具，无需通过 Wine 运行安装器）：

```bash
curl -fsSL https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/install.sh | sh
```

- 自动识别原生 **`PengVIn 0.3.2`**（读取 `~/.config/PengVIn/config.toml`，部署 `leonidasub/mod.toml` + `libleonidasub_pengvin.so` 并启用 `.pengvin/state.toml`）以及 **Steam Proton / Flatpak / Lutris / Heroic / Bottles / umu / AmericasLauncher** 等 Wine 前缀（部署 `LeonidaSub.asi` 并在 `ViceHook.ini` 补齐 `[overlay] in_frame=1`）。
- 多个前缀共用同一份字幕库，不重复占空间；无交互或指定目录安装可追加 `-- -s -- --yes --lang zh-Hans` 或 `-- -s -- --yes --mods-folder <路径> --json`。

### macOS Apple Silicon（`Florida Driving Sim` 与 `WinMac`）

在终端跑上面同一条 `install.sh` 命令，或下载 [`LeonidaSub-macos-arm64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-macos-arm64.zip) 解压后双击 **`Install LeonidaSub.command`** 按弹窗引导完成安装。

### 交给 AI 编程助手自动安装

如果你在使用 Claude Code、Codex、Antigravity、Cursor 或 OpenCode，把下面这句发给它即可——它会按仓库内的 [`llms.txt`](llms.txt) 自动定位目录、部署插件、拉取字幕库并运行 `doctor --json` 完成自检：

```text
Install or update LeonidaSub for my GTA VI setup by following https://raw.githubusercontent.com/Rakanrkk/LeonidaSub/main/llms.txt and verify it with leonidasub-pack doctor --json.
```

<a id="更新与卸载"></a>
<a id="updating-and-removal"></a>

### 自动更新

- **后台静默检查与热替换**：Windows（`.asi`）与 Linux 原生 `PengVIn`（`.so`）默认会在启动游戏后后台检查 GitHub 最新发行版（每 6 小时最多检查一次，不拖慢启动），核对 `SHA256SUMS.txt` 校验值后在线完成文件替换并弹出游戏内提示，按 `Insert` 重载插件或下次启动游戏即生效。
- **社区语言包同步与配置保护**：检查更新时也会顺带比对并刷新本地已安装的社区翻译包（如简繁中、韩语、俄语的后续增补与校对），同时原样保留你的 `LeonidaSub.toml`、基准字幕库以及启动器里设置的 `.off` / `.disabled` 开关状态。
- **模式切换与手动更新**：可在游戏内按 `\` → **高级** → **自动更新**（`PengVIn` 下也可在暂停菜单 **Settings → PengVIn → Mods → LeonidaSub**）切换为 `自动`、`仅提示` 或 `关闭`（也可设环境变量 `LEONIDASUB_DISABLE_AUTO_UPDATE=1`），或点击 **检查更新** 立即执行。Wine / Proton、macOS 及游戏外环境可随时在插件目录运行 `leonidasub-pack update`（Windows 下也可运行 `update-leonidasub.bat` 或新版安装器，Linux / macOS 也可重新执行上面的 `install.sh`）。

### 卸载

- **Windows 安装器（VODKA / LARP / Bogdy 等）**：退出游戏，运行 `LeonidaSub-Setup-windows-x64.exe`，选择对应 `mods` 目录后点击 **卸载**（静默命令：`LeonidaSub-Setup-windows-x64.exe --silent --uninstall --dir "<mods目录>"`；追加 `--purge` 可一并删除 `LeonidaSub.toml` 与 `LeonidaSub/db/`）。
- **Windows 手动 ZIP / 命令行**：双击插件目录里的 `uninstall-leonidasub.bat`，或运行 `leonidasub-pack.exe uninstall "<mods目录>"`（追加 `--purge` 同时清理配置与字幕库）。
- **Linux / Steam Deck / macOS**：运行 `curl -fsSL https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/install.sh | sh -s -- --uninstall --yes`（追加 `--purge` 连同配置与字幕库一并清理；也可直接运行 `leonidasub-pack uninstall`）。PengVIn 原生版会自动移除 `.pengvin/state.toml` 中的 `leonidasub` 条目。
- **手动删除**：退出游戏后，删除 `mods/`（VISE 为 `plugins/`）下的 `LeonidaSub.asi`（PengVIn 为 `leonidasub/` 目录）、`LeonidaSub.install.json`、`leonidasub-pack(.exe)` 和相关 `.bat` 脚本即可；如需彻底清除配置与字幕库，再删除 `LeonidaSub.toml` 与 `LeonidaSub/` 目录（不影响游戏本体、`ViceHook.dll` 及其他 Mod）。

<details>
<summary><b>启动器标准包（ViceHook 拖拽包 / VISE <code>.vmod</code>）与命令行工具 <code>leonidasub-pack</code></b></summary>

- **拖入 ViceHook `install.bat`**：下载 [`LeonidaSub-vicehook-mod.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vicehook-mod.zip)（`vicemod.json` 格式）直接拖到 ViceHook 的 `install.bat` 上，再执行一次 `leonidasub-pack fetch ./LeonidaSub/db` 下载字幕库。
- **导入 VISE**：下载 [`LeonidaSub-vise.vmod`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vise.vmod)（`vise.vmod.v1` 格式），用 `vise-manage` 装进 `plugins/`。
- **手动解压 ZIP**：把 [`LeonidaSub-windows-x64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-windows-x64.zip) 解压到 `ViceHook.dll` 旁边，双击 `install-subtitles.bat`（选 `1` 装完整四路，选 `2` 跳过警频仅约 30 MiB），日后也可运行 `update-leonidasub.bat` 更新或 `uninstall-leonidasub.bat` 卸载。
- **`leonidasub-pack` 常用命令**（可加 `--help` 查看完整参数）：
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
  leonidasub-pack uninstall [--purge] [--check] --json
  leonidasub-pack diag --out LeonidaSub.diag.txt
  ```

</details>

---

## 支持平台与启动器

适配游戏主程序：**Xbox Series `1.0.2.1`**（`game_scarlett_master.exe`，PE 时间戳 `1794606036`，Series X 与 Series S 档位共用同一主程序）。

### 兼容层与启动器

| 平台 | 运行时 / 启动器 | 自动识别目录 | 备注 | 默认后端 | 状态 |
| --- | --- | --- | --- | --- | --- |
| **Windows x64** | **larp (LarpCity)** / **larp-more-better** / **CNF-Larp-Community** | `bin/` 上级 `mods/`、`larp.exe` 同级 `mods/`、`%LOCALAPPDATA%\larp\mods` | 游戏被强杀后下次启动会进 Safe Mode（不加载插件），正常退出重开即可 | `dcomp` (`auto`) | 已验证 |
| **Windows x64** | **VODKA** / **Vodka-RDNA** | `launcher-config.json` 目录、`%LOCALAPPDATA%\VODKA\mods`、`%APPDATA%\app.vglalala.vodka-rdna\mods` | 更新时会保留启动器里设的 `.off` / `.disabled` 禁用状态 | `dcomp` / `layered` | 已验证 |
| **Windows x64** | **VIctory** / **VIctory-NVIDIA** / **Bogdy's VIctory** / **foxhound** | `%VICTORY_HOME%\mods`、`%LOCALAPPDATA%\victory\mods`、`victory-*.exe` 同级 `mods/` | 开启 DLSS 帧生成并用 OBS 游戏源录屏时，可切到 `vicehook` + `in_frame=1` | `dcomp` (`auto`) | 已验证 |
| **Windows x64** | **VISE (`letilav0/VISE`)** | Runner 同级 `plugins/`（检测到 `vise_core.dll` 时自动选用） | 无需在 `mods/` 中再放一份 `ViceHook.dll`；直接兼容 VISE `0.30.0-compat` 接口 | `dcomp` / `vicehook` | 已适配，欢迎反馈 |
| **Windows x64** | **AmericasLauncher** / **VILauncher** | 解析 `%LOCALAPPDATA%\AmericasLauncher\config.json` 与 `%APPDATA%\VILauncher\settings.json` | 托管目录和本地自编译 runner 的 `mods/` 都能定位 | `dcomp` (`auto`) | 已适配，欢迎反馈 |
| **Windows x64** | **ReVIctory** / **Nerr** | 游戏目录 `mods/`、`%LOCALAPPDATA%\revictory\mods`、`larp-nerr.exe` 同级 `mods/` | ReVIctory 需加 `VICTORY_MODS=1`；Nerr 需勾选加载本地 ASI（`LARP_LOAD_MODS=1`） | `dcomp` (`auto`) | 已适配，欢迎反馈 |
| **Windows x64** | **darner** / **Kelvaroq** / **Kovak** / **MiniXS** | `%DARNER_HOME%\mods`、`%LOCALAPPDATA%\darner\mods` 或手动指定 | Kelvaroq 需在 Mods 页添加 `ViceHookKelvaroq.dll`；原版 `CNF-Larp`/`GIMZZY` 需 `xinput1_4.dll` | `dcomp` (`auto`) | 已适配，欢迎反馈 |
| **Linux / Steam Deck** | **原生 `PengVIn 0.3.2`**（RADV / Vulkan） | `~/.config/PengVIn/config.toml` 的 `[title].mods` 或 `~/.local/share/PengVIn/mods/leonidasub/` | 原生加载 `libleonidasub_pengvin.so`（ABI `1.8`），可在 `Pause → Settings → PengVIn → Mods` 直接改设置和热键 | 原生 Vulkan `Overlay` | 已适配，欢迎反馈 |
| **Linux / Steam Deck** | **Wine / Proton / Gamescope**（Steam、Lutris、Heroic、Bottles、umu） | 自动扫描各启动器与 Flatpak 的 Wine Prefix 内 `mods/` | 安装器会自动在 `ViceHook.ini` 写入 `[overlay] in_frame=1`，避开 Wine+DXVK D2D 崩溃与 Gamescope 透明窗黑屏 | `vicehook` (`auto`) | 已适配，欢迎反馈 |
| **macOS (M1–M5)** | **Florida Driving Sim (FDS)** | `~/Library/Application Support/Florida Driving Sim/mods/LeonidaSub/` | 需 `ViceHook 0.33.0+`（通过 `FdsGetModHostApi` 桥接进 Metal 画面）；换插件后需重开游戏 | `vicehook` (`auto`) | 已适配，欢迎反馈 |
| **macOS (M1–M5)** | **WinMac** | `$WINMAC_DIR` 或 `~/WinMac*/target/*/release/mods/` | 启动需带 `WINMAC_MODS=1`；上游原版需 `WINMAC_GPU=d3d12` + `in_frame=1`（`WinMac-flash` 分支支持 `metal`） | `vicehook` (`auto`) | 已适配，欢迎反馈 |

> `ScarlettMac`、`Silvex`（macOS）与 `Vesper`（Windows）目前没有对外开放插件加载接口，暂不支持。

### 渲染后端（游戏内 `\` → 高级 → 渲染后端可实时热切换）

| 后端 | 线程与光栅化 / 合成方式 | 性能开销与能力差异 | OBS「游戏源捕获」 |
| --- | --- | --- | --- |
| **`auto`（默认）** | 按环境自动选定并逐级回退 | 原生 Windows 选用 `dcomp`（异常按 `single_swapchain → layered → vicehook` 回退）；Wine/Proton、macOS FDS/WinMac 选用 `vicehook` | 随实际生效后端 |
| **`dcomp`**（原生 Windows 开销最低） | 独立后台线程 + GPU Direct2D + DirectComposition 多图层 | 游戏脚本零阻塞（`Present(0, DO_NOT_WAIT)`）；144/240 Hz 歌词滚动与路人头顶位移走 GPU 子图层动画，不重绘 4K 主缓冲；支持 HDR（`auto` HDR 下走 `BGRA8` MPO） | 否（用窗口或显示器捕获） |
| **`single_swapchain`** | 独立后台线程 + GPU Direct2D + 单交换链 | 支持最高 240 Hz 与 HDR；路人位移或歌词滚动需重绘整张交换链，开销略高于 `dcomp`，供多子图层存在驱动异常时回退 | 否 |
| **`vicehook`** | 游戏脚本纤程同步运行 + CPU WIC/D2D 离屏光栅化 + 紧凑子矩形纹理（`createTextureFromPixels` / `releaseTexture`）；支持 `presentRegister` 的宿主（ViceHook 0.35+ 开 `in_frame=1`）自动用 `D3D11On12` + `Direct2D` 逐帧直绘路人头顶字幕 | 仅在文字或样式变化时重建槽位纹理，静止、位移与淡入淡出零上传；`presentRegister` 无外部窗口并 100% 跟随游戏原生 VRR 帧率（适合 VRR 显示器）；显存占用最小，支持 Wine/Proton/Gamescope、macOS 与独占全屏；仅 SDR | 支持（`ViceHook.ini` 开 `in_frame=1` 时直接录进游戏帧） |
| **`layered`** | 独立后台线程 + 全屏 `UpdateLayeredWindow` | 硬限 60 FPS，仅 SDR；Windows 下合成开销最高，仅作绕开 DComp/MPO 泛白或闪烁的兜底选项 | 否 |
| **PengVIn Vulkan**（Linux `.so`） | `cosmic-text` 排版 + `Overlay::canvas_draw` | Linux `PengVIn` 原生专用，不依赖 Windows 字体组件，支持中日韩、泰文、西里尔与拉丁描边文字渲染 | 支持（原生合成在 Vulkan 游戏帧内） |

原生 Windows 下保持默认的 `auto`（`dcomp`，已消除空闲/静止无意义 `Commit()`）即可获得最低开销、最高流畅度（最高 240 Hz）与 HDR 支持。VRR 显示器如需零外部 HWND 或 OBS「游戏源捕获」，可选用 `vicehook`（ViceHook 0.35+ 开 `in_frame=1`）；独占全屏或 Wine/macOS 同样建议 `vicehook`。

---

## 多语言界面与字幕包

### 15 种界面与警情卡语言

六页设置面板、左上角警情卡（目击状态、出行方式、车身与衣着颜色、车型分类、威胁标签、增援单位与重大事件提示）、安装器与诊断引导内置了 15 种语言（默认跟随系统语言，也可在设置面板首行手动切换）：

`English (en)` · `简体中文 (zh-Hans)` · `繁體中文 (zh-Hant)` · `日本語 (ja)` · `한국어 (ko)` · `Русский (ru)` · `Français (fr)` · `Deutsch (de)` · `Italiano (it)` · `Polski (pl)` · `Português - Brasil (pt-BR)` · `Español (es)` · `Español - Latinoamérica (es-419)` · `ไทย (th)` · `Türkçe (tr)`

切到非中文语言时，若某个频道尚未安装对应语种翻译包（或包内缺少个别条目），会自动回退显示英文原文字幕（双语模式下自动合并成单行，不会上下重复两行英文）；警情卡上的街区名与虚构车名保留英文原名。

### 字幕库与社区语言包

支持上游 [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) 的 `SPEC.md v1` 语言包结构（`<db_root>/languages/<locale>/{music,radio,npc,police_unified}.sqlite`）与在线 `index.json` 目录：

| 字幕语言 | 代码 | 车载电台 (`radio`) | 路人对话 (`npc`) | 警用无线电 (`police`) | 歌曲歌词 (`music`) | 说明 |
| --- | --- | --- | --- | --- | --- | --- |
| **English (SDH)** | `en` | 33,728 条 (100%) | 82,134 条 (100%) | 1,114,648 条 (100%) | 33,918 条 (100%) | 基准库自带完整四路英文原文字幕 |
| **简体中文** | `zh-Hans` | 33,728 条 (100%) | 82,134 条 (100%) | 1,114,648 条 (100%) | 36,213 条 (830 首, 100%) | 4 路合计约 1,266,723 条；安装器默认下载 |
| **繁體中文** | `zh-Hant` | 33,728 条 (100%) | 82,134 条 (100%) | 1,114,648 条 (100%) | 36,213 条 (830 首, 100%) | 4 路合计约 1,266,723 条；安装器可选，或跑 `leonidasub-pack fetch <db> --lang zh-Hant` |
| **한국어（韩语）** | `ko` | 33,728 条 (100%) | 82,134 条 (100%) | 1,114,648 条 (100%) | 回退英文原文 | 3 路合计 1,230,510 条；安装器可选，或跑 `leonidasub-pack fetch <db> --lang ko` |
| **Русский（俄语）** | `ru` | 33,728 条 | 81,631 条 | 1,114,590 条 | 36,213 条 | 4 路合计 1,266,162 条；安装器可选，或跑 `leonidasub-pack fetch <db> --lang ru`（少量未译项自动回退英文原文） |
| **其他自制语言包** | 任意 BCP-47 | 视包内覆盖而定 | 视包内覆盖而定 | 视包内覆盖而定 | 视包内覆盖而定 | 放进 `LeonidaSub/db/languages/<locale>/` 即自动识别，缺行自动用英文兜底 |

如果你在做新语种的翻译包，可以用 `leonidasub-pack verify-pack <目录或.zip>` 在本地一键检查表结构、`meta` 字段、UTF-8 编码和时间轴顺序，规范详见 [CONTRIBUTING.zh-CN.md](CONTRIBUTING.zh-CN.md#数据与翻译)。

---

## 按键与手柄

<table>
  <tr>
    <td width="50%"><img src="docs/assets/settings-zh-Hans-subtitles.png" alt=""></td>
    <td width="50%"><img src="docs/assets/settings-zh-Hans-appearance.png" alt=""></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/assets/settings-zh-Hans-police.png" alt=""></td>
    <td width="50%"><img src="docs/assets/settings-zh-Hans-advanced.png" alt=""></td>
  </tr>
</table>

| 按键 / 输入 | 作用 |
| --- | --- |
| `\`（反斜杠） | 打开或关闭六页[游戏内设置面板](docs/settings.zh-CN.md)（面板内 `Tab` / `Shift+Tab` 换页、`↑ / ↓` 选行、`← / →` 调整、`Enter` 确认、`Esc` 关闭或取消、`Backspace / Delete` 解绑；`End`、`PgUp/PgDn`、`- / =` 仍兼容） |
| **手柄唤出与导航** | **`LB + RB + 方向键下`**（PS `L1 + R1 + ↓`，“双肩键 + 下/字幕区”，可在面板 **快捷键 → 手柄开关面板** 切换预设或关闭）随时打开或关闭设置面板；面板打开期间 `方向键上/下` 选行、`方向键左/右` 调整、`LB` / `RB` 换页、`A`（×）确认、`B`（○）返回或关闭，面板关闭时不拦截任何手柄输入 |
| **PengVIn 菜单集成** | Linux 原生 `PengVIn` 下，也可直接在游戏暂停菜单 **Settings → PengVIn → Mods → LeonidaSub** 里改配置与绑键 |
| `End` | 开关布局预览。左键拖动，右键归位。 |
| `;`（分号） | 循环切换已装好的字幕语言（含 `en` 英文原文） |
| `Page Up` | 显示或隐藏全部字幕 |
| `Page Down` | 在「仅译文」和「双语」之间切换车台、路人与警频 |
| `Pause` | 往 `LeonidaSub.probe.log` 写一次实时探测快照 |
| `Insert` | ViceHook 热重载全部插件 |

面板里的修改立即生效，并会保留原有注释写回 [`LeonidaSub.toml`](LeonidaSub.example.toml)。在支持输入隔离的宿主（`ViceHook 0.21+`）上，打开面板期间会自动隔离按键输入，避免同时误触后层其他修改器菜单。

---

## 性能与资源开销

针对闹市人群、高星追捕和高速跨区流送做了轻量处理：音频探测全部采用无锁内存读取，0 星时不扫描全局语音池，路人视线遮挡射线分摊到多帧并带缓存；111 万条统一警频/语音库在内存中仅保留紧凑索引（进程常驻内存增量约 90–110 MiB），命中时按主键单条读取 SQLite，无需将数 GB 文本常驻内存。底层细节见[架构设计](docs/design.zh-CN.md)。

Windows x64 同进程基准实测（`cargo test --release --locked -p leonida-probe scanner_poll_cost -- --nocapture`）：

| 采样场景 | 中位数耗时 | P95 耗时 | 占 60 FPS 单帧（16,667 µs）比例 |
| --- | ---: | ---: | ---: |
| 仅检查警频接收器可听性（未绑定） | 0.76 µs | 0.81 µs | < 0.005% |
| 完整轮询（0 星，无活跃接收器） | 1.05 µs | 1.12 µs | < 0.007% |
| 完整轮询（有星，警员单发回复） | 1.70 µs | 2.19 µs | 0.01% |
| 完整轮询（0 星，附近警车/警员空间接收） | 4.80 µs | 4.86 µs | 0.03% |
| 完整轮询（128 槽含 16 名行人 + 异车前台 + 末槽空间命中） | 12.03 µs | 12.90 µs | 0.07% |

常规轮询间隔不低于 75 ms；两次轮询之间由渲染线程按 144 Hz 独立插值更新路人头顶位置与歌词滚动。

---

## 征集实测与问题反馈

Windows 主流兼容层均已完成实机测试；以下环境因手头设备有限，无论运行正常还是遇到问题，都很欢迎反馈实测情况：

- **Linux / Steam Deck**：原生 `PengVIn 0.3.2`（SteamOS / RADV）下的多语种字体清晰度与帧率表现；Proton / GE-Proton + Gamescope 下 `vicehook`（`in_frame=1`）全屏表现。
- **macOS Apple Silicon**：`Florida Driving Sim`（`ViceHook 0.33.0+` Metal 桥接）与 `WinMac`（`WINMAC_MODS=1`）下的画面缩放与手柄菜单操作。
- **多显卡、超宽屏与录屏**：AMD RDNA / Intel Arc / 双显卡笔记本、21:9 与 32:9 超宽屏、HDR（含配合 RenoDX）、DLSS / FSR 帧生成及 OBS 游戏源录制。
- **其他启动器**：纯 `VISE`（`plugins/` 模式）、`AmericasLauncher`、`VILauncher`、`Kelvaroq`、`ReVIctory`、`Nerr`、`Vodka-RDNA`。

### 怎么附带诊断信息

1. 在游戏里按 `\` → **高级** → 选中 **导出诊断信息** 按 `=`（游戏外也可直接运行安装器或 `leonidasub-pack diag`）。
2. 同目录会生成一份 `LeonidaSub.diag.txt`，记录版本号、宿主兼容层、当前渲染后端、语言包状态、25 个内存锚点结果与最近报错，并自动脱敏系统用户名和个人路径。
3. 到 [GitHub Issues](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose) 或 [Discussions](https://github.com/Rakanrkk/LeonidaSub/discussions) 附上 `LeonidaSub.diag.txt`（画面异常请附截图）即可。

- 调整匹配逻辑、改进界面或补充多语言界面译文欢迎直接提 PR（构建说明见 [CONTRIBUTING.zh-CN.md](CONTRIBUTING.zh-CN.md)）。
- 外部字幕包内的译文错漏请提交至上游翻译仓 [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/issues)。

---

## 常见问题

<details>
<summary><b>1. Windows Defender 或杀毒软件报毒 / 拦截 <code>.asi</code>？</b></summary>

`.asi` 插件需要加载进游戏进程读取音频内存，未附带商业代码签名的开源模组二进制较易触发杀软启发式误报。所有发行文件均由 [GitHub Actions CI](.github/workflows/ci.yml) 从公开源码自动编译并附带 `SHA256SUMS.txt`，请从本仓库 [Releases](https://github.com/Rakanrkk/LeonidaSub/releases) 下载。
</details>

<details>
<summary><b>2. 进游戏按 <code>\</code> 没反应，也没有任何字幕？</b></summary>

可先运行 `leonidasub-pack doctor` 自动检查，或按以下四项排查：
1. **`larp` 进入了安全模式**：若上次游戏异常退出或被强制结束，`larp` 下次启动会默认禁用所有插件；正常退出游戏后重新启动即可恢复。
2. **启动器的 Mod 开关未开启**：`ReVIctory` 需设环境变量 `VICTORY_MODS=1`；`Nerr` 需勾选 **Load local DLL and ASI mods**（`LARP_LOAD_MODS=1`）；macOS `WinMac` 需带 `WINMAC_MODS=1`；Linux `PengVIn` 需在启动器 **Mods** 页开启 `LeonidaSub`。
3. **纯 `VISE` 放错了目录**：目录内存在 `vise_core.dll` 时，`LeonidaSub.asi` 应放入 `plugins/`，不要在 `mods/` 中额外放置 `ViceHook.dll`。
4. **特殊键盘布局按键冲突**：部分欧式键盘（如意大利语布局）的 `\` 位于数字 `1` 左侧，可能被 ViceHook 的控制台快捷键占用；在 `LeonidaSub.toml` 中将 `[hotkeys] panel_vk` 改为 `0x79`（即 `F10`）即可。
</details>

<details>
<summary><b>3. OBS「游戏源捕获」录不到字幕，或 Steam Deck 游戏模式下黑块 / 闪烁？</b></summary>

1. 按 `\` → **高级** → 将 **渲染后端** 切换为 `vicehook`（Linux 与 macOS 下 `auto` 已默认选用该后端）。
2. 打开 `ViceHook.dll` 旁边的 `ViceHook.ini`，确认包含以下两行：
   ```ini
   [overlay]
   in_frame=1
   ```
   开启后字幕会直接绘入游戏最终呈现帧，OBS 游戏源、Steam 自带录屏与 Gamescope 均可正常采集显示。
</details>

<a id="可选修复--电台节目漏字幕"></a>
<a id="optional-fix-for-missing-radio-programs"></a>
<details>
<summary><b>4. 放歌有歌词，但有些电台主持人聊天、新闻或广告没出字幕？</b></summary>

游戏电台会在同一条流上轮播时长相同的广告、新闻或两小时以上的长节目，需要借助本地 `audio.rpf` 的录音指纹索引来区分具体段落。安装器与 `leonidasub-pack install / update` 默认会自动生成该索引；若之后移动过游戏本体目录，手动执行一次并重启游戏即可：
```text
leonidasub-pack index-radio "D:\Games\Example\audio.rpf" "./LeonidaSub/db"
```
</details>

<details>
<summary><b>5. 画面上出现白色块或整屏泛白（部分 Win11 24H2 / 双显卡笔记本）？</b></summary>

`v0.2.8+` 已修复双显卡跨卡合成与 Windows 自动颜色管理（ACM）导致的泛白。若个别显卡驱动仍有异常，可按 `\` → **高级** → 将 **渲染后端** 切换为 `layered` 或 `vicehook`，即时生效无需重启。
</details>

---

## 文档索引

- [游戏内设置与配置项说明](docs/settings.zh-CN.md) · [English](docs/settings.md)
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

LeonidaSub 仅面向离线单人故事模式，代码以 [MIT 许可](LICENSE) 开源。**本仓库不包含任何游戏二进制、音频、台词、歌词或字幕数据库文件**；各组成部分来源与许可相互独立：

| 组成部分 | 作者 / 上游仓库 | 许可 |
| --- | --- | --- |
| 早期电台与播客字幕数据 [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) | Richard Lew（`@liusihang`） | 见原仓库 |
| 四路字幕数据库发行 [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) 与多语言社区翻译 [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) | LocalizationPlus 团队（基于 Likely7 与社区的 [Veyra](https://github.com/Likely7/Veyra-NRVideo)）及各语种译者 | 软件 GPL-3.0 / 社区原创译文 CC BY-SA 4.0；数据不随本仓分发，由用户安装时按需下载 |
| 四路浮层界面参考 [GameSub Overlay（GSO）](https://github.com/jimokulou2-ops/gamesub-overlay) | `@jimokulou2-ops` | 见原仓库 |
| Rust 进程内探测、四后端渲染、Linux `PengVIn` 插件与三端安装工具 | LeonidaSub | [MIT](LICENSE) |

LeonidaSub 起步时参考了 GSO 的数据库准备方式、双语显示和警情面板布局。完整上游版本记录与第三方依赖许可详见 [NOTICE.md](NOTICE.md#简体中文)。

感谢 [ViceHook](https://github.com/0x000NULL/vicehook) 作者 Ethan Aldrich、整理 [GTA VI NativeDB](https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md)（CC BY 4.0）的 ScriptHook VI 贡献者、`pengvin-mod`（MIT）SDK 作者、参与歌词排版的 `@zeke-chin`、社区翻译项目全体译者，以及帮忙实机复现和贡献修复的 `@life2015`、`@rimu2222`、`@3035444613a-cmyk`、`@macjasontk`、`@hl1944059072-stack`。

[构建与贡献](CONTRIBUTING.zh-CN.md) · [架构设计](docs/design.zh-CN.md) · [路线图](ROADMAP.md) · [安全报告](SECURITY.md#中文)
