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

The [v0.2.0 settings panel](docs/settings.md) offers English and Simplified Chinese controls and shows the subtitle language in use for each channel. [Windows Setup](docs/installer.md#repair-and-uninstall) follows the system language. [Translation guidance](CONTRIBUTING.md#data-and-translation) covers the panel catalog and screenshot tests.

- Bring dispatch labels, setup dialogs, download progress and updater errors into the shared catalog. Keep command names and machine-readable fields stable.
- Test partial community packs, missing translations and long lines across writing systems. Check font fallback, wrapping and safe areas during play.
- Check placeholders when adding formatted messages. Publish a glossary with new language packs.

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

[v0.2.0 的设置面板](docs/settings.zh-CN.md)提供简体中文和英文界面，并显示各频道实际采用的字幕语言。[Windows 安装器](docs/installer.md#repair-and-uninstall)跟随系统语言。[翻译指南](CONTRIBUTING.zh-CN.md#数据与翻译)介绍面板词库和截图测试。

- 将警频标签、安装提示、下载进度和更新报错接入词库，保留命令名和供程序读取的字段。
- 用部分频道缺失的社区字幕库、缺译内容和多种文字的长句测试字体回退、换行和游戏安全区。
- 加入带参数的消息时校验占位符。发布新语言包时同步提供术语表。
