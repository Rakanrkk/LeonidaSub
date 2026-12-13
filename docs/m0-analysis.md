# LeonidaSub M0 实机日志 + 二进制深度分析（M1/M2/M3 最终偏移锁定）

基于 `probe_capture_final.log`（66.3 KB 实机采集）与 `game_scarlett_master.exe` 静态反汇编交叉验证，结合 `db-loader` 全库碰撞结果（#37）：

---

## 1. 电台当前曲目与实时播放时间（M1）

### 实机差量与静态代码对照
- `audRadioStation`（`entity + 0x1C0`）：
  - `+0x020/+0x028/+0x030/+0x038`：4 个轮转电台播放槽/音轨对象指针（切歌时轮转）。
  - `+0x154`：切歌变化字段（`0x6394B600` → `0x02BC37D6`），经全库碰撞**非** `GameSub` 的 `game_recording.hash`/`sound_hash`/`wave_hash`/`stream_id`（应为内部运行时句柄或状态字）。
  - `+0x360`：`audRadioStationMetadata*` → `[+0x08]` 为内部电台代号 Hash（实机 `idx=2` 为 `0x5869FB39`，非显示名 `joaat`）。
  - `+0x370`：切歌时从 `0` 变为 `0x10DFD3C54`（与 `+0x360` 元数据区 `0x10DFCFAEC` 同处音频元数据内存段，为**当前播放曲目/节目的音频元数据对象指针** `audTrackMetadata*` / `audSoundMetadata*`）。
  - `+0x390` / `+0x398`：`f64` 实时曲目播放秒数（实机切歌时从 `0.202s` 跳至 `115.166s`）；`+0x3A8` 为 `f64` 跳过/时间偏移秒数（由 `audRadioStation::SkipForward @ 0x243D2D0` 累加）。
- **M1 下一步实机精定位**：在电台播放时对 `*(void**)(station + 0x370)`（非空时）与 `station + 0x020..0x038` 指向的 4 个槽对象各 dump 前 `0x80` 字节，与 `GameSub` `radio/tracks.sqlite` & `music/tracks.sqlite` 碰撞即可锁定 `sound_hash`/`wave_hash`/`track_id` 的最终偏移。

---

## 2. 路人语音标识与 GTA VI 真实头部骨骼（M2）

### 2.1 `GET_AMBIENT_VOICE_NAME_HASH` (`0x4BF3B80`) 与 `audSpeechAudioEntity`
- **重要纠偏**：反汇编 `0x4BF3B80` 确认其返回值为 **64 位 `RAX`**（`mov qword ptr [rcx], rax`），且内部函数 `0x5B6A230` 返回的是**堆指针/对象指针**而非 32 位 Hash——这就是实机读取低 32 位得到高度聚集值 `0x8427E668` / `0x8427DC90`（同一堆页）的根因。
- **`audSpeechAudioEntity + 0x168` 虚表（RVA `0x65AB560`）**：
  - `slot[3]`（`0x4128900`）读取 `[this + 0x38]`（即 `audSpeechAudioEntity + 0x1A0`）指向的语音/对话控制器对象，并向其 `+0x68` 提交语音事件。
- **`audSpeechAudioEntity` 已确认偏移**：
  - `+0x58`：`uint32_t` 播放位图（`bit 1` = Ambient，`bit 2` = Scripted）。
  - `+0x94`：`uint32_t` 上次语音 pre-finalized JOAAT hash（经 `0x5E8FF40` 补做 finalizer；经 `db-loader` 碰撞，该值非 `npc` 库的 `context_hash`/`voice_hashes` 明文，应为音频银行内复合上下文 hash）。
  - `+0x1A0`（子对象 `+0x38`）：语音/对话事件提交目标指针（M2 实机需对其 dump `0x00..0x100` 以锁定 `voiceHash` / `contextHash` / `waveHash`）。

### 2.2 `SKEL_Head` 退化根因与正确调用方式
- 反汇编 `GET_PED_BONE_COORDS`（`0x4BCBF70` → `0x4BEA2A0` → `0xA8D6A0`）确认：
  - `0xA8D6A0` 将 `r8d`（32 位 `boneTag`）传入 `0x6E840(skeletonData, &out, boneTag)` 查骨骼索引；GTA V 的 `0x796E`（`31086`）在 GTA VI 骨骼表中未命中，导致返回实体根节点（`dz = +0.000m`）。
- **推荐替换方案**：
  - 反汇编 `GET_ENTITY_BONE_INDEX_BY_NAME`（`0x3C09B00`，Hash `0x3893EDB145357016`）确认其第 2 参数为 **`uint32_t` 骨骼名 Hash**（`mov edx, dword ptr [rax + 0x10]`，如 `joaat("SKEL_Head")` / `joaat("skel_head")`），返回 `int32_t boneIdx`。
  - 拿到 `boneIdx` 后调用 `GET_WORLD_POSITION_OF_ENTITY_BONE`（`0x3C0CCF0`，Hash `0xCB97E35A7D305AF1`，`(Entity, int32_t boneIdx) -> Vector3`）即可获取真实头部世界坐标；若某模型仍查不到则以 `entity_pos + (0, 0, 0.72)` 兜底。

---

## 3. 警用无线电 `audScannerReport` 结构（M3）

通过反汇编实机捕获的共享虚表 `0x61DDD90`（`slot[5]=0x2438120`, `slot[6]=0x127BE0`, `slot[10]=0x1B37210`, `slot[11]=0x2438160`），锁定 `audScannerReport` 关键字段：

| 偏移 | 类型 | 含义 | 验证依据 |
| --- | --- | --- | --- |
| `+0x00` | `void*` | 虚表指针（RVA `0x61DDD90`） | 实机 9 份 Dump 一致 |
| `+0x58` | `uint32_t` | 报告状态机（`== 7` 表示就绪/活跃） | `slot[6] @ 0x127BE0` |
| `+0x70` | `audScannerSentence*` | **活跃音频句子/播报控制器指针**（`+0x10` 传入 `0x1272F0` / `0x364940`） | `slot[5]` / `slot[10]` / `slot[11]` |
| `+0xA0` | `void*` | 次级/覆盖音频句子指针 | `slot[10] @ 0x1B3725A` |
| `+0xA8` | `audScannerReportMetadata*` | **报告元数据指针**：`[+0x18]` = `uint32_t` 优先级/类别（`< 0x10`）；`[+0x20]` = `uint32_t` 标志位（`bit 1` = 已完成/跳过，`bit 4` = 特殊类型校验） | `slot[6]` / `slot[10]` / `slot[11]` |
| `+0xB0` | `uint8_t` | 播报控制标志（转发至 `*(+0x70) + 0x10`） | `slot[5] @ 0x243812B` |
| `+0xB8` | `uint32_t` | 报告子类型 ID（`slot[10]` 与 `0x117` 比对） | `slot[10] @ 0x1B3724A` |

- **M3 下一步实机精定位**：当 `audScannerReport + 0x58 == 7` 且 `+0x70 != 0` 时，dump `*(void**)(report + 0x70)`（`0x00..0x100`）与 `*(void**)(report + 0xA8)`（`0x00..0x80`），即可直接拿到正在播报的警用无线电 `sound_hash` / `wave_hash` 与 `crime_type`。

---

## 4. 二级子对象深挖补充（汇编实证）

### 4.1 警用无线电 `audScannerSentence`（`*(report + 0x70) + 0x10`）与全局波槽表
反汇编 `0x1272F0` 与 `0x364940` 实证：
- 令 `sent = *(uint8_t**)(report + 0x70) + 0x10`：
  - `sent + 0x14`：`uint32_t` 播报起始时间（ms）
  - `sent + 0x2C`：`uint32_t` 当前已加载的 Bank/Wave ID（从全局表 `base + 0xAA282E0 + 0x979C + slotIdx * 0x20` 拷贝）
  - `sent + 0x44`：`uint32_t` 音频时钟戳（来自 `base + 0xABBEF40`）
  - `sent + 0x54`：`uint32_t` 句子播放状态机（`1..5`）
  - `sent + 0x5C`：`uint32_t` `waveSlotIndex`（用于索引全局波槽表 `0xAA282E0`，步长 `0x20`）
- **全局音频波槽表**：`base + 0xAA282E0`（`.data`），`+0x979C + slotIdx * 0x20` 存放每个活跃波槽的 32-bit Bank/Wave ID。

### 4.2 路人语音全局事件环形队列（`0x1799880`）
反汇编 `audSpeechAudioEntity+0x168::slot[3]`（`0x4128900`）→ `0x1799880` 实证：
- 每次路人提交语音播放事件时，通过 `lock cmpxchg` 原子递增 `*(uint32_t*)(base + 0x7BC8E04)`，向全局队列 `base + 0x7BC8E20 + idx * 0x1E0`（条目步长 `0x1E0` 字节，容量上限在 `base + 0x7BC8E00`）写入一条完整语音事件结构。
- `GET_AMBIENT_VOICE_NAME_HASH`（`0x4BF3B80` → `0x5B6A230` → `0x5B6A320`）确认返回的是 RAGE9 实体/对象池句柄封装（而非 32-bit voice hash），M2 应优先从 `audSpeechAudioEntity` 与全局语音事件队列 `0x7BC8E00` 采集 `voiceHash`/`contextHash`。

---

## 5. `probe_capture_v2.log` 虚表深挖（电台播放槽 `0x61DA120` & 警频 `0x631D500`）

### 5.1 电台播放槽 `station + slot[0]`（虚表 `RVA 0x61DA120`）
反汇编 `slot[7]=0x80EBB0`、`slot[8]=0x80EAC0`、`slot[9]=0x80EA80`、`slot[11]=0x126F60` 实证：
- `+0x78`：`audRadioStation**`（`(*(+0x78)) + 0x61C` 为电台的 `int32_t` 流槽/波槽索引）
- `+0x80`：`f64` 当前曲目播放位置（秒）
- `+0x88`：`f64` 当前曲目总时长（秒）
- `+0x94`：`uint32_t` 播放状态机（`0`=空闲，`1`=准备中，`2`=正在播放）
- `+0x2D0`：内部锁
- `+0x2F0`：`audTrackMetadata*`（曲目元数据指针，`[+0x18] & 0x10` 决定波槽偏移 `+0x5B` / `+0x63`）
- `+0x318`：活跃流/音频对象指针
- `+0x340` / `+0x348`：活跃 `audSound` 句柄（经 `0x4DA31B0` 解析，`[sound + 0x7E]` 与 `[sound + 0xD4]` 索引全局声音池 `base + 0xAB73AA0`，步长 `0x8AD0`）

### 5.2 警用无线电 `audScannerReport.sent (+0x70)`（虚表 `0x631D4E0` / `0x631D500`）
- `0x631D4E0` 为对象基类虚表（`+0x00`），`0x631D500` 为内嵌 `sent+0x10` 子接口虚表（`slot[1] @ 0x1277E0` 执行 `add rcx, -0x10` 还原主对象）。
- `slot[11] @ 0xC905C0`（`this = sent + 0x10`）实证：
  - `this + 0x108`、`this + 0x138`（即 `sent + 0x118`、`sent + 0x148`）：连续的 `0x30` 字节短语/语音片段播放器数组（由 `0xC907B0` / `0xC90760` 驱动）
  - `this + 0x395`（即 `sent + 0x3A5`）：`uint8_t` 播放完成/状态标志位

### 5.3 `PAT_PED_SPATIAL_GRID` 偏移修正
- `PAT_PED_SPATIAL_GRID` 命中 `0x4BEB93B`，`call FindPedsInSphere (0x4F8D270)` 位于 `0x4BEB97A`：
  - **`E8` 操作码偏移为 `+0x3F`**（`0x4BEB97A - 0x4BEB93B = 0x3F`）
  - **`rel32` 4 字节立即数偏移为 `+0x40`**（`e8 f1 18 3a 00`）

---

## 6. M2 多路人零 Native 骨骼投影 & `FindPedsInSphere` 精确 ABI & 字幕大小设置边界

### 6.1 `FindPedsInSphere` (`0x4F8D270`) 精确 Win64 ABI
反汇编 `0x4F8D270` 入口实证，完全匹配标准 Win64 `extern "C"`：
```rust
#[repr(C, align(16))]
pub struct AlignedVec4(pub [f32; 4]); // 必须 16 字节对齐（函数内使用 vmovaps xmm0, [rdx]）

pub type FindPedsInSphereFn = unsafe extern "C" fn(
    grid: *mut c_void,          // RCX: *(void**)(base + 0xAB72E08)
    center: *const AlignedVec4, // RDX: 16B 对齐中心坐标
    radius: f32,                // XMM2: 半径（米）
    out_buf: *mut PedSphereHit, // R9: 16B 步长输出数组
    max_count: i32,             // [RSP+0x20]: 最大返回数（如 0x400）
    flag: u8,                   // [RSP+0x28]: 0
) -> i32;
```

### 6.2 从 `CPed*` 直接取骨骼世界坐标（零 Native / 零 GC）
反汇编 `GET_WORLD_POSITION_OF_ENTITY_BONE`（`0x3C0CCF0` → `0x5DAAD60`）实证：
1. 调用虚函数 `skel = (*(void* (**)(void*))(*(uintptr_t*)ped + 0xA8))(ped)`；
2. 边界校验 `skel != null && *(uint32_t*)(skel + 0x1D4) > (uint32_t)bone_idx`（如 `bone_idx = 218`）；
3. 调用 `GetBoneWorldPos(skel, &out_vec4, bone_idx)`（RVA `0x4FB4F10`，唯一 AOB `0x5DAADAE` 处 `+0x30` `E9` / `+0x31` `rel32`）。

### 6.3 原生「字幕大小」设置项边界结论
- 核查 `Larp/data/7952987A/storage/settings/settings.xml`：仅含图形/显示设置，无字幕大小键。
- 玩家 Profile 设置保存在二进制存档 `saves/.../SettingsProfileSettings~0b4e25fca06268d0/v45/0`（7,339 字节）中，且 `game_scarlett_master.exe` 无公开 `GET_PROFILE_SETTING` Native。
- **结论**：运行时保持通过 `LeonidaSub.toml` 的 `NativeSubtitleSize`（`Small` / `Medium` / `Large`）配置是最稳定无风险的方案。
