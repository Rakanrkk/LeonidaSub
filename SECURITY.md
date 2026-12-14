# Security · 安全报告

[English](#english) · [简体中文](#中文)

## English

[Report a vulnerability privately](https://github.com/Rakanrkk/LeonidaSub/security/advisories/new) if an archive, database, configuration file or update can lead to unsafe behavior. Include the version, affected component, expected behavior and the smallest safe reproduction. Use synthetic files and remove account names, personal paths, access tokens and signed URLs.

Use the latest stable release when checking a report. [Release checksums](https://github.com/Rakanrkk/LeonidaSub/releases/latest) help detect a damaged or mismatched download. Compare the ZIP with `SHA256SUMS.txt` from the same release.

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath .\LeonidaSub-windows-x64.zip
```

For a missing caption or a layout issue, use the [public issue forms](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose). Please keep full logs, dumps, game files, save files and external subtitle databases out of public reports.

## 中文

安装、更新、加载数据库或处理配置时发现安全问题，请通过 [GitHub 私密报告](https://github.com/Rakanrkk/LeonidaSub/security/advisories/new) 提交。请写明版本、影响范围、预期行为和最小复现步骤。使用自拟样本，隐去账号、个人路径、令牌和带签名的下载地址。

请在[最新稳定版](https://github.com/Rakanrkk/LeonidaSub/releases/latest)中复核。下载后用以下命令计算压缩包的 SHA-256，与同版 `SHA256SUMS.txt` 比对，排查文件损坏或版本不符。

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath .\LeonidaSub-windows-x64.zip
```

字幕缺失或显示问题请走[公开反馈](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose)，只附必要的脱敏片段。请勿公开完整日志、内存转储、游戏文件、存档或外部字幕库。
