# 从播放实例到字幕

[English](m0-analysis.en.md) · 简体中文

本文针对 GTA VI 1.0.2.1（PE 时间戳 `1794606036`）。M0 指早期静态分析和实机采样，M1、M2、M3 分别对应日志中的电台、路人和警频。旧样本取自 `probe_capture_final.log` 和 `probe_capture_v2.log`。静态地址、NativeDB 来源和离线检查命令见[音频锚点和偏移](m0-offsets.md)。

## 怎样读运行日志

在正常游戏画面查看插件目录下的 `LeonidaSub.probe.log`。先找最近一次 `ViceHook: hook=` 启动行，再看 `DB Ready:` 和 `Overlay: host OK backend=`。默认按 `Pause` 请求当前诊断快照。在配置的 `[general]` 节设置 `probe_mode = true` 可记录更多候选值。诊断输出可能包含本机路径、进程内地址和内存片段。公开反馈时只摘录必要字段。

| 要查的问题 | 日志与含义 |
| --- | --- |
| 切台或切歌后字幕错位 | 对照 `[RADIO_SLOTS]` 和 `[RADIO]` 的槽、进度与总时长。`[M1_MUSIC_HIT]` 和 `[M1_RADIO_HIT]` 记录编号命中，带 `_DUR_HIT` 的记录使用时长。`[RADIO_CANDIDATE]` 仅记录诊断候选。 |
| 路人开口后没有字幕 | `[M2_NPC_EXACT]` 给出实际命中方式和时间，`[M2_NPC_OFFICER]` 表示从警库匹配到附近警员的录音，`[M2_NPC_MISS]` 表示没有选到轨道。`[M2_NPC_CANDIDATE]` 只表示诊断数据中出现了某个库内数值。 |
| 警频字幕和战术板不同步 | `[M3_WAIT]` 表示还在等待播放，`[M3_START]` 记录首次有效进度和时钟来源，`[M3_HIT]` 表示找到轨道，`[M3_DRAW]` 记录图层组合变化或手动快照。只更新通缉阶段的播报可以出现 `card=false banner=false caption=true`。 |
| 测试预览始终有字幕 | `preview=true` 时使用固定样例，暂停实时采集。再次按 `End` 返回实时画面。 |

电台状态、说话人发现和警频共用 [poll_elapsed](../crates/leonida-probe/src/engine.rs) 的间隔判定。正常采样至少相隔 75 ms，实际间隔由脚本调度决定。手动诊断和退出预览会立即请求一次采样。已命中轨道的路人可在采样间隔内继续更新头顶位置。

## M1 车载电台与音乐

### 选择活动槽

`audRadioAudioEntity + 0x1C0` 指向当前电台。`audRadioStation + 0x20/0x28/0x30/0x38` 保存四个轮转槽的指针。早期样本中 `station + 0x154` 会随切歌由 `0x6394B600` 变成 `0x02BC37D6`，两者均未命中当时的曲目索引。在索引为 2 的电台元数据 `+0x08` 处读到 `0x5869FB39`，这个值用来识别电台。

切歌时 `station + 0x390/0x398` 的值曾从 0.202 秒跳到 115.166 秒。当前 [poll_radio](../crates/leonida-probe/src/engine.rs) 用 `+0x398` 与各槽的起始时间比对。两值均为正且相差小于 0.05 秒，同时播放状态为 2 的槽优先。其余评分依据包括时间范围、流对象和总时长。

| 播放槽偏移 | 当前用途 |
| --- | --- |
| `+0x78` | 时钟引用指针，目标的 `+0x08` 是 `u16 clock_id`。 |
| `+0x80` | `f64` 起始时间戳，单位为秒。 |
| `+0x88` | `f64` 调台时的起始偏移。若用作总时长，播放进度超过该偏移后字幕就会消失。 |
| `+0x94` | `u32` 状态，显示要求值为 2。 |
| `+0x2F0` | 元数据指针，变化时触发重新匹配。 |
| `+0x2F8` | 条目指针，解引用后 `+0x08` 取 `u32` 哈希。 |
| `+0x318` | 活动流指针，后续沿 `+0x48 → +0xC0 → +0x04` 读取流编号。 |
| `+0x350` | `f64` 流时长。接受大于 1 秒且小于 10,800 秒的值，以支持超过两小时的节目。其余值按时长未知处理。 |

### 播放进度与曲目查找

`read_slot_play_time_sec` 对应早期槽虚表 `0x61DA120` 的 `slot[17]`（`0x51D3B90`）。时钟编号上限为 `0xCC`。以解引用后的 `g_RadioClockMgr_slot` 为 `clock_manager`，计算方式如下。

```text
entry = clock_manager + 0x1660 + clock_id × 0x468
now_sec = f64(entry + 0x3030)
position_sec = max(now_sec - f64(slot + 0x80) + offset_sec, 0)
```

`entry + 0x3490` 的有效标志必须非零。`offset_sec` 来自 `slot + 0x88`，读不到或非有限时取零。早期把 `+0x80` 直接当播放进度、`+0x88` 一律当总时长的解释会使切歌时的字幕错位。

同一播放槽和流对象可能被复用。每次轮询都会读取条目哈希与流编号，任一值变化都会重新匹配。相关回归测试见 [radio_tests.rs](../crates/leonida-probe/src/engine/radio_tests.rs)。

部分新闻时长完全相同，活动流编号也可能复用。可选的 [index-radio 命令](../crates/leonida-pack/src/index_radio.rs) 读取三段经过 SHA-256 校验的元数据，从节目条目沿声音引用找到波形，再用波形编号的低 29 位、音频容器、时长和可用的波形引用匹配唯一轨道。存在歧义或未匹配的节目时停止生成。本地索引只保存音频版本、条目哈希、时长和音频 ID。

[加载器](../crates/leonida-db/src/radio/recordings.rs) 在打开字幕库时对照轨道校验整份索引。只有条目哈希可以命中节目索引，精确的音乐录音编号仍然优先。命中后可用索引补齐缺失的时长。如果槽时长与索引相差超过 100 毫秒，或轨道没有字幕，插件会等待数据更新，避免旧流触发错误字幕。索引节目结束后立即收起字幕。播放时钟失效时隐藏文字，恢复后继续同步。

索引不可用或条目未命中时，沿用常规匹配流程。

1. 先查条目哈希，再查活动流的完整编号和低 29 位。每次先查[音乐库](../crates/leonida-db/src/music.rs)，再查[节目库](../crates/leonida-db/src/radio.rs)。已知槽时长大于 1 秒时，音乐编号命中还要求与曲目时长相差不超过 6 秒。
2. 编号均未命中且槽时长大于 10 秒、小于 3,600 秒时，音乐依次尝试毫秒值、减 1 毫秒、加 1 毫秒。节目要求至少 25 秒，按 50 毫秒取整。对应索引只接受该时长下的唯一轨道。
3. 显示还要求游戏镜头有效、电台可听、索引有效并且槽正在播放。电台节目还需在当前时间找到对应字幕。

早期槽对象的其他记录包括 `slot[7/8/9/11]`（`0x80EBB0`、`0x80EAC0`、`0x80EA80`、`0x126F60`）、`+0x2D0` 的锁和 `+0x340/+0x348` 的声音句柄。旧笔记从 `0x4DA31B0` 追到声音池，当前电台路径直接使用上表中的条目与流编号。

## M2 路人语音与头顶字幕

### 当前语音匹配

[路人采集器](../crates/leonida-probe/src/engine/npc.rs) 跳过玩家本人和脚本对话，检查活跃语音的播放状态。下表中的 `+0x1C8` 分别以语音实例和播放器为基址。

| 数据来源 | 读取与校验 |
| --- | --- |
| `audSpeechAudioEntity` | `+0x58` 的位图满足 `(flags & 0x6) == 0x2`，从 `+0x10` 的数组中选取活动语音。 |
| 活动语音 | `+0x214 == 5` 且 `+0x2AC` 的标志包含 `0x02`，`+0x1C8` 为播放器指针。 |
| 播放器 | `+0x1C8` 是用于辨别实例的句柄。`+0xA30` 起的五个 `u32` 依次为 `voice0`、`voice1`、`wave`、`context`、`take`。 |
| [语音池](../crates/leonida-probe/src/engine/audio.rs) | 尝试播放器 `+0x1C8/+0x08/+0x10` 的句柄。检查桶、槽、代次、语音类型和播放状态后获取进度与请求。请求的 `+0x00/+0x08` 分别是音频和容器编号。 |

播放器和请求都给出有效音频编号时，低 29 位必须一致。优先使用播放器编号，缺失时采用请求编号。实例状态、指针或句柄前后不一致时，跳过本次采样。

[resolve_speech_exact](../crates/leonida-db/src/npc.rs) 先按音频编号的低 29 位组合容器或声音标识查找。多路结果指向不同轨道时跳过。组合键没有匹配结果时，尝试用完整编号查唯一名称哈希。只有缺少有效音频编号时才用声音标识、上下文和具体变体编号查找，避免换句时沿用上一句的上下文。时间优先采用同一实例的已播毫秒数，缺失时按本地时钟估算。

### 早期诊断字段

- NativeDB 将 `GET_AMBIENT_VOICE_NAME_HASH`（`0x4BF3B80`）的返回类型标为 `uint`。该构建在调用 `0x5B6A230` 后执行 `mov qword ptr [rcx], rax`，写入 64 位值。早期样本截断后的低 32 位数值十分接近，不能据此确认语音哈希。底层对象的具体类型尚无定论。
- `audSpeechAudioEntity + 0x94` 经 `0x5E8FF40` 做 JOAAT 终结。按 `Pause` 时可在 `[SPEECH]` 对照原值和结果。`+0x168` 子对象的虚表为 `0x65AB560`，其 `slot[3]`（`0x4128900`）读取位于语音实体 `+0x1A0` 的控制器指针。诊断时尝试采集控制器前 `0x100` 字节。
- 在 `0x1799880` 的事件提交路径中，`q = base + 0x7BC8E00` 的首两个 `u32` 为容量和计数。条目起点是 `q + 0x10 + i × 0x1E0`，参数区起点是 `q + 0x20 + i × 0x1E0`。条目头占 16 字节。计数有效时，`[SPEECH_Q]` 对应最后一项的诊断快照。

### 附近路人查询和骨骼定位

`PAT_PED_SPATIAL_GRID` 命中 `0x4BEB93B`。调用指令 `E8` 位于 `+0x3F`（`0x4BEB97A`），其 `rel32` 字段从 `+0x40` 开始，目标为 `FindPedsInSphere`（`0x4F8D270`）。函数读取中心坐标时使用 `vmovaps`，输入须按 16 字节对齐。Win64 接口节选如下。

```rust
use core::ffi::c_void;

#[repr(C, align(16))]
struct AlignedVec4([f32; 4]);

#[repr(C)]
struct PedSphereHit {
    node: usize,
    dist_sq: f32,
    _pad: u32,
}

type FindPedsInSphereFn = unsafe extern "C" fn(
    grid: *mut c_void,          // RCX
    center: *const AlignedVec4, // RDX
    radius: f32,                // XMM2
    out_buf: *mut PedSphereHit, // R9
    max_count: i32,             // 调用方栈上参数 5，当前为 0x400
    flag: u8,                   // 调用方栈上参数 6，当前为 0
) -> i32;
```

`PedSphereHit` 在 Win64 上占 16 字节。当前插件通过 `GET_PED_NEARBY_PEDS` 获取附近人物，跳过已由[警频](police.md)接管的语音。开启 `npc.require_line_of_sight` 时对候选人物分帧检查视线。

早期探针调用 `GET_PED_BONE_COORDS`（`0x4BCBF70 → 0x4BEA2A0 → 0xA8D6A0 → 0x6E840`）并传入骨骼标签 `0x796E` 时，返回点相对实体高度差为零。当前实现先在玩家模型上用 `GET_ENTITY_BONE_INDEX_BY_NAME`（`0x3C09B00`，ID `0x3893EDB145357016`）尝试 `SKEL_Head` 的完整与部分 JOAAT 值，再尝试 `IK_Head`。第一个满足 `0.30 m < dz < 1.25 m` 的索引被缓存，未命中时使用 218。

- 通过 `CPed` 虚表 `+0xA8` 取骨架，用 `skel + 0x1D4` 的数量检查索引。随后调用 `GetBoneWorldPos`（`0x4FB4F10`，由 `0x5DAADAE + 0x30` 的跳转定位）。
- 取不到坐标时尝试 `GET_WORLD_POSITION_OF_ENTITY_BONE`（`0x3C0CCF0 → 0x5DAAD60`，ID `0xCB97E35A7D305AF1`），再尝试实体位置上移 0.72 米。

两条路径都叠加 `npc.head_z_offset_m`，再用游戏的屏幕投影接口计算显示位置。字幕按镜头距离排序、淡出，并应用上限 `npc.max_simultaneous`。

## M3 警频与战术板

### 报告和句子

早期样本的 `audScannerReport` 共用虚表 `0x61DDD90`。相关函数为 `slot[5]=0x2438120`、`slot[6]=0x127BE0`、`slot[10]=0x1B37210`、`slot[11]=0x2438160`。当前 [current_phrase](../crates/leonida-probe/src/engine/police.rs) 从报告读取状态和当前句子，表内其他字段保留作历史对照。

| 偏移 | 类型 | 含义 | 验证依据 |
| --- | --- | --- | --- |
| `+0x00` | `void*` | 虚表指针（RVA `0x61DDD90`） | 9 份早期样本一致 |
| `+0x54` | `uint32_t` | 当前播放状态，现场播报时为 `5` | 与当前短语、语音实例的播放状态及声音请求交叉核对 |
| `+0x70` | `audScannerSentence*` | 当前句子指针（`+0x10` 传入 `0x1272F0` / `0x364940`） | `slot[5]` / `slot[10]` / `slot[11]` |
| `+0xA0` | `void*` | 候选次级句子指针 | `slot[10] @ 0x1B3725A` |
| `+0xA8` | `audScannerReportMetadata*` | 元数据指针，曾观察到目标 `+0x18` 与 `0x10` 比较，`+0x20` 检查 bit 1 和 bit 4 | `slot[6]` / `slot[10]` / `slot[11]` |
| `+0xB0` | `uint8_t` | 播报控制标志（转发至 `*(+0x70) + 0x10`） | `slot[5] @ 0x243812B` |
| `+0xB8` | `uint32_t` | 候选子类型 ID（`slot[10]` 与 `0x117` 比对） | `slot[10] @ 0x1B3724A` |

`sentence = *(report + 0x70)` 指向主对象（虚表 `0x631D4E0`）。`sentence + 0x10` 是另一接口（虚表 `0x631D500`）。短语表偏移 `+0x78`、数量与容量 `+0x80/+0x82`、当前序号 `+0x88` 都相对主对象计算。

早期探针误把子接口 `+0x2C` 及全局表 `0xAA282E0 + 0x979C + slot × 0x20` 的时钟值当成音频编号，未能匹配字幕。现在只对语音类型的当前短语读取 `+0x260`，跟随活动语音 `+0x1C8` 进入播放器。播放器 `+0xA38` 和同一代声音请求提供音频编号。短语与活动语音就绪时，音频仍可能在排队。声音实例 `+0x114` 的已播毫秒数大于零且有效后才选择字幕，停顿和跳转同样使用该时钟。完整采集与回退条件见[警频采集和验证](police.md)。

### 两条可复核的播报

| 播放器编号 | 字幕库标识 | 两星测试中的预期结果 |
| --- | --- | --- |
| `0xA978FF02` | `audio_68c21000_0978ff02` | 只更新 `wantedPhase=reported`。没有其他有效情报时只显示警频字幕。 |
| `0x9CE70DA3` | `audio_28960000_1ce70da3` | 车辆信息包含“肌肉车”，警频字幕和车辆情报同时显示。 |

在 Windows x64 下安装 Rust 和 Python 3.11 或更高版本后，以下命令分别使用合成库和外部 GameSub 库。第二次运行时将 `GameSub` 换成含警频字幕与元数据的目录。

```text
cargo build --locked -p leonida-asi
python scripts/smoke_asi.py target/debug/LeonidaSub.dll
python scripts/smoke_asi.py target/debug/LeonidaSub.dll GameSub
```

[测试脚本](../scripts/smoke_asi.py) 在独立 Windows 桌面加载插件副本，模拟语音实例和通缉状态。它检查轨道命中与图层提交。游戏中的实际位置、遮挡与自然播报仍需结合现场画面判断。

## 字号配置

`LeonidaSub.toml` 中的 `npc.native_subtitle_size` 接受 `"small"`、`"medium"`、`"large"`，默认 `"medium"`。[字号倍率](../crates/leonida-core/src/snapshot.rs) 分别为 0.85、1.00、1.22。车载电台和警频字幕共用这个预设。`npc.follow_native_subtitle_size` 控制头顶字幕是否也采用该倍率。

早期检查的图形设置文件没有提供字幕大小，该版 NativeDB 也未列出对应的读取接口。插件使用手动预设，不读取玩家存档中的个人设置。

[播放与渲染](design.zh-CN.md) · [发版指南](releasing.zh-CN.md)
