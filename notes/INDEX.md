# 识别样本与复核方法

- [LeonidaSub v1.0.0 分步实施计划](v1.0.0-plan.md)
- [LeonidaSub v1.0.0 技术设计规格书](v1.0.0-design.md)
- [全平台运行时、框架与多语种生态档案（2026-12-25）](ecosystem.md)

## VIctoryBogdy 安装与对白避让

[#15](https://github.com/Rakanrkk/LeonidaSub/issues/15#issuecomment-8082811489) 的日志中，插件已加载，25 个锚点全部解析，加载字幕库时找不到目录。预览使用内置样本，不能证明实际库可读。[启动器 2.5 源码](https://git.victorybogdy.com/victory-bogdy/victory-bogdy/src/tag/launcher-v2.5.0/launcher/src-tauri/src/lib.rs) 读取 `launcher/config.json`，优先查 `install_dir`，再查默认版本目录。安装器按 `selected` 排序，检测到多个版本时仍允许手选。`scripts/test_setup.py` 覆盖从菜单缓存迁移完整库，`scripts/test_vicehook_abi_matrix.py` 让游戏工作目录与插件目录不同，验证相对路径。

[#16](https://github.com/Rakanrkk/LeonidaSub/issues/16) 未附游戏画面或显示设置。默认布局采用路人字幕原有的屏高 78% 作为对白区上界。验收按各频道的实际输出范围检查长句、歌词和多人同屏，游戏自定义安全区仍需现场核对。

## 字幕布局编辑

在预览中按画面宽高分别保存相对默认位置的偏移。三个频道的命中框、边界和拖动状态见 [placement.rs](../crates/leonida-core/src/placement.rs)。窗口尺寸改变时，使用当前尺寸重新计算可移动区域。按下时记录抓取点，移动只更新渲染配置，松开后通过 `ConfigWatcher` 写盘。切换焦点、退出预览、外部热重载或保存失败均须撤销尚未提交的位置。

Windows 优先用 [ViceHook SDK](https://github.com/0x000NULL/vicehook/blob/main/sdk/inc/main.h) 的 `getMouseState` 和 `VH_BLOCK_MOUSE_POINTER`，兼容被游戏锁在中心的系统光标。旧宿主回退到窗口客户区坐标。Linux 用 [PengVIn 的输入表](https://github.com/Arasaka109/PengVIn-zh-CN/blob/main/crates/pengvin-mod/src/input.rs)，将输出像素换为相对坐标。四种 Windows 宿主测试见 `scripts/test_vicehook_abi_matrix.py`，原生 Linux 宿主验证见 `scripts/verify_pengvin_linux_e2e.py`。

## Linux 运行库

v1.0.1 的公开压缩包与 v1.1.0 的 [main 构建](https://github.com/Rakanrkk/LeonidaSub/actions/runs/51899845830) 中，PengVIn 插件依赖 `acosf@GLIBC_2.43`，在 Ubuntu 24.04 上安装成功后 `dlopen` 仍会失败。[GitHub 切换 ubuntu-latest 到 26.04](https://github.com/actions/runner-images/issues/14748) 后，本机构建与发行包可能链接不同的 glibc。v1.1.0 只保留标签，未发布。Linux 构建固定为 Ubuntu 24.04，打包后按[发版指南](../docs/releasing.zh-CN.md)检查三个 ELF 与实际加载路径。

## 警频接收器

`live_probe6.log` 的 1.0.2.1 现场样本中，玩家无星步行，未听见警频。11.069 秒时 `reports=0 playing=0`，前台计数已经非零。19.299、29.493、40.583 秒开始的三条通报（`241A122B`、`97A66C86`、`0FE1271A`）分别从 50、30、54 毫秒起播，旧版均显示了字幕。日志没有记录接收者、绑定数值或混音电平，无法回溯该时刻是哪一个对象持有绑定。

`python scripts/probe_rvas.py --exe <game-exe> verify-all` 复核[混音器、接收器与监听点](../docs/m0-offsets.md#警频接收器与混音)。`+0x7E0` 在资源分配前递增，声音定义还能按哈希选择子混音。用这个计数代替接收状态，会把常驻绑定当成正在收听。旧测试将计数和可听性同步切换，未覆盖这种情况。回归须独立控制绑定、声音请求、玩家与车的关系、监听点和播放进度。

- `0x4DA28F0` 检查 `[0x7C331C8][id & 0x1FFFF] & 3 == 2`。`0xB4AF50`、`0xB4AF80` 将组件 `+0x2B` 的两位经 `0x2DB3B00`、`0x56F0CD0` 镜像到表中。`0x5BDB450` 经 `0x1DD5FA0` 把标志设给另一个行人并清除原行人。车辆的 `0x506C6B0` 先经 `0x4EB37F0` 找乘员再检查这两位。路径支持玩家相关标志的推断，不能据此确定网络权限或排除全部 AI。
- `0x582A1B7` 选用 `scanner_emitter_settings_ped`（`0x11B2E019`），`0xB9A3FF` 与 `0xB9A323` 的哈希对应 `frontend` 和 `positioned`。行人前台句柄不能证明玩家坐在接收警频的车内。用 `[M3_RX]` 的 `raw_local_fe`、`local_fe`、`ped_fe` 和 `other_car` 区分主角、其他行人和异车。另见[日志读法](../docs/police.md)。
- 前台 `0xB9A05E` 和空间 `0xB9A15F` 两条更新路径都经 `0xB9A460` 写两项半精度的 1.0，再将设置中的 dB 值经 `0x4E63040` 写入请求 `+0x3AA + 0xA0 × [0x764E82C]`。配置有效且请求已启动仍不足以测量最终混音、遮挡、设备音量或玩家听感。空间接收另按有效监听点与接收器设置的距离比较，车内接收核对车辆归属。
- Rust 以三个实测起播进度模拟持续绑定，并覆盖异车前台、同句换至匹配车辆、丢失玩家对象及通缉查询失效。玩家处于乘车状态不足以识别具体车辆。`smoke_asi.py` 在缺少玩家对象指针时分别模拟步行和任意车内状态，二者都拒绝前台信号，仍允许有效行人或车辆的空间接收。

`cargo test --release --locked -p leonida-asi scanner_poll_cost -- --nocapture` 在 Windows x64 同进程模拟内存，按 100 批、每批 100 次取每批单次平均耗时的中位数和 P95。单位为微秒。完整采样含模拟通缉查询、接收器、活动语音、声音句柄及进度读取、状态机与 HUD 快照。进度固定在 150 毫秒，模拟步长 80 毫秒。可见字幕已缓存，无文件日志，不含首次查库、活动语音池大规模回退遍历、游戏现场负载与绘图。正常采样间隔至少 75 毫秒，手动诊断或退出预览可提前采样。

| 路径 | 中位数 | P95 |
| --- | ---: | ---: |
| 仅接收判定，无绑定 | 0.756 | 0.808 |
| 仅接收判定，空间 | 4.328 | 4.387 |
| 仅接收判定，车内与空间并存 | 7.645 | 7.829 |
| 完整采样，无星无接收 | 1.048 | 1.122 |
| 完整采样，无星空间接收 | 4.796 | 4.859 |
| 完整采样，有星无接收 | 1.151 | 1.201 |
| 完整采样，有星独立回应 | 1.702 | 2.188 |
| 完整采样，128 槽中 16 个行人，仅末项有空间接收，另有异车前台 | 12.028 | 12.898 |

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
