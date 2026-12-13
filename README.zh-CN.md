<div align="center">

# LeonidaSub

**GTA VI PC 原生内存直读四路字幕 & 144 Hz 路人头顶 3D 浮字 `.asi` Mod**

零声纹识别 · 亚毫秒无锁直读 · 144 Hz 硬件 GPU 插值 · 4K HDR10 & DLSS 4x MFG 兼容

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![CI](https://github.com/Rakanrkk/LeonidaSub/actions/workflows/ci.yml/badge.svg)](https://github.com/Rakanrkk/LeonidaSub/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Rakanrkk/LeonidaSub?include_prereleases)](https://github.com/Rakanrkk/LeonidaSub/releases)
[![Game Build](https://img.shields.io/badge/GTA%20VI-1.0.2.1%20(1794606036)-green.svg)](#兼容矩阵)
[![Rust](https://img.shields.io/badge/Rust-1.80%2B-orange.svg)](Cargo.toml)

[English](README.md) | **简体中文**

</div>

---

## 为什么选择 LeonidaSub？

传统外置字幕叠加层需要持续录屏/抓桌面音频，再对数 GB 声纹库做实时检索——不仅存在 1–3 秒延迟、占用大量 CPU，在枪战、爆炸或引擎轰鸣时也极易误判或漏检。

**LeonidaSub** 以纯 Rust 单文件 `.asi` 插件形式直接运行在游戏进程内，通过 14 组唯一 AOB 内存锚点无锁直读电台曲目、精确播放时钟、说话路人的 3D 头骨坐标与警用调度队列，彻底告别声纹识别。

| 对比维度 | 传统声纹识别外挂 | **LeonidaSub（原生 `.asi` 直读）** |
| --- | --- | --- |
| 识别延迟与抗干扰 | 1 – 3 秒（枪战/爆炸/引擎声易失灵） | **0 延迟**（直接读取游戏内存状态） |
| 运行时 CPU 开销 | 15 – 30% CPU + 持续音频采集 | **约 0.02 ms / 帧**（256 槽 `VirtualQuery` 页缓存） |
| 字幕数据包下载体积 | 约 2.1 GB（绝大部分为 `.npy`/`.bin` 声纹） | **约 30 MB**（三路）/ **约 165 MB**（全四路，HTTP Range 跳过声纹） |
| 街头路人对话 | 底部纯文本（分不清谁在说话） | **144 Hz GPU 插值头顶 3D 浮字**（直读 `SKEL_Head` 头骨） |
| 警用无线电内存占用 | ~3 GB 声纹索引常驻内存 | **约 17 MB**（111 万条 B-tree SQLite 按需点查） |
| HDR10 与 DLSS 4x MFG | 易破坏 MPO 独立翻转与补帧节奏 | **MPO BGRA8 / scRGB FP16**，零 `g_AudioScriptLock` 锁竞争 |

---

## 核心功能

1. **车载电台 + 右侧同步双语歌词（歌曲 / 谈话 / 新闻 / 广告 / 播客全覆盖）**
   - 无锁直读 `g_RadioManager` + `g_RadioClockMgr_slot`（0.01 秒级曲内进度），严格校验车辆电台通电（`+0x3D7`）与播放态（`+0x94 == 2`），车未发动或关闭电台时绝不误显歌词。
   - 右侧滚动双语歌词面板（798 首 / 32,172 句歌词）带柔和渐隐背幕与均衡器动效。
   - 电台谈话、播客、新闻与广告（5,109 轨 / 33,728 句）采用与 GTA VI 原生底部字幕一致的无框纯文字 + 柔和描边投影样式，自动清洗乱码/十六进制说话人标签。
2. **极简 GTA VI 原生风格路人头顶 3D 浮字（144 Hz 硬件 GPU 插值）**
   - 通过 `g_PedSpatialGrid`（`FindPedsInSphere`）多路人无 GC 扫描并逐帧投影真实头骨 `SKEL_Head (idx 218)`（35,485 轨 / 82,134 句）。
   - 极简纯文字 + 柔和描边阴影（无边框、无背景盒、无赛博徽章），支持跟随 `small` / `medium` / `large` 原生字幕字号档位，2D 防重叠自动避让准星与底部官方剧情字幕。
   - 每位说话路人拥有独立紧凑的 `IDCompositionSurface` 与 `C0` 连续 **144 Hz GPU `IDCompositionAnimation`** 位移插值，零 4K 主画布重绘、零锯齿回跳。
3. **警用无线电 + 左上角三段式战术卡片**
   - 无锁读取 `GetPedWantedLevel` 与 `g_PoliceScanner`，通过 17 MB 轻量哈希表 + SQLite 主键按需点查覆盖 **1,112,690** 条警频语音与 `police-metadata.sqlite` 战术标注（全四路联合启动仅约 450 ms）。
   - 内置 13 域净室战术状态机：目击锁定/丢失侧条、位置与载具/徒步状态、威胁标签、嫌犯衣着色块、增援倒计时、红色重大事件横幅，消星（0 星）瞬间清空。
4. **全程鼠标穿透、暂停零假死、支持 `Insert` 热重载**
   - 叠加窗通过一次性 `WH_GETMESSAGE` 建在游戏 120 Hz 主 UI 线程（`user32.dll!DefWindowProcW`），取消 `WS_EX_TOPMOST` 并启用 `WS_EX_LAYERED | WS_EX_TRANSPARENT`：切出到桌面/其他软件 0 延迟被覆盖且完全不拦截鼠标点击，暂停再久不假死，ViceHook `Insert` 重载无死锁。

---

## 一分钟上手安装

1. 前往 [GitHub Releases](https://github.com/Rakanrkk/LeonidaSub/releases) 下载 **`LeonidaSub-windows-x64.zip`**。
2. 将压缩包内全部文件解压到游戏的 `mods/` 目录（例如 `GTA6PC/Larp/mods/`）。
3. **一键下载纯字幕包**：双击 `mods/` 目录下的 **`install-subtitles.bat`**。
   - 选 **`[1]` 全四路完整包**（音乐 + 电台 + 路人 + 警用战术卡，仅需下载约 165 MB）；
   - 选 **`[2]` 极速三路包**（音乐 + 电台 + 路人，仅需下载约 30 MB）。
   - 工具通过 HTTP Range 从上游公开 Release 仅拉取纯 SQLite 字幕与元数据，自动跳过约 1.9 GB 的声纹文件；支持断点续传跳过已完成文件。
4. **启动 GTA VI**，LeonidaSub 将由 ViceHook 自动加载生效。
5. **后续一键更新**：双击 `mods/` 目录下的 **`update-leonidasub.bat`**（或运行 `leonidasub-pack.exe update`），自动从 GitHub Releases 拉取最新版并校验 `SHA256SUMS.txt`，安全热替换 `LeonidaSub.asi`（游戏开着也能更新，切回游戏按 `Insert` 即刻生效），完整保留你的 `LeonidaSub.toml` 与字幕库。

> 如果你本机已有旧版 `GameSubOverlay` 数据库目录，也可以直接用 `leonidasub-pack.exe` 本地剥离声纹文件：
> ```powershell
> leonidasub-pack.exe strip 旧版\db\GameSub mods\LeonidaSub\db
> ```

安装完成后 `mods/` 目录结构：

```text
mods/
├── LeonidaSub.asi
├── LeonidaSub.toml
├── leonidasub-pack.exe
├── install-subtitles.bat
├── update-leonidasub.bat
└── LeonidaSub/
    └── db/
        ├── music/
        ├── radio/
        ├── npc/
        └── police/
```

---

## 兼容矩阵

| 组件 | 支持范围 |
| --- | --- |
| 游戏版本 | GTA VI Xbox Series `1.0.2.1`（PE 时间戳 `1794606036`） |
| PC 兼容层 | VODKA、LarpCity（`larp`）、Darner、VIctory |
| Script Hook ABI | ViceHook `0.3.x` / `0.9.0+`（零 `.lib` 依赖，动态加载导出表） |
| 显示与超分/补帧 | 1080p–4K、SDR & HDR10（MPO `BGRA8` / `FP16 scRGB`）、DLSS 4x MFG、RenoDX |

---

## 快捷键与配置热重载

默认快捷键已避开 VODKA、Kerosene 与 ViceHook 占用的全部 `F1`–`F12`、`Alt`、`[`、`]` 与 `` ` `` 键位：

| 快捷键 | 功能 |
| --- | --- |
| `PageUp` | 显示 / 隐藏全部叠加层 |
| `PageDown` | 切换电台、路人、警频的显示模式（仅译文 ↔ 双语） |
| `End` | 开启 / 关闭全四路布局预览 |
| `Pause` | 手动向 `LeonidaSub.probe.log` 写入一次内存诊断快照 |
| `Insert` | ViceHook 插件热重载 |

修改 `mods/LeonidaSub.toml`（完整字段见 [LeonidaSub.example.toml](LeonidaSub.example.toml)）保存后约 1 秒内自动热生效：

- `general.language`：目标语言代码（`"zh-Hans"`、`"zh-Hant"` 等，自动发现 `subtitles.<lang>.sqlite`）。
- `render.hdr_white_level`：`{ mode = "auto" }`（MPO `BGRA8` 跟随系统 SDR 白电平）或 `{ mode = "fixed_nits", nits = 500.0 }`（`FP16 scRGB` 对齐 RenoDX 纸白）。
- `music.display` / `radio.display` / `npc.display` / `police.display`：`"off"` / `"target_only"` / `"source_only"` / `"bilingual"`。
- `npc.native_subtitle_size`：`"small"` / `"medium"` / `"large"`（对应游戏原生字幕大小档位）。

---

## 后续路线图（v0.2+）

完整规划见 [ROADMAP.md](ROADMAP.md)：
1. 流畅度与渲染性能深度优化
2. 整体代码结构与模块重构优化
3. 细节 Bug 修复与 29 台电台/警频边界加固
4. 优化路人头顶浮字显示逻辑：改为基于**可听见性**过滤（听不见不显示，能听见的都显示，不再死卡视线遮挡）
5. 制作完整的游戏内 UI/UX 交互与可视化配置页面
6. 审视并打磨完整显示链路的优雅度与跨层通用性

---

## 从源码构建

需要 Windows x64 环境与 Rust `1.80+`（stable）：

```powershell
cargo test --workspace
cargo build --release -p leonida-asi -p leonida-pack -p leonida-render
```

编译产物位于 `target/release/LeonidaSub.dll`（重命名为 `LeonidaSub.asi` 即可使用）。如需在本地跑四路真实字幕库压测，可先设置环境变量 `LEONIDASUB_TEST_DB_DIR` 指向你的 `db/` 目录再执行 `cargo test`。

---

## 开源协议与致谢

- **LeonidaSub**：[MIT License](LICENSE)
- **ViceHook**（[`0x000NULL/vicehook`](https://github.com/0x000NULL/vicehook)）：MIT License
- **GTA VI NativeDB**（经 ViceHook 分发）：CC BY 4.0
- **社区字幕数据集与视觉设计参考**：感谢 [`liusihang/Veyra-LocalizationPlus`](https://github.com/liusihang/Veyra-LocalizationPlus) 与 [`liusihang/GTAVI-LocalizationPlus-Translations`](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) 提供的社区外置字幕库及电台歌词/警频卡片视觉范式（LeonidaSub 为完全独立的 MIT 净室实现，仓库本身不包含任何游戏文件或第三方字幕库）。

完整第三方声明见 [NOTICE.md](NOTICE.md)。
