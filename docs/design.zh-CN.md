# 播放匹配与字幕渲染

[English](design.md) · 简体中文

LeonidaSub 同时提供面向 Windows x64 / Wine / macOS 的 `.asi` 插件（兼容 `ViceHook` 与纯 `VISE`）以及原生 Linux `PengVIn 0.3.2` `.so` 插件（`libleonidasub_pengvin.so`）。两者共用跨平台 `leonida-probe` 核心，读取游戏音频播放状态并在本地 SQLite 数据库中查找字幕。运行时插件不录制系统声音，也不连接服务器。只有玩家主动下载、拉取语言包或更新时，独立的 `leonidasub-pack` 工具与安装器才会访问 GitHub。

## 从声音到画面

```mermaid
flowchart LR
    game[游戏播放状态] --> hook[ViceHook 脚本]
    pack[(本地 SQLite)] --> lookup[各频道索引]
    hook --> lookup
    lookup --> frame[HUD 快照]
    frame --> captions[汽车电台和警频字幕]
    frame --> people[路人头顶字幕]
    frame --> music[歌词]
    captions --> dcomp[DirectComposition]
    people --> dcomp
    music --> dcomp
```

| 来源 | 如何匹配 | 画面显示 |
| --- | --- | --- |
| [汽车电台](../crates/leonida-probe/src/engine.rs) | 先确定电台和当前播放槽，再查条目哈希或音频流 ID。部分音轨还能按唯一时长识别。 | 显示当前节目字幕或歌曲的滚动歌词。即使播放器复用了同一对象，稍后才读到的 ID 也会触发重新匹配。 |
| [路人语音](../crates/leonida-probe/src/engine/npc.rs) | 根据正在播放的声音实例及音频标识查找音轨。无法区分多条候选时跳过。 | 按时间显示字幕，逐帧将说话人的位置投影到屏幕上。回退到附近行人查询时，若能取得游戏原生实体句柄，还可检查视线遮挡。仅凭空间网格无法做这项检查。 |
| [警用电台](../crates/leonida-probe/src/engine/police.rs) | 核对当前短语和声音实例，等待已播时长大于零。多条音频共用 ID 时按时长区分。 | 按语音进度选择字幕。[本轮追捕的情报](../crates/leonida-db/src/police_fsm/mod.rs)只在通报生效时更新，重大事件单独计时。 |

无星时，自动模式会从车辆池和行人池[检查警频接收器](../crates/leonida-probe/src/engine/police/receiver.rs)。混音绑定用于筛选候选路径，再检查声音句柄是否有效、所属实体是否活动、播放请求是否运行。前台声音的所属车辆必须与玩家 `CPed` 指向的所乘车辆一致。缺少玩家或车辆指针时，只排除前台接收。空间接收要求车辆或其他行人身上的接收器与最近有效监听点之间的距离在配置范围内（`distance² ≤ max²`）。

## 显示规则

[电台渲染器](../crates/leonida-render/src/radio.rs) 用 DirectWrite 测量两路字幕。汽车电台在游戏对白上方，警频在下方，两者使用相同的描边、行距和说话人配色。长句先换行，再按可用高度缩放。默认布局下，电台字幕的下沿不超过画面高度的 78%，警频留在对白区下方，歌词位于电台字幕上方。插件不读取游戏对白文本或其精确的显示边界。

[战术板](../crates/leonida-render/src/police.rs) 先测量各行，再确定位置。靠左显示时，顶部留出屏幕高度的 15.5%，靠右时留出 26%。面板和事件条的下沿不超过屏幕高度的 69%，使用 `above_minimap` 时不超过 65.5%。[歌词面板](../crates/leonida-render/src/lyrics.rs) 出现时，右侧战术板会移到左侧对应的位置。这些固定比例按标准 HUD 设计，使用自定义 HUD 时可能需要换一个锚点。

原生 Windows 下，[DirectComposition](../crates/leonida-render/src/dcomp/mod.rs) 为歌词和头顶字幕分别建立图层。`auto` 后端在原生 Windows 优先选用 `dcomp`（失败时按 `single_swapchain` → `layered` → `vicehook` 降级），在 Wine/Proton/Gamescope、macOS `Florida Driving Sim` 与 `WinMac` 上自动选用紧凑包围盒 `vicehook` 内存纹理后端，仅在内容或样式变化时调用 `setTexturePixels`，移动与淡入淡出帧零像素拷贝。原生 Linux `PengVIn` 使用 `cosmic-text` 排版并通过 GPU `Overlay` 画布合成。SDR 和 HDR 各有渲染路径，纸白亮度设置作用于 HDR。

## 生命周期与兼容性

脚本在运行时解析 ViceHook 的导出函数，其中 19 个为必需项。`gameInView` 是可选项。缺少它时，叠加层仍可检查所属窗口和前台状态。除这项 ABI 检查外，插件还会单独定位游戏地址。在已测试的游戏版本上，22 组特征码可解析出 **25 个游戏地址**。地址及测试命令见[音频锚点和偏移](m0-offsets.md)。

- [数据库加载器](../crates/leonida-asi/src/loader.rs) 在后台线程上建立索引，工作期间保留模块引用。只有最近一次请求的数据源会生效。新库加载失败时继续使用当前库。各频道独立选择语言。
- [叠加层宿主](../crates/leonida-render/src/host.rs) 绑定游戏窗口，跟随窗口显隐、尺寸变化和窗口替换。进入菜单或 `gameInView` 返回假时叠加层隐藏。失焦选项单独控制 Windows 前台窗口检查。心跳检测发现脚本停止运行时也会隐藏叠加层。
- 脚本被删除时，[纤程清理逻辑](../crates/leonida-asi/src/lifetime.rs) 释放当前会话，后台线程各自完成工作。重复加载的插件副本无法再注册一个活动会话。

## 主分支的游戏内设置

[设置面板](settings.zh-CN.md)复用主叠加层，字幕隐藏或完全透明时仍可操作。[ViceHook 键盘回调](../crates/leonida-asi/src/input.rs)检查焦点、文本输入、修饰键和按键重复，再把操作交给脚本线程处理，面板不激活窗口。失焦时面板关闭，脚本恢复时丢弃暂停期间的按键。

[配置读写模块](../crates/leonida-core/src/config.rs)先校验改动，只写入有变化的字段，替换文件前再次检查外部修改。重载失败时保留生效中的设置。[界面词库](../crates/leonida-core/src/i18n.rs)单独决定菜单语言。字幕库按频道独立匹配，依次尝试指定语言、简体中文、同语种的其他变体，最后按语言标记排序取第一个可用库。

## 验证

[构建指南](../CONTRIBUTING.zh-CN.md) 介绍合成输入测试和独立预览。[像素测试](../crates/leonida-asi/src/pixels_tests/pixels.rs) 通过 WARP 回读 Direct2D 绘制结果。[ASI 集成测试](../scripts/smoke_asi.py) 在独立的 Windows 桌面上，用两个版本的测试 ABI 分别加载实际插件，模拟 12 个音频地址（`anchors=12/25`）。游戏内另行检查启动情况和[警频显示](police.md)。

[从播放实例到字幕](m0-analysis.md) · [警频与显示验证](police.md) · [发版指南](releasing.zh-CN.md) · [GameSub / LocalizationPlus 与 GameSub Overlay 署名](../NOTICE.md#简体中文)
