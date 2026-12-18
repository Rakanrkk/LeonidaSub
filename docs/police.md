# 警频字幕与战术板

[English](police.en.md) · 简体中文

[安装](../README.zh-CN.md#安装) · [播放与渲染](design.zh-CN.md) · [字幕库与警情面板来源](../NOTICE.md#简体中文)

警频字幕默认只跟随通缉期间开始播放的通报。战术板在追捕中收到补充情报才出现，电台安静时保留最近通报。单纯升星不会弹板。

游戏可能在后台播放玩家听不到的警频。插件能读取录音进度，无法判断声音是否传到玩家耳机或扬声器。如果你在无星时也能听到警频，可在 `LeonidaSub.toml` 的 `[police]` 段设置 `show_ambient_captions = true`。这也会显示听不到的后台通报。

## 游戏内检查

回到游玩画面，按 **End** 查看布局，再按一次回到实时播报。**Page Up** 控制总开关，**Page Down** 切换译文和双语。按 **Pause** 请求诊断快照。**Insert** 是 ViceHook 的默认重载键，会重新加载所有插件。

| 现象 | 查看插件目录里的 `LeonidaSub.probe.log` |
| --- | --- |
| 切换插件后没有反应 | 看最新的 `ViceHook: hook=` 启动行。1.0.2.1 完整匹配时有 `anchors=19/19` 和插件版本。 |
| 预览或字幕不可见 | 找 `Overlay: InlineDComp OK` 和 `[OVERLAY_ERR]`。确认游戏在前台，`render.opacity` 大于 0.01。 |
| 警频无字幕 | 看 `DB Ready` 是否有 `police=true`，`[M3]` 是否有活动语音，`[M3_HIT]` 是否命中。检查 `police.display` 和 `show_caption`。 |
| 漏掉警员的简短回应 | 部分回应无法唯一匹配录音。遇到 `[M3_MISS]` 时，请附上当时的时间、音源 `via`、录音编号 `wave` 和时长。相近台词可能对应多条录音。 |
| 字幕时机异常 | `[M3_WAIT]` 表示等待起播。看 `[M3_START]` 里的 `clock`、`elapsed_ms` 和 `wait_s`，再比对同一 `wave` 的 `[M3_HIT]` 和 `[M3_DRAW]`。`sound_ms` 是录音总长。 |
| 听到播报却没有战术板 | `W` 表示原生通缉等级。仅阶段变化或普通呼叫时，`card=false` 正常。收到额外情报且仍在通缉时检查 `show_status_card`。 |
| 画面和日志看似对不上 | `[M3_DRAW]` 在图层组合变化或手动诊断时记录。预览带 `preview=true`，退出后再核实实况。 |

## 信息何时出现

- 车台和警频都按实际播报出字幕，分别位于原生对白的上方和下方。切到双语时，译文在上，原文在下。
- 目击、失去目视、最后位置、载具和人员描述来自警频标注。待核实的消息保留来源或不确定性。单位目的地与嫌疑人位置分别记录。
- 警星由游戏显示。单纯的调度阶段变化不会生成空板。时间表示消息距今多久，超过一分钟按分钟显示。地点和行进情况来自不同通报时，分行显示各自的时间。
- `[police]` 中的 `keep_intel_until_clear` 默认为 `true`。位置、车辆、人员、风险和每个单位的最近通报一直保留，直到有新消息更正、明确撤回或追捕结束。旧配置会自动采用这个默认值。
- 默认 30 秒没有新目击时，彩色信号会换成时钟。收到新的衣着或车辆描述不会让旧目击重新高亮。单位通报 20 秒后也换成时钟。重大事件横幅独立显示 6.5 秒（`major_event_duration_sec`）。
- 设 `keep_intel_until_clear = false` 恢复定时清除。单条情报默认保留 45 秒（`fact_expire_sec`），整板无新情报 30 秒后收起（`status_idle_timeout_sec`），单位通报保留 20 秒（`deployment_duration_sec`）。保留情报时，前两项中较短的时限控制目击高亮，第三项控制单位高亮。
- 消星后战术板立即清空。有播放进度的当前通报可继续显示到录音结束。无星时被过滤的通报不会在升星后补播。
- `show_caption`、`show_status_card` 和 `show_major_event_banner` 各自控制字幕、状态板和事件提示。设 `display = "off"` 可关闭整个警频频道。

## 识别路径

| 对象 | 读取和校验 |
| --- | --- |
| Scanner | `+0x5390` 报告指针表，`+0x5398/0x539A` 为数量和容量。报告 `+0x54 == 5` 时取 `+0x70` 的句子。 |
| Sentence | `+0x78` 短语指针表，`+0x80/0x82` 为数量和容量。校验 `+0x88` 的当前索引。 |
| Phrase | 语音短语虚表 RVA `0x631D310`，状态 `+0x54 == 5`。只有该类型的 `+0x260` 才按活动语音读取。 |
| Active speech | `+0x214 == 5`，播放器在 `+0x1C8`。排除预加载和已结束的实例。 |
| Player | `+0xA38` 是音频编号。对声音句柄核验桶数、容量、槽号、代次、语音类型和播放状态。 |
| Speech sound | 虚表 RVA `0x65F93A0`。`+0x114/0x118` 记录已播毫秒数和总时长，`+0x128` 是请求下标。 |

同时检查 Scanner 的 `+0x248` 和 `+0x55C0` 两组语音实体。队列与实体都没有可用语音，且有星或存在报告时，再查活动语音池。辅助来源需要警频说话人或结构化标注。按语音实例、播放器、代次和编号去重。

短语和活动语音都进入状态 5 后，录音仍可能排队。完整匹配声音池时，插件等待同一代声音实例的已播时间大于零，跳过无效值。字幕按当前进度进入和退出对应的时间段，句间留白。进度停住时保持当前句，向前跳时直接取对应句。每段录音只提交一次情报。游戏版本缺少声音池定位点时才用本地计时，日志标为 `clock=local`。

现场样本的当前索引为 1，共 2 个短语。播放器和请求都给出 `A978FF02`，声音槽 582、请求 15、进度 882/2940 ms。低 29 位 `0978ff02` 对应 `audio_68c21000_0978ff02`，标注为 `wantedPhase=reported`。同号音频按时长区分，无法唯一确定时跳过。回归样本覆盖跨库重号 `193af0ca` 和同库后缀变体 `0d94db51`。

## 本地回归

Windows x64 上可用 Rust、Python 3.12 和 Windows SDK 运行合成测试。第二条命令加载实际 DLL，使用隔离桌面和脚本创建的临时库。

```text
cargo build --release --locked -p leonida-asi
python scripts/smoke_asi.py target/release/LeonidaSub.dll
cargo test --workspace --locked --release
```

额外验证可设置 `LEONIDASUB_TEST_GAME_EXE` 指向本地 1.0.2.1 可执行文件，`LEONIDASUB_TEST_DB_DIR` 指向四路 GameSub 库，再运行 Rust 测试。将该目录作为第二个位置参数传给 `smoke_asi.py` 可复核真实库。测试接口模拟 6 个音频地址，覆盖排队、进度停顿、短暂失采、句间空白、情报保留与撤回、消星、预览、暂停、重载和卸载。

`python scripts/probe_rvas.py --exe <game-exe> verify-all` 用于静态检查，依赖 Capstone。实际游戏启动后，`python scripts/smoke_asi.py --verify-log <probe.log>` 检查当前版本和 19 个定位点。有播报后加 `--require-dispatch`，检查最近一次启动后的语音进度、同一音频的字幕匹配和非预览字幕图层。日志无法衡量扬声器的延迟，声画同步和位置还需在游戏里核对。

[原始采集与字段说明](m0-analysis.md) · [备份、安装和回退](releasing.zh-CN.md)
