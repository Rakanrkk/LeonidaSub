# 全平台运行时、框架与多语种生态档案（2026-12-25）

目标构建统一为 Xbox Series `1.0.2.1`（`game_scarlett_master.exe`，PE 时间戳 `1794606036`，`6,829` 个 native，主窗口类 `sgaWindowClass` / 标题 `"Americas"`）。Series X 与 Series S 档位共用同一二进制映像。

## 1. Windows x64 运行时与启动器路径

| 运行时 / 启动器 | 可执行文件 | `mods` 探测路径与优先级 | 加载条件与注意事项 |
| --- | --- | --- | --- |
| `larp` (LarpCity) / `larp-more-better` / `CNF-Larp-Community` / `CNF-Larp-AMD` | `larp.exe` | 1. `bin/` 上级 `mods/`；2. `larp.exe` 同级 `mods/`；3. `%LOCALAPPDATA%\larp\mods`；4. `LARP_MODS_DIR`（存在 `larp-launcher.exe` 时忽略） | 异常退出后首次启动进入 Safe Mode 不加载插件（`LARP_SAFE_MODE=0` 可覆盖）；占用 `F5–F10` |
| `Nerr` | `larp-nerr.exe` | 同 `larp` | 需设置 `LARP_LOAD_MODS=1` 或在启动器勾选加载本地 DLL/ASI |
| 原版 `CNF-Larp` / `GIMZZY` | `larp.exe` | `larp.exe` 同级或 `bin/` 上级 `mods/` | 无内置加载器，需在 `larp.exe` 同级放 ViceHook `xinput1_4.dll` |
| `VODKA` | `vodka.exe` | 1. `%APPDATA%\app.skuza.vodka\launcher-config.json` 的 `paths.modsDir`；2. `%LOCALAPPDATA%\VODKA\mods`；3. `vodka.exe` 同级 `mods/`；4. `LARP_MODS_DIR` | 禁用插件后缀为 `.off` 或 `.disabled`，更新时须保留禁用态 |
| `Vodka-RDNA` | `vodka.exe` | `%APPDATA%\app.vglalala.vodka-rdna\mods` | RDNA 分支 |
| `VIctory` / `VIctory-NVIDIA` | `victory.exe` | `%VICTORY_HOME%\mods`，未设时 `%LOCALAPPDATA%\victory\mods` | 占用 `F1–F3`、`F7–F9`；DLSS FG 2x 下需 `ViceHook.ini` `[overlay] in_frame=1` |
| `foxhound` | `victory.exe` | 固定 `%LOCALAPPDATA%\victory\mods`（忽略 `VICTORY_HOME`） | — |
| `Bogdy's VIctory` | `victory-{amd,nvidia,intel}.exe` | 可执行文件同级 `mods/` | `%LOCALAPPDATA%\VIctoryBogdy\` 及 `launcher\versions\*` |
| `ReVIctory` | `victory.exe`（与游戏同目录） | 1. 游戏目录 `mods/`；2. `%LOCALAPPDATA%\revictory\mods` | 需 `VICTORY_MODS=1` |
| `darner` | `darner.exe` | `%DARNER_HOME%\mods`，未设时 `%LOCALAPPDATA%\darner\mods` | 占用 `F1`、`F5`、`F6`、`F8–F10` |
| `Kelvaroq` | `kelvaroq-engine.exe` | 用户自选（含 `ViceHook.dll` 与 `ViceHookKelvaroq.dll`） | 需在启动器 Mods 页手动添加 `ViceHookKelvaroq.dll` |
| `Kovak` / `MiniXS` | `kovak.exe` / `MiniXS.exe` | `%APPDATA%\app.kovak\mods` / `%LOCALAPPDATA%\minixs\mods`（或 exe 同级 `mods/`） | — |
| `Keystone` / `Leonida` | `leonida.exe` 等 | `mods\.keystone` 所在 `mods/` | 仅识别带 `mod.json` 的包 |
| `AmericasLauncher` | 聚合启动器 | 读取 `%LOCALAPPDATA%\AmericasLauncher\config.json`（`VodkaInstallDir`、`CustomRunnersDir`），编译版 VODKA 位于 `sources\vodka\target\release\mods` | — |
| `VILauncher` (`Mandyhub`) | 聚合启动器 | 读取 `%APPDATA%\VILauncher\settings.json`（`install_dir`），扫描 `%LOCALAPPDATA%\{VILauncher,Mandyhub,VI Launcher}` 及 `target\<owner>_<repo>` | — |

## 2. Linux / SteamOS / Steam Deck 双轨生态

### 2.1 原生 Linux 轨道：`PengVIn`（`0.3.2` stable，`pengvin-mod` MIT ABI `1.8`）
- **配置与路径**：
  - 配置文件：`${XDG_CONFIG_HOME:-~/.config}/PengVIn/config.toml`（`game` 为游戏目录，`[title].mods` 为自定义 Mod 根目录）。
  - 程序路径：`${XDG_DATA_HOME:-~/.local/share}/PengVIn/current/pengvin`。
  - 默认 Mods 根目录：`${XDG_DATA_HOME:-~/.local/share}/PengVIn/mods`。
  - 包布局：`<mods_root>/<mod-id>/mod.toml` + `lib<name>.so`（仅加载原生 Linux x86_64 ELF `.so`，不加载 `.asi`）。宿主状态与配置位于 `<mods_root>/.pengvin/{state.toml,hotkeys.toml,config/<mod-id>.toml,data/<mod-id>/,logs/<mod-id>.log}`。
- **ABI `1.8` 能力与限制**：
  - 导出 `pengvin_mod_entry(host: *const HostApi, callbacks: *mut ModCallbacks) -> bool`。
  - `HostApi` 提供 `title_base`、`title_image_size`、`title_timestamp`、`regions.query`（替代 Win32 `VirtualQuery`；不可用 `process_vm_readv`，因显卡映射含 `VM_PFNMAP | VM_IO`）、`memory.read` / `is_readable` / `find_pattern` / `call_win64`（自带 System V ↔ Win64 汇编桥与信号恢复，访问 Win32 TEB `gs:[0x48]` 的游戏函数须在游戏脚本线程调用）、`natives.invoke`（仅脚本线程）。
  - **字体限制**：`pengvin-vk/src/hud/font.rs` 内置 `Overlay::text` 仅含预烘焙 **Inter** `font.bin` 图集，缺字回退 `'?'`，不支持中日韩与泰文。多语种字幕须用纯 Rust 字体排版库光栅化为 RGBA8，经 `Overlay::canvas_create` + `canvas_update` / `canvas_update_rect` + `canvas_draw` 提交到 GPU 合成器。
  - **设置与热键**：通过 `ConfigApi` 与 `host.actions()` 注册后，自动集成进 `PengVIn Launcher → Mods` 与游戏内 `Pause → Settings → PengVIn → Mods`。

### 2.2 Wine / Proton / Steam Deck 轨道
- **Prefix 扫描清单**：
  1. `$WINEPREFIX`、`~/.wine`
  2. Steam / Proton：`~/.steam/steam/steamapps/compatdata/*/pfx`、`~/.local/share/Steam/steamapps/compatdata/*/pfx`、`~/.var/app/com.valvesoftware.Steam/.local/share/Steam/steamapps/compatdata/*/pfx`
  3. Lutris：`~/Games/*` 及 `~/.config/lutris/games/*.yml` 中 `prefix:`
  4. Heroic：`~/Games/Heroic/Prefixes/*/*` 及 Flatpak `~/.var/app/com.heroicgameslauncher.hgl/Games/Heroic/Prefixes/*/*`
  5. Bottles：`~/.local/share/bottles/bottles/*` 及 Flatpak `~/.var/app/com.usebottles.bottles/data/bottles/bottles/*`
  6. umu：`~/Games/umu/*`、`~/.local/share/umu/*`
  7. 专用启动器：`${XDG_DATA_HOME:-~/.local/share}/{AmericasLauncher/prefix,VILauncher/proton/pfx,larp/pfx/pfx}`
- **外置窗口缺陷**：
  - Wine `d2d1` 创建 DC Render Target 依赖 `DXGID3D10CreateDevice`，遇到 DXVK 的 `dxgi.dll` 会直接 abort 进程。
  - X11/Wayland 无 DWM，外置 `WS_EX_TOPMOST` 窗口易被全屏游戏遮挡；**Steam Deck Gaming Mode (Gamescope)** 下独立 `UpdateLayeredWindow` 窗口常出现透明通道变黑屏或抢焦点。
  - 解决方案：在 Wine/Proton 下引导开启 `ViceHook.ini` `[overlay] in_frame=1`（Hook D3D12 `Present` 经 `vkd3d-proton` 帧内合成），配合 `ViceHook` 内存纹理后端上传自绘多语种像素。

## 3. macOS Apple Silicon (M1–M5) 生态

- **`WinMac` (`sahib453/WinMac`)**：
  - 扫描路径：`$WINMAC_DIR`、`~/WinMac*`、`~/Downloads/WinMac*`、`~/Desktop/WinMac*`、`~/Applications/WinMac*`。
  - 插件目录：`<WinMac>/target/<triple>/release/mods`（与 `winmac.exe` 同级）；存档位于 `~/Library/Application Support/WinMac/Saves`。
  - 需 `WINMAC_MODS=1`（或 `WINMAC_MODS_DIR`）启用加载。`WINMAC_GPU=d3d12`（D3DMetal）支持标准绘制与 `in_frame=1`；`WINMAC_GPU=metal` 依赖宿主导出 `winmac_overlay_{register,create_texture,destroy_texture,submit}`（目前仅 `WinMac-flash` 分支提供，上游主分支未导出）。
- **`Florida Driving Sim` (FDS)**：
  - 数据路径：`~/Library/Application Support/Florida Driving Sim`（`fds.toml`、`mods/<name>/`），缓存 `~/Library/Caches/florida-driving-sim`，日志 `~/Library/Logs/florida-driving-sim`。
  - 画面桥接：`ViceHook 0.33.0+` 通过 `FdsGetModHostApi` / `FDS_MOD_HOST_API` 获取 `FdsHost`（144 字节 v1 表），每帧经 `onPresent` + `submit` 将整窗预乘 BGRA 位图交给 FDS Metal 渲染。插件通过 `setTexturePixels` + `drawImage` 绘制的内容会自动汇总上屏。FDS 自行加载同目录 `.asi`，`Insert` 热重载不生效。
- **`ScarlettMac` / `Silvex`**：当前无内置 `.asi` / `ViceHook` 插件加载接口。

## 4. `ViceHook` 与 `VISE` ABI 边界、性能与打包格式

- **`VISE` (`letilav0/VISE`) 兼容层**：
  - 核心文件（`xinput1_4.dll`、`vise_core.dll`、`vise.ini`）位于 runner `.exe` 同级（覆盖 54 种 runner 可执行文件名模式）；`.vmod` 插件位于 `plugins/`，`vise.mod.json` 包位于 `packages/<id>/`。注意：已有 `vise_core.dll` 时不可在 `mods/` 放入第二个 `ViceHook.dll`。
  - 内置 `ViceHook.dll` 桥接（`getHookVersion() == 0x001E00`，212 符号）完整实现了 `<= 0.20.0` 的全部 196 个函数（**含 `0.15+` 的 `createTextureFromPixels` 与 `setTexturePixels`**），但**缺失 `0.21.0–0.29.2` 的 109 个函数**（无 `drawBlur`、`drawTextStyled`、`layerBegin`、`inputOwnerPush`、`pauseRowAdd`），且导出序号与上游错位。
  - **二进制兼容铁律**：全部通过 `GetProcAddress` 按函数名动态解析；核心功能仅依赖 `<= 0.20.0` 导出，`0.21+` 导出全部作为 `Option` 可选增强，即可单 `.asi` 通吃 `ViceHook` 与纯 `VISE`。
- **`setTexturePixels` 性能约束**（`vicehook/src/overlay.cpp`）：
  - 每次调用均整块拷贝 `vector<uint32_t>` 并触发渲染线程销毁重建 `ID2D1Bitmap`（Wine 软件路径还会二次拷贝）。
  - **严禁每帧上传整屏纹理**：必须按活跃字幕块/卡片拆分**紧凑包围盒纹理**，仅在文字或样式改变时调用 `setTexturePixels`；位置跟随（如路人头顶移动）与淡入淡出仅每帧调用 `drawImage(tex, x, y, w, h, opacity)`，保持零像素拷贝。
- **主流热键占用**：
  - `Insert` 被 `ViceHook` 全局 `reload_key` 独占拦截（且为 `VISE` 新装默认菜单键），不可用作插件自有功能键。
  - `VISE` 菜单打开时占用 `PgUp` / `PgDn` / `Home` / `End`；`ViceMenu`（`F4`）打开时 `End` 为收藏键；菜单关闭时 `\`、`End`、`;`、`PgUp`、`PgDn`、`Pause` 均无默认冲突。
- **标准包格式**：
  - `ViceHook` 包：顶层仅允许 `vicemod.json` + `asi/LeonidaSub.asi`（支持 `install.bat -Mod`、拖拽安装及 `vicehook.com/mods/` `list.json` 收录）。
  - `VISE` 包：`.vmod`（`vmod.json` + `plugins/LeonidaSub.asi`，带 SHA-256）或 `vise.mod.json`。
  - `Keystone` / `Leonida`：`mod.json`（`type: "plugin"`）。

## 5. 全球多语种字幕与术语生态

- **Xbox 原生 13 语种**：`en`（唯一配音 + 字幕）、`fr`、`de`、`it`、`ja`、`ko`、`pl`、`pt-BR`、`ru`、`es-MX` (`es-419`)、`es-ES` (`es`)、`zh-Hans`、`zh-Hant`。社区活跃高需求非官方语种含 `tr`（土耳其语）、`th`（泰语）、`ar`（阿拉伯语）、`fa`（波斯语）、`uk`（乌克兰语）、`vi`（越南语）、`id`（印尼语）。
- **`GTAVI-LocalizationPlus-Translations`（`SPEC.md` Schema v1）**：
  - 发布索引：`releases/latest/download/index.json` + `pack.<locale>.zip`（解压至 `<db_root>/languages/<locale>/<resource_id>.sqlite` + `pack.json`，`resource_id` 含 `music`、`radio`、`npc`、`police_unified`）。
  - `v1.3.0` 已发版：`zh-Hans`（4 库 1,264,310 条）、`zh-Hant`（4 库 1,264,310 条）、`ko`（缺 `music`，其余 3 库 1,230,510 条）、`ru`（首批 `radio` 1,214 条；PR #17–#19 正补齐 `npc`/`music`/`police`，PR #16 扩容 `music` 至 830 首 34,918 条）。
  - **缺译回退契约**：表 `subtitle_cue(audio_id, a, b, src, zh, speaker)` 保留全量行，未译行 `zh = ""`；非中文语种若某频道无对应 `<locale>/<resource_id>.sqlite`，须借用基准库的时间轴与 `src` 并启用 `subtitle_source_only = true`（屏蔽基准库 `zh` 中文译文），确保输出纯净英文原文（同时天然满足欧美母语/听障玩家的四路英文 SDH 无障碍字幕需求）。
  - **官方术语表**：`glossary/official/` 提供 12 门官方语言的 172 条带 GTA VI label 哈希的对照 CSV（涵盖地名、电台、节目、角色、载具）。
