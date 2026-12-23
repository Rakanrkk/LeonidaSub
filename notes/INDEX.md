# 识别样本与复核方法

## 警频接收器

1.0.2.1 的[混音器字段与交叉引用](../docs/m0-offsets.md#警频接收器与混音)由 `python scripts/probe_rvas.py --exe <game-exe> verify-all` 复核。两项接收计数分别跟随前台和空间声音的绑定与析构。用 [Police 日志](../docs/police.md)核对安全屋、靠近警员、进入和离开警车、闪星及消星时的 `W`、`audible`、`wave`、`clock` 和听感。静态检查未能判定闪星时经其他输出传到玩家的声音。

`cargo test --release --locked -p leonida-asi scanner_poll_cost -- --nocapture` 在 Windows x64 同进程模拟内存，按 100 批、每批 100 次取每批单次平均耗时的中位数和 P95。以下单位为微秒。完整采样固定一条已开始的录音，调用通缉等级桩函数、接收器、活动语音表、声音句柄及进度读取、状态机与 HUD 快照。通报进度固定在 150 毫秒，模拟步长 80 毫秒。可见字幕已缓存，无文件日志，不含首次查库、活动语音池大规模回退遍历、游戏现场负载与绘图。正常采样间隔至少 75 毫秒，手动诊断或退出预览可提前采样。

| 路径 | 中位数 | P95 |
| --- | ---: | ---: |
| 仅接收器，无绑定 | 1.033 | 1.115 |
| 仅接收器，空间 | 1.033 | 1.050 |
| 仅接收器，前台优先 | 0.762 | 1.021 |
| 完整采样，无星无接收 | 1.485 | 1.628 |
| 完整采样，无星空间接收 | 1.078 | 1.567 |
| 完整采样，有星无接收 | 1.112 | 1.263 |
| 完整采样，有星独立回应 | 1.671 | 2.493 |

## [Issue #13](https://github.com/Rakanrkk/LeonidaSub/issues/13) 的零星语音

1.0.2.1 的[对象布局与调用点](../docs/m0-offsets.md)显示，共享语音实体在 Scanner 范围之外。[识别规则](../docs/police.md)按报告、登记表与专用实体判断警频归属。仅有旧日志中的 `Auxiliary` 无法确定说话人。

Issue 的 0.2.7 摘录报告 132 次 `Phrase` 命中和 15 次 `Auxiliary` 未命中。后者有 9 个不同编号。按低 29 位在本地 `audio.rpf` 的 7,160 个 ADAT 容器中查找同号流，用样本数和采样率换算毫秒，取时长最近的一条试听。解析方法见 [rpf_audio_dump.py](https://github.com/Jim-Chen2008/gta-vi-audio.rpf-dump/blob/main/rpf_audio_dump.py)。

| 样本 | 最近候选与日志相差 0–1 ms | 其余样本及绝对误差 |
| --- | --- | --- |
| Issue 贴出的 15 行 | 11 行 | `523D158C` 3935 ms 差 76 ms，`EB36C79D` 4821 ms 差 104 ms，`FD1FEB6F` 3674 ms 差 307 ms，`E72B3F1B` 3025 ms 差 41 ms |
| 历史探针日志，筛选 `[M3_MISS] W=0 via=Auxiliary` 并按含时间的整行去重，30 行共 24 组编号与时长 | 29 行 | `85222B4E` 3557 ms 差 530 ms |

最近候选的内容包括球赛助威、街头争吵和日常交谈。比如 `F1AFCF0F` 的 883、1530 和 2634 ms 分别对应三个不同音频库。现场没有同步录音或容器标识，无法从这些日志定位玩家听到的警员回应。

## 警员字幕库

完整 GameSub 库可用下列命令只读检查。精简安装库缺少原始来源表。

```text
python scripts/audit_officers.py <GameSub> 523D158C F514DAEE BA24650E EB36C79D FD1FEB6F E72B3F1B 38495C41 B8F3DD94 F1AFCF0F
```

| 来源 | 录音数 | 未通过 `is_dispatch` | NPC 同一录音 ID | 与 NPC 共享音频库数 |
| --- | ---: | ---: | ---: | ---: |
| `officers_raw_v1` | 34,768 | 30,476 | 517 | 51 |
| `officers_generic_candidate_v1` | 25,448 | 15,564 | 286 | 61 |
| `officers_heli_candidate_v1` | 1,560 | 677 | 0 | 0 |
| 按录音 ID 去重 | 45,668 | 34,029 | 517 | 61 |

三组共 61,776 条来源引用。去重后均为 `category=police_radio`、`speaker_role=officer`，字幕说话人为空。7,743 段带 `event_system=SpeechContext`，其余没有事件系统。3,801 个不同流编号中，只有 256 个在警库内只有一个来源。Issue 的 9 个编号在警库和 NPC 库都没有对应流。

`000178be` 的录音有 1154、1210、1500 和 1950 ms 等时长。容器 `d373d29a` 和声优 `1464f868` 指向音频库 `306966000`，可确定 1154 ms 的录音。无音频库线索时，1154 和 1210 ms 太接近，跳过两者，1950 ms 仍能唯一匹配。
