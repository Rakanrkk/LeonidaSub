# Roadmap · 后续方向

[English](#english) · [简体中文](#简体中文) · [Changelog · 更新记录](CHANGELOG.md)

## English

Player reports help set priorities. [Send a report](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose) with the versions, steps to reproduce, expected result and a short sanitized example.

| Area | What to check next |
| --- | --- |
| Display compatibility | Check native dialogue margins at different safe-zone settings, on HDR and ultrawide displays and when switching monitors. |
| Ambient speech | Compare speaker placement and visibility in crowds, indoors and behind obstacles. The current line-of-sight check needs a native entity handle. |
| Radio and dispatch | Record the timing and channel of missed or ambiguous calls. Add test cases before changing match priority. |
| Languages | [Internationalization plan](#internationalization-i18n) |
| Game builds | Check signatures on each new build and repeat in-game tests before listing support. |

### Internationalization (i18n)

Today, `general.language` selects subtitle content. Music and car radio include Simplified and Traditional Chinese. The current pedestrian and police libraries fall back to Simplified Chinese. Setup uses Chinese, the batch launchers include both languages, and the guides are available in English and Simplified Chinese.

1. **Interface language.** Move in-game labels, preview text, setup prompts, download progress and updater errors into shared message catalogs. Start with English and Simplified Chinese. Keep command names and machine-readable fields stable.
2. **Language selection.** Offer a saved interface choice with a system-language default and an English fallback for missing messages. Allow players to change subtitle language separately. Show the actual language used by each channel and preserve existing settings during updates.
3. **Subtitle packs.** Test one channel at a time with partial libraries and missing translations. Check source-only, translated and bilingual output after a language change. Coordinate new tracks with the subtitle authors.
4. **Layout and testing.** Check font fallback, missing glyphs, long strings, wrapping and line height in busy street scenes, the dispatch board and setup dialogs. Test a fresh install, an upgrade, live changes and a return to the original language.
5. **Contributions.** Publish a message template and glossary alongside the [contribution guide](CONTRIBUTING.md). Check placeholders and missing keys in CI. Review both README files and installation instructions together when controls or defaults change.

## 简体中文

我们按玩家反馈安排优先级。[提交反馈](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose)时请注明版本、复现步骤和预期效果，附一小段脱敏样本。

| 方向 | 接下来要核对的内容 |
| --- | --- |
| 显示兼容 | 检查不同安全区设置、HDR、超宽屏和切换显示器时，原生对白区域的留白是否足够。 |
| 路人语音 | 对比人群、室内和有遮挡时的字幕位置与可见性。当前视线检查需要游戏提供原生实体句柄。 |
| 电台与警频 | 记录未匹配或有歧义的语音出现时间及频道。调整匹配优先级前，先补上相应的测试样本。 |
| 多语言 | [国际化计划](#国际化计划i18n) |
| 游戏版本 | 在每个新版本上核对特征匹配结果，实机复测后再列为支持版本。 |

### 国际化计划（i18n）

目前，`general.language` 控制字幕语言。歌词和汽车电台有简繁中文，路人与警频在缺少繁体字幕时回退到简体。安装器使用中文，批处理入口有中英文提示，使用指南提供英文和简体中文。

1. **界面翻译。** 提取游戏内标签、预览文字、安装提示、下载进度和更新错误，先整理英文与简体中文两套文案。命令名和供程序读取的字段保持稳定。
2. **语言切换。** 界面默认跟随系统，允许手动选择并记住设置，缺失的界面文案回退到英文。字幕语言独立切换，显示各频道实际采用的语言，升级保留已有选择。
3. **字幕库。** 逐路测试库不齐、缺译文和切换语言后的原文、译文、双语显示。新增字幕轨与上游字幕作者协作。
4. **排版与验收。** 在多人对话、战术板和安装窗口检查缺字、字体回退、长句换行和行高。覆盖新装、升级、运行中切换和切回原语言。
5. **参与翻译。** 在[贡献指南](CONTRIBUTING.zh-CN.md)中提供翻译模板和术语表，用自动检查找出漏译和占位符错误。按键或默认设置变动时同步核对中英文首页和安装说明。
