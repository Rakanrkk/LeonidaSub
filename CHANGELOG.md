# Changelog · 更新记录

## v1.1.1 (2026-12-26)

### 可自定义的字幕布局

从 v1.0.1 直接升级即可，保留现有配置和字幕库。Linux 原生 PengVIn 插件已移除对 glibc 2.43 的依赖。若 v1.0.1 在 Ubuntu 24.04 无法加载，请按 [Linux 安装指南](README.zh-CN.md#linux--steam-deck原生-pengvin-与-wine--proton) 重新安装。

- [#16](https://github.com/Rakanrkk/LeonidaSub/issues/16) 关闭设置后按 **End**，拖动电台、歌词或警频字幕框。松开左键保存，右键点击单个框让它归位。切出游戏会取消未完成的拖动。
- 按 `\` 打开设置，在**布局**页用键盘或手柄微调电台和歌词位置、宽度、歌词字号和背景浓度。**警务**页可独立设置警频字幕位置和宽度。重置布局会保留语言、快捷键和字幕库。
- 未移动过的字幕沿用默认避让区域。路人字幕会避开移动后的字幕框。[布局操作](docs/settings.zh-CN.md#布局)

### Custom subtitle layout

Upgrade directly from v1.0.1 to keep your settings and subtitle library. The native Linux PengVIn plugin no longer requires glibc 2.43. If v1.0.1 failed to load on Ubuntu 24.04, rerun the installer using the [Linux instructions](README.md#linux--steam-deck-native-pengvin--wine--proton).

- [#16](https://github.com/Rakanrkk/LeonidaSub/issues/16) With settings closed, press **End** and drag the radio, lyrics or dispatch frame. Release to save or right-click a frame to restore its position. Leaving the game window cancels an unfinished drag.
- Open **Layout** in settings to fine-tune radio and lyrics placement, width, lyrics text size and background opacity with a keyboard or controller. **Police** has separate dispatch position and width controls. Layout resets preserve language, shortcuts and database settings.
- Unmoved captions keep their default safe areas. Nearby speech avoids the repositioned frames. [Layout controls](docs/settings.md#layout)

[GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) · [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) · [GameSub Overlay](https://github.com/jimokulou2-ops/gamesub-overlay) · [Credits](NOTICE.md#english) · [项目来源与致谢](NOTICE.md#简体中文)

## v1.0.1 (2026-12-26)

### 安装与字幕位置

- [#15](https://github.com/Rakanrkk/LeonidaSub/issues/15) Windows 安装器会读取 VIctoryBogdy 的版本选择和自定义目录，跳过菜单与导入缓存。预览正常但游戏没有字幕时，退出游戏，重新运行安装器，核对所选版本的 `mods` 目录。安装器可从旧目录迁移完整字幕库。
- [#16](https://github.com/Rakanrkk/LeonidaSub/issues/16) 电台字幕为多行游戏对白留出更多空间。Linux 原生 PengVIn 的歌词移到右侧，避开底部对白区。

### Installation and subtitle placement

- [#15](https://github.com/Rakanrkk/LeonidaSub/issues/15) Windows Setup reads the selected VIctoryBogdy version and custom install location and skips the menu and import caches. If the preview works but live captions are missing, close the game, rerun Setup and check the selected version’s `mods` folder. Setup can migrate a complete subtitle library from an earlier installation.
- [#16](https://github.com/Rakanrkk/LeonidaSub/issues/16) Radio captions leave more space for multiline dialogue. On native Linux PengVIn, lyrics move to the right side above the dialogue area.

[GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) · [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) · [GameSub Overlay](https://github.com/jimokulou2-ops/gamesub-overlay) · [Credits](NOTICE.md#english) · [项目来源与致谢](NOTICE.md#简体中文)

## v1.0.0 (2026-12-25)

**全平台正式版：15 国语言界面与战术情报卡、上游 `SPEC.md v1` 语言包与四路英文 SDH 回退、原生 Linux `PengVIn` `.so` 插件、四后端自适应渲染与三端一键/AI Agent 无交互安装。**
- **15 国语言界面与警频战术情报卡**：新增 `en`、`zh-Hans`、`zh-Hant`、`ja`、`ko`、`ru`、`fr`、`de`、`it`、`pl`、`pt-BR`、`es`、`es-419`、`th`、`tr` 共享词库，覆盖 5 页设置面板、警频战术卡动态状态词、安装器向导与 CLI 提示。非中文语种下街区地名与虚构车名保留英文原名，杜绝混入中文。
- **上游 `SPEC.md v1` 多语言包与四路英文无障碍字幕（SDH）**：支持双目录布局（`<db_root>/languages/<locale>/{music,radio,npc,police_unified}.sqlite` 与传统路径）；非中文语种遇到缺译频道时自动启用 `subtitle_source_only` 输出纯净英文原文，双语模式下单行去重；残缺包自动补齐基准库缺失行；坏包非致命跳过。
- **四后端自适应与 `vicehook` 内存纹理后端**：新增 `auto` 与 `vicehook` 渲染后端。Wine/Proton/Gamescope、macOS `Florida Driving Sim` 与 `WinMac` 自动选用基于紧凑包围盒内存纹理的 `vicehook` 后端（仅在文字或样式变化时调用 `setTexturePixels`，移动与淡入淡出帧零像素拷贝）；原生 Windows 优先 `dcomp`，失败时按 `dcomp` → `single_swapchain` → `layered` → `vicehook` 自动降级。
- **原生 Linux `PengVIn 0.3.2` `.so` 插件**：抽离跨平台 `leonida-probe` 核心，新增 `leonida-pengvin`（`libleonidasub_pengvin.so`），使用 `cosmic-text` 多语种排版与 `Overlay` GPU 画布合成，并接入 `ConfigApi` 与 `ActionsApi`。
- **后台自动更新、空心闪星通缉识别、市民短语音回退与一键脱敏诊断**：支持后台静默检查并在线热替换完成插件与已安装社区语言包更新（高级页可选 `自动` / `仅提示` / `关闭` 或手动点击 **检查更新**）；直读玩家底层法务对象识别空心搜寻星（`☆☆`）阶段的通缉等级，补齐搜寻逃脱期间的警频播报与路人库外短惊呼的安全回退；面板支持 **`LB + RB + 方向键下`** 手柄组合键随时开关（含 XInput 回退与面板内预设选择，可在 **快捷键 → 手柄开关面板** 切换或关闭），打开期间支持手柄方向键/LB/RB/A/B 导航及可选输入隔离（`inputOwnerPush` / `holdGamePad`）；设置面板高级页、安装器与 `leonidasub-pack diag` 均可导出脱敏的 `LeonidaSub.diag.txt`。
- **三端一键安装、标准启动器包与 AI Agent 无交互 CLI**：覆盖 Windows、Linux/Steam Deck（含原生 `PengVIn` 与全部 Wine/Proton/Flatpak/Lutris/Heroic/Bottles/umu 前缀）与 macOS Apple Silicon；随版产出 `LeonidaSub-Setup-windows-x64.exe`、`LeonidaSub-linux-x64.tar.gz`、`LeonidaSub-macos-arm64.zip`、`LeonidaSub-vicehook-mod.zip`、`LeonidaSub-vise.vmod` 与 `install.sh`；新增 `llms.txt` 及 `leonidasub-pack` 的 `discover`、`install --yes --json`、`doctor --json`、`langs`、`fetch --lang`、`verify-pack` 与 `diag` 子命令。

**Cross-platform `v1.0.0` release: 15-language UI and tactical dispatch card, upstream `SPEC.md v1` language packs with 4-channel English SDH fallback, native Linux `PengVIn` `.so` plugin, 4-backend adaptive rendering, and one-shot / AI Agent headless installation.**
- **15-language UI and police tactical card**: Shared catalog for `en`, `zh-Hans`, `zh-Hant`, `ja`, `ko`, `ru`, `fr`, `de`, `it`, `pl`, `pt-BR`, `es`, `es-419`, `th`, and `tr` covering the 5-page settings panel, dispatch card labels, installer dialogs, and CLI output. Non-Chinese locales keep English street and vehicle names with no stray Chinese text.
- **Upstream `SPEC.md v1` language packs and 4-channel English SDH**: Loads both `<db_root>/languages/<locale>/{music,radio,npc,police_unified}.sqlite` and legacy paths. Untranslated channels on non-Chinese locales enable `subtitle_source_only` for clean English captions (deduplicated to a single line in bilingual mode), partial packs merge missing baseline rows, and corrupt packs skip safely with warnings.
- **Adaptive 4-backend rendering and `vicehook` texture backend**: Adds `auto` and `vicehook`. Wine/Proton/Gamescope, macOS `Florida Driving Sim`, and `WinMac` automatically select the compact bounding-box `vicehook` texture backend (calling `setTexturePixels` only on content/style changes, with zero pixel uploads during movement or fades). Native Windows prefers `dcomp` and falls back through `single_swapchain` → `layered` → `vicehook`.
- **Native Linux `PengVIn 0.3.2` `.so` plugin**: Extracts the cross-platform `leonida-probe` core and adds `leonida-pengvin` (`libleonidasub_pengvin.so`) with `cosmic-text` shaping, GPU `Overlay` canvas composition, and `ConfigApi` / `ActionsApi` integration.
- **Background auto-update, evasion wanted-star tracking, ped speech fallback, and sanitized diagnostics**: Checks and completes verified plugin and community language-pack updates in the background with live in-use file replacement (configurable under Advanced as `Auto` / `Notify` / `Off` plus manual **Check updates**); reads the underlying wanted object during hollow-star (`☆☆`) search/evasion phases and safely recovers unindexed short pedestrian reactions from the unified speech index; supports **`LB + RB + D-Pad Down`** gamepad panel open/close toggle (with XInput fallback and in-panel preset selector under **Shortcuts → Gamepad open**), plus gamepad navigation while open with optional `inputOwnerPush` / `holdGamePad` isolation, and exports sanitized `LeonidaSub.diag.txt` reports.
- **Three-platform installers, standard mod packages, and AI Agent CLI**: Detects launchers across Windows, Linux/Steam Deck (native `PengVIn` plus Wine/Proton/Flatpak/Lutris/Heroic/Bottles/umu prefixes), and macOS Apple Silicon. Ships `LeonidaSub-Setup-windows-x64.exe`, `LeonidaSub-linux-x64.tar.gz`, `LeonidaSub-macos-arm64.zip`, `LeonidaSub-vicehook-mod.zip`, `LeonidaSub-vise.vmod`, and `install.sh`, alongside `llms.txt` and `leonidasub-pack` subcommands `discover`, `install --yes --json`, `doctor --json`, `langs`, `fetch --lang`, `verify-pack`, and `diag`.

[GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) · [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) · [GameSub Overlay](https://github.com/jimokulou2-ops/gamesub-overlay) · [Credits](NOTICE.md#english) · [项目来源与致谢](NOTICE.md#简体中文)

## v0.2.9 (2026-12-24)

**警频自动可听性判断、单发警员回复与附近执勤警员字幕补齐，以及 5 页全量游戏内设置面板（#13）。**
- **警频接收端可听性判断（默认 `caption_trigger = "auto"`）**：直接核验游戏警频车辆/行人接收器归属、玩家所乘车辆与监听距离，无星身处安全屋或安静街道听不见警频时自动保持静默；无星坐进警车或走近可听范围的警车/警员时自动出字幕（支持半句中途接上、离开即隐藏）；通缉及闪星逃脱阶段全量保底不漏。可选 `auto`、`wanted_only`、`always`，并完整兼容旧版 `show_ambient_captions` 配置。
- **修复警频单发语音漏扫与误报（#13）**：移除对紧邻扫描器的共享全局语音实体（`+0x55C0`）的直接扫描，避免街头路人环境语音进入警频路径或误报 `[M3_MISS]`；改为安全读取游戏警频单发登记表（`g_PoliceScanner + 0x53A0`，表项指针位于 `+0x53A8`，记为 `via=OneShot`），放行警员无线电回复并结合容器、声优与录音时长精准消歧。
- **补齐附近执勤警员头顶字幕**：附近角色语音在 NPC 闲聊库未命中时安全回退查警员字幕库，按活动语音实例与警频严格去重，避免同一台词重复显示。
- **5 页全量游戏内设置面板（按 `\` 打开）**：由 3 页扩展为「字幕 / 样式 / 警务 / 高级 / 快捷键」5 页共 39 项，纳入警频触发模式、战术板/事件横幅/保留情报/锚点位置与时效、渲染后端热切换（`dcomp`/`single_swapchain`/`layered`）、失焦隐藏、路人视线与距离联动、歌词信息卡及诊断日志开关，修改即热生效并原子保注释写回 `LeonidaSub.toml`。另恢复覆盖层实际绘制反馈（`[M3_DRAW]` / `[OVERLAY_ERR]`）。

**Live police scanner audibility gating, one-shot and nearby officer captions, and an expanded 5-page in-game settings panel (#13).**
- **Live receiver-based police audibility (`caption_trigger = "auto"` by default)**: Inspects active police vehicle and ped scanner receivers, player vehicle occupancy, and audio listener distance so inaudible zero-star background broadcasts stay hidden indoors or on quiet streets, while audible scanner traffic inside a police vehicle or near a responding unit appears automatically (including mid-line pickup and exit hiding). Pursuits and flashing-star escapes always remain fully covered. Supports `auto`, `wanted_only`, and `always` with full backward compatibility for `show_ambient_captions`.
- **Fixes missed police one-shot transmissions and false `Auxiliary` misses (#13)**: Stops scanning the adjacent shared global speech entity (`+0x55C0`) directly so unrelated street chatter no longer enters the police probe or logs false `[M3_MISS]` entries. Instead reads the scanner's own one-shot registration list (`g_PoliceScanner + 0x53A0`, entries pointer at `+0x53A8`, logged as `via=OneShot`), stops rejecting registered officer replies under `is_dispatch()`, and disambiguates colliding waves by container, voice, and duration.
- **Nearby officer overhead captions**: Nearby ped lines absent from the NPC chat database fall back safely to the police officer database while deduplicating live active speech against the police channel.
- **Expanded 5-page in-game settings panel (`\`)**: Expands to **Subtitles / Appearance / Police / Advanced / Shortcuts** (39 rows), exposing caption trigger mode, tactical board/banner/retention/anchor/timing controls, hot-swappable render backends (`dcomp` / `single_swapchain` / `layered`), hide-when-unfocused, pedestrian line-of-sight and linked fade distances, lyric header card, and diagnostic logging with live reload and comment-preserving atomic saves. Also restores live overlay presentation feedback (`[M3_DRAW]` / `[OVERLAY_ERR]`).

[GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) · [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) · [GameSub Overlay](https://github.com/jimokulou2-ops/gamesub-overlay) · [Credits](NOTICE.md#english) · [项目来源与致谢](NOTICE.md#简体中文)

## v0.2.8 (2026-12-23)

**修复 DirectComposition 透明覆盖层在部分 Windows 11 24H2 / NVIDIA 环境下出现白色块与整屏泛白的问题，并新增可热切换的兼容渲染后端（#11）。** 移除 `WS_EX_NOREDIRECTIONBITMAP` 窗口上非法的 `SetLayeredWindowAttributes` 调用；修复三处 `IDCompositionSurface::BeginDraw` 缺失 `PushAxisAlignedClip` 导致的共享图集越界清屏；改为按目标窗口所在显示器匹配 `IDXGIAdapter1` 创建 D3D11 设备（避免双显卡笔记本跨卡合成），并在 SDR 模式下显式声明 `DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709` 以规避自动颜色管理（ACM）导致的画面泛白。同时在 `LeonidaSub.toml` 的 `[render]` 新增 `backend` 选项（支持 `"dcomp"`、`"single_swapchain"`、`"layered"`，保存即热切换无需重启游戏），其中 `"layered"` 走经典 Win32 `UpdateLayeredWindow` 路径，彻底绕开 DirectComposition 与 DWM MPO/Flip 管线。

**Fixes white blocks and washed-out transparent overlays under Windows 11 24H2 / NVIDIA environments and adds hot-swappable fallback render backends (#11).** Removes the invalid `SetLayeredWindowAttributes` call on `WS_EX_NOREDIRECTIONBITMAP` windows, adds missing `PushAxisAlignedClip` / `PopAxisAlignedClip` guards around `IDCompositionSurface::BeginDraw` clears to prevent atlas over-clearing, matches the `IDXGIAdapter1` owning the target monitor (preventing cross-GPU composition on Optimus laptops), and explicitly sets `DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709` in SDR mode to prevent Windows 11 ACM washout. Also introduces `[render] backend` (`"dcomp"`, `"single_swapchain"`, or `"layered"`, hot-reloaded without restarting the game), where `"layered"` renders via classic Win32 `UpdateLayeredWindow` and completely bypasses DirectComposition and DWM MPO/Flip pipelines.

[GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) · [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) · [GameSub Overlay](https://github.com/jimokulou2-ops/gamesub-overlay) · [Credits](NOTICE.md#english) · [项目来源与致谢](NOTICE.md#简体中文)

## v0.2.7 (2026-12-22)

**修复电影视角模式（Cinematic Camera）下电台字幕、滚动歌词与路人头顶浮字被隐藏的问题。** 此前电台与路人探测仅以 `CAM::IS_GAMEPLAY_CAM_RENDERING` 作为过场门控，导致玩家在驾驶或漫游时切换电影视角后被误判为过场动画而关闭覆盖层。现新增 `CAM::IS_CINEMATIC_CAM_RENDERING`（`0xCE552407408387F8`）联合判定，电影视角下车台对白、歌词与路人 3D 浮字均正常显示，同时保持剧情过场动画期间自动隐藏。

**Fixes missing radio captions, scrolling lyrics, and pedestrian overhead captions in Cinematic Camera mode.** Radio and pedestrian probes previously gated visibility solely on `CAM::IS_GAMEPLAY_CAM_RENDERING`, which evaluates to `false` when the player enables the cinematic camera and caused LeonidaSub to treat it as a cutscene. Now combines `CAM::IS_CINEMATIC_CAM_RENDERING` (`0xCE552407408387F8`) so radio dialogue, lyrics, and 3D overhead captions remain visible in cinematic view while still hiding during scripted cutscenes.

[GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) · [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) · [GameSub Overlay](https://github.com/jimokulou2-ops/gamesub-overlay) · [Credits](NOTICE.md#english) · [项目来源与致谢](NOTICE.md#简体中文)

## v0.2.6 (2026-12-22)

**修复 ViceHook 热重载 (`Insert`) 触发的 `0xc000041d` 覆盖层回调崩溃。** `LeonidaSubDCompOverlay` 窗口类改用本模块句柄注册并在窗口销毁时注销，窗口过程直接绑定系统 `user32!DefWindowProcW`（转发至 `ntdll!NtdllDefWindowProc_W`），不再向操作系统窗口类表残留指向已卸载 `.asi` 镜像的回调函数指针。

**Fixes `0xc000041d` overlay callback crash on ViceHook hot-reload (`Insert`).** Registers the `LeonidaSubDCompOverlay` window class under the plugin's own module handle, unregisters it on window destruction, and binds `lpfnWndProc` directly to the system `DefWindowProcW` entry point so hot-reloading never leaves a dangling window procedure pointing into an unloaded `.asi` image.

[GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) · [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) · [GameSub Overlay](https://github.com/jimokulou2-ops/gamesub-overlay) · [Credits](NOTICE.md#english) · [项目来源与致谢](NOTICE.md#简体中文)

## v0.2.5 (2026-12-22)

**消除高速驾驶帧毛刺、摊销路人物理射线并自动补齐电台节目索引。** 内存可读区缓存升级为 2048 槽 4-way 组相联并按 `VirtualQuery` 返回的完整 VAD 区间写入，大幅降低高速地图流送时的缓存未命中与 44ms 帧毛刺。路人 3D 遮挡射线改为分帧摊销并加入查库缓存，同时改为无锁读取骨骼矩阵。图形安装器 `leonida-setup` 与命令行更新器 `leonidasub-pack update` 均会在安装、修复或升级时自动探测本地 `audio.rpf` 并生成 `db/radio/recordings.v1.json`，自动补齐等长广告、新闻与超过 2 小时的电台节目字幕。

**Eliminates high-speed streaming frame spikes, amortizes ped raycasts, and auto-indexes local radio recordings.** Upgrades the readable-region cache to a 2048-slot 4-way set-associative cache keyed on full VAD ranges from `VirtualQuery`, eliminating 44ms frame spikes during high-speed map streaming. Amortizes 3D pedestrian occlusion raycasts across frames with database lookup caching and lock-free bone matrix reads. Both `leonida-setup` and `leonidasub-pack update` now automatically detect local `audio.rpf` during install, repair, or update to generate `db/radio/recordings.v1.json`, restoring equal-length ads, news, and 2-hour+ radio show captions without manual commands.

[GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) · [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) · [GameSub Overlay](https://github.com/jimokulou2-ops/gamesub-overlay) · [Credits](NOTICE.md#english) · [项目来源与致谢](NOTICE.md#简体中文)

## v0.2.4 (2026-12-22)

**144Hz 头顶浮字丝滑跟随与脚本线程大幅降耗。** 移除路人探测中每帧抢占 `g_AudioScriptLock` 的 `is_ambient_speech_playing` / `is_scripted_speech_playing` native 调用，改用无锁内存判定；无通缉（`W=0`）时跳过 `g_ActiveSpeechPool` 全量扫描，并将 `ReadableRegionCache` TTL 调至 1 秒，显著降低热闹场景下的脚本线程耗时与 `VirtualQuery` 频率。渲染侧引入 `CreateWaitableTimerExW` 高精度 144Hz 帧步进、30Hz→144Hz 速度前瞻外推与临界阻尼亚像素跟随，移除 DComp 二次延迟拖影与 1.5px 阶梯死区。

**144Hz smooth overhead tracking and major script-thread overhead reduction.** Removes per-frame `is_ambient_speech_playing` / `is_scripted_speech_playing` native calls that contended on `g_AudioScriptLock` in favor of lock-free memory checks, skips full `g_ActiveSpeechPool` scans while not wanted (`W=0`), and raises `ReadableRegionCache` TTL to 1 second to cut frame spikes and `VirtualQuery` churn in crowded scenes. On the render side, adds `CreateWaitableTimerExW` high-resolution 144Hz pacing, velocity dead-reckoning between 30Hz samples with critically damped sub-pixel tracking, and removes secondary DComp delayed-lerp lag and the 1.5px step deadzone.

[GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) · [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) · [GameSub Overlay](https://github.com/jimokulou2-ops/gamesub-overlay) · [Credits](NOTICE.md#english) · [项目来源与致谢](NOTICE.md#简体中文)

## v0.2.3 (2026-12-22)

**修复路人头顶字幕卡住与覆盖层高刷更新，加固生命周期与安全性。** 合入 PR #10 修复主 HUD 静止时路人头顶字幕停止更新、无法跟随 NPC 及语音结束后未消失的问题，并补充歌词独立高刷层。覆盖层宿主线程改为原生 Win32 `CreateThread` 配合 `FreeLibraryAndExitThread` 消除热卸载竞态，使用 Owned `WS_POPUP` 并修复设置面板可见性与急停隐藏。同时加固路人托管数组边界检查、警务时长匹配容差、ZIP 偏移溢出防护与 `leonida-setup` 在 Windows GNU 工具链下的编译兼容。

**Pedestrian overhead refresh, high-refresh overlay, and lifecycle hardening.** Merges PR #10 so overhead pedestrian captions keep updating, follow speakers, and fade out while the main HUD is static, and adds an independent high-refresh lyrics pass. The overlay host thread now uses Win32 `CreateThread` with `FreeLibraryAndExitThread` to prevent unload races, uses an owned `WS_POPUP` window, and fixes settings panel visibility and emergency hide. Also hardens managed nearby-ped decoding bounds, police duration tolerance, ZIP header offset overflow checks, and `leonida-setup` builds on Windows GNU toolchains.

[GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) · [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) · [GameSub Overlay](https://github.com/jimokulou2-ops/gamesub-overlay) · [Credits](NOTICE.md#english) · [项目来源与致谢](NOTICE.md#简体中文)

## v0.2.2 (2026-12-20)

**路人字幕与覆盖层稳定性修复。** 修正 VODKA 0.8.x 路人托管数组解析，恢复路人头顶字幕。游戏窗口被兼容层或分辨率切换重建后，覆盖层会自动重新创建。后台设置面板和预览状态同步也已修正。

**Pedestrian captions and overlay stability fixes.** VODKA 0.8.x managed nearby-ped arrays are decoded correctly, restoring pedestrian captions. The overlay recreates itself after the game window is replaced by a compatibility layer or resolution switch. Background settings and preview state synchronization is also corrected.

[GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) · [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) · [GameSub Overlay](https://github.com/jimokulou2-ops/gamesub-overlay) · [Credits](NOTICE.md#english) · [项目来源与致谢](NOTICE.md#简体中文)

## v0.2.1 (2026-12-20)

**修复 VODKA 0.7.7 下的覆盖层崩溃。** DirectComposition 改由独立宿主线程维护，避免游戏 UI 线程子窗口触发兼容层空指针。路人扫描改用受 ViceHook 保护的 `GET_PED_NEARBY_PEDS`，警务通话和 4K 内置 4x 保持可用。

路人数组解析已兼容 VODKA 0.8.x 的托管数组布局，恢复路人头顶字幕。

游戏窗口重建后自动重新创建覆盖层，避免切换兼容层或分辨率后字幕永久消失。

[GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) · [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) · [GameSub Overlay](https://github.com/jimokulou2-ops/gamesub-overlay) · [Credits](NOTICE.md#english)

**Fixed overlay crashes on VODKA 0.7.7.** DirectComposition now runs in a dedicated host thread instead of a game UI child window. Pedestrian discovery uses the ViceHook-protected `GET_PED_NEARBY_PEDS` wrapper. Police captions and 4K internal 4x remain enabled.

Pedestrian captions now parse the managed nearby-ped array used by VODKA 0.8.x.

The overlay recreates itself after the game window is replaced, so subtitles recover after a compatibility-layer or resolution switch.

[GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) · [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) · [GameSub Overlay](https://github.com/jimokulou2-ops/gamesub-overlay) · [项目来源与致谢](NOTICE.md#简体中文)

## v0.2.0 (2026-12-19)

**游戏内设置与安装维护。** 退出游戏，运行新版 [Windows 安装器](https://github.com/Rakanrkk/LeonidaSub/releases/download/v0.2.0/LeonidaSub-Setup-windows-x64.exe)，选择「安装或升级」。已有的配置与字幕库会保留。改过插件程序文件时，请使用新版安装器，旧版批处理可能覆盖本地修改。

- 按 `\` 打开游戏内设置。**End** 换页，**PgUp / PgDn** 选行，减号或等号调整并保存。可选中英文界面、各频道显示模式、字号、描边、透明度、路人距离、同屏人数及快捷键。
- 关闭面板后，按英文分号切换字幕语言，**PgUp** 显隐，**PgDn** 切换译文和双语。路人和警频缺少繁体字幕时使用简体。无星时开始的警频仍默认隐藏。
- 多人同时开口时，优先给正在说话的人留位置，再安排淡出的字幕。双语长句按画面宽度换行。
- 安装器读取同目录的原版字幕 ZIP，并行下载缺少的部分。中断后重试可复用已校验数据。离线修复和卸载均保留配置、字幕库与其他模组。

**In-game settings and installer maintenance.** Close the game and run the new [Windows installer](https://github.com/Rakanrkk/LeonidaSub/releases/download/v0.2.0/LeonidaSub-Setup-windows-x64.exe). Choose **Install or update** to keep your settings and subtitle library. Use the new installer if you edited any program files. Older batch updaters may overwrite local changes.

- Press `\` to open settings. **End** changes pages, **PgUp / PgDn** select a row and **− / =** adjust and save it. Choose the interface language, channel modes, size, outlines, opacity, distance, visible speaker count and shortcuts.
- With settings closed, the semicolon key changes subtitle language. **PgUp** toggles visibility and **PgDn** switches between translated and bilingual captions. Missing Traditional Chinese tracks use Simplified Chinese. Dispatch calls starting at zero stars remain hidden by default.
- Active speakers take priority over fading captions in crowds. Long bilingual lines wrap to fit the screen.
- Setup reads original subtitle ZIPs beside the EXE and downloads missing parts in parallel. A retry reuses verified parts. Offline repair and uninstall preserve settings, subtitle libraries and other mods.

[GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) · [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) · [GameSub Overlay](https://github.com/jimokulou2-ops/gamesub-overlay) · [Credits](NOTICE.md#english) · [项目来源与致谢](NOTICE.md#简体中文)

## v0.1.6 (2026-12-19)

**修复无通缉时出现听不到的警频字幕。** 游戏有时会推进背景警频的播放时间，即使玩家听不到通话。现在默认忽略无星时开始的通报。消星时战术板立即清空，正在播放的追捕通话可以说完。

退出游戏，运行 **`LeonidaSub-Setup-windows-x64.exe`** 或插件目录中的 `update-leonidasub.bat`。已有配置和字幕库可继续使用。若无星时也能听到警频，可在 `[police]` 中设置 `show_ambient_captions = true`。

**Fixed police captions appearing on quiet streets.** The game can advance a background dispatch clock without playing the call to you. Calls that start at zero stars are now hidden by default. When a pursuit ends, the board clears immediately and the active call can finish.

Close the game and run **`LeonidaSub-Setup-windows-x64.exe`** or `update-leonidasub.bat` in your plugin folder. Keep your current settings and subtitle library. If you hear dispatch at zero stars, set `show_ambient_captions = true` under `[police]`.

[GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) · [LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) · [GameSub Overlay](https://github.com/jimokulou2-ops/gamesub-overlay) · [Credits](NOTICE.md#english) · [项目来源与致谢](NOTICE.md#简体中文)

## v0.1.5 (2026-12-18)

**首次安装请下载 `LeonidaSub-Setup-windows-x64.exe`。** 装好 ViceHook 后退出游戏，运行 EXE，确认插件目录，点“一键安装”。安装器优先复用完整的四路字幕库，缺库时自动下载约 165 MiB。已有配置和旧库会保留。ZIP 供更新器和手动安装使用。

**For a new installation, download `LeonidaSub-Setup-windows-x64.exe`.** Install ViceHook, close the game and run the EXE. Confirm the plugin folder and select **一键安装** (Install). Setup reuses a complete four-channel library or downloads about 165 MiB automatically. Existing settings and libraries are preserved. The ZIP remains available for the updater and manual installs.

[GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) · [LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) · [GameSub Overlay](https://github.com/jimokulou2-ops/gamesub-overlay) · [Credits](NOTICE.md#english) · [项目来源与致谢](NOTICE.md#简体中文)

## v0.1.4 (2026-12-17)

**[Windows x64 ZIP](https://github.com/Rakanrkk/LeonidaSub/releases/download/v0.1.4/LeonidaSub-windows-x64.zip)** · [SHA-256](https://github.com/Rakanrkk/LeonidaSub/releases/download/v0.1.4/SHA256SUMS.txt) · [English guide](README.md) · [中文安装说明](README.zh-CN.md)

### Radio program matching and long broadcasts

- Fixed radio broadcasts longer than two hours being cut off when the slot tune-in offset was used as the duration.
- Hidden radio captions when the playback clock is temporarily unavailable instead of restarting from the first cue.
- Added an optional offline `leonidasub-pack index-radio` command to generate `radio/recordings.v1.json`, distinguishing equal-length news, ads, presenter segments and shows by recording ID on reused streams. See [setup instructions](README.md#optional-fix-for-missing-radio-programs).

**Updating from v0.1.3** — Run `update-leonidasub.bat`, then restart the game or press **Insert** to reload all ViceHook plugins. Keep your existing settings and subtitle files. See [manual updates](README.md#updating-and-removal) for earlier versions.

Thanks to [@life2015](https://github.com/life2015) for the radio matching and timing fixes ([#6](https://github.com/Rakanrkk/LeonidaSub/pull/6)). LeonidaSub builds on Richard Lew’s [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) and [GameSub Overlay (GSO)](https://github.com/jimokulou2-ops/gamesub-overlay) by `@jimokulou2-ops`. The radio work goes back to Richard’s [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH). Thank you to the subtitle authors, translators and HUD contributors. [Full credits](NOTICE.md#english)

### 电台节目匹配与长节目字幕

- 修复超过两小时的电台节目因调台偏移被当作总时长而提前断字的问题。
- 播放时钟暂时失效时隐藏字幕，不再跳回第一句，恢复后继续同步。
- 新增可选离线命令 `leonidasub-pack index-radio`，生成 `radio/recordings.v1.json` 按录音条目哈希区分同长度新闻、广告、主持人串场与节目，避免复用流时漏字幕。详见[使用说明](README.zh-CN.md#可选修复--电台节目漏字幕)。

**从 v0.1.3 升级**可运行 `update-leonidasub.bat`，保留原配置与字幕库。重启游戏或按 **Insert** 重载全部 ViceHook 插件。更早版本请看[手动更新说明](README.zh-CN.md#更新与卸载)。

感谢 [@life2015](https://github.com/life2015) 提交本次电台匹配与计时修复（[#6](https://github.com/Rakanrkk/LeonidaSub/pull/6)）。LeonidaSub 在 Richard Lew 的 [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) 和 `@jimokulou2-ops` 的 [GameSub Overlay（GSO）](https://github.com/jimokulou2-ops/gamesub-overlay) 基础上开发。早期电台字幕来自 Richard 的 [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH)。感谢字幕作者、译者和界面贡献者。[完整署名与上游说明](NOTICE.md#简体中文)

[Report an issue · 问题反馈](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose)

## v0.1.3 (2026-12-14)

**[Windows x64 ZIP](https://github.com/Rakanrkk/LeonidaSub/releases/download/v0.1.3/LeonidaSub-windows-x64.zip)** · [SHA-256](https://github.com/Rakanrkk/LeonidaSub/releases/download/v0.1.3/SHA256SUMS.txt) · [English guide](README.md) · [中文安装说明](README.zh-CN.md)

![Dispatch details and the two radio caption positions](docs/assets/dispatch.png)

### Dispatch timing and report history

- Police captions wait for playback to start. A call can sit in the queue longer than the whole recording. Captions now follow the sound through pauses, jumps and gaps between lines.
- Radio silence leaves the latest reports on screen until a correction, withdrawal or the end of the pursuit. A clock marks older reports. Urgent highlights and event banners still time out.
- Dispatch can describe a vehicle or a person across several calls. The board keeps those details together and separates reports about different suspects.

**Updating from v0.1.2** — Run `update-leonidasub.bat`, then restart the game or press **Insert** to reload all ViceHook plugins. Keep your existing settings and subtitle files. For timed dismissal, set `keep_intel_until_clear = false` under `[police]`. See [manual updates](README.md#updating-and-removal) for earlier versions.

LeonidaSub builds on Richard Lew’s [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) and [GameSub Overlay (GSO)](https://github.com/jimokulou2-ops/gamesub-overlay) by `@jimokulou2-ops`. The radio work goes back to Richard’s [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH). Thank you to the subtitle authors, translators and HUD contributors. [Full credits](NOTICE.md#english)

### 警频字幕与战术板

- 警频录音排队时不再提前出字。即使等待时间超过整段录音的长度，字幕也会在语音起播后按实际进度显示，保留停顿和句间空白。
- 电台安静下来后，战术板保留本轮追捕中最近的有效情报。旧通报带时钟标记，紧急高亮和事件横幅仍会按时结束。更正或撤回只影响相关内容，消星后清空整板。
- 同一车辆或人物分几次播报的描述可以合并，不同嫌疑人的信息分别显示。

**从 v0.1.2 升级**可运行 `update-leonidasub.bat`，保留原配置与字幕库。重启游戏或按 **Insert** 重载全部 ViceHook 插件。要恢复定时收板，在 `[police]` 中设 `keep_intel_until_clear = false`。更早版本请看[手动更新说明](README.zh-CN.md#更新与卸载)。

LeonidaSub 在 Richard Lew 的 [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) 和 `@jimokulou2-ops` 的 [GameSub Overlay（GSO）](https://github.com/jimokulou2-ops/gamesub-overlay) 基础上开发。早期电台字幕来自 Richard 的 [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH)。感谢字幕作者、译者和界面贡献者。[完整署名与上游说明](NOTICE.md#简体中文)

[Report an issue · 问题反馈](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose)

## v0.1.2 (2026-12-14)

**[Windows x64 ZIP](https://github.com/Rakanrkk/LeonidaSub/releases/download/v0.1.2/LeonidaSub-windows-x64.zip)** · [SHA-256](https://github.com/Rakanrkk/LeonidaSub/releases/download/v0.1.2/SHA256SUMS.txt) · [English guide](README.md) · [中文安装说明](README.zh-CN.md)

![Dispatch board and radio layout](docs/assets/dispatch.png)

### Radio and dispatch

LeonidaSub builds on [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) by Richard Lew and the [GameSub Overlay (GSO)](https://github.com/jimokulou2-ops/gamesub-overlay) project by `@jimokulou2-ops`. Thank you to the subtitle authors, translators and HUD contributors. [Full credits](https://github.com/Rakanrkk/LeonidaSub/blob/main/NOTICE.md#english)

- Car radio captions sit above native dialogue and police speech sits below it. Both use the same text renderer. **Page Down** toggles bilingual lines.
- Dispatch follows the playing speech, including delayed cues. The board only opens for extra information. It leaves the game's own stars, status bars and minimap clear. Locations, vehicle descriptions, separate suspects, outfits, reports and unit updates expire as they age.
- Fixed stale pedestrian lines, late radio track changes, lyrics highlighting during gaps, and overlays left behind on pause. Reloading a plugin during database startup is covered by a Windows integration test.
- Added per-channel language fallback and support for ViceHook builds without `gameInView`.

**First install** — Copy the [six plugin files](README.md#installation) next to the active `ViceHook.dll`. Run `install-subtitles.bat` and choose **1** for all channels. Test the layout with **End**. The ZIP contains no game files or subtitle databases.

**Upgrading from v0.1.0 or v0.1.1** — Extract to a separate folder and manually replace the ASI, pack utility, both batch files and example TOML. Keep your own `LeonidaSub.toml` and database. Older updaters may overwrite other files in a shared directory. Restart or press **Insert** in gameplay to reload all ViceHook plugins.

### 中文说明

LeonidaSub 在 Richard Lew 的 [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) 和 `@jimokulou2-ops` 的 [GameSub Overlay（GSO）](https://github.com/jimokulou2-ops/gamesub-overlay) 基础上开发。感谢字幕作者、译者和界面贡献者。[完整署名与上游说明](https://github.com/Rakanrkk/LeonidaSub/blob/main/NOTICE.md#简体中文)

- 车台在原生对白上方，警频在下方，两路共用字体和描边。**Page Down** 切换双语。
- 警频按实际播放进度出字幕。战术板只在有补充情报时展开，避让状态条和小地图，警星沿用原版。位置、车辆、多人衣着和增援按通报更新，过期收起。
- 修复路人旧字幕残留、电台迟到编号漏匹配、间奏高亮和暂停残影。优化加载途中热重载，允许缺少 `gameInView` 的 ViceHook 加载。各频道独立选择可用语言。

**首次安装**请按[插件清单](README.zh-CN.md#安装)复制六个文件，运行 `install-subtitles.bat`，选 **1** 安装四路字幕。**End** 开关预览。

**旧版升级**请单独解压后手动替换 ASI、安装程序、两个批处理文件和示例配置，保留自己的 `LeonidaSub.toml` 和字幕库。旧版更新器可能覆盖其他同名文件。重启游戏或在游玩时按 **Insert** 重载所有 ViceHook 插件。

Tested in single-player on Windows x64 with build 1.0.2.1, Larp and ViceHook 0.3.4. [Feedback · 问题反馈](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose)

## v0.1.1 (2026-12-14)

- Moved scrolling lyrics to independent DirectComposition visuals and measured wrapped lines with DirectWrite.
- Adjusted NPC projection, radio outlines, window positioning and plugin reload behavior.
- Added a GitHub release lookup fallback and checksum verification. [Release](https://github.com/Rakanrkk/LeonidaSub/releases/tag/v0.1.1)

- 滚动歌词使用独立的 DirectComposition 图层，通过 DirectWrite 测量折行后的文字高度。
- 调整路人字幕投影、电台描边、窗口定位和插件重载。
- 为 GitHub 发行版查询增加备用方式和校验值验证。[发行页](https://github.com/Rakanrkk/LeonidaSub/releases/tag/v0.1.1)

## v0.1.0 (2026-12-14)

- Initial Windows plugin for radio, music, ambient dialogue and police dispatch.
- Shipped the subtitle installer, update utility and offline preview. [Release](https://github.com/Rakanrkk/LeonidaSub/releases/tag/v0.1.0)

- Windows 插件支持汽车电台、歌曲、路人语音和警频字幕。
- 随附字幕库安装工具、更新工具和离线预览。[发行页](https://github.com/Rakanrkk/LeonidaSub/releases/tag/v0.1.0)
