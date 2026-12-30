<div align="center">

<img src="../assets/cover.svg" alt="LeonidaSub" width="100%">

<br/>

<a href="../../README.md">English</a> &nbsp;&middot;&nbsp;
<a href="../../README.zh-CN.md">简体中文</a> &nbsp;&middot;&nbsp;
<a href="README.zh-Hant.md">繁體中文</a> &nbsp;&middot;&nbsp;
<b>日本語</b> &nbsp;&middot;&nbsp;
<a href="README.ko.md">한국어</a> &nbsp;&middot;&nbsp;
<a href="README.ru.md">Русский</a> &nbsp;&middot;&nbsp;
<a href="README.fr.md">Français</a> &nbsp;&middot;&nbsp;
<a href="README.de.md">Deutsch</a>
<br/>
<a href="README.it.md">Italiano</a> &nbsp;&middot;&nbsp;
<a href="README.pl.md">Polski</a> &nbsp;&middot;&nbsp;
<a href="README.pt-BR.md">Português (Brasil)</a> &nbsp;&middot;&nbsp;
<a href="README.es.md">Español</a> &nbsp;&middot;&nbsp;
<a href="README.es-419.md">Español (Latinoamérica)</a> &nbsp;&middot;&nbsp;
<a href="README.th.md">ไทย</a> &nbsp;&middot;&nbsp;
<a href="README.tr.md">Türkçe</a>

<br/>
<br/>

<a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/Rakanrkk/LeonidaSub?style=flat-square&amp;color=ce5578&amp;label=Release"></a>
<a href="https://github.com/Rakanrkk/LeonidaSub/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/Rakanrkk/LeonidaSub/total?style=flat-square&amp;color=2ab7a9&amp;label=Downloads"></a>
<a href="https://github.com/Rakanrkk/LeonidaSub/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/Rakanrkk/LeonidaSub/ci.yml?branch=main&amp;style=flat-square&amp;label=Win%20%7C%20Linux%20%7C%20macOS%20CI"></a>
<img alt="GTA VI 1.0.2.1" src="https://img.shields.io/badge/GTA%20VI-1.0.2.1%20(1794606036)-3c3c3c?style=flat-square">
<img alt="Cues" src="https://img.shields.io/badge/Cues-1.26M%2B%20%C2%B7%204%20Channels-0ea5e9?style=flat-square">
<img alt="i18n" src="https://img.shields.io/badge/i18n-15%20UI%20Languages%20%2B%20English%20SDH-6366f1?style=flat-square">
<a href="../../LICENSE"><img alt="MIT" src="https://img.shields.io/badge/License-MIT-10b981?style=flat-square"></a>

<br/>

<a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe"><b>Windows インストーラーをダウンロード</b></a> &nbsp;&middot;&nbsp;
<a href="#install">インストール</a> &nbsp;&middot;&nbsp;
<a href="#auto-update">自動更新</a> &nbsp;&middot;&nbsp;
<a href="#supported-platforms">対応環境</a> &nbsp;&middot;&nbsp;
<a href="#languages">言語と字幕</a> &nbsp;&middot;&nbsp;
<a href="#controls">操作方法</a> &nbsp;&middot;&nbsp;
<a href="#performance">パフォーマンス</a> &nbsp;&middot;&nbsp;
<a href="#feedback">フィードバック</a> &nbsp;&middot;&nbsp;
<a href="#faq">FAQ</a>

</div>

---

> **[v1.2.3](https://github.com/Rakanrkk/LeonidaSub/releases/tag/v1.2.3)** — ラジオ／警察無線の合間に DLSS 5 Frame Generation 環境で発生する `DComp` の点滅や、ネイティブランチャーでの `vicehook` / `single_swapchain` / `layered` クラッシュ（WARP `layered` フォールバック、`DComp <-> SingleSwapchain` の直接切替、テクスチャの遅延解放、DLSS FG 時の `presentRegister` バイパス）を修正し、頭上字幕の安定性と 24 cm の安定ソート、`GET_GAME_TIMER` の一時停止継続、ネイティブランチャーの検出にも対応。[レイアウト設定](../settings.md#layout)

GTA VI の標準字幕はメインストーリーの会話とカットシーンにしか対応していません。カーラジオの DJ トークやニュース、数百曲におよぶ歌詞、すれ違う通行人の会話、追跡中の警察無線はすべて字幕なしで再生されます。

**LeonidaSub** はゲームプロセス内のオーディオ状態と話者位置を直接読み取り、4 つのチャンネルのリアルタイム字幕と、画面左上のコンパクトな警察ディスパッチカードを表示します。**Windows x64**、**Linux / Steam Deck**（ネイティブ `PengVIn` `.so` プラグインおよび Wine / Proton）、**macOS Apple Silicon** で動作します（オフラインのシングルプレイヤー専用、対象ビルド `1.0.2.1`、PE タイムスタンプ `1794606036`）。

<p align="center">
  <img src="../assets/overview-en.png" alt="" width="100%">
</p>

![](../assets/pedestrians.jpg)

<table>
  <tr>
    <td width="50%"><img src="../assets/crowd.jpg" alt=""></td>
    <td width="50%"><img src="../assets/dispatch.png" alt=""></td>
  </tr>
</table>

https://github.com/user-attachments/assets/746176ee-dc66-49d2-8178-fb070ba08f34

| チャンネル | 挙動 |
| --- | --- |
| **歩行者の頭上字幕** | 144 Hz で各話者の頭部を滑らかに追従し、距離に応じて縮小・フェードアウトします。複数の会話が重なっても照準やゲーム標準の字幕を避けて配置され、オプションで壁の背後にある場合は非表示にできます |
| **カーラジオ** | DJ のトーク、ニュース、トーク番組、CM をゲーム標準の字幕の上に中央揃えで表示します。ローカルの `audio.rpf` 録音インデックスを使い、同じ長さの CM や 2 時間超のラジオ番組を判別します |
| **警察無線 + ディスパッチカード** | ゲーム標準の字幕の下に中央揃えで表示されます。初期設定では追跡中、星点滅の捜索中、または手配度 0 でもパトカー乗車中や付近のパトカー／警官の可聴範囲内にいるときだけ表示され、屋内や通常の街中では静かに保たれます。左上のカードには目撃状況、車両情報、容疑者の服装、応援部隊が要約表示され、手配度が消えると自動的に閉じます |
| **スクロール歌詞** | 画面右側に再生中の歌詞をハイライト表示し、滑らかにスクロールします。原文・翻訳・バイリンガル表示に対応し、曲名／アーティスト名カードの切り替えも可能です |

ポーズ中、Alt+Tab 切り替え中、カットシーン中は自動的に非表示になり、シネマティックカメラモードでは表示されたままになります。

---

<a id="install"></a>

## インストールと自動更新

### Windows インストーラー

1. [ViceHook](https://github.com/0x000NULL/vicehook)（または [VISE](https://github.com/letilav0/VISE)）をインストールしてゲームを終了し、[**LeonidaSub-Setup-windows-x64.exe**](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe)（[SHA-256 とリリースノート](https://github.com/Rakanrkk/LeonidaSub/releases/latest)）を実行します。
2. インストーラーがランチャーと `mods/` フォルダを自動検出します（純粋な VISE 環境では `plugins/`）。字幕言語を選んで **Install** をクリックすると、既存のデータベースを再利用するか新規ダウンロード・検証（約 165 MiB ダウンロード、展開後約 3 GiB）を行い、選択したコミュニティ言語パックの取得とローカル `audio.rpf` のインデックス作成を実行します。
3. ゲーム内で `End` キーを押すと 4 つの表示領域をプレビュー（再押下で終了）、`\` キーで 6 ページ・59 項目の設定パネルを開閉できます。

> **オフライン・不安定回線での再利用**：接続が不安定な場合は、元のファイル名のまま上流の字幕 ZIP をインストーラーと同じフォルダに置いておけば、ローカルデータを再利用して不足分だけを取得します（[ガイド](../installer.md#slow-or-interrupted-connections)）。

### Linux / Steam Deck（ネイティブ `PengVIn` & Wine / Proton）

ネイティブ Linux ツールとプラグインは Ubuntu 24.04（glibc 2.39）でテスト済みです。v1.0.1 が `GLIBC_2.43` エラーで読み込めない場合は、インストーラーを再実行して上書き更新してください。

ターミナルで次の 1 行を実行してください（`SHA256SUMS.txt` を検証してネイティブ Linux インストーラーを起動するため、Wine は不要です）：

```bash
curl -fsSL https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/install.sh | sh
```

- ネイティブ **`PengVIn 0.3.2`**（`~/.config/PengVIn/config.toml` → `leonidasub/mod.toml` + `libleonidasub_pengvin.so` を配置し `.pengvin/state.toml` を有効化）に加え、**Steam Proton、Flatpak、Lutris、Heroic、Bottles、umu、AmericasLauncher** の Wine prefix を検出します（`LeonidaSub.asi` を導入し、`ViceHook.ini` に `[overlay] in_frame=1` を設定）。
- 複数の prefix 間で単一の字幕データベースを共有します。非対話実行する場合は `-- -s -- --yes --lang zh-Hans` や `-- -s -- --yes --mods-folder <path> --json` を末尾に追加してください。

### macOS Apple Silicon（`Florida Driving Sim` & `WinMac`）

上記と同じ `install.sh` コマンドを実行するか、[`LeonidaSub-macos-arm64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-macos-arm64.zip) をダウンロードして展開し、**`Install LeonidaSub.command`** をダブルクリックしてください。

### AI コーディングエージェントにインストールを任せる

Claude Code、Codex、Antigravity、Cursor、OpenCode をお使いの場合は、次の一文を送るだけで [`llms.txt`](../../llms.txt) に従ってランチャー検出・プラグイン導入・データベース取得・`doctor --json` による検証まで実行できます：

```text
Install or update LeonidaSub for my GTA VI setup by following https://raw.githubusercontent.com/Rakanrkk/LeonidaSub/main/llms.txt and verify it with leonidasub-pack doctor --json.
```

<a id="auto-update"></a>

### 自動更新

- **バックグラウンド確認とホットスワップ**：Windows（`.asi`）およびネイティブ Linux `PengVIn`（`.so`）では、起動後にバックグラウンドで GitHub Releases を確認します（起動を遅らせないよう 6 時間ごとに制限）。`SHA256SUMS.txt` の検証後にゲーム実行中でもプログラムファイルを差し替え、ゲーム内に通知を表示します。`Insert` キーでのリロードまたは次回起動時に反映されます。
- **言語パック同期と設定保持**：更新確認時にはインストール済みのコミュニティ翻訳パック（`zh-Hans`、`zh-Hant`、`ko`、`ru` など）のチェックサム変更も確認して自動更新します。`LeonidaSub.toml`、ベース `db/`、ランチャー側の `.off` / `.disabled` 切り替え状態は保持されます。
- **モード切り替えと手動更新**：`\` → **Advanced** → **Auto update**（Linux では **Settings → PengVIn → Mods → LeonidaSub**、または環境変数 `LEONIDASUB_DISABLE_AUTO_UPDATE=1`）から `Auto`、`Notify`、`Off` を切り替えられます。**Check updates** でいつでも確認できます。Wine / Proton、macOS、またはゲーム外からは mods フォルダで `leonidasub-pack update` を実行してください（Windows では `update-leonidasub.bat` またはインストーラー、Linux / macOS では `install.sh` の再実行でも更新可能です）。

<details>
<summary><b>ランチャー用パッケージ（ViceHook ドラッグ＆ドロップ / VISE <code>.vmod</code>）と <code>leonidasub-pack</code> CLI</b></summary>

- **ViceHook `install.bat` へドラッグ＆ドロップ**：[`LeonidaSub-vicehook-mod.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vicehook-mod.zip)（`vicemod.json` 形式）を ViceHook の `install.bat` にドロップし、字幕データベース用に `leonidasub-pack fetch ./LeonidaSub/db` を 1 回実行します。
- **VISE へインポート**：[`LeonidaSub-vise.vmod`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vise.vmod)（`vise.vmod.v1` 形式）を `vise-manage` 経由で `plugins/` にインストールします。
- **手動 Windows ZIP**：[`LeonidaSub-windows-x64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-windows-x64.zip) を `ViceHook.dll` と同じ場所に展開し、`install-subtitles.bat` を実行します（**1** で全 4 チャンネル、**2** で警察無線をスキップして約 30 MiB）。`update-leonidasub.bat` でいつでも手動更新できます。
- **`leonidasub-pack` コマンド一覧**（全オプションは `--help` で確認）：
  ```text
  leonidasub-pack discover --json
  leonidasub-pack install --yes --lang ko --json
  leonidasub-pack install "<mods_dir>" --yes --json
  leonidasub-pack doctor --json
  leonidasub-pack langs ./LeonidaSub/db
  leonidasub-pack fetch ./LeonidaSub/db --lang ko,ru
  leonidasub-pack verify-pack ./pack.ko.zip
  leonidasub-pack index-radio "D:\Games\Example\audio.rpf" "./LeonidaSub/db"
  leonidasub-pack update
  leonidasub-pack diag --out LeonidaSub.diag.txt
  ```

</details>

---

<a id="supported-platforms"></a>

## 対応プラットフォームとランチャー

対象ゲーム実行ファイル：**Xbox Series `1.0.2.1`**（`game_scarlett_master.exe`、PE タイムスタンプ `1794606036`。Series X / Series S プロファイルは同じ実行ファイルを使用）。

### 互換レイヤーとランチャー

| プラットフォーム | ランタイム / ランチャー | 自動検出パス | 備考 | デフォルトバックエンド | 状態 |
| --- | --- | --- | --- | --- | --- |
| **Windows x64** | **larp (LarpCity)** / **larp-more-better** / **CNF-Larp-Community** | `bin/` または `larp.exe` 横の `mods/`、`%LOCALAPPDATA%\larp\mods` | 強制終了すると次回起動がセーフモード（MOD 無効）になります。一度通常終了すると復旧します | `dcomp` (`auto`) | 検証済み |
| **Windows x64** | **VODKA** / **Vodka-RDNA** | `launcher-config.json` のディレクトリ、`%LOCALAPPDATA%\VODKA\mods`、`%APPDATA%\app.vglalala.vodka-rdna\mods` | 更新時に `.off` / `.disabled` のプラグイン状態を維持します | `dcomp` / `layered` | 検証済み |
| **Windows x64** | **VIctory** / **VIctory-NVIDIA** / **Bogdy's VIctory** / **foxhound** | `%VICTORY_HOME%\mods`、`%LOCALAPPDATA%\victory\mods`、`victory-*.exe` 横の `mods/` | DLSS Frame Gen 使用時に OBS ゲームキャプチャで録画する場合は `vicehook` + `in_frame=1` に切り替えてください | `dcomp` (`auto`) | 検証済み |
| **Windows x64** | **VISE (`letilav0/VISE`)** | runner `.exe` 横の `plugins/`（`vise_core.dll` 検出時） | `mods/` に別の `ViceHook.dll` を置かないでください。VISE `0.30.0-compat` エクスポートで直接動作します | `dcomp` / `vicehook` | 対応済み（報告歓迎） |
| **Windows x64** | **AmericasLauncher** / **VILauncher** | `%LOCALAPPDATA%\AmericasLauncher\config.json` と `%APPDATA%\VILauncher\settings.json` を解析 | 管理ディレクトリおよびローカルビルド runner の `mods/` を両方検出します | `dcomp` (`auto`) | 対応済み（報告歓迎） |
| **Windows x64** | **ReVIctory** / **Nerr** | ゲームフォルダの `mods/`、`%LOCALAPPDATA%\revictory\mods`、`larp-nerr.exe` 横の `mods/` | ReVIctory は `VICTORY_MODS=1`、Nerr は **Load local DLL and ASI mods**（`LARP_LOAD_MODS=1`）が必要です | `dcomp` (`auto`) | 対応済み（報告歓迎） |
| **Windows x64** | **darner** / **Kelvaroq** / **Kovak** / **MiniXS** | `%DARNER_HOME%\mods`、`%LOCALAPPDATA%\darner\mods` または明示指定 | Kelvaroq は Mods で `ViceHookKelvaroq.dll` の追加が必要。標準 `CNF-Larp`/`GIMZZY` は `xinput1_4.dll` が必要 | `dcomp` (`auto`) | 対応済み（報告歓迎） |
| **Linux / Steam Deck** | **ネイティブ `PengVIn 0.3.2`**（RADV / Vulkan） | `~/.config/PengVIn/config.toml` の `[title].mods` または `~/.local/share/PengVIn/mods/leonidasub/` | ネイティブ `libleonidasub_pengvin.so`（`ABI 1.8`）。設定とキーバインドは `Pause → Settings → PengVIn → Mods` にあります | ネイティブ Vulkan `Overlay` | 対応済み（報告歓迎） |
| **Linux / Steam Deck** | **Wine / Proton / Gamescope**（Steam、Lutris、Heroic、Bottles、umu） | 各ランチャーと Flatpak の Wine prefix をスキャン | インストーラーが `ViceHook.ini` に `[overlay] in_frame=1` を設定し、Wine+DXVK の D2D 異常終了や Gamescope の黒画面を回避します | `vicehook` (`auto`) | 対応済み（報告歓迎） |
| **macOS (M1–M5)** | **Florida Driving Sim (FDS)** | `~/Library/Application Support/Florida Driving Sim/mods/LeonidaSub/` | `ViceHook 0.33.0+`（`FdsGetModHostApi` Metal ブリッジ）が必要。プラグイン更新後はゲームを再起動してください | `vicehook` (`auto`) | 対応済み（報告歓迎） |
| **macOS (M1–M5)** | **WinMac** | `$WINMAC_DIR` または `~/WinMac*/target/*/release/mods/` | `WINMAC_MODS=1` 付きで起動。上流版は `WINMAC_GPU=d3d12` + `in_frame=1` が必要（`WinMac-flash` は `metal` 対応） | `vicehook` (`auto`) | 対応済み（報告歓迎） |

> `ScarlettMac`、`Silvex`（macOS）、`Vesper`（Windows）は現在、公開プラグインローダーインターフェースを提供していません。

### レンダリングバックエンド（`\` → Advanced → Renderer でホットスワップ可能）

| バックエンド | 仕組み | 推奨用途 | OBS ゲームキャプチャ |
| --- | --- | --- | --- |
| **`auto`（デフォルト）** | 環境に応じて自動選択・フォールバック | ネイティブ Windows では `dcomp`（必要に応じて `single_swapchain → layered → vicehook` へフォールバック）、Wine/Proton・macOS FDS・WinMac では自動的に `vicehook` を選択 | 使用中のバックエンドに従う |
| **`dcomp`** | マルチレイヤー DirectComposition | Windows 11 での標準選択。頭上字幕とスクロール歌詞を専用の 144 Hz レイヤーで描画し、自動または固定 nit の HDR ペーパーホワイトに対応 | 非対応（ウィンドウ／画面キャプチャを使用） |
| **`single_swapchain`** | シングルスワップチェーン DirectComposition | マルチサーフェス副レイヤーに不具合が出る GPU ドライバー向けフォールバック | 非対応 |
| **`layered`** | Win32 `UpdateLayeredWindow` | DirectComposition と DWM Flip パイプラインをバイパスし、特定ドライバーでの白飛びやちらつきを回避 | 非対応 |
| **`vicehook`** | オフスクリーン WIC/D2D + 部分矩形テクスチャ（`createTextureFromPixels` + `releaseTexture`） | テキスト／スタイル変更時のみスロットを再生成（静止・移動・フェード時はゼロアップロード）。Wine/Proton/Gamescope、macOS Metal、排他フルスクリーン向け | 対応（`ViceHook.ini` で `in_frame=1` 設定時） |
| **PengVIn Vulkan**（Linux `.so`） | `cosmic-text` シェーピング + `Overlay::canvas_draw` | Windows フォントに依存しない Linux `PengVIn` ネイティブレンダラー。CJK、タイ文字、キリル文字、ラテン文字を鮮明に描画 | 対応（ゲームの Vulkan フレーム内に合成） |

---

<a id="languages"></a>

## 言語と字幕パック

### 15 言語の UI とディスパッチカード

全 6 ページ・59 項目の設定パネル、左上のディスパッチカード（目撃状況、移動手段、車両／服装の色、車種、脅威タグ、応援部隊、重大警告）、インストーラー、診断出力が 15 言語に対応しています（初期設定は OS 言語に追従、パネル先頭行で変更可能）：

`English (en)` · `简体中文 (zh-Hans)` · `繁體中文 (zh-Hant)` · `日本語 (ja)` · `한국어 (ko)` · `Русский (ru)` · `Français (fr)` · `Deutsch (de)` · `Italiano (it)` · `Polski (pl)` · `Português - Brasil (pt-BR)` · `Español (es)` · `Español - Latinoamérica (es-419)` · `ไทย (th)` · `Türkçe (tr)`

非中国語言語の使用時、翻訳が存在しないチャンネルや行は英語原文にフォールバックします（バイリンガルモードでは同じ英語が 2 行重複せず 1 行にまとまります）。ディスパッチカードの通り名と車両名は英語のまま表示されます。

### 字幕データベースとコミュニティパック

上流 [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) の `SPEC.md v1` 言語パック（`<db_root>/languages/<locale>/{music,radio,npc,police_unified}.sqlite`）とオンライン `index.json` カタログに互換対応しています：

| 字幕言語 | タグ | カーラジオ (`radio`) | 歩行者 (`npc`) | 警察無線 (`police`) | 歌詞 (`music`) | 備考 |
| --- | --- | --- | --- | --- | --- | --- |
| **English (SDH)** | `en` | 33,728 行 (100%) | 82,134 行 (100%) | 1,114,648 行 (100%) | 33,918 行 (100%) | ベースデータベースに全 4 チャンネルを収録 |
| **简体中文** | `zh-Hans` | 33,728 行 (100%) | 82,134 行 (100%) | 1,114,648 行 (100%) | 36,213 行 (830 曲, 100%) | 4 チャンネル合計約 1,266,723 行；デフォルトでダウンロード |
| **繁體中文** | `zh-Hant` | 33,728 行 (100%) | 82,134 行 (100%) | 1,114,648 行 (100%) | 36,213 行 (830 曲, 100%) | 4 チャンネル合計約 1,266,723 行；セットアップで選択、または `leonidasub-pack fetch <db> --lang zh-Hant` |
| **한국어** | `ko` | 33,728 行 (100%) | 82,134 行 (100%) | 1,114,648 行 (100%) | 英語へフォールバック | 3 チャンネル合計 1,230,510 行；セットアップで選択、または `leonidasub-pack fetch <db> --lang ko` |
| **Русский** | `ru` | 33,728 行 | 81,631 行 | 1,114,590 行 | 36,213 行 | 4 チャンネル合計 1,266,162 行；`leonidasub-pack fetch <db> --lang ru`（少数の未翻訳行は英語表示） |
| **カスタムパック** | 任意の BCP-47 | パック依存 | パック依存 | パック依存 | パック依存 | `LeonidaSub/db/languages/<locale>/` に配置。欠損行は英語へフォールバック |

他言語の翻訳パックを作成する場合は、ローカルで `leonidasub-pack verify-pack <dir_or_zip>` を実行して SQLite テーブル、`meta` キー、UTF-8 エンコーディング、タイムスタンプを検証できます。詳細は [CONTRIBUTING.md](../../CONTRIBUTING.md#data-and-translation) をご覧ください。

---

<a id="controls"></a>

## 操作方法とコントローラー

<table>
  <tr>
    <td width="50%"><img src="../assets/settings-en-subtitles.png" alt=""></td>
    <td width="50%"><img src="../assets/settings-en-appearance.png" alt=""></td>
  </tr>
  <tr>
    <td width="50%"><img src="../assets/settings-en-police.png" alt=""></td>
    <td width="50%"><img src="../assets/settings-en-advanced.png" alt=""></td>
  </tr>
</table>

| キー / 入力 | 動作 |
| --- | --- |
| `\`（バックスラッシュ） | 6 ページの[ゲーム内設定パネル](../settings.md)を開閉（`End` でタブ切替、`PgUp` / `PgDn` で項目選択、`-` / `=` で調整・割り当て） |
| **コントローラー開閉・操作** | **`LB + RB + 方向パッド下`**（PS `L1 + R1 + ↓`、**Shortcuts → Gamepad open** でプリセット変更または無効化可能）でいつでもパネルを開閉できます。開いている間は `方向パッド上/下` で選択、`方向パッド左/右` で調整、`LB` / `RB` でタブ切替、`A`（×）で決定、`B`（○）で戻る／閉じる。パネルが閉じている間はゲーム入力に一切干渉しません |
| **PengVIn メニュー** | ネイティブ Linux `PengVIn` では、**Settings → PengVIn → Mods → LeonidaSub** からも設定・キー割り当てが可能です |
| `End` | 4 チャンネルのレイアウトプレビューを切り替え。左ドラッグで枠を移動、右クリックで単枠リセット、再度 `End` で終了 |
| `;`（セミコロン） | インストール済みの字幕言語を巡回（`en` 英語 SDH を含む） |
| `Page Up` | すべての字幕を表示／非表示 |
| `Page Down` | カーラジオ・歩行者・警察無線の翻訳単体表示とバイリンガル表示を切り替え |
| `Pause` | ライブプローブのスナップショットを `LeonidaSub.probe.log` に出力 |
| `Insert` | ViceHook で全プラグインをホットリロード |

変更内容は即時反映され、コメントを残したまま [`LeonidaSub.toml`](../../LeonidaSub.example.toml) に保存されます。`inputOwnerPush` 対応ホスト（`ViceHook 0.21+`）ではパネル開放中に入力を分離するため、背後の他トレーナーメニューを誤操作しません。

---

<a id="performance"></a>

## パフォーマンスとリソース消費

密集地帯、手配度 5 の追跡、高速なマップストリーミング中でも負荷を抑える設計です。オーディオポーリングはロックフリーのメモリ読み取りで行われ、手配度 0 ではグローバル音声スキャンを省略し、歩行者の遮蔽判定レイキャストは複数フレームに分散されます。111 万行の統合音声インデックスは軽量な検索マップのみ RAM に常駐させ（RSS 増加約 90–110 MiB）、一致した SQLite 行のみオンデマンドで読み込みます。アーキテクチャの詳細は[設計ドキュメント](../design.md)を参照してください。

Windows x64 プロセス内ベンチマーク（`cargo test --release --locked -p leonida-probe scanner_poll_cost -- --nocapture`）：

| シナリオ | 中央値 | P95 | 60 FPS フレーム比率（16,667 µs） |
| --- | ---: | ---: | ---: |
| 警察無線受信機の可聴チェックのみ（未バインド） | 0.76 µs | 0.81 µs | < 0.005% |
| フルポーリング（手配度 0、アクティブ受信機なし） | 1.05 µs | 1.12 µs | < 0.007% |
| フルポーリング（手配中、警官の単発応答） | 1.70 µs | 2.19 µs | 0.01% |
| フルポーリング（手配度 0、付近のパトカー／警官空間受信） | 4.80 µs | 4.86 µs | 0.03% |
| フルポーリング（128 スロット中 16 名の歩行者 + 他車フロントエンド + 末尾スロット空間一致） | 12.03 µs | 12.90 µs | 0.07% |

通常のポーリング間隔は 75 ms 以上で、描画スレッドは独立して 144 Hz の頭部追従と歌詞スクロールを補間します。

---

<a id="feedback"></a>

## 動作テストとバグ報告

主要な Windows 環境は十分に検証されていますが、以下の組み合わせは実機カバレッジがまだ限られています。該当環境をお使いの方は、不具合報告だけでなく動作報告も歓迎します：

- **Linux / Steam Deck**：ネイティブ `PengVIn 0.3.2`（SteamOS / RADV）での多言語フォントの鮮明さとフレームペーシング、Proton / GE-Proton + Gamescope フルスクリーンでの `vicehook`（`in_frame=1`）安定性。
- **macOS Apple Silicon**：`Florida Driving Sim`（`ViceHook 0.33.0+` Metal ブリッジ）と `WinMac`（`WINMAC_MODS=1`）のスケーリングおよびコントローラー操作。
- **GPU、ウルトラワイド、録画**：AMD RDNA、Intel Arc、デュアル GPU ノート PC、21:9 / 32:9 ウルトラワイド比率、HDR（RenoDX 含む）、DLSS / FSR フレーム生成、OBS ゲームキャプチャ。
- **その他ランチャー**：純粋な `VISE`（`plugins/` 配置）、`AmericasLauncher`、`VILauncher`、`Kelvaroq`、`ReVIctory`、`Nerr`、`Vodka-RDNA`。

### 診断ログのエクスポート

1. ゲーム内で `\` → **Advanced** → **Export diagnostics** を選び `=` を押します（ゲーム外からはインストーラーまたは `leonidasub-pack diag` を実行）。
2. プラグイン横に `LeonidaSub.diag.txt` が生成されます。バージョン、ホストレイヤー、レンダリングバックエンド、言語パック、25 個のメモリアンカー状態、直近エラーが記録され、OS ユーザー名と個人パスは自動的に匿名化されます。
3. [GitHub Issue](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose) または [Discussion](https://github.com/Rakanrkk/LeonidaSub/discussions) に `LeonidaSub.diag.txt`（表示崩れの場合はスクリーンショットも）を添付してください。

- マッチングロジック、HUD 調整、15 言語の UI 文言改善の PR を歓迎します（詳細は [CONTRIBUTING.md](../../CONTRIBUTING.md)）。
- 外部字幕パック内の誤訳・誤字は上流の [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/issues) へ報告してください。

---

<a id="faq"></a>

## FAQ

<details>
<summary><b>1. Windows Defender やウイルス対策ソフトがインストーラーや <code>.asi</code> を検出しますか？</b></summary>

`.asi` プラグインはゲームプロセスにロードされてオーディオメモリを読み取るため、署名のないオープンソース MOD バイナリはヒューリスティック警告の対象になりやすいです。すべてのリリースは [GitHub Actions CI](../../.github/workflows/ci.yml) 上で公開ソースから直接ビルドされ `SHA256SUMS.txt` が付与されています。必ず公式の [GitHub Releases](https://github.com/Rakanrkk/LeonidaSub/releases) から入手してください。
</details>

<details>
<summary><b>2. ゲーム内で <code>\</code> を押しても反応がなく、字幕も出ません。</b></summary>

まず `leonidasub-pack doctor` で確認するか、よくある 4 つの原因をチェックしてください：
1. **`larp` セーフモード**：クラッシュや強制終了の後、`larp` は次回起動時に全プラグインを無効化します。一度通常終了してから再起動してください。
2. **ランチャーの MOD スイッチがオフ**：`ReVIctory` は `VICTORY_MODS=1`、`Nerr` は **Load local DLL and ASI mods**（`LARP_LOAD_MODS=1`）、macOS `WinMac` は `WINMAC_MODS=1`、Linux `PengVIn` は **Mods** での `LeonidaSub` 有効化が必要です。
3. **純粋な `VISE` の配置場所**：`vise_core.dll` がある環境では `LeonidaSub.asi` を `plugins/` に配置してください。`mods/` に別の `ViceHook.dll` を入れないでください。
4. **非 US キーボード配列**：一部の欧州配列（イタリア語など）では `\` が `1` の左側にあり、ViceHook のコンソールキーに奪われます。`LeonidaSub.toml` の `[hotkeys] panel_vk` を `0x79`（`F10`）に設定してください。
</details>

<details>
<summary><b>3. OBS ゲームキャプチャに字幕が映らない、または Steam Deck ゲームモードで黒枠／ちらつきが出ます。</b></summary>

1. `\` → **Advanced** → **Renderer** を `vicehook` に設定します（Linux と macOS では `auto` が自動で選択します）。
2. `ViceHook.dll` 横の `ViceHook.ini` に以下の設定があることを確認してください：
   ```ini
   [overlay]
   in_frame=1
   ```
   これにより字幕がゲームフレームに直接描画され、OBS ゲームキャプチャ、Steam ゲーム録画、Gamescope でそのまま映るようになります。
</details>

<details>
<summary><b>4. 歌詞は出ますが、一部のラジオ DJ トークやニュース、CM の字幕が出ません。</b></summary>

GTA VI は同じ長さの CM やニュース、2 時間超のトーク番組でラジオストリームを再利用するため、判別にはローカルの `audio.rpf` ハッシュテーブルが必要です。通常はインストーラーと `leonidasub-pack install / update` が自動生成しますが、あとからゲームフォルダを移動した場合は 1 回実行して再起動してください：
```text
leonidasub-pack index-radio "D:\Games\Example\audio.rpf" "./LeonidaSub/db"
```
</details>

<details>
<summary><b>5. Windows 11 24H2 で透明オーバーレイに白いブロックや色褪せが出ます。</b></summary>

`v0.2.8+` でデュアル GPU のクロスアダプター合成と Windows 自動カラーマネジメント（ACM）による白飛びを修正済みです。特定のドライバーで再発する場合は、`\` → **Advanced** → **Renderer** を `layered` または `vicehook` に切り替えてください（再起動不要で即反映）。
</details>

---

## ドキュメント

- [ゲーム内 6 ページ設定・構成リファレンス](../settings.md) · [简体中文](../settings.zh-CN.md)
- [インストーラー・オフライン再利用・修復・アンインストールガイド](../installer.md)
- [アーキテクチャ：オーディオ状態から表示まで](../design.md) · [简体中文](../design.zh-CN.md)
- [4 チャンネル再生マッチング解析](../m0-analysis.en.md) · [简体中文](../m0-analysis.md)
- [Build 1.0.2.1 25 個のメモリアンカーとオフセット](../m0-offsets.en.md) · [简体中文](../m0-offsets.md)
- [警察無線受信機の検証とログガイド](../police.en.md) · [简体中文](../police.md)
- [AI エージェント向けヘッドレスインストールガイド (`llms.txt`)](../../llms.txt)
- [ビルドとコントリビューションガイド](../../CONTRIBUTING.md) · [简体中文](../../CONTRIBUTING.zh-CN.md)
- [リリース検証](../releasing.md) · [ロードマップ](../../ROADMAP.md) · [変更履歴](../../CHANGELOG.md)

---

## 出典・ライセンス・クレジット

LeonidaSub はオフラインのシングルプレイヤーストーリーモード専用であり、[MIT ライセンス](../../LICENSE) で公開されています。**本リポジトリにはゲームバイナリ、音声、セリフ、歌詞、字幕データベースファイルは一切含まれていません。** エコシステムの各要素には個別のライセンスが適用されます：

| コンポーネント | 作者 / 上流 | ライセンス |
| --- | --- | --- |
| 初期のラジオ・ポッドキャスト字幕データ [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) | Richard Lew (`@liusihang`) | 上流リポジトリを参照 |
| 4 チャンネル字幕データベース配布 [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) & コミュニティ翻訳 [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) | LocalizationPlus チーム（Likely7 とコミュニティによる [Veyra](https://github.com/Likely7/Veyra-NRVideo) ベース）およびコミュニティ翻訳者 | ソフトウェア GPL-3.0 / コミュニティ翻訳 CC BY-SA 4.0（本リポジトリでは配布せずインストール時にオンデマンド取得） |
| 4 チャンネルオーバーレイ配置リファレンス [GameSub Overlay (GSO)](https://github.com/jimokulou2-ops/gamesub-overlay) | `@jimokulou2-ops` | 上流リポジトリを参照 |
| Rust プロセス内プローブ、4 バックエンドレンダラー、Linux `PengVIn` プラグイン、3 OS インストーラー | LeonidaSub | [MIT](../../LICENSE) |

LeonidaSub は GSO のデータベース準備、バイリンガル表示、警察パネルレイアウトを出発点としています。上流バージョンとサードパーティ依存ライブラリのライセンス全文は [NOTICE.md](../../NOTICE.md#english) をご覧ください。

[ViceHook](https://github.com/0x000NULL/vicehook) の Ethan Aldrich 氏、[GTA VI NativeDB](https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md)（CC BY 4.0）の ScriptHook VI コントリビューターの皆さま、`pengvin-mod`（MIT）の作者様、歌詞タイポグラフィの `@zeke-chin` 氏、コミュニティ翻訳プロジェクトの皆さま、そしてバグ修正・診断にご協力いただいた `@life2015`、`@rimu2222`、`@3035444613a-cmyk`、`@macjasontk`、`@hl1944059072-stack` の皆さまに感謝いたします。

[ビルドと貢献](../../CONTRIBUTING.md) · [アーキテクチャ](../design.md) · [ロードマップ](../../ROADMAP.md) · [セキュリティ](../../SECURITY.md)
