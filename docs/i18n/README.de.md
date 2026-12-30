<div align="center">

<img src="../assets/cover.svg" alt="LeonidaSub" width="100%">

<br/>

<a href="../../README.md">English</a> &nbsp;&middot;&nbsp;
<a href="../../README.zh-CN.md">简体中文</a> &nbsp;&middot;&nbsp;
<a href="README.zh-Hant.md">繁體中文</a> &nbsp;&middot;&nbsp;
<a href="README.ja.md">日本語</a> &nbsp;&middot;&nbsp;
<a href="README.ko.md">한국어</a> &nbsp;&middot;&nbsp;
<a href="README.ru.md">Русский</a> &nbsp;&middot;&nbsp;
<a href="README.fr.md">Français</a> &nbsp;&middot;&nbsp;
<b>Deutsch</b>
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

<a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe"><b>Windows-Installer herunterladen</b></a> &nbsp;&middot;&nbsp;
<a href="#install">Installation</a> &nbsp;&middot;&nbsp;
<a href="#auto-update">Auto-Update</a> &nbsp;&middot;&nbsp;
<a href="#supported-platforms">Plattformen</a> &nbsp;&middot;&nbsp;
<a href="#languages">Sprachen</a> &nbsp;&middot;&nbsp;
<a href="#controls">Steuerung</a> &nbsp;&middot;&nbsp;
<a href="#performance">Performance</a> &nbsp;&middot;&nbsp;
<a href="#feedback">Feedback</a> &nbsp;&middot;&nbsp;
<a href="#faq">FAQ</a>

</div>

---

> **[v1.2.3](https://github.com/Rakanrkk/LeonidaSub/releases/tag/v1.2.3)** — behebt das `DComp`-Flackern mit DLSS 5 Frame Generation während Radio-/Polizeifunk-Pausen sowie `vicehook`-/`single_swapchain`-/`layered`-Abstürze bei nativen Launchern (WARP-`layered`-Fallback, direkter Wechsel zwischen `DComp` und `SingleSwapchain`, verzögerte Texturfreigabe und DLSS-FG-Bypass für `presentRegister`); außerdem stabilere Overhead-Untertitel mit fester 24-cm-Sortierung, pausenkontinuierlicher `GET_GAME_TIMER` und Erkennung nativer Launcher. [Layout-Einstellungen](../settings.md#layout)

Von Haus aus untertitelt GTA VI nur Hauptstory-Dialoge und Zwischensequenzen — Radiomoderatoren und Nachrichten, hunderte Songtexte, Straßengespräche im Vorbeigehen und der Polizeifunk bei Verfolgungsjagden bleiben ohne Untertitel.

**LeonidaSub** liest den aktiven Audiozustand und die Sprecherpositionen direkt im Spielprozess aus und bringt Echtzeit-Untertitel für alle vier Kanäle samt kompakter Polizei-Dispatch-Karte oben links auf den Bildschirm. Läuft unter **Windows x64**, **Linux / Steam Deck** (natives `PengVIn`-`.so`-Plugin und Wine / Proton) und **macOS Apple Silicon** (nur Offline-Einzelspieler, Zielbuild `1.0.2.1`, PE-Zeitstempel `1794606036`).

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

| Kanal | Verhalten |
| --- | --- |
| **Passanten über dem Kopf** | Folgt dem Kopf jedes Sprechers flüssig mit 144 Hz, skaliert und blendet mit der Entfernung aus; versetzt überlappende Gespräche weg vom Fadenkreuz und den nativen Dialogen und blendet sich optional hinter Wänden aus |
| **Autoradio** | Zeigt DJ-Moderationen, Nachrichten, Talkshows und Werbung zentriert über den nativen Dialogen; unterscheidet per lokalem `audio.rpf`-Index gleich lange Werbespots und über 2 Stunden lange Radiosendungen |
| **Polizeifunk + Dispatch-Karte** | Zentriert unter den nativen Dialogen. Standardmäßig nur bei aktiven Verfolgungsjagden, Fahndung (blinkende Sterne) oder bei null Sternen im Polizeiwagen bzw. in Hörweite einer Streife aktiv — in Innenräumen und normalen Straßen ruhig. Die Karte oben links fasst Sichtstatus, Fahrzeugdaten, Verdächtigenkleidung und Verstärkung zusammen und verschwindet automatisch, sobald die Sterne fallen |
| **Laufende Songtexte** | Hebt die aktuell gesungene Zeile rechts am Bildschirm mit weichem Scrolling hervor; unterstützt Original, Übersetzung oder zweisprachige Anzeige sowie eine optionale Titel-/Künstlerkarte |

Untertitel werden in Pausen, beim Alt-Tab oder in Zwischensequenzen automatisch ausgeblendet und bleiben in der Kinokamera sichtbar.

---

<a id="install"></a>

## Installation & Auto-Update

### Windows-Installer

1. Installiere [ViceHook](https://github.com/0x000NULL/vicehook) (oder [VISE](https://github.com/letilav0/VISE)), schließe das Spiel und starte [**LeonidaSub-Setup-windows-x64.exe**](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe) ([SHA-256 & Release Notes](https://github.com/Rakanrkk/LeonidaSub/releases/latest)).
2. Das Setup erkennt deine Launcher und den `mods/`-Ordner automatisch (`plugins/` bei reinem VISE). Wähle deine Untertitelsprache und klicke auf **Install** — es übernimmt vorhandene Datenbanken oder lädt und prüft eine (~165 MiB Download, ~3 GiB entpackt), holt das gewählte Community-Sprachpaket und indiziert die lokale `audio.rpf`.
3. Drücke im Spiel `End`, um alle vier Bereiche vorzuschauen (erneut drücken zum Schließen), und `\`, um das 6-seitige Einstellungsmenü (59 Optionen) zu öffnen.

> **Offline & instabile Verbindungen**: Lege bei schwacher Verbindung die Upstream-Untertitel-ZIPs mit ihren Originalnamen neben das Setup — lokale Daten werden wiederverwendet und nur fehlende Teile nachgeladen ([Anleitung](../installer.md#slow-or-interrupted-connections)).

### Linux / Steam Deck (natives `PengVIn` & Wine / Proton)

Die nativen Linux-Tools und das Plugin sind unter Ubuntu 24.04 (glibc 2.39) getestet. Falls v1.0.1 mit einem `GLIBC_2.43`-Fehler nicht startet, führe den Installer erneut für ein In-Place-Upgrade aus.

Führe einen einzigen Befehl im Terminal aus (prüft `SHA256SUMS.txt` und startet den nativen Linux-Installer — kein Wine für das Setup nötig):

```bash
curl -fsSL https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/install.sh | sh
```

- Erkennt natives **`PengVIn 0.3.2`** (`~/.config/PengVIn/config.toml` → installiert `leonidasub/mod.toml` + `libleonidasub_pengvin.so` und aktiviert `.pengvin/state.toml`) sowie Wine-Präfixe von **Steam Proton, Flatpak, Lutris, Heroic, Bottles, umu und AmericasLauncher** (installiert `LeonidaSub.asi` und setzt `[overlay] in_frame=1` in `ViceHook.ini`).
- Teilt eine einzige Untertiteldatenbank zwischen Präfixen; hänge `-- -s -- --yes --lang zh-Hans` oder `-- -s -- --yes --mods-folder <path> --json` für automatisierte Läufe an.

### macOS Apple Silicon (`Florida Driving Sim` & `WinMac`)

Nutze denselben `install.sh`-Befehl oben oder lade [`LeonidaSub-macos-arm64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-macos-arm64.zip) herunter, entpacke es und führe **`Install LeonidaSub.command`** per Doppelklick aus.

### Per KI-Coding-Agent installieren lassen

Mit Claude Code, Codex, Antigravity, Cursor oder OpenCode genügt diese Zeile — der Agent folgt [`llms.txt`](../../llms.txt), findet deine Launcher, installiert das Plugin, lädt die Datenbanken und prüft alles mit `doctor --json`:

```text
Install or update LeonidaSub for my GTA VI setup by following https://raw.githubusercontent.com/Rakanrkk/LeonidaSub/main/llms.txt and verify it with leonidasub-pack doctor --json.
```

<a id="auto-update"></a>

### Auto-Update

- **Hintergrundprüfung & Live-Hot-Swap**: Unter Windows (`.asi`) und nativem Linux `PengVIn` (`.so`) prüft LeonidaSub nach dem Start unauffällig GitHub Releases im Hintergrund (auf einmal alle 6 Stunden gedrosselt), verifiziert `SHA256SUMS.txt`, tauscht Programmdateien im laufenden Betrieb aus und zeigt einen Hinweis im Spiel — aktiv nach `Insert`-Reload oder beim nächsten Start.
- **Sprachpaket-Sync & Konfig-Erhalt**: Aktualisiert auch installierte Community-Sprachpakete (`zh-Hans`, `zh-Hant`, `ko`, `ru` usw.) bei geänderten Upstream-Prüfsummen und lässt `LeonidaSub.toml`, `db/` sowie `.off` / `.disabled`-Schalter im Launcher unberührt.
- **Modi & manuelle Updates**: Wechsle unter `\` → **Advanced** → **Auto update** zwischen `Auto`, `Notify` und `Off` (unter Linux auch **Settings → PengVIn → Mods → LeonidaSub**, oder per `LEONIDASUB_DISABLE_AUTO_UPDATE=1`) oder starte jederzeit **Check updates**. Unter Wine / Proton, macOS oder außerhalb des Spiels: `leonidasub-pack update` im Mods-Ordner ausführen (bzw. `update-leonidasub.bat` / Setup unter Windows oder erneut `install.sh` unter Linux und macOS).

<details>
<summary><b>Launcher-Pakete (ViceHook Drag-and-Drop / VISE <code>.vmod</code>) &amp; <code>leonidasub-pack</code> CLI</b></summary>

- **Auf ViceHook `install.bat` ziehen**: Ziehe [`LeonidaSub-vicehook-mod.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vicehook-mod.zip) (`vicemod.json`-Format) auf `install.bat` von ViceHook und führe anschließend einmal `leonidasub-pack fetch ./LeonidaSub/db` für die Untertiteldatenbank aus.
- **In VISE importieren**: Installiere [`LeonidaSub-vise.vmod`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vise.vmod) (`vise.vmod.v1`-Format) per `vise-manage` nach `plugins/`.
- **Manuelles Windows-ZIP**: Entpacke [`LeonidaSub-windows-x64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-windows-x64.zip) neben `ViceHook.dll` und starte `install-subtitles.bat` (**1** für alle vier Kanäle, **2** ohne Polizeifunk mit ~30 MiB). Manuelle Updates gehen jederzeit über `update-leonidasub.bat`.
- **`leonidasub-pack`-Befehle** (`--help` für alle Optionen):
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

## Unterstützte Plattformen & Launcher

Ziel-Executable: **Xbox Series `1.0.2.1`** (`game_scarlett_master.exe`, PE-Zeitstempel `1794606036`; Series X und Series S nutzen dieselbe Datei).

### Kompatibilitätsschichten & Launcher

| Plattform | Runtime / Launcher | Automatisch erkannter Pfad | Hinweise | Standard-Backend | Status |
| --- | --- | --- | --- | --- | --- |
| **Windows x64** | **larp (LarpCity)** / **larp-more-better** / **CNF-Larp-Community** | `mods/` neben `bin/` oder `larp.exe`, `%LOCALAPPDATA%\larp\mods` | Nach hartem Beenden startet die nächste Sitzung im abgesicherten Modus (Mods aus); einmal regulär beenden stellt alles wieder her | `dcomp` (`auto`) | Verifiziert |
| **Windows x64** | **VODKA** / **Vodka-RDNA** | Ordner von `launcher-config.json`, `%LOCALAPPDATA%\VODKA\mods`, `%APPDATA%\app.vglalala.vodka-rdna\mods` | Behält `.off` / `.disabled`-Plugin-Zustände bei Updates bei | `dcomp` / `layered` | Verifiziert |
| **Windows x64** | **VIctory** / **VIctory-NVIDIA** / **Bogdy's VIctory** / **foxhound** | `%VICTORY_HOME%\mods`, `%LOCALAPPDATA%\victory\mods`, `mods/` neben `victory-*.exe` | Für DLSS Frame Gen mit OBS Game Capture auf `vicehook` + `in_frame=1` umstellen | `dcomp` (`auto`) | Verifiziert |
| **Windows x64** | **VISE (`letilav0/VISE`)** | `plugins/` neben der Runner-`.exe` (bei vorhandenem `vise_core.dll`) | Keine zweite `ViceHook.dll` in `mods/` ablegen; läuft direkt mit VISE `0.30.0-compat`-Exports | `dcomp` / `vicehook` | Unterstützt, Feedback willkommen |
| **Windows x64** | **AmericasLauncher** / **VILauncher** | Wertet `%LOCALAPPDATA%\AmericasLauncher\config.json` & `%APPDATA%\VILauncher\settings.json` aus | Findet verwaltete sowie lokal gebaute Runner-`mods/`-Ordner | `dcomp` (`auto`) | Unterstützt, Feedback willkommen |
| **Windows x64** | **ReVIctory** / **Nerr** | `mods/` im Spielordner, `%LOCALAPPDATA%\revictory\mods`, `mods/` neben `larp-nerr.exe` | ReVIctory benötigt `VICTORY_MODS=1`; Nerr benötigt **Load local DLL and ASI mods** (`LARP_LOAD_MODS=1`) | `dcomp` (`auto`) | Unterstützt, Feedback willkommen |
| **Windows x64** | **darner** / **Kelvaroq** / **Kovak** / **MiniXS** | `%DARNER_HOME%\mods`, `%LOCALAPPDATA%\darner\mods` oder expliziter Pfad | Kelvaroq benötigt `ViceHookKelvaroq.dll` unter Mods; Stock-`CNF-Larp`/`GIMZZY` benötigen `xinput1_4.dll` | `dcomp` (`auto`) | Unterstützt, Feedback willkommen |
| **Linux / Steam Deck** | **Natives `PengVIn 0.3.2`** (RADV / Vulkan) | `[title].mods` in `~/.config/PengVIn/config.toml` oder `~/.local/share/PengVIn/mods/leonidasub/` | Natives `libleonidasub_pengvin.so` (`ABI 1.8`); Optionen und Tasten unter `Pause → Settings → PengVIn → Mods` | Natives Vulkan `Overlay` | Unterstützt, Feedback willkommen |
| **Linux / Steam Deck** | **Wine / Proton / Gamescope** (Steam, Lutris, Heroic, Bottles, umu) | Durchsucht Launcher- und Flatpak-Wine-Präfixe | Setup setzt `[overlay] in_frame=1` in `ViceHook.ini`, um Wine+DXVK-D2D-Abstürze und schwarze Gamescope-Fenster zu vermeiden | `vicehook` (`auto`) | Unterstützt, Feedback willkommen |
| **macOS (M1–M5)** | **Florida Driving Sim (FDS)** | `~/Library/Application Support/Florida Driving Sim/mods/LeonidaSub/` | Erfordert `ViceHook 0.33.0+` (`FdsGetModHostApi` Metal-Brücke); Spiel nach Plugin-Updates neu starten | `vicehook` (`auto`) | Unterstützt, Feedback willkommen |
| **macOS (M1–M5)** | **WinMac** | `$WINMAC_DIR` oder `~/WinMac*/target/*/release/mods/` | Mit `WINMAC_MODS=1` starten; Upstream erfordert `WINMAC_GPU=d3d12` + `in_frame=1` (`WinMac-flash` unterstützt `metal`) | `vicehook` (`auto`) | Unterstützt, Feedback willkommen |

> `ScarlettMac`, `Silvex` (macOS) und `Vesper` (Windows) bieten derzeit keine öffentliche Plugin-Loader-Schnittstelle.

### Render-Backends (im laufenden Spiel wechselbar unter `\` → Advanced → Renderer)

| Backend | Funktionsweise | Wann sinnvoll | OBS Game Capture |
| --- | --- | --- | --- |
| **`auto` (Standard)** | Wählt nach Umgebung mit automatischem Fallback | Nutzt `dcomp` unter nativem Windows (Fallback `single_swapchain → layered → vicehook` bei Bedarf) und automatisch `vicehook` unter Wine/Proton, macOS FDS und WinMac | Abhängig vom aktiven Backend |
| **`dcomp`** | Mehrschichtiges DirectComposition | Alltagswahl unter Windows 11; eigene 144-Hz-Layer für Kopf-Untertitel und Songtexte, mit automatischem oder festem HDR-Weißwert (Nits) | Nein (Fenster-/Bildschirmaufnahme nutzen) |
| **`single_swapchain`** | Single-Swapchain DirectComposition | Fallback bei GPU-Treibern mit Problemen bei mehreren Sublayern | Nein |
| **`layered`** | Win32 `UpdateLayeredWindow` | Umgeht DirectComposition und DWM Flip, um treiberspezifisches Auswaschen oder Flackern zu vermeiden | Nein |
| **`vicehook`** | Offscreen WIC/D2D + Teilrechteck-Texturen (`createTextureFromPixels` + `releaseTexture`) | Erstellt einen Slot nur bei Text-/Stiländerung neu (null Uploads im Leerlauf, bei Bewegung oder Fade); ideal für Wine/Proton/Gamescope, macOS Metal und exklusives Vollbild | Ja (mit `in_frame=1` in `ViceHook.ini`) |
| **PengVIn Vulkan** (Linux `.so`) | `cosmic-text`-Shaping + `Overlay::canvas_draw` | Nativer Linux-`PengVIn`-Renderer ohne Windows-Schriftabhängigkeit; stellt CJK, Thai, Kyrillisch und Latein sauber dar | Ja (direkt im Vulkan-Frame des Spiels) |

---

<a id="languages"></a>

## Sprachen & Untertitelpakete

### 15 UI- & Dispatch-Kartensprachen

Alle 6 Einstellungsseiten (59 Optionen), die Dispatch-Karte oben links (Sichtstatus, Fortbewegungsart, Fahrzeug-/Kleidungsfarben, Fahrzeugklassen, Bedrohungstags, Verstärkung und Großalarme), Installer-Dialoge und Diagnosen unterstützen 15 Sprachen (folgt standardmäßig der OS-Sprache oder direkt in der ersten Menüzeile wählbar):

`English (en)` · `简体中文 (zh-Hans)` · `繁體中文 (zh-Hant)` · `日本語 (ja)` · `한국어 (ko)` · `Русский (ru)` · `Français (fr)` · `Deutsch (de)` · `Italiano (it)` · `Polski (pl)` · `Português - Brasil (pt-BR)` · `Español (es)` · `Español - Latinoamérica (es-419)` · `ไทย (th)` · `Türkçe (tr)`

Bei nicht-chinesischen Sprachen fällt jeder Kanal bzw. jede Zeile ohne Übersetzung sauber auf das englische Original zurück (im zweisprachigen Modus einzeilig statt doppelt englisch); Straßen- und Fahrzeugnamen auf der Dispatch-Karte bleiben auf Englisch.

### Untertiteldatenbanken & Community-Pakete

Kompatibel mit den `SPEC.md v1`-Sprachpaketen von [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) (`<db_root>/languages/<locale>/{music,radio,npc,police_unified}.sqlite`) und dem zugehörigen Online-Katalog `index.json`:

| Untertitelsprache | Tag | Autoradio (`radio`) | Passanten (`npc`) | Polizeifunk (`police`) | Songtexte (`music`) | Hinweise |
| --- | --- | --- | --- | --- | --- | --- |
| **Englisch (SDH)** | `en` | 33.728 Zeilen (100 %) | 82.134 Zeilen (100 %) | 1.114.648 Zeilen (100 %) | 33.918 Zeilen (100 %) | In der Basisdatenbank für alle vier Kanäle enthalten |
| **Chinesisch (vereinfacht)** | `zh-Hans` | 33.728 Zeilen (100 %) | 82.134 Zeilen (100 %) | 1.114.648 Zeilen (100 %) | 36.213 Zeilen (830 Songs, 100 %) | ~1.266.723 Zeilen gesamt; wird standardmäßig heruntergeladen |
| **Chinesisch (traditionell)** | `zh-Hant` | 33.728 Zeilen (100 %) | 82.134 Zeilen (100 %) | 1.114.648 Zeilen (100 %) | 36.213 Zeilen (830 Songs, 100 %) | ~1.266.723 Zeilen gesamt; im Setup wählen oder `leonidasub-pack fetch <db> --lang zh-Hant` |
| **Koreanisch (`한국어`)** | `ko` | 33.728 Zeilen (100 %) | 82.134 Zeilen (100 %) | 1.114.648 Zeilen (100 %) | Fallback Englisch | 1.230.510 Zeilen (3 Kanäle); im Setup wählen oder `leonidasub-pack fetch <db> --lang ko` |
| **Russisch (`Русский`)** | `ru` | 33.728 Zeilen | 81.631 Zeilen | 1.114.590 Zeilen | 36.213 Zeilen | 1.266.162 Zeilen über 4 Kanäle; `leonidasub-pack fetch <db> --lang ru` (wenige unübersetzte Zeilen bleiben Englisch) |
| **Eigene Pakete** | Beliebiges BCP-47 | Je Paket | Je Paket | Je Paket | Je Paket | In `LeonidaSub/db/languages/<locale>/` ablegen; fehlende Zeilen fallen auf Englisch zurück |

Du erstellst ein eigenes Sprachpaket? Prüfe SQLite-Tabellen, `meta`-Schlüssel, UTF-8-Kodierung und Zeitstempel lokal mit `leonidasub-pack verify-pack <dir_or_zip>` — siehe [CONTRIBUTING.md](../../CONTRIBUTING.md#data-and-translation).

---

<a id="controls"></a>

## Steuerung & Gamepad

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

| Taste / Eingabe | Aktion |
| --- | --- |
| `\` (Backslash) | Das 6-seitige [Einstellungsmenü im Spiel](../settings.md) öffnen oder schließen (`End` wechselt Tabs, `PgUp` / `PgDn` wählt Zeilen, `-` / `=` stellt Werte ein oder belegt Tasten) |
| **Gamepad-Steuerung** | **`LB + RB + Steuerkreuz unten`** (PS `L1 + R1 + ↓`; Preset unter **Shortcuts → Gamepad open** änderbar oder abschaltbar) öffnet/schließt das Menü jederzeit; im Menü wählt `Oben/Unten` Zeilen, `Links/Rechts` ändert Werte, `LB` / `RB` wechselt Tabs, `A` (Kreuz) bestätigt und `B` (Kreis) geht zurück/schließt; im geschlossenen Zustand komplett unberührt |
| **PengVIn-Menü** | Unter nativem Linux `PengVIn` sind Optionen und Tasten auch unter **Settings → PengVIn → Mods → LeonidaSub** verfügbar |
| `End` | Vorschau des 4-Kanal-Layouts umschalten. Links ziehen verschiebt einen Rahmen, Rechtsklick setzt diesen Rahmen zurück, erneut `End` beendet die Vorschau |
| `;` (Semikolon) | Durch installierte Untertitelsprachen schalten (inkl. `en` Englisch SDH) |
| `Page Up` | Alle Untertitel ein- oder ausblenden |
| `Page Down` | Autoradio, Passanten und Polizei zwischen Zielsprache und zweisprachig umschalten |
| `Pause` | Live-Probe-Snapshot in `LeonidaSub.probe.log` schreiben |
| `Insert` | ViceHook-Hot-Reload aller Plugins |

Änderungen greifen sofort und werden kommentar-erhaltend in [`LeonidaSub.toml`](../../LeonidaSub.example.toml) gespeichert. Auf Hosts mit `inputOwnerPush` (`ViceHook 0.21+`) isoliert das geöffnete Menü die Eingaben, sodass keine Trainer-Menüs im Hintergrund mitgesteuert werden.

---

<a id="performance"></a>

## Performance & Ressourcenbedarf

Ausgelegt auf dichte Menschenmengen, 5-Sterne-Verfolgungen und schnelles Map-Streaming: Audio-Polling nutzt lock-freie Speicherreads, überspringt globale Speech-Scans bei null Sternen und verteilt Passanten-Sichtlinien-Raycasts über mehrere Frames; der 1,11-Mio.-Zeilen-Index hält nur eine kompakte Lookup-Map im RAM (~90–110 MiB RSS-Delta) und liest SQLite-Zeilen bei Bedarf. Details stehen in [Design](../design.md).

In-Process-Benchmark unter Windows x64 (`cargo test --release --locked -p leonida-probe scanner_poll_cost -- --nocapture`):

| Szenario | Median | P95 | Anteil an 60-FPS-Frame (16.667 µs) |
| --- | ---: | ---: | ---: |
| Nur Hörbarkeitsprüfung Polizeifunk (ungebunden) | 0,76 µs | 0,81 µs | < 0,005 % |
| Vollständiger Poll (0 Sterne, kein aktiver Empfänger) | 1,05 µs | 1,12 µs | < 0,007 % |
| Vollständiger Poll (gesucht, kurze Funkantwort eines Beamten) | 1,70 µs | 2,19 µs | 0,01 % |
| Vollständiger Poll (0 Sterne, räumlicher Empfang naher Streife/Beamter) | 4,80 µs | 4,86 µs | 0,03 % |
| Vollständiger Poll (128 Slots mit 16 NPCs + Fremdfahrzeug-Frontend + Last-Slot-Treffer) | 12,03 µs | 12,90 µs | 0,07 % |

Reguläre Polls laufen im Abstand von ≥ 75 ms, während der Render-Thread Kopfverfolgung und Songtext-Scrolling unabhängig mit 144 Hz interpoliert.

---

<a id="feedback"></a>

## Tests & Fehlerberichte

Gängige Windows-Setups sind gut abgedeckt; für die folgenden Kombinationen fehlt noch breite Hardware-Rückmeldung — sowohl Fehlerberichte als auch Bestätigungen funktionierender Setups sind willkommen:

- **Linux / Steam Deck**: Schriftbild (Multi-Script) und Frame-Pacing mit nativem `PengVIn 0.3.2` (SteamOS / RADV); Vollbild-Stabilität mit Proton / GE-Proton + Gamescope und `vicehook` (`in_frame=1`).
- **macOS Apple Silicon**: Skalierung und Controller-Navigation in `Florida Driving Sim` (`ViceHook 0.33.0+` Metal-Brücke) und `WinMac` (`WINMAC_MODS=1`).
- **GPUs, Ultrawide & Aufnahme**: AMD RDNA, Intel Arc, Dual-GPU-Laptops, 21:9- und 32:9-Seitenverhältnisse, HDR (inkl. RenoDX), DLSS / FSR Frame Generation und OBS Game Capture.
- **Weitere Launcher**: Reines `VISE` (`plugins/`), `AmericasLauncher`, `VILauncher`, `Kelvaroq`, `ReVIctory`, `Nerr` und `Vodka-RDNA`.

### Diagnose exportieren

1. Im Spiel `\` → **Advanced** → **Export diagnostics** wählen und `=` drücken (oder außerhalb des Spiels über das Setup / `leonidasub-pack diag`).
2. Dabei entsteht `LeonidaSub.diag.txt` neben dem Plugin — mit Versionen, Host-Layer, Render-Backend, Sprachpaketen, Status aller 25 Speicheranker und aktuellen Fehlern; OS-Benutzername und persönliche Pfade werden automatisch bereinigt.
3. Hänge `LeonidaSub.diag.txt` (bei Grafikproblemen mit Screenshot) an ein [GitHub Issue](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose) oder eine [Discussion](https://github.com/Rakanrkk/LeonidaSub/discussions).

- Pull Requests für Matching-Logik, HUD-Feinschliff und UI-Texte in allen 15 Sprachen sind willkommen — siehe [CONTRIBUTING.md](../../CONTRIBUTING.md).
- Übersetzungsfehler innerhalb externer Untertitelpakete bitte direkt bei [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/issues) melden.

---

<a id="faq"></a>

## FAQ

<details>
<summary><b>1. Windows Defender oder Antivirus meldet den Installer oder die <code>.asi</code>?</b></summary>

`.asi`-Plugins werden in den Spielprozess geladen und lesen Audiospeicher aus, was bei unsignierten Open-Source-Mods häufig heuristische Warnungen auslöst. Jedes Release wird direkt aus dem öffentlichen Quellcode in [GitHub Actions CI](../../.github/workflows/ci.yml) mit `SHA256SUMS.txt` gebaut — nutze ausschließlich die offiziellen [GitHub Releases](https://github.com/Rakanrkk/LeonidaSub/releases).
</details>

<details>
<summary><b>2. <code>\</code> zeigt im Spiel keine Wirkung und es erscheinen keine Untertitel?</b></summary>

Führe `leonidasub-pack doctor` aus oder prüfe diese vier häufigen Ursachen:
1. **`larp` Abgesicherter Modus**: Nach einem Absturz oder harten Beenden deaktiviert `larp` beim nächsten Start alle Plugins. Einmal normal beenden und erneut starten.
2. **Mod-Schalter im Launcher aus**: `ReVIctory` braucht `VICTORY_MODS=1`; `Nerr` braucht **Load local DLL and ASI mods** (`LARP_LOAD_MODS=1`); macOS `WinMac` braucht `WINMAC_MODS=1`; Linux `PengVIn` braucht aktiviertes `LeonidaSub` unter **Mods**.
3. **Ordnerstruktur bei reinem `VISE`**: Wenn `vise_core.dll` vorhanden ist, gehört `LeonidaSub.asi` nach `plugins/` — keine zusätzliche `ViceHook.dll` in `mods/` ablegen.
4. **Nicht-US-Tastaturlayout**: Auf manchen europäischen Layouts (z. B. Italienisch) liegt `\` links neben `1` und wird von der ViceHook-Konsole abgefangen. Setze `[hotkeys] panel_vk` in `LeonidaSub.toml` auf `0x79` (`F10`).
</details>

<details>
<summary><b>3. OBS Game Capture erfasst keine Untertitel, oder im Steam-Deck-Spielmodus gibt es schwarze Kästen / Flackern?</b></summary>

1. `\` → **Advanced** → **Renderer** auf `vicehook` stellen (`auto` wählt das unter Linux und macOS bereits).
2. In `ViceHook.ini` neben `ViceHook.dll` sicherstellen, dass Folgendes eingetragen ist:
   ```ini
   [overlay]
   in_frame=1
   ```
   Dadurch werden Untertitel direkt ins ausgegebene Spielbild gezeichnet und sind für OBS Game Capture, Steam-Spielaufnahme und Gamescope nativ sichtbar.
</details>

<details>
<summary><b>4. Songtexte laufen, aber manche DJ-Moderationen, Nachrichten oder Werbespots haben keine Untertitel?</b></summary>

GTA VI nutzt dieselben Radiostreams für gleich lange Werbespots, Nachrichten und über 2-stündige Talkshows. LeonidaSub braucht deshalb eine Hash-Tabelle deiner lokalen `audio.rpf`, um sie zu unterscheiden. Setup und `leonidasub-pack install / update` erstellen sie automatisch; falls der Spielordner später verschoben wurde, einmal ausführen und das Spiel neu starten:
```text
leonidasub-pack index-radio "D:\Games\Example\audio.rpf" "./LeonidaSub/db"
```
</details>

<details>
<summary><b>5. Das transparente Overlay zeigt weiße Blöcke oder ausgewaschene Farben unter Windows 11 24H2?</b></summary>

`v0.2.8+` behebt Dual-GPU Cross-Adapter-Composition sowie Auswaschen durch Windows Auto Color Management (ACM). Falls ein bestimmter Treiber dennoch Probleme macht, unter `\` → **Advanced** → **Renderer** auf `layered` oder `vicehook` wechseln (greift sofort ohne Neustart).
</details>

---

## Dokumentation

- [6-seitige Einstellungen & Konfigurationsreferenz](../settings.md) · [简体中文](../settings.zh-CN.md)
- [Installer, Offline-Wiederverwendung, Reparatur & Deinstallation](../installer.md)
- [Architektur: Vom Audiozustand zur Darstellung](../design.md) · [简体中文](../design.zh-CN.md)
- [4-Kanal-Wiedergabe-Matching-Analyse](../m0-analysis.md) · [English](../m0-analysis.en.md)
- [Build 1.0.2.1: 25 Speicheranker & Offsets](../m0-offsets.en.md) · [简体中文](../m0-offsets.md)
- [Polizeifunk-Prüfung & Log-Anleitung](../police.en.md) · [简体中文](../police.md)
- [Headless-Installationsleitfaden für KI-Agenten (`llms.txt`)](../../llms.txt)
- [Build- & Mitwirkungsleitfaden](../../CONTRIBUTING.md) · [简体中文](../../CONTRIBUTING.zh-CN.md)
- [Release-Verifikation](../releasing.md) · [Roadmap](../../ROADMAP.md) · [Changelog](../../CHANGELOG.md)

---

## Herkunft, Lizenzen & Danksagungen

LeonidaSub ist ausschließlich für den Offline-Einzelspielermodus gedacht und steht unter der [MIT-Lizenz](../../LICENSE). **Dieses Repository enthält keine Spieldateien, Audiodaten, Dialogtexte, Songtexte oder Untertiteldatenbanken**; jeder Teil des Ökosystems unterliegt seiner eigenen Lizenz:

| Komponente | Autor / Upstream | Lizenz |
| --- | --- | --- |
| Frühe Radio- & Podcast-Untertiteldaten, [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) | Richard Lew (`@liusihang`) | Siehe Upstream |
| 4-Kanal-Untertiteldatenbanken, [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) & Community-Übersetzungen, [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) | LocalizationPlus-Team (basierend auf [Veyra](https://github.com/Likely7/Veyra-NRVideo) von Likely7 & Community) und Community-Übersetzer | Software GPL-3.0 / Community-Übersetzungen CC BY-SA 4.0; nicht in diesem Repository enthalten, Download bei Bedarf während der Installation |
| Layout-Referenz für das 4-Kanal-Overlay, [GameSub Overlay (GSO)](https://github.com/jimokulou2-ops/gamesub-overlay) | `@jimokulou2-ops` | Siehe Upstream |
| Rust In-Process-Probes, 4-Backend-Renderer, Linux-`PengVIn`-Plugin & 3-OS-Installer | LeonidaSub | [MIT](../../LICENSE) |

LeonidaSub basiert ursprünglich auf GSOs Datenbankvorbereitung, zweisprachiger Anzeige und dem Layout des Polizeipanels. Alle Upstream-Versionen und Drittanbieter-Lizenzen stehen in [NOTICE.md](../../NOTICE.md#english).

Vielen Dank an Ethan Aldrich für [ViceHook](https://github.com/0x000NULL/vicehook), die ScriptHook-VI-Mitwirkenden hinter [GTA VI NativeDB](https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md) (CC BY 4.0), die Autoren von `pengvin-mod` (MIT), `@zeke-chin` für die Songtext-Typografie, alle Beteiligten im Community-Übersetzungsprojekt sowie `@life2015`, `@rimu2222`, `@3035444613a-cmyk`, `@macjasontk` und `@hl1944059072-stack` für Bugfixes und Diagnosen.

[Bauen und beitragen](../../CONTRIBUTING.md) · [Architektur](../design.md) · [Roadmap](../../ROADMAP.md) · [Sicherheit](../../SECURITY.md)
