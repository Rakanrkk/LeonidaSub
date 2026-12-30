# Changelog · 更新记录

## v1.2.3 (2026-12-30)

### DLSS 5 帧生成闪屏与多后端崩溃修复、头顶字幕稳定性与真暂停连续性升级

从 v1.2.2 或更早版本直接升级即可，保留现有配置与字幕库。

- **修复 DLSS 5 帧生成下电台 DJ 与警用频道偶发闪屏**：`DComp` 覆盖层将窗口资格与当前帧有无字幕解耦，游戏前台活跃期间不再因电台或警频句间停顿反复 `SetRoot(None)` 与 `SW_HIDE`/`SW_SHOWNOACTIVATE`，消除旧帧暴露与 DWM iFlip ↔ MPO 反复切换闪烁；恢复显示改为先绘制/清屏再显示，并将 `PauseWatch` 阈值放宽至 900 ms、警频失联脉动降至 4 Hz，同时保证游戏暂停隐藏后不会被渲染线程顶回。
- **修复三明治原生 + DLSS 5 下切换 `vicehook` / `single_swapchain` / `layered` 后端易崩溃**：
  - `vicehook`：`present_dx12` 检测到 `sl.dlss_g.dll` / `nvngx_dlssg.dll` 时自动跳过 `D3D11On12` `presentRegister` 钩子并无缝回退像素纹理通道；加入静态回调门控防注销 UAF、`ReleaseWrappedResources` 与释放包装资源前后双 `Flush()` 保 `ResizeBuffers` 安全，以及 5 秒限频重试；`VicehookRenderer` 将纹理释放改为延迟 8 帧回收（防 DLSS 帧生成多帧在途 GPU UAF）并将警频板重绘降至 4 Hz。
  - `single_swapchain`：`DComp ↔ SingleSwapchain` 改为原地切换模式，不再销毁重建窗口与 D3D11/DXGI 设备；`OverlayHost::stop()` 改为有界等待防止跨线程死锁。
  - `layered`：改为优先使用 `D3D_DRIVER_TYPE_WARP` 软件光栅并跳过空闲/静态帧重复绘制，零硬件 NVIDIA GPU 与 Streamline 队列干扰。
- **路人头顶字幕稳定性与 24 cm 稳定排序**：每帧 4 次 LOS 探测额度优先分配给已追踪与视野内路人；新增 650 ms 遮挡宽限、+0.4 m / 150 ms 边界迟滞与 120 ms 瞬时读取容错；引入 24 cm 排序迟滞（贯通至碰撞避让排版）与距离字号平滑，消除同车/近距路人反复互换跳动。
- **真暂停连续性、输入收尾与 Native 启动器目录发现**：警务战术板与本地时钟改用 `GET_GAME_TIMER` 步进（兼容 `u32` 回绕与早期 `0` 值保护），长时间 ESC 暂停恢复不再瞬间过期情报；退出布局编辑时排空按住的鼠标键，卸载前释放 ViceHook 输入所有权，配置文件落盘增加 `sync_all`；自动发现与电台索引补齐 `larp-game-dir.txt`、`LARP_GAME_DIR`、`DARNER_GAME_DIR` 以及 `cointosser` / `lmb` 启动器识别。

### DLSS 5 Frame Generation flash & multi-backend crash fixes, overhead stability and pause continuity

Upgrade directly from v1.2.2 or earlier to keep your settings and subtitle library.

- **Eliminate `DComp` flashing during Radio DJ and Police Scanner gaps under DLSS 5 Frame Generation**: Decouples overlay window eligibility from transient content presence so the active gameplay overlay clears once in place instead of toggling `SetRoot(None)` and `SW_HIDE`/`SW_SHOWNOACTIVATE` between cues (preventing stale-frame flashes and DWM iFlip/MPO transitions). Draws before showing on recovery, throttles police lost-visual pulsing to 4 Hz, relaxes `PauseWatch` stall tolerance to 900 ms, and preserves pause-driven hides until the script thread resumes submitting.
- **Fix crashes on `vicehook`, `single_swapchain` and `layered` under Native launchers + DLSS 5**:
  - `vicehook`: Automatically skips the `D3D11On12` `presentRegister` hook when `sl.dlss_g.dll` / `nvngx_dlssg.dll` is loaded (falling back seamlessly to pixel sprites), adds a static callback gate against unregister UAF, double-flushes around wrapped back-buffer teardown for `ResizeBuffers` safety, adds 5 s rate-limited retries, defers texture releases by 8 frames against multi-frame in-flight GPU UAF, and throttles police card pulsing to 4 Hz.
  - `single_swapchain`: Switches `DComp <-> SingleSwapchain` in place without tearing down the overlay HWND or D3D11/DXGI device, and bounds `OverlayHost::stop()` joins against cross-thread deadlocks.
  - `layered`: Defaults to `D3D_DRIVER_TYPE_WARP` software rendering with idle/static frame blit skipping so it never contends with hardware NVIDIA DX12 / Streamline queues.
- **Overhead subtitle stability & 24 cm stable ordering**: Prioritizes tracked and on-screen pedestrians for the per-tick LOS budget, adds 650 ms occlusion grace, +0.4 m / 150 ms range boundary hysteresis, and 120 ms transient read-miss grace, plus 24 cm stable ordering propagated through collision avoidance and smoothed distance scaling.
- **True pause continuity, input cleanup & Native launcher discovery**: Advances police FSM and local-clock fallbacks from `GET_GAME_TIMER` (wrap-safe and zero-guarded) so long ESC pauses no longer expire tactical intel on resume; drains held mouse buttons when leaving layout edit mode, pops ViceHook input ownership before unload, calls `sync_all` when persisting config, and adds `larp-game-dir.txt`, `LARP_GAME_DIR`, `DARNER_GAME_DIR`, `cointosser`, and `lmb` discovery support.

[GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) · [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) · [GameSub Overlay](https://github.com/jimokulou2-ops/gamesub-overlay) · [Credits](NOTICE.md#english) · [项目来源与致谢](NOTICE.md#简体中文)

## v1.2.2 (2026-12-30)

### ViceHook 后端刷新与 DualSense 原生手柄修复、`native/` 运行层启动器支持

从 v1.2.1 或更早版本直接升级即可，保留现有配置与字幕库。感谢 [@Coalmeow](https://github.com/Coalmeow) 贡献 [#21](https://github.com/Rakanrkk/LeonidaSub/pull/21)，以及 `threm` 提供的社区 VRR 补丁思路。

- **VRR / 帧率与路人头顶字幕丝滑度全面治理**：修复 `DComp` 静止路人每帧无条件 144/240 Hz `Commit()`、`SingleSwapchain` / `Layered` 静态歌词持续全屏重绘、隐藏覆盖层未解绑 DComp 视觉树等问题并改用 `FLIP_DISCARD`；全后端路人头顶插值升级为延迟单调三次 Hermite 插值（消除转视角急停/反打晃动）；在 `vicehook` 后端且宿主支持 `presentRegister`（如 ViceHook 0.35+）时，自动启用 `D3D11On12` + `Direct2D` 逐帧直绘路人头顶字幕（无外部窗口、100% 跟随游戏原生 VRR 帧率，不支持时自动回退像素纹理）。
- **设置面板自然快捷键**：面板内新增 `↑ / ↓` 选行、`← / →` 调整、`Enter` 确认、`Tab` / `Shift+Tab` 换页、`Esc` 关闭面板或取消快捷键录制、`Backspace` / `Delete` 解绑（原有 `PgUp` / `PgDn` / `-` / `=` / `End` 全部保留兼容），同步更新面板底部提示与设置文档截图。

- **修复切到 `vicehook` 后端后的界面刷新与面板误关**：`VicehookRenderer` 在内容变更时统一改为 `releaseTexture` + `createTextureFromPixels` 重建局部纹理（静止、移动与淡入淡出仍命中内容哈希零重建），彻底解决部分宿主 `ViceHook.dll`（如 LARP Sandwich）下 `setTexturePixels` 原位刷新未上屏导致面板同尺寸操作卡死的问题；切换后端或关闭 `OverlayHost` 时立即解除 `PauseWatch` 定时并等待回调收尾，修复切到 `vicehook` 360 ms 后面板被误关并重置的问题；`input::attach` 重绑窗口时保留 `panel_open` 状态，`SettingsPanel` 哈希纳入 `ui_locale`。
- **原生 Windows DualSense / DualShock 4 手柄支持**：修复宿主 `getPadState` 返回全 0 时阻塞回退的问题，改为按位合并 `getPadState | XInput | WinMM`；新增 `winmm.dll`（`joyGetPosEx`）原生 Sony DualSense / DualSense Edge / DualShock 4 读取与 2 秒热插拔刷新，无需 DS4Windows 或 Steam Input 即可直接使用 `L1 + R1 + ↓` 开关面板及方向键 / `L1` / `R1` / `✕` / `○` 导航。
- **支持 `native/` 运行层包装目录（[#21](https://github.com/Rakanrkk/LeonidaSub/pull/21)）**：`discovery`、`install`、`update`、电台补索引与 Setup 修复均支持将运行器放在 `<game>/native/` 下的启动器（`native/plugins` 纯 VISE、`native/mods` 与 `native/bin/mods`），复用同级 `native/LeonidaSub/db` 并沿 4 级祖先与 `game-dir.txt` 定位 `audio.rpf`；显式配置的 `general.db_dir` 与运行时/`doctor` 保持独占一致，避免空本地目录遮蔽真实库；同步加固 `running()` 对 `VisePure` 进程检测与 Setup 卸载禁用插件（`.off` / `.disabled`）的真实路径去重与符号链接防护。
- **渲染后端性能说明**：在 README 与设置文档中补全四后端的线程、显存、帧率上限与适用场景对比（原生 Windows 优先 `auto` / `dcomp`，开销最低）。

### ViceHook refresh & native DualSense fixes, and `native/` runner layout support

Upgrade directly from v1.2.1 or earlier to keep your settings and subtitle library. Thanks to [@Coalmeow](https://github.com/Coalmeow) for [#21](https://github.com/Rakanrkk/LeonidaSub/pull/21) and `threm` for the community VRR patch idea.

- **VRR, frame-pacing & overhead smoothness overhaul**: Fixes unconditional 144/240 Hz `DComp` `Commit()` on stationary pedestrians, continuous full-screen redraws for static lyrics on `SingleSwapchain` / `Layered`, and hidden overlays not detaching the DComp visual tree, and switches to `FLIP_DISCARD`. Upgrades overhead tracking across all backends to delayed monotone cubic Hermite interpolation (eliminating whip/recoil on rapid camera turns and stops). On `vicehook` hosts exposing `presentRegister` (e.g. ViceHook 0.35+), automatically draws overhead captions per-present via `D3D11On12` + `Direct2D` (zero external window, locked to native game VRR frame rate; falls back to pixel textures when unsupported).
- **Natural settings-panel keyboard controls**: Adds `↑ / ↓` to select rows, `← / →` to adjust, `Enter` to confirm, `Tab` / `Shift+Tab` to switch tabs, `Esc` to close the panel or cancel shortcut capture, and `Backspace` / `Delete` to unbind (retaining `PgUp` / `PgDn` / `-` / `=` / `End` compatibility), with updated panel footer hints and settings screenshots.

- **ViceHook texture refresh & backend-switch fixes**: `VicehookRenderer` now releases and recreates changed sub-rectangle textures (`releaseTexture` + `createTextureFromPixels`) instead of calling `setTexturePixels` in place (keeping idle, movement, and fade frames at zero uploads), preventing frozen same-size updates (such as in-panel navigation) on host `ViceHook.dll` builds like LARP Sandwich where `setTexturePixels` does not refresh the GPU texture. Disarms `PauseWatch` cleanly when switching to `VicehookRenderer` so the settings panel is no longer dismissed and reset 360 ms after switching, preserves `panel_open` across window re-attach, and hashes `ui_locale` into `SettingsPanel`.
- **Native Windows DualSense / DualShock 4 gamepad support**: Bitwise-merges `getPadState`, `XInput`, and a new `winmm.dll` (`joyGetPosEx`) Sony PlayStation controller reader (DualSense, DualSense Edge, DualShock 4, with 2 s hot-plug detection) so native USB/Bluetooth PlayStation controllers work for `L1 + R1 + ↓` panel toggling and menu navigation without DS4Windows or Steam Input.
- **`native/` runner wrapper support ([#21](https://github.com/Rakanrkk/LeonidaSub/pull/21))**: Discovery, install, update language-pack sync, radio indexing, and Setup repair now support launchers wrapping `vise_core.dll` / `ViceHook.dll` inside `<game>/native/` (`native/plugins`, `native/mods`, `native/bin/mods`), reusing sibling `native/LeonidaSub/db` and locating `audio.rpf` up to 4 ancestors plus `game-dir.txt`. Enforces exclusive `general.db_dir` semantics, skips empty local dirs/language folders, detects running `VisePure` hosts, and hardens Setup uninstall path deduplication for `.off`/`.disabled` plugins and symlink guards for `--purge`.
- **Backend comparison docs**: Documents thread model, overhead, VRAM, refresh ceilings, and recommendations across all four Windows render backends (`auto`/`dcomp` has the lowest overhead on native Windows).

[GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) · [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) · [GameSub Overlay](https://github.com/jimokulou2-ops/gamesub-overlay) · [Credits](NOTICE.md#english) · [项目来源与致谢](NOTICE.md#简体中文)

## v1.2.1 (2026-12-29)

### 歌词自适应对齐与紧凑行高、战术板自由拖拽、系统界面语言修复

从 v1.2.0 或更早版本直接升级即可，保留现有配置与字幕库。感谢 [@Coalmeow](https://github.com/Coalmeow) 贡献 [#20](https://github.com/Rakanrkk/LeonidaSub/pull/20)，以及 [@zhangjisheng1990](https://github.com/zhangjisheng1990)（[#18](https://github.com/Rakanrkk/LeonidaSub/issues/18)）与 [@qq571935385](https://github.com/qq571935385)（[#19](https://github.com/Rakanrkk/LeonidaSub/issues/19)）的反馈。

- **界面语言跟随系统（[#20](https://github.com/Rakanrkk/LeonidaSub/pull/20)）**：修复默认 `ui_language = "auto"` 下警频说话人标签、战术卡时间/状态词、设置面板与通知回退英文的问题。在 `leonida-core` 统一实现 15 国系统语言探测（Windows 读取 `GetUserDefaultUILanguage()`，Linux 读取 `LC_ALL` / `LC_MESSAGES` / `LANG`），ASI、PengVIn 与安装器共享同一套解析路径。
- **歌词三区自动对齐与按行数自适应高度（[#18](https://github.com/Rakanrkk/LeonidaSub/issues/18)）**：在 `End` 布局预览拖动歌词框时，按水平位置自动切换左对齐（贴左边缘）、居中对齐与右对齐，并同步调整背景渐变与歌名/均衡器方向；歌词框高度随 `max_visible_lines` 与字号动态缩放，1–2 行去掉多余上下留白并居中显示，支持紧贴屏幕顶部或底部居中放置（DComp、ViceHook 与 Linux PengVIn 全端一致）。
- **警情战术板手动拖动与仅字幕模式完善（[#18](https://github.com/Rakanrkk/LeonidaSub/issues/18)、[#19](https://github.com/Rakanrkk/LeonidaSub/issues/19)）**：`End` 预览新增战术板拖拽框，支持左键拖动、右键归位，并在 `\` → **布局**页提供「战术板左右 / 上下位置」（`card_offset_x` / `card_offset_y`）；手动定位后不再随歌词自动左右翻转，切换**警务 → 战术板位置**预设或**重置全部布局**会归零偏移。将「歌词字号 / 歌词背景浓度」归入**样式**页，保持各页不超 12 行。同时关闭**战术板**与**事件横幅**可仅保留警情字幕，并在预览中隐藏战术板拖拽框。
- **跨平台完整卸载支持（[Discussion #17](https://github.com/Rakanrkk/LeonidaSub/discussions/17)）**：新增 `leonidasub-pack uninstall [--purge] [--check]`、`install.sh --uninstall`、`uninstall-leonidasub.bat` 及 Windows 安装器 `--purge` 选项（支持同时清理 `LeonidaSub.toml` 与 `LeonidaSub/db/`），补齐 Unix 安装脚本卸载选项、PengVIn `.pengvin/state.toml` 条目清理与 README/文档卸载指引。

### Auto-aligned compact lyrics, draggable police board and system UI language fix

Upgrade directly from v1.2.0 or earlier to keep your settings and subtitle library. Thanks to [@Coalmeow](https://github.com/Coalmeow) for [#20](https://github.com/Rakanrkk/LeonidaSub/pull/20), and [@zhangjisheng1990](https://github.com/zhangjisheng1990) ([#18](https://github.com/Rakanrkk/LeonidaSub/issues/18)) and [@qq571935385](https://github.com/qq571935385) ([#19](https://github.com/Rakanrkk/LeonidaSub/issues/19)) for the feedback.

- **Honor system UI language for `ui_language = "auto"` ([#20](https://github.com/Rakanrkk/LeonidaSub/pull/20))**: Fixes default `auto` falling back to English on police dispatch speaker labels, tactical board timestamps/headlines, settings panels, and notifications. Unifies 15-locale OS detection (`GetUserDefaultUILanguage()` on Windows, `LC_ALL` / `LC_MESSAGES` / `LANG` on Linux) in `leonida-core` across ASI, PengVIn, and Setup.
- **Auto-aligned lyrics and dynamic line-count height ([#18](https://github.com/Rakanrkk/LeonidaSub/issues/18))**: Dragging lyrics in the `End` layout preview automatically switches text, gradient veil, and header/equalizer alignment across left, center, and right zones. Lyrics box height now scales with `max_visible_lines` and `font_scale` so 1–2 lines sit centered in a compact box flush against the top or bottom screen edge across DComp, ViceHook, and Linux PengVIn.
- **Draggable police tactical board and captions-only polish ([#18](https://github.com/Rakanrkk/LeonidaSub/issues/18), [#19](https://github.com/Rakanrkk/LeonidaSub/issues/19))**: Adds mouse dragging and right-click reset for the police tactical board in `End` preview, plus **Board · horizontal / vertical** (`card_offset_x` / `card_offset_y`) on the **Layout** tab (moving lyrics text size and background to **Appearance** so every tab stays within 12 rows). Manual placement disables auto-flip opposite lyrics; switching **Board position** presets or **Reset all layouts** clears offsets. Disabling both **Tactical board** and **Event banner** keeps dispatch captions only and hides the board preview frame.
- **Full cross-platform uninstall support ([Discussion #17](https://github.com/Rakanrkk/LeonidaSub/discussions/17))**: Adds `leonidasub-pack uninstall [--purge] [--check]`, `install.sh --uninstall`, `uninstall-leonidasub.bat`, and Windows Setup `--purge` (to optionally remove `LeonidaSub.toml` and `LeonidaSub/db/`), along with Unix Setup uninstall support, PengVIn `.pengvin/state.toml` cleanup, and README/docs uninstall guides.

[GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) · [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) · [GameSub Overlay](https://github.com/jimokulou2-ops/gamesub-overlay) · [Credits](NOTICE.md#english) · [项目来源与致谢](NOTICE.md#简体中文)

## v1.2.0 (2026-12-28)

### 原生对白动态避让、增量字幕补丁与跨平台稳定性升级

从 v1.1.1 或 v1.0.1 直接升级即可，保留现有配置与字幕库。

- **纯只读原生剧情字幕动态避让**：无 Hook 只读探测游戏原生字幕管理器在屏行数，无对白或单行保持原位，多行与大号原生对白出现时自动上抬电台字幕与路人头顶安全底线，保持四路字幕同屏共存且不遮挡剧情对白。
- **警频闪星与路人头骨精度修复**：修复通缉空心闪星逃脱期间每 250 ms 震荡导致警频静默的问题，以及音频线程并发释放发射器时的整帧静音误判；新增无锁纯内存 `crSkeletonData` 跨模型头骨查找（无脚本句柄的发声路人也可准确锚定），提升人群视线检查吞吐并消除电台预缓冲早弹与时钟停滞。
- **渲染、多语种与输入修复**：修复异步隐藏窗口后覆盖层永不恢复的问题；`vicehook` 后端头顶字幕改为基准字号缩放，消除 Wine / Proton / macOS 移动时的逐帧纹理重建风暴；补齐多屏同独显 HDR 纸白精确匹配、头顶避让警察战术卡与歌词左移自动翻卡、泰文高声调防裁切、繁/日/韩字形与缓存隔离、144 Hz 急停阻尼以及游戏失焦手柄焦点守卫。
- **Linux / Steam Deck 原生 PengVIn 增强**：纯 Rust 解析 `fontconfig` 与 `/run/host/fonts`、支持超 45 MiB Super-OTC 字体与按语种切换字形、补齐自定义字体配置与热重载；新增 FFI 结构体大小校验、退出游戏 `SIGTERM` 宽限收尾、1280×800 战术卡裁剪与拖动准星光标。
- **上游 `v1.4.2` 增量补丁与安装更新加固**：内置社区翻译索引同步至 `v1.4.2`（俄语补齐全部四路、中文歌词扩充至 36,213 条），接入通道级 `.json.gz` 增量补丁链与单通道 `.sqlite.gz` 基线更新，单通道更新流量从百兆级降至百 KB–数 MB 级；新增 `HTTPS_PROXY` / `NO_PROXY` 代理支持、tar 解压前 PAX 路径校验、单锁事务、Wine 盘符路径转换、更多启动器识别与更严密的诊断日志脱敏。

### Dynamic native dialogue avoidance, incremental subtitle patches and cross-platform fixes

Upgrade directly from v1.1.1 or v1.0.1 to keep your settings and subtitle library.

- **Read-only native dialogue avoidance**: Reads the game's native subtitle manager without hooks to detect active on-screen lines. Radio captions and pedestrian overhead limits stay in place when clear and lift automatically for multiline or large native dialogue so all four channels remain simultaneous without overlapping story captions.
- **Flashing-star dispatch and lock-free skeleton precision**: Fixes the 250 ms wanted-state oscillation that silenced police captions during flashing-star escapes, plus emitter-pool scan races. Adds lock-free `crSkeletonData` head-bone lookup across models (including speech-only peds without script handles), raises crowd LOS throughput, and fixes prebuffered radio early firing and stalled clocks.
- **Rendering, typography and input fixes**: Recovers overlays hidden externally by timeout or window transitions; scales `vicehook` overhead textures from a fixed raster to eliminate per-frame texture rebuild storms on Wine / Proton / macOS; matches multi-monitor HDR white levels by display device; avoids the police tactical board and flips the board away from left-docked lyrics; fixes Thai tone clipping, Traditional Chinese / Japanese / Korean glyph selection and cache keys, 144 Hz sudden-stop braking, and unfocused gamepad gating.
- **Native Linux / Steam Deck PengVIn improvements**: Parses `fontconfig` and `/run/host/fonts` in pure Rust, raises the font cap to 128 MiB for Super-OTC packages, matches glyph locale to the selected language, and adds hot-reloadable custom font settings. Adds FFI struct size guards, graceful `SIGTERM` updater shutdown, 1280×800 tactical card clipping, and a drawn drag cursor.
- **Upstream `v1.4.2` incremental patches and updater hardening**: Syncs the bundled translations index to `v1.4.2` (full 4-channel Russian and 36,213 music cues) and implements per-channel `.json.gz` patch chains with `.sqlite.gz` baseline fallback, cutting routine pack updates from ~135 MB to kilobytes or a few megabytes. Adds `HTTPS_PROXY` / `NO_PROXY` support, pre-extraction tar/PAX path validation, single-lock update transactions, Wine drive-path translation, broader launcher discovery, and stricter diagnostic sanitization.

[GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) · [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) · [GameSub Overlay](https://github.com/jimokulou2-ops/gamesub-overlay) · [Credits](NOTICE.md#english) · [项目来源与致谢](NOTICE.md#简体中文)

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
