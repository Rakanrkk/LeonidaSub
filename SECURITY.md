# Security · 安全报告

[English](#english) · [简体中文](#中文)

## English

[Report a vulnerability privately](https://github.com/Rakanrkk/LeonidaSub/security/advisories/new) if an archive, database, configuration file or update can lead to unsafe behavior. Include the version, affected component, expected behavior and the smallest safe reproduction. Use synthetic files and remove account names, personal paths, access tokens and signed URLs.

For installation, repair or uninstall issues, say which files were changed or retained and whether a local edit was involved. Give both versions for an upgrade. Use sample filenames in place of personal paths.

### Check a download

Download the file and its checksum from the [same stable release](https://github.com/Rakanrkk/LeonidaSub/releases/latest). Match the filename and the full SHA-256 before running Setup or extracting the ZIP. Run the command for the file you downloaded.

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath .\LeonidaSub-Setup-windows-x64.exe
Get-FileHash -Algorithm SHA256 -LiteralPath .\LeonidaSub-windows-x64.zip
```

On Linux or macOS, verify downloaded release archives against `SHA256SUMS.txt`:

```sh
sha256sum -c SHA256SUMS.txt --ignore-missing
```

Compare the EXE with `LeonidaSub-Setup-windows-x64.exe.sha256` and the ZIP with `SHA256SUMS.txt`. If they differ, stop and download both files again from the same tag. Report a persistent mismatch privately with the tag, filename and both hashes.

For a missing caption or a layout issue, use the [public issue forms](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose). Keep full logs, setup reports, dumps, game files, save files and external subtitle databases out of public reports.

## 中文

安装、更新、加载数据库或处理配置时发现安全问题，请通过 [GitHub 私密报告](https://github.com/Rakanrkk/LeonidaSub/security/advisories/new) 提交。请写明版本、影响范围、预期行为和最小复现步骤。使用自拟样本，隐去账号、个人路径、令牌和带签名的下载地址。

安装、修复或卸载问题请注明哪些文件发生变化、哪些留在原位、此前是否有本地修改。升级问题请注明前后版本。个人路径请用示例路径替代。

### 下载校验

请在[同一稳定版](https://github.com/Rakanrkk/LeonidaSub/releases/latest)下载程序和配套校验文件。启动安装器或解压 ZIP 前，选择对应命令，核对文件名和完整的 SHA-256。

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath .\LeonidaSub-Setup-windows-x64.exe
Get-FileHash -Algorithm SHA256 -LiteralPath .\LeonidaSub-windows-x64.zip
```

Linux 或 macOS 可直接对照 `SHA256SUMS.txt` 校验已下载的压缩包：

```sh
sha256sum -c SHA256SUMS.txt --ignore-missing
```

EXE 对照 `LeonidaSub-Setup-windows-x64.exe.sha256`，ZIP 对照 `SHA256SUMS.txt`。不一致时请暂停安装，从同一版本标签重新下载程序和校验文件。仍不一致时请私密提交标签、文件名和两份摘要。

字幕缺失或显示问题请走[公开反馈](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose)，只附必要的脱敏片段。请勿公开完整日志、安装报告、内存转储、游戏文件、存档或外部字幕库。
