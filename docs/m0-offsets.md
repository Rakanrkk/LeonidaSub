# GTA VI 1.0.2.1 音频锚点和偏移

[English](m0-offsets.en.md) · 简体中文

M0 是早期探针的代号。本页列出该版本的静态地址、结构偏移和复核方法。查找当前字幕所用的音频编号、播放时钟和日志标记，见[从播放实例到字幕](m0-analysis.md)。

## 复核游戏文件

目标文件为 Xbox Series 版 `game_scarlett_master.exe`，PE32+，时间戳 `1794606036`，首选基址 `0x140000000`，映像大小 `0xB06D000`，文件大小 120,181,760 字节。使用游戏文件本身，启动器和兼容层的可执行文件有各自的节表。

在仓库根目录运行 [probe_rvas.py](../scripts/probe_rvas.py)，需要 Python 3 和 Capstone。以下命令中的文件名可换成带引号的完整路径。

```text
python scripts/probe_rvas.py --exe game_scarlett_master.exe sections
python scripts/probe_rvas.py --exe game_scarlett_master.exe search-strings font_lib_efigs.swf
python scripts/probe_rvas.py --exe game_scarlett_master.exe verify-all
python scripts/probe_rvas.py --exe game_scarlett_master.exe --db natives-1794606036.json list-natives
python scripts/probe_rvas.py --exe game_scarlett_master.exe --db natives-1794606036.json disasm GET_PLAYER_WANTED_LEVEL --depth 0 --max-insns 12
```

`sections`、`search-strings` 和 `verify-all` 只需游戏文件和仓库源码。`list-natives` 和 `disasm` 还会打开 [ViceHook 收录的 NativeDB](https://github.com/0x000NULL/vicehook/blob/496b2150291f2bfaa74271e2d0c8d391a270cc79/data/natives-1794606036.json)。此表有 6,829 条记录，下文摘录其名称、ID、RVA、声明和可信度。原表由 [ScriptHook VI 贡献者](https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md)以 CC BY 4.0 发布，详见[上游署名](../NOTICE.md#简体中文)。这些声明中含有推断结果，尤其要留意 `GET_AMBIENT_VOICE_NAME_HASH` 的返回值。

| 检查位置 | 计数的含义 |
| --- | --- |
| `verify-all` | 22 条运行时特征和 5 条诊断特征各自在预期 RVA 唯一命中，另核对 17 处音频引用。 |
| 完整启动行 `anchors=25/25` | 从内存映像的 `.text` 解析出 25 个地址。单条特征可以解析多个地址，两条电台特征共用同一个管理器。 |
| 私有桌面测试 `anchors=12/25` | [smoke_asi.py](../scripts/smoke_asi.py) 构造警频测试需要的 12 个目标。 |

启动行统计已解析的地址。各频道的字幕是否命中仍要查看播放日志。

### PE 节表节选

运行时地址等于加载基址加 RVA。节内偏移 `delta = RVA - VirtualAddress` 只有在 `0 <= delta < RawSize` 时才能换算为文件偏移 `RawOffset + delta`。`.data` 的虚拟范围大于文件内容，部分全局量只在映像中有存储空间。

| Section | VirtualAddress | VirtualSize | RawOffset | RawSize | VirtualAddress − RawOffset |
| --- | --- | --- | --- | --- | --- |
| `.text` | `0x00001000` | `0x05F3F966` | `0x00000400` | `0x05F3FA00` | `0x0C00` |
| `.rdata` | `0x05F41000` | `0x008A0C0C` | `0x05F3FE00` | `0x008A0E00` | `0x1200` |
| `.data` | `0x067E2000` | `0x043EC398` | `0x067E0C00` | `0x00622E00` | `0x1400` |
| `.pdata` | `0x0ABCF000` | `0x0036CBAC` | `0x06E03A00` | `0x0036CC00` | `0x3DCB600` |

## 字节特征与解析结果

下表省略 [anchors.rs](../crates/leonida-asi/src/anchors.rs) 中常量的 `PAT_` 前缀。特征起点和目标均为 1.0.2.1 的 RVA。日志中的 `_slot` 表示存放指针的位置。警频的 `g_PoliceScanner` 直接指向静态对象。

| 运行时特征 | 特征起点 | 目标及 RVA |
| --- | --- | --- |
| `IS_RADIO_RETUNING_INNER` | `0x4C064C0` | `g_RadioManager_slot` `0xAB5CDF8`，`GetPlayerRadioEntity` `0x4FD4560` |
| `GET_PLAYER_RADIO_IDX_INNER` | `0x4C07EA0` | 同一管理器，`GetCurrentRadioStation` `0x127200` |
| `AUDIO_IS_MUSIC_PLAYING_HASH` | `0x4BF58BE` | 经 `0x4C07780` 取得 `g_InteractiveMusicMgr_slot` `0xAB73228` |
| `RESOLVE_PED_HANDLE` | `0x526E340` | `ResolvePedHandle` `0x526E340` |
| `GET_LAST_PLAYED_SPEECH_INNER` | `0x5E8FF40` | `GetSpeechAudioEntity` `0x5009180` |
| `CANCEL_ALL_POLICE_REPORTS_HASH` | `0x4BF26EF` | 经 `0x4C0E620` 取得 `g_PoliceScanner` `0xA9F69E0` |
| `PED_SPATIAL_GRID` | `0x4BEB93B` | `g_PedSpatialGrid_slot` `0xAB72E08`，`FindPedsInSphere` `0x4F8D270` |
| `WAVE_SLOT_TABLE` | `0x36497E` | `g_WaveSlotTable` `0xAA282E0`，计时表 |
| `SPEECH_EVENT_QUEUE` | `0x17998DF` | `g_SpeechEventQueue` `0x7BC8E00`，诊断用 |
| `GET_BONE_WORLD_POS` | `0x5DAADAE` | `GetBoneWorldPos` `0x4FB4F10` |
| `GET_PED_WANTED_LEVEL` | `0x53C100` | `GetPedWantedLevel` `0x53C100` |
| `RADIO_CLOCK_MGR` | `0x4DA4590` | `g_RadioClockMgr_slot` `0xA924088` |
| `SOUND_POOL_BUCKETS` | `0x4DA31E2` | `g_SoundPoolBuckets_slot` `0xAB73AA0`，`g_SoundSlotStride` `0xAB73A88` |
| `SCANNER_SPEECH_PHRASE` | `0x172C20D` | `ScannerSpeechPhrase_vtable` `0x631D310` |
| `SPEECH_SOUND` | `0x20D7D0D` | `SpeechSound_vtable` `0x65F93A0` |
| `ACTIVE_SPEECH_POOL` | `0x5213461` | `g_ActiveSpeechPool_slot` `0x7BC85C8` |
| `SCANNER_SUBMIXES` | `0x5CB29B8` | `g_RadioClockMgr_slot` `0xA924088`，`ScannerFE` `0xAA3692E`，`ScannerPos` `0xAA36930` |
| `SUBMIX_REFCOUNT` | `0x13D554` | `g_RadioClockMgr_slot` `0xA924088` |
| `SCANNER_PED_POOL` | `0x5B9BE24` | `ScannerPedPool` `0x99FB0A0` |
| `SCANNER_VEHICLE_POOL` | `0x5BA1AF4` | `ScannerVehiclePool` `0x9E2F3F0` |
| `PED_VEHICLE` | `0x587BFF3` | 经 `0x4DD7540` 取得 `PedComponents` 步长 `0xABBEECC`、索引表指针槽 `0xABBEED8`、组件池指针槽 `0xABBEEE8` |
| `SCANNER_LISTENERS` | `0x4EA6020` | `ScannerListeners` `0xAB73C10` |

完整字节串与相对位移计算见 `ResolvedAnchors::resolve`。脚本从同一个文件读取特征。车辆组件查询有两份相同实现，因此从唯一的调用点追到目标函数，交叉核对三个地址。

下列 5 个特征只在静态脚本的 `DIAGNOSTIC_AOBS` 中，不计入启动行。插件利用取消报告函数附近的引用定位警频实例，采集字幕时不执行取消操作。

| 诊断特征 | RVA | 研究用途 |
| --- | --- | --- |
| `GET_RADIO_STATION_NAME_inner` | `0x4C07DD0` | 对照管理器和 `GetStationByIndex` |
| `IsMusicPlaying` | `0x5DBCF0` | 对照交互音乐管理器 |
| `IsSpeechPlaying` | `0x5009150` | 对照语音实体的 `+0x58` 位图 |
| `audPoliceScanner::CancelAllReports` | `0x23FC580` | 对照报告数组 |
| `audPoliceScanner::CancelReportAt` | `0x3658C0` | 对照单条报告下标 |

## M1 电台与音乐

### NativeDB 中的 12 条电台与音乐记录

| Native 名称 | 64 位 Hash | RVA | NativeDB 声明 | 可信度 |
| --- | --- | --- | --- | --- |
| `GET_PLAYER_RADIO_STATION_INDEX` | `0x3F95236C1750883B` | `0x4BF4920` | `() -> int` | corroborated |
| `GET_RADIO_STATION_NAME` | `0xFB9357464D7135EA` | `0x4BF4A40` | `(int) -> int` | corroborated |
| `GET_PLAYER_RADIO_STATION_GENRE` | `0x0329D4DB2FC4C2D5` | `0x4BF48C0` | `() -> int` | inferred-medium |
| `IS_RADIO_RETUNING` | `0xB5DEB19A5EAE58C6` | `0x4BF66A0` | `() -> bool` | corroborated |
| `DOES_PLAYER_VEH_HAVE_RADIO` | `0x0045375EEF69681D` | `0x4BF3610` | `() -> bool` | corroborated |
| `GET_NUM_UNLOCKED_RADIO_STATIONS` | `0xAF1FE2180E9DF134` | `0x4BF4630` | `() -> int` | corroborated |
| `SKIP_RADIO_FORWARD` | `0x71D163DA92244226` | `0x4BF9810` | `() -> void` | corroborated |
| `AUDIO_IS_MUSIC_PLAYING` | `0xB01105C17BA003C5` | `0x4BF5880` | `() -> bool` | corroborated |
| `GET_MUSIC_PLAYTIME` | `0x3BEBAF84185F2DC2` | `0x4BF45E0` | `() -> int` | corroborated |
| `_TRIGGER_MUSIC_EVENT_WITH_HASH` | `0x4B2BD70BFA29E6A0` | `0x4BFA2B0` | `(uint) -> bool` | guide |
| `RELEASE_SCRIPT_AUDIO_BANK` | `0x1AED1E50F066E3A8` | `0x4BF8310` | `() -> void` | inferred-medium |
| `SET_VEH_HAS_NORMAL_RADIO` | `0xF407B85AD006F6F0` | `0x4A93660` | `(entity) -> void` | inferred-medium |

### 管理器和函数

| 符号 | RVA | 说明 |
| --- | --- | --- |
| `g_RadioManager` | `0xAB5CDF8` (`.data`) | 指针 `audRadioManager*` |
| `g_InteractiveMusicManager` | `0xAB73228` (`.data`) | 指针 `audInteractiveMusicManager*` |
| `GetPlayerRadioEntity` | `0x4FD4560` | `(g_RadioManager) -> audRadioAudioEntity*` |
| `GetCurrentRadioStation` | `0x127200` | `(g_RadioManager) -> audRadioStation*` |
| `GetStationIndex` | `0x17F1FF0` | `(g_RadioManager, audRadioStation*) -> int`（未命中返回 `0xFF`） |
| `GetStationByIndex` | `0x5335960` | `(g_RadioManager, uint32_t idx) -> audRadioStation*` |
| `IsMusicPlaying` | `0x5DBCF0` | `(g_InteractiveMusicManager) -> bool` |
| `GetMusicPlaytime` | `0x4531960` | `(g_InteractiveMusicManager) -> int32_t`（ms，调用 `0x451E470` 返回秒后乘常量） |

早期分析在部分 `AUDIO` 处理函数中观察到对 `g_AudioScriptLock`（`0xAAD44E0`）的加锁与解锁调用（`0x4B40`、`0x4D9DAB0`）。当前 [poll_radio](../crates/leonida-asi/src/probe.rs) 从电台实体和播放槽读取进度。

| 对象 | 偏移 | 字段与用途 |
| --- | --- | --- |
| `audRadioManager` | `+0x40`，`+0x840` | 电台指针数组和 `u32` 数量。插件最多比较 256 项以还原索引。 |
| 同上 | `+0xF90`，`+0xFA0/+0xFA8` | 第一项在缺少 `GetPlayerRadioEntity` 时用作实体指针。后两项曾见于 `0x4FD45B0` 的输入。 |
| `audRadioAudioEntity` | `+0x1C0`，`+0x38C`，`+0x3D7` | 当前电台、调台状态和供电标记。状态为 0 或 3，或供电标记为 0 时跳过。 |
| `audRadioStation` | `+0x20/+0x28/+0x30/+0x38` | 四个轮转播放槽的指针。 |
| 同上 | `+0x360`，`+0x370` | 前者指向电台元数据，解引用后 `+0x08` 为电台名哈希。后者用于检测换曲和辅助识别电台。 |
| 同上 | `+0x390/+0x398` | 两个 `f64` 时钟字段。后者参与选择活动槽。 |
| 同上 | `+0x3A8`，`+0x650` | 早期观察到 `SkipForward`（`0x243D270` → `0x243D2D0`）在标记为零时累加时间偏移。 |
| `audInteractiveMusicManager` | `+0x2BC4 + slot × 0x470`，`+0x30D8` | 早期 `GetMusicPlaytime` 路径的时长字段和锁。槽选择见 `0x5B551D0`，时间换算见 `0x451E470` 和 `0x4531960`，相应常量位于 `0x615BCC0` 和 `0x5FC6ED0`。 |

## M2 路人语音和空间查询

### 语音相关 NativeDB 摘录

`list-natives` 在语音关键字分组中列出 34 条记录。下表的 `uint` 是数据库对 `GET_AMBIENT_VOICE_NAME_HASH` 的推断。运行时从播放器读取语音标识，见[路人语音匹配与投影](m0-analysis.md#m2-路人语音与头顶字幕)。

| Native 名称 | 64 位 Hash | RVA | NativeDB 声明 | 可信度 |
| --- | --- | --- | --- | --- |
| `_GET_LAST_PLAYED_SPEECH_FOR_PED` | `0x897996699400483D` | `0x4BF44A0` | `(entity) -> uint` | guide |
| `IS_AMBIENT_SPEECH_PLAYING` | `0x66F840526F8D374B` | `0x4BF5270` | `(entity) -> bool` | corroborated |
| `IS_ANY_SPEECH_PLAYING` | `0xA05C61368D6F8DCA` | `0x4BF5580` | `(entity) -> bool` | corroborated |
| `IS_SCRIPTED_SPEECH_PLAYING` | `0x338F7B0B33655E72` | `0x4BF6A30` | `(entity) -> bool` | corroborated |
| `GET_AMBIENT_VOICE_NAME_HASH` | `0xAB0564C417F0A05F` | `0x4BF3B80` | `(entity) -> uint` | inferred-medium |
| `PLAY_PED_AMBIENT_SPEECH_NATIVE` | `0xD72BDB9D71FB0122` | `0x4BF3050` | `(entity, any) -> bool` | guide-order-conflict |
| `STOP_CURRENT_PLAYING_SPEECH` | `0x907E26F2862D0F19` | `0x4BF9AF0` | `(entity, int) -> void` | corroborated |

### 句柄与语音对象

| 符号 | RVA | 说明 |
| --- | --- | --- |
| `ResolveEntityHandle` | `0x4372D0` | 通用实体句柄 → `CEntity*` |
| `ResolvePedHandle` | `0x526E340` | 调用 `0x4372D0` 后校验 `vtable+0x08(0x94821659)` 确认 `CPed*` |
| `GetSpeechAudioEntity` | `0x5009180` | `(uint32_t pedAudioId) -> audSpeechAudioEntity*`（经 `0x4DD30B0` + `0x50091B0` 组件表解析） |
| `GetLastPlayedSpeech_inner` | `0x5E8FF40` | `(CPed*) -> uint32_t` |
| `IsSpeechPlaying` | `0x5009150` | `(audSpeechAudioEntity*, int typeBit, bool checkFlag) -> bool` |

`CPed + 0x9C` 的 `u32 audioId` 传给 `GetSpeechAudioEntity`。返回对象的 `+0x10` 指向活动语音数组，`+0x18` 是 `u16` 数量。当前实现要求 `+0x58` 的位图满足 `(flags & 0x6) == 0x2`，即环境语音开启且脚本语音关闭。`+0x94` 的值经过 `0x5E8FF40` 的 JOAAT 终结步骤后供脚本查询，插件仅用于诊断。

`GET_PED_NEARBY_PEDS`（处理函数 `0x4BCB640` → 内层函数 `0x4BEAD50`）使用托管脚本数组。Native 会把数组对象指针写入第一个输出单元，数组对象的 qword 2 是数量，qword 5 起是 16 字节实体引用。当前实现先验证这些地址范围，再读取每个候选，不再回退到不稳定的 `GET_CLOSEST_PED` 或 `FindPedsInSphere` 路径。

## M3 警频与通缉调度

### 警频相关 NativeDB 摘录

`list-natives` 的警频关键字分组共 26 条。表内同时列出静态分析的定位依据和通缉等级查询。

| Native 名称 | 64 位 Hash | RVA | NativeDB 声明 | 可信度 |
| --- | --- | --- | --- | --- |
| `CANCEL_ALL_POLICE_REPORTS` | `0x898F4E904B06F050` | `0x4BF26C0` | `() -> void` | corroborated |
| `_GET_CRIME_DISPATCH_TYPE_FOR_PLAYER` | `0xEBE3619BEB718537` | `0x3E84FA0` | `(entity, int, bool) -> uint` | guide |
| `REPORT_POLICE_SPOTTED_PLAYER` | `0x05963394343308C0` | `0x3E8F3C0` | `(entity, int) -> void` | corroborated |
| `GET_PLAYER_WANTED_LEVEL` | `0xF6740262543ACD06` | `0x3E885A0` | `(entity) -> int` | verified-medium |
| `REPORT_CRIME` | `0xF787567009FC7988` | `0x3E8F370` | `(int) -> void` | corroborated |

### 警频对象

| 符号 | RVA | 说明 |
| --- | --- | --- |
| `g_PoliceScanner` | `0xA9F69E0` (`.data`) | `audPoliceScanner` 静态实例，地址由 `lea rcx, [rip+...]` 给出 |
| `audPoliceScanner::CancelAllReports` | `0x23FC580` | 清空全部待播警用报告 |
| `audPoliceScanner::CancelReportAt` | `0x3658C0` | 按索引取消单条报告 |

删除析构器在 `0x23FC484` 给出的对象大小为 `0x5428`。Scanner 的专用语音实体在 `+0x160 + 0xE8 = +0x248`，活动语音表在实体的 `+0x10`。相邻全局对象从 `0xA9FBE08` 开始，在 `+0xB0 + 0xE8` 内嵌共享实体 `0xA9FBFA0`。虽然它与 Scanner 相距 `0x55C0`，普通脚本也能向它送入语音。

| Scanner 偏移 | 内容 |
| --- | --- |
| `+0x5390` | 报告指针数组，`+0x5398/+0x539A` 分别为 `u16` 数量和容量。 |
| `+0x53A0/+0x53A4/+0x53A8` | 独立语音表的 `u32` 容量、`u32` 数量和条目指针。步长 `0x18`，条目 `+0` 直接存放活动语音指针，`+0x10` 为调用参数 `r9d`，`+0x14` 为 `r9d == 1`。 |
| `+0x5408` | 游戏登记与清理时使用的锁。插件不取锁。 |

`0x2437EC0` 根据传入实体和检查结果选用 `+0x248` 或沿用原实体。下列 8 个位置直接调用它，登记归属本身无法说明玩家能否听到声音。

| 直接调用点 | 实体和分支 |
| --- | --- |
| `0x35E635`、`0x2D5C7FC` | 传入共享实体，分别用 `r9d=1` 和 `0`。 |
| `0x2F54C44`、`0x2F55001` | 使用动态查询的实体，普通语音分支直接调用 `0x3DA4B0`。 |
| `0x4C0D844`、`0x4C0DF33` | 脚本入口先检查参数。前者可接收动态实体或共享实体，后者直接传入 `+0x248`。 |
| `0x59196E6`、`0x5919C5C` | 动态查询实体，标志低两位为 `01` 时登记，其他分支直接播放。 |

`0x51DC190` 检查指针非空且 `+0x214 != 6`，通过后由 `0x5BF43A0` 持锁登记。写入先增加数量，移除可能用末项覆盖原槽。插件按容量、声音池可寻址槽总数和可读字节数检查数量，采样前后复核表头和条目。字幕还要求活动语音状态为 `5`。表头或内容变化时放弃该次登记表采样。

短语工厂 `0x1A20750` 有语音（虚表 `0x631D310`）和任务（`0x631D3B0`）两条构造路径。语音短语在 `0x127E34` 可绕过登记表直接播放。仅对语音类型读取 `+0x260`。声音请求与字幕查找见[警频采集和验证](police.md)。

### 警频接收器与混音

`audPoliceScanner::Update`（`0x35B910`）维护报告和语音进度。录音在没有接收器时也能推进。`0x5CB2CE0` 创建 `SpchDsp_0` 至 `SpchDsp_7`，`0x5CB2830` 创建 `ScannerPos` 和 `ScannerFE`。`verify-all` 扫描 `.text` 中指向两个索引的直接 RIP 相对引用。

| 全局索引 | 初始化写入 | 路由读取 | 接收器读取 |
| --- | --- | --- | --- |
| `ScannerFE` `0xAA3692E` | `0x5CB29CB` | `0x5CB2D86`，语音到前台 | `0xB9A3B6` |
| `ScannerPos` `0xAA36930` | `0x5CB288F` | `0x5CB29E7`，前台到空间 | `0xB9A28C` |

行人池和车辆池分别由 `0x5486F90`、`0xC03390` 枚举。每项 `0xA8` 字节，存活条件为 `(flags[i] & mask) == mask`，标志表指针在 `+0x28`，掩码在 `+0x30`。行人和车辆虚表 `0x65AA3D0`、`0x662DC70` 的 `+0x10` 分别指向 `0xB99F40`、`0xC034E0`。两路都将音频实体 `+0x68` 的接收器传给 `0xB99F80`。

| 音频实体偏移 | 含义 |
| --- | --- |
| `+0x70` | 所属对象指针。对象位置在对象 `+0x70`，`0x4DC3790` 将末尾两个有符号网格坐标乘以 `0x6159C90` 处的向量 `(32, 32, 0, 0)`，再加局部坐标。 |
| `+0x78`、`+0x80` | 空间和前台声音句柄。超距时 `0xB9A25C` 请求停止空间声音，退出前台时 `0xB9A155` 请求停止前台声音。 |
| `+0x88` | 设置指针。设置 `+0x04` 为电平，`0x4E63040` 接受 −300 至 24 dB。插件排除下限值。设置 `+0x14` 为最大距离，游戏在 `0xB99FDE` 至 `0xB99FEB` 比较距离平方。 |

`0x4DA31B0` 按代际表 `+0x6208` 或 `+0x7608` 解析句柄。声音 `+0x7E` 选择步长为 `0x8AD0` 的桶，`+0xD4` 索引桶 `+0x8AC0` 的请求表。请求 `+0x63A` 在 `0x4A79AC` 置启动位 `0x01`，在 `0x951A2F` 置停止位 `0x04`，另一停止路径还在 `0x951A92` 置 `0x20`。插件要求 `(flags & 0x25) == 1`，并在读取前后复核代际。

玩家对象 `+0x9C` 的标识用于查询车辆组件。组件 `+0x10` 的 `0x20` 位有效时，`+0x898` 指向所乘车辆。无星时，自动模式按下列顺序选取符合条件的接收器。

| 日志原因 | 归属 |
| --- | --- |
| `vehicle_fe` | 玩家所乘车辆的前台声音。缺少玩家对象指针时，可通过原生函数确认在车内，此时无法核对具体车辆。 |
| `vehicle_pos` | 车辆的空间声音。 |
| `ped_pos` | 玩家以外行人的空间声音。 |

行人前台声音和单独的子混音计数都不足以确认接收器。能读取玩家对象时，前台车辆声音必须来自所乘车辆。

空间声音由 `0x4EA5F40` 检查两组监听器，地址为 `0xAB73C10 + 0x30 + i × 0x10B0`。权重 `+0x1080` 必须大于 `0x5FC6F14` 处的常量 `1e-5`。`0x4DAF1A0` 读取 `+0x280` 的位置数量和 `+0x1A0 + j × 0x90` 的世界坐标。声源到各监听点的最小距离平方不能超过范围平方。没有有效监听点时不放行空间声音。日志中的 `listener_m` 取整到米。

| 混音器字段 | 读取依据 |
| --- | --- |
| `[0xA924088]` | 电台时钟、子混音初始化、计数写入必须解析到同一指针槽。 |
| `+0x14`、`+0x18` | 子混音数量和数组指针。每项 `0x820` 字节，`+0x7D4` 的索引须与目标一致。 |
| `+0x7E0` | 声音绑定计数。`0x180E746` 初始化为零，`0x13D566` 绑定时递增，`0x4DE2D31` 析构时递减。`0x180E2B0` 提交路由命令，不增加绑定计数。 |

接收器将参数 `+0x382` 的低字节经 `0x467655` 传入。`0x203582` 可按声音定义中的哈希匹配子混音 `+0x810`，`0x2035D4` 覆盖参数 `+0x85`。绑定计数在 `0x13D586` 申请资源和 `0x13D5D6` 提交播放命令之前已增加。接收器句柄还可能指向父声音，`+0x234` 的子混音索引仅适用于虚表为 `0x65F7E20` 的声音子类。

计数只能筛选候选。即使前台计数持续非零，也不能据此推断玩家听到了警频。静态检查确认字段与调用路径，最终音量还取决于混音与输出设备。`W>0` 时，新通报和战术情报不受接收器限制。

## 字幕大小与字体线索

该版 NativeDB 中名称含 `SUBTITLE` 的条目只有 `GRAPHICS::ENABLE_MOVIE_SUBTITLES(bool)`（RVA `0x3C07EF0`）。表中没有 `GET_PROFILE_SETTING`。`.rdata` 中的 `font_lib_efigs.swf`（`0x678145C`）和 `Applying FontMap: "`（`0x678A175`）只能说明存在字体资源和映射逻辑。

插件用 `LeonidaSub.toml` 的 `npc.native_subtitle_size` 选择预设，具体作用见[字号配置](m0-analysis.md#字号配置)。
