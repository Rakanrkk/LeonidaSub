# LeonidaSub 发版指南

[English](releasing.md) · 简体中文

在 Windows x64 上用 Git Bash 进入仓库根目录。Rust MSVC 工具链和 Python 版本与 [CI](../.github/workflows/ci.yml) 保持一致。准备好 Windows SDK、MSVC 构建工具、rustfmt、Clippy 和已登录的 GitHub CLI。

## 准备候选版本

Linux 原生产物在 Ubuntu 24.04 上构建。用 `python3 scripts/verify_pengvin_linux_e2e.py --archive target/dist/LeonidaSub-linux-x64.tar.gz --sums target/dist/SHA256SUMS.txt` 验收打包结果，发布后再用下载的归档、校验文件及 `--install-sh` 指定的正式安装脚本复验。该检查依赖 C 编译器与 GNU readelf，会检查两个工具及插件所需的 glibc 版本不高于 2.39，再执行安装、动态加载、绘制、热更新与卸载。

用 `python scripts/bump_version.py X.Y.Z` 同步工作区、锁文件、PengVIn 清单和封面的版本号。在[更新日志](../CHANGELOG.md)中为本版保留一个带日期的标题，正文将用作 GitHub 发行说明。中英文都要注明 GTAVI-Radio-ZH、GameSub / LocalizationPlus 和 GameSub Overlay，附上[完整署名](../NOTICE.md#简体中文)链接，并核对压缩包内的两份指南。下方命令从工作区版本读取标签。任一步失败都应先停止发布。

```bash
tag=$(python -c 'from scripts.package_release import TAG; print(TAG)')
cargo fmt --all -- --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --locked --workspace
python -m unittest discover -s scripts -p 'test_*.py'
GITHUB_REF="refs/tags/$tag" python scripts/package_release.py --notes-file target/dist/RELEASE_NOTES.md
(cd target/dist && sha256sum --check --strict SHA256SUMS.txt LeonidaSub-Setup-windows-x64.exe.sha256)
python scripts/test_setup.py target/dist/LeonidaSub-Setup-windows-x64.exe
LEONIDASUB_TEST_RELEASE_DIR=target/dist LEONIDASUB_TEST_UPDATER="$(cygpath -am target/release/leonidasub-pack.exe)" cargo test --locked -p leonida-pack update::tests
python scripts/smoke_asi.py target/release/LeonidaSub.dll
```

`GITHUB_REF` 用于在本地启用标签和日期检查。打包时，[third_party_licenses.py](../scripts/third_party_licenses.py) 会按锁定的依赖版本生成第三方许可文件。若面板项或界面文案有增删调整，先设置 `LEONIDASUB_PREVIEW_DIR` 运行 `settings_pages_draw_without_subtitles_in_both_languages` 将新导出的 `settings-*-1080p.png` 同步到 `docs/assets/settings-*.png`。检查文档链接、署名和 ZIP 内容，排除个人设置、日志、游戏文件、凭据和字幕库。已有 ZIP 和同目录下的校验文件时，可运行 `python scripts/package_release.py --verify-only --output target/dist` 复核。

保留项目的 [MIT 许可](../LICENSE)、[NOTICE.md](../NOTICE.md#简体中文) 和 `THIRD-PARTY-LICENSES.txt`。核对 NativeDB 的来源、改动说明及 CC BY 4.0 全文，保留适用社区译文的署名和 CC BY-SA 4.0 全文。公开发布上传全部 9 个经校验的附件（`LeonidaSub-Setup-windows-x64.exe`、`LeonidaSub-Setup-windows-x64.exe.sha256`、`LeonidaSub-windows-x64.zip`、`LeonidaSub-vicehook-mod.zip`、`LeonidaSub-vise.vmod`、`LeonidaSub-linux-x64.tar.gz`、`LeonidaSub-macos-arm64.zip`、`install.sh` 与 `SHA256SUMS.txt`）。[离线字幕库](installer.md#what-the-public-terms-cover)留在本地。

## 验证安装与更新

在独立插件目录安装上一稳定版，自定义一项设置，记录 TOML、字幕库和一个无关插件的哈希。若有 `LeonidaSub.install.json`，将它另存到插件目录外。否则记下“无安装记录”。用候选版升级，逐一核对程序文件与候选 ZIP、`LeonidaSub.install.json`。字幕库位置不变时，前三项哈希都应保持一致。另按[安装器指南](installer.md)测试字幕库迁移。

在中英文界面分别测试[离线修复和卸载](installer.md#repair-and-uninstall)。检查缺失文件能否补齐、确认后能否另存本地改动、文件被占用时能否回滚，以及卸载后有改动的文件是否保留。检查仍在原位的自定义 ASI 是否列在结果中。命令行操作先用 `--check` 预演。下载器有改动时，运行断流测试和真实字幕库恢复测试。后者最多下载 165 MiB，需预留 3 GiB 磁盘空间。

```bash
cargo test --locked -p leonida-pack retry_resumes_truncation_and_discards_corrupt_data
python scripts/test_setup.py target/dist/LeonidaSub-Setup-windows-x64.exe --fetch-recovery
```

## 测试插件

冒烟测试在独立桌面上运行，使用两套 ViceHook 测试接口和合成字幕。再用含简体中文警频字幕的四路数据库复测。`--quiet-seconds 65` 会使用默认时限，在每套接口下让警频静默 65 秒，检查战术板保持可见，随后清星收板。将下面的数据库和游戏路径换成本机路径，启用依赖这些文件的 Rust 测试。

```bash
db='D:/GameSub'
game='D:/Games/GTA VI/game_scarlett_master.exe'
python scripts/smoke_asi.py target/release/LeonidaSub.dll "$db" --quiet-seconds 65
LEONIDASUB_TEST_DB_DIR="$db" LEONIDASUB_TEST_GAME_EXE="$game" cargo test --release --locked --workspace
```

更新现有安装时，将备份保存在 `mods` 之外。部署脚本会保存原插件、配置和日志，然后仅替换 ASI。可通过 `--expect-sha256` 核对已安装的 ASI 哈希值。

```bash
mods='D:/Games/GTA VI/mods'
python scripts/deploy_local.py "$mods" 'D:/ModBackups' --from-archive target/dist/LeonidaSub-windows-x64.zip
```

回到游戏按一次 **Insert**，重载全部 ViceHook 插件。运行 `python scripts/smoke_asi.py --verify-log "$mods/LeonidaSub.probe.log"` 检查启动记录。按 **End** 打开预览，再按一次退出。听到一次有字幕的警频播报后，用 `python scripts/smoke_asi.py --verify-log "$mods/LeonidaSub.probe.log" --require-dispatch` 核对本次启动中的语音进度、字幕匹配和实际出字记录。实机检查切歌、路人语音以及[战术板显隐](police.md)。确认汽车电台字幕在原生对白上方，警频字幕在下方，战术板避开人物状态条。检查排队阶段无字幕、语音起播后再出字。追捕中保持电台静默超过 45 秒，核对情报仍在，清星后收板。

每项结果注明提交与 ASI 哈希，区分合成样本、**End** 预览和单人实机。零星且听不到警频时应无警频字幕。真实播报要对照可听台词、画面时间和日志事件。分别核对[界面语言与各频道的字幕回退](settings.zh-CN.md)，验证游戏失焦后不拦截前台应用的按键。对外只提供脱敏片段，隐去账号、个人路径和签名网址，勿附完整日志或安装报告。

## 发布与验收

提交拉取请求或推送到 `main` 都会生成预览包。预览包内的文档链接指向构建时的提交，正式发行包则指向对应的版本标签。单独推送发行分支不会发布版本。**推送匹配 `v*` 的标签将触发自动发布。** 确认工作区干净、远端指向 `Rakanrkk/LeonidaSub`、该提交在 `main` 上的 CI 已通过，且远端标签查询结果为空。

```bash
sha=$(git rev-parse HEAD)
git status --short
gh run list --workflow ci.yml --branch main --commit "$sha"
git ls-remote origin "refs/tags/$tag"
```

为审查通过的提交创建附注标签。先核对标签指向的提交 SHA，再单独推送该标签。

```bash
git tag -a "$tag" "$sha" -m "LeonidaSub $tag" &&
  test "$(git rev-parse "refs/tags/$tag^{commit}")" = "$sha" &&
  git push origin "refs/tags/$tag"
```

在 [Actions](https://github.com/Rakanrkk/LeonidaSub/actions/workflows/ci.yml) 查看标签触发的工作流。CI 会重新下载草稿中的九个附件（`LeonidaSub-Setup-windows-x64.exe`、`LeonidaSub-Setup-windows-x64.exe.sha256`、`LeonidaSub-windows-x64.zip`、`LeonidaSub-vicehook-mod.zip`、`LeonidaSub-vise.vmod`、`LeonidaSub-linux-x64.tar.gz`、`LeonidaSub-macos-arm64.zip`、`install.sh` 与 `SHA256SUMS.txt`），逐一与构建产物比对，并在发布前再次核对标签。验收时确保本地仓库仍处于该标签对应的提交，每次选择一个尚不存在的输出目录。

```bash
python scripts/verify_release.py "$tag" --output "target/verified/$tag" --record-program
LEONIDASUB_TEST_RELEASE_DIR="target/verified/$tag" cargo test --locked -p leonida-pack installs_packaged_release
```

验收脚本会比对标签指向的提交和 `HEAD`，确认发布的是正式版，检查附件名称、大小、GitHub 提供的摘要、两份校验文件和 ZIP 内容。测试没有安装记录的手动升级时，另将 `LEONIDASUB_TEST_LEGACY_DIR` 指向已核验的上一版目录，目录内需有 ZIP 和校验文件。将下载的安装器与同一标签的 ZIP 配对实测，记录公开下载链接及哈希值。运行 `target/release/leonidasub-pack.exe update --check`，确认显示的最新标签符合预期。

```bash
python scripts/test_setup.py "target/verified/$tag/LeonidaSub-Setup-windows-x64.exe"
```

验收通过后，在开发分支核对并提交 `crates/leonida-pack/src/legacy-files.json` 中的新条目。`--record-program` 从正式 ZIP 提取程序文件的哈希，供后续安装器识别缺少安装记录的手动安装。如果已有同版本条目且哈希不同，脚本会中止。只读验收源码时省略该参数。

## 故障恢复

- **上传中断**　运行 `gh run view RUN_ID --log-failed` 查看失败日志。若是临时故障，运行 `gh run rerun RUN_ID --failed` 重试同一标签的失败任务。重试会刷新草稿附件，已发布的附件保持不变。
- **提交或摘要不符**　停止分发。比对标签指向的提交与工作流 SHA，再比对下载文件与 CI 构建产物。不要移动已发布的标签或替换已发布的 ZIP。修复后提高版本号，另行发布。
- **本机更新后出现问题**　仅测试 ASI 时，恢复原来的 `LeonidaSub.asi`，重载 ViceHook。保留玩家的 TOML 配置和字幕库。
- **完整回退在线更新**　退出游戏和更新器。在独立测试目录中，从上一个验收通过的 ZIP 恢复 ASI、配套工具、两个批处理脚本和示例 TOML。放回先前保存的 `LeonidaSub.install.json`，核对其中的哈希与恢复后文件的哈希。若升级前没有安装记录，仅移除本次测试生成的记录。在恢复后的目录运行 `leonidasub-pack.exe update --check`，核对识别出的版本。
