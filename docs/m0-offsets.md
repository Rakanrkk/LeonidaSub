# LeonidaSub M0 静态逆向偏移与内存锚点规格

- **目标二进制**：`game_scarlett_master.exe`（Xbox Series 1.0.2.1，PE32+，ImageBase `0x140000000`，SizeOfImage `0xB06D000`，FileSize `120,181,760` 字节）
- **NativeDB 来源**：`0x000NULL/vicehook` `data/natives-1794606036.json`（共 6,829 条）
- **复现脚本**：`python scripts/probe_rvas.py verify-all`（11/11 条 AOB 全文唯一命中 1 次）

## PE 节表映射（RVA ↔ FileOffset）

| Section | VirtualAddress | VirtualSize | RawOffset | RawSize | 差值 (VA - Raw) |
| --- | --- | --- | --- | --- | --- |
| `.text` | `0x00001000` | `0x05F3F966` | `0x00000400` | `0x05F3FA00` | `0x0C00` |
| `.rdata` | `0x05F41000` | `0x008A0C0C` | `0x05F3FE00` | `0x008A0E00` | `0x1200` |
| `.data` | `0x067E2000` | `0x043EC398` | `0x067E0C00` | `0x00622E00` | `0x1400` |
| `.pdata` | `0x0ABCF000` | `0x0036CBAC` | `0x06E03A00` | `0x0036CC00` | `0x3DCB600` |

> 所有 AUDIO Native Handler 均先对全局音频脚本锁 `g_AudioScriptLock`（`.data` RVA `0xAAD44E0`）执行 `lock(0x4B40)` / `unlock(0x4D9DAB0)`。

---

## 1. 电台与音乐链路（Radio & Music）

### 关键 Native 列表（共 12 条，均属 `AUDIO`）

| Native 名称 | 64位 Hash | RVA | 签名 | Confidence |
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

### 已确认全局指针与函数 RVA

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

### 结构体偏移

- **`audRadioManager`**（`*g_RadioManager`）：
  - `+0x0040`：`audRadioStation* stations[256]`（指针数组）
  - `+0x0840`：`uint32_t stationCount`
  - `+0x0F90`：`audRadioAudioEntity*`（回退电台实体句柄/指针）
  - `+0x0FA0` / `+0x0FA8`：当前活跃载具/玩家电台实体解析输入（传给 `0x4FD45B0`）
- **`audRadioAudioEntity`**（`GetPlayerRadioEntity` 返回值）：
  - `+0x01C0`：`audRadioStation* currentStation`
  - `+0x038C`：`uint32_t retuneState`（`== 3` 表示正在切台）
  - `+0x03D7`：`uint8_t isActive`
- **`audRadioStation`**：
  - `+0x0360`：`audRadioStationMetadata*` → `[+0x08]` 为 `uint32_t` 电台名 Hash（无电台时走 `.rdata` `"OFF"` @ `0x678790E`）
  - `+0x03A8`：`double` 电台播放时间/偏移秒数（由 `SKIP_RADIO_FORWARD` → `0x243D270` → `audRadioStation::SkipForward @ 0x243D2D0` 执行 `vaddsd [rcx+0x3A8], xmm1` 确认）
  - `+0x0650`：`uint8_t` 跳过禁用/冻结标志（`0x243D2D0` 校验非零则跳过累加）
  - **待实机验证**：当前播放曲目 `trackId` / `waveSlot` 偏移（M0 探针在切歌前后对 `audRadioStation` `0x000..0x400` 做差量 dump 即可锁定）
- **`audInteractiveMusicManager`**（`*g_InteractiveMusicManager`）：
  - `+0x2BC4 + slot * 0x470`：`int32_t` 当前活跃音乐槽位播放时长（由 `GetMusicPlaytime` → `0x451E470` 确认，槽位步长 `0x470`，活跃槽位索引由 `0x5B551D0` 返回，乘 `.rdata` `0x615BCC0` 转秒后由 `0x4531960` 乘 `0x5FC6ED0` 转毫秒）
  - `+0x30D8`：内部锁（传给 `0x4B40`/`0x4D9DAB0`）

---

## 2. 路人语音与实体句柄解析（Ped Speech & Entity Resolver）

### 核心 Native（精选，完整 34 条可用 `probe_rvas.py list-natives` 列出）

| Native 名称 | 64位 Hash | RVA | 签名 | Confidence |
| --- | --- | --- | --- | --- |
| `_GET_LAST_PLAYED_SPEECH_FOR_PED` | `0x897996699400483D` | `0x4BF44A0` | `(entity) -> uint` | guide |
| `IS_AMBIENT_SPEECH_PLAYING` | `0x66F840526F8D374B` | `0x4BF5270` | `(entity) -> bool` | corroborated |
| `IS_ANY_SPEECH_PLAYING` | `0xA05C61368D6F8DCA` | `0x4BF5580` | `(entity) -> bool` | corroborated |
| `IS_SCRIPTED_SPEECH_PLAYING` | `0x338F7B0B33655E72` | `0x4BF6A30` | `(entity) -> bool` | corroborated |
| `GET_AMBIENT_VOICE_NAME_HASH` | `0xAB0564C417F0A05F` | `0x4BF3B80` | `(entity) -> uint` | inferred-medium |
| `PLAY_PED_AMBIENT_SPEECH_NATIVE` | `0xD72BDB9D71FB0122` | `0x4BF3050` | `(entity, any) -> bool` | guide-order-conflict |
| `STOP_CURRENT_PLAYING_SPEECH` | `0x907E26F2862D0F19` | `0x4BF9AF0` | `(entity, int) -> void` | corroborated |

### 已确认函数与结构体偏移

| 符号 | RVA | 说明 |
| --- | --- | --- |
| `ResolveEntityHandle` | `0x4372D0` | 通用实体句柄 → `CEntity*` |
| `ResolvePedHandle` | `0x526E340` | **可跨全 Mod 复用**：调用 `0x4372D0` 后校验 `vtable+0x08(0x94821659)` 确认 `CPed*` |
| `GetSpeechAudioEntity` | `0x5009180` | `(uint32_t pedAudioId) -> audSpeechAudioEntity*`（经 `0x4DD30B0` + `0x50091B0` 组件表解析） |
| `GetLastPlayedSpeech_inner` | `0x5E8FF40` | `(CPed*) -> uint32_t` |
| `IsSpeechPlaying` | `0x5009150` | `(audSpeechAudioEntity*, int typeBit, bool checkFlag) -> bool` |

- **`CPed*` → `audSpeechAudioEntity*` 链路（RAGE9 ECS 间接寻址）**：
  1. `uint32_t audioId = *(uint32_t*)(CPed + 0x9C);`
  2. `audSpeechAudioEntity* speech = GetSpeechAudioEntity(audioId);`（RVA `0x5009180`）
- **`audSpeechAudioEntity` 已确认偏移**：
  - `+0x58`：`uint32_t playingBits[]`（位图：`bit 1` = Ambient Speech 正在播放；`bit 2` = Scripted Speech 正在播放）
  - `+0x94`：`uint32_t lastSpeechHashPreFinal`（`0x5E8FF40` 读取后执行标准 Jenkins one-at-a-time 终结混淆 `h += h<<3; h ^= h>>11; h += h<<15;` 返回给脚本）
  - **待实机验证**：`voiceHash`、`contextHash`、`waveSlot`/`bankId` 候选区位于 `audSpeechAudioEntity + 0x00..0x200`

---

## 3. 警用无线电与通缉调度（Police Scanner & Dispatch）

### 核心 Native（精选，完整 26 条可用 `probe_rvas.py list-natives` 列出）

| Native 名称 | 64位 Hash | RVA | 签名 | Confidence |
| --- | --- | --- | --- | --- |
| `CANCEL_ALL_POLICE_REPORTS` | `0x898F4E904B06F050` | `0x4BF26C0` | `() -> void` | corroborated |
| `_GET_CRIME_DISPATCH_TYPE_FOR_PLAYER` | `0xEBE3619BEB718537` | `0x3E84FA0` | `(entity, int, bool) -> uint` | guide |
| `REPORT_POLICE_SPOTTED_PLAYER` | `0x05963394343308C0` | `0x3E8F3C0` | `(entity, int) -> void` | corroborated |
| `GET_PLAYER_WANTED_LEVEL` | `0xF6740262543ACD06` | `0x3E885A0` | `(entity) -> int` | verified-medium |
| `REPORT_CRIME` | `0xF787567009FC7988` | `0x3E8F370` | `(int) -> void` | corroborated |

### 已确认全局实例与偏移

| 符号 | RVA | 说明 |
| --- | --- | --- |
| `g_PoliceScanner` | `0xA9F69E0` (`.data`) | **静态全局实例** `audPoliceScanner`（非二级指针，`lea rcx, [rip+...]`） |
| `audPoliceScanner::CancelAllReports` | `0x23FC580` | 清空全部待播警用报告 |
| `audPoliceScanner::CancelReportAt` | `0x3658C0` | 按索引取消单条报告 |

- **`audPoliceScanner` (`base + 0xA9F69E0`) 已确认偏移**：
  - `+0x5390`：`audScannerReport** reports`（`atArray<audScannerReport*>` 数据指针）
  - `+0x5398`：`uint16_t reportCount`（当前队列中报告条数）
  - `+0x5408`：内部锁（传给 `0x4B40`/`0x4D9DAB0`）
  - 每条 `audScannerReport*` 具有虚表（`+0x00`），**待实机验证**其内部 `crimeHash` / `streetHash` / `areaHash` / `scannerSoundHash` 偏移（触发通缉后 dump `reports[0..reportCount]` 各 `0x100` 字节）。

---

## 4. 原生字幕大小与字体线索

- **NativeDB 检索结果**：`natives-1794606036.json` 中仅包含 1 条含 `SUBTITLE` 的 Native：`ENABLE_MOVIE_SUBTITLES(bool)`（`0x3C07EF0`，`GRAPHICS`），**未包含** `GET_PROFILE_SETTING` 或字幕大小查询 Native（可能未收录于该版 NativeDB 或改为 UI Scaleform/CProfileSettings 直接读）。
- **字体字符串线索（`.rdata`）**：
  - `0x0678145C`：`font_lib_efigs.swf`（沿用 RAGE Scaleform SWF 字体库机制；中文版对应同目录或语言包下的 CJK SWF 字体库）
  - `0x0678A175`：`Applying FontMap: "`（运行时通过 `FontMap` 映射逻辑字体名到实际字体文件）
  - 二进制中未硬编码 `Chalet`/`Noto`/`SourceHan`/`PingFang`/`Microsoft YaHei` 明文。

---

## 5. 跨兼容层唯一 AOB Pattern 清单（11/11 已验证唯一命中）

| 锚点名称 | 目标 RVA | 唯一 AOB Pattern | 用途 / 解析方式 |
| --- | --- | --- | --- |
| `IS_RADIO_RETUNING_inner` | `0x4C064C0` | `48 83 EC 28 48 8B 0D ? ? ? ? E8 ? ? ? ? 48 85 C0 74 0C 83 B8 ? ? ? ? 03` | `+0x07` RIP 解析得 `g_RadioManager` (`0xAB5CDF8`)；`+0x0C` rel32 得 `GetPlayerRadioEntity` (`0x4FD4560`) |
| `GET_PLAYER_RADIO_STATION_INDEX_inner` | `0x4C07EA0` | `48 83 EC 28 48 8B 0D ? ? ? ? E8 ? ? ? ? 48 85 C0 74 13 48 8B 0D ? ? ? ?` | `+0x07` 得 `g_RadioManager`；`+0x0C` 得 `GetCurrentRadioStation` (`0x127200`) |
| `GET_RADIO_STATION_NAME_inner` | `0x4C07DD0` | `56 48 83 EC 20 48 89 CE 48 8B 0D ? ? ? ? E8 ? ? ? ? 48 85 C0 74 11 48 8B 80 ? ? ? ?` | `+0x10` 得 `GetStationByIndex` (`0x5335960`) |
| `AUDIO_IS_MUSIC_PLAYING_hash` | `0x4BF58BE` | `48 B9 C5 03 A0 7B C1 05 11 B0 48 89 08 EB C2` | 向前 `-0x20` 处的 `E8` (`0x4BF589E`) 指向 `0x4C07780`，其 `+0x03` RIP 解析得 `g_InteractiveMusicManager` (`0xAB73228`) |
| `IsMusicPlaying` | `0x5DBCF0` | `56 57 53 48 83 EC 20 48 8D B1 ? ? ? ? 48 89 CB 48 89 F1 E8 ? ? ? ? 48 89 D9` | 直接调用或 Hook |
| `ResolvePedHandle` | `0x526E340` | `56 48 83 EC 20 E8 ? ? ? ? 48 85 C0 74 1E 48 89 C6 48 8B 00 BA 59 16 82 94 48 89 F1` | 直接调用将 `Ped` 句柄转为 `CPed*` |
| `GetLastPlayedSpeech_inner` | `0x5E8FF40` | `56 48 83 EC 20 31 F6 48 85 C9 74 27 8B 89 ? ? ? ? E8 ? ? ? ? 48 85 C0 74 17 8B 80 ? ? ? ?` | `+0x13` rel32 得 `GetSpeechAudioEntity` (`0x5009180`) |
| `IsSpeechPlaying` | `0x5009150` | `B8 58 00 00 00 45 84 C0 74 12 48 01 C1 89 D0 C1 E8 05 8B 04 81 0F A3 D0` | 校验 `audSpeechAudioEntity + 0x58` 播放位图 |
| `CANCEL_ALL_POLICE_REPORTS_hash` | `0x4BF26EF` | `48 B9 50 F0 06 4B 90 4E 8F 89 48 89 08 EB CD` | 向前 `-0x15` 处的 `E8` (`0x4BF26DA`) 指向 `0x4C0E620`，其 `+0x03` RIP 解析得 `g_PoliceScanner` (`0xA9F69E0`) |
| `audPoliceScanner::CancelAllReports` | `0x23FC580` | `56 57 53 48 83 EC 20 48 8D B1 ? ? ? ? 48 89 CF 48 89 F1 E8 ? ? ? ? 0F B7 9F ? ? ? ?` | 警用无线电取消入口 |
| `audPoliceScanner::CancelReportAt` | `0x3658C0` | `56 57 53 48 83 EC 20 48 8D B1 ? ? ? ? 48 89 CF 89 D3 48 89 F1 E8 ? ? ? ? 0F B7 87 ? ? ? ?` | 单条报告取消入口 |
| `GET_CLOSEST_PED_inner` | `0x4BEB93B` | `C5 F8 28 01 48 8B 05 ? ? ? ? 48 8B B4 24 ? ? ? ? 44 89 CB 48 8D 54 24 50 4C 8D 4C 24 60` | `+0x07` RIP 解析得 `g_PedSpatialGrid` (`0xAB72E08`)；`+0x40` (`0x4BEB97A`) `E8` 得 `FindPedsInSphere` (`0x4F8D270`) |
| `audScannerSentence (g_WaveSlotTable)` | `0x36497E` | `48 8B 05 ? ? ? ? 48 8D 0D ? ? ? ? 8B 80 ? ? ? ? C4 E1 FA 2A C0 C5 FA 59 05 ? ? ? ?` | `+0x0A` RIP 解析得 `g_WaveSlotTable` (`0xAA282E0`)；条目 `+0x979C + slotIdx * 0x20` 为 32-bit `bankId`/`waveId` |
| `audSpeechSub (g_SpeechEventQueue)` | `0x17998DF` | `8B 35 ? ? ? ? 44 8B 35 ? ? ? ? 44 39 F6 74 35 8D 4E 01 89 F0 F0 0F B1 0D ? ? ? ?` | `+0x02` RIP 得 `count` (`0x7BC8E04`)，`+0x09` RIP 得 `g_SpeechEventQueue` 基址/`capacity` (`0x7BC8E00`)；条目 `+0x10 + idx * 0x1E0`（`+0x00` 为 32-bit `pedPoolHandle`，`+0x10..+0x1E0` 为 `audSpeechParams` 拷贝，`+0x90` `u8` flags、`+0x94` `u32` 字段） |

---

## 7. 全局 Ped 空间查询接口（M2 附近路人批量扫描，替代 `GET_PED_NEARBY_PEDS`）

经反汇编 `GET_PED_NEARBY_PEDS`（`0x4BEAD50`）与 `GET_CLOSEST_PED`（`0x4BEB910`）：
- **`GET_PED_NEARBY_PEDS` 走 RAGE9 GC 脚本数组**（`0xAEB590` 分配 + write-barrier），不适合直接用于 C++/Rust 高频轮询。
- **`GET_CLOSEST_PED` 底层使用原生空间球体查询 `FindPedsInSphere`**，一次调用即可获取半径内最多 1024 名 `CPed*`：
  - **全局指针**：`g_PedSpatialGrid` = `*(void**)(base + 0xAB72E08)`（`.data`）
  - **查询函数**：`FindPedsInSphere`（RVA `0x4F8D270`）
    ```c
    struct PedSphereHit { void* node; float dist_sq; uint32_t pad; }; // 16 字节步长
    int32_t FindPedsInSphere(void* spatialGrid, const float center[4], float radius,
                             PedSphereHit* outBuf, int32_t maxCount, uint8_t flag /* 0 */);
    ```
  - **从 `PedSphereHit.node` 还原 `CPed*`**：
    ```c
    CPed* ped = (CPed*)(*(uintptr_t*)((uint8_t*)hit.node - 0x20) & ~0xFULL);
    ```
  - 拿到 `CPed*` 后直接读 `audioId = *(uint32_t*)(ped + 0x9C)` → `GetSpeechAudioEntity(0x5009180)` → 检查 `+0x58` 播放位图与 `+0x94` 语音 Hash，全程零 Native 开销。

---

## 6. M0 实机探针 `.asi` 运行时 Dump 规格

M0 `.asi` 加载后按以下顺序通过上述 AOB 动态解析地址，并在按键触发或状态变化时落盘 hex dump：

1. **电台探针（上车开电台、切台、切歌各 dump 一次）**：
   - 解析 `mgr = *(void**)(base + 0xAB5CDF8)`，记录 `stationCount = *(uint32_t*)(mgr + 0x840)`。
   - 调用 `entity = GetPlayerRadioEntity(mgr)`，记录 `retuneState = *(uint32_t*)(entity + 0x38C)` 与 `station = *(void**)(entity + 0x1C0)`。
   - Dump `station` 的 `0x000..0x400` 字节及 `*(void**)(station + 0x360)` 的 `0x00..0x80` 字节，比对切歌前后变化字段以锁定当前曲目 `trackId` 与 `playTimeMs`。
2. **路人语音探针（靠近说话路人时轮询）**：
   - 通过附近 Ped 句柄调用 `ped = ResolvePedHandle(&handle)` → `audioId = *(uint32_t*)(ped + 0x9C)` → `speech = GetSpeechAudioEntity(audioId)`。
   - 当 `*(uint32_t*)(speech + 0x58) & 0x6` 非零或 `*(uint32_t*)(speech + 0x94)` 变化时，dump `speech` 的 `0x000..0x200` 字节，锁定 `voiceHash`、`contextHash` 与 `wave/bank` 字段。
3. **警用无线电探针（触发通缉后轮询）**：
   - 读取 `scanner = base + 0xA9F69E0`，监控 `count = *(uint16_t*)(scanner + 0x5398)`。
   - 当 `count > 0` 时，读取 `arr = *(void***)(scanner + 0x5390)`，对每个 `arr[i]` dump `0x000..0x100` 字节，锁定 `crimeHash`、`areaHash` 与音频槽位字段。
