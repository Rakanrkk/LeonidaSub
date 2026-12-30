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
<a href="README.de.md">Deutsch</a>
<br/>
<a href="README.it.md">Italiano</a> &nbsp;&middot;&nbsp;
<b>Polski</b> &nbsp;&middot;&nbsp;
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

<a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe"><b>Pobierz instalator Windows</b></a> &nbsp;&middot;&nbsp;
<a href="#install">Instalacja</a> &nbsp;&middot;&nbsp;
<a href="#auto-update">Aktualizacje</a> &nbsp;&middot;&nbsp;
<a href="#supported-platforms">Platformy</a> &nbsp;&middot;&nbsp;
<a href="#languages">Języki</a> &nbsp;&middot;&nbsp;
<a href="#controls">Sterowanie</a> &nbsp;&middot;&nbsp;
<a href="#performance">Wydajność</a> &nbsp;&middot;&nbsp;
<a href="#feedback">Zgłoszenia</a> &nbsp;&middot;&nbsp;
<a href="#faq">FAQ</a>

</div>

---

> **[v1.2.3](https://github.com/Rakanrkk/LeonidaSub/releases/tag/v1.2.3)** — usuwa migotanie `DComp` z DLSS 5 Frame Generation w przerwach między komunikatami radia i policji oraz awarie `vicehook` / `single_swapchain` / `layered` w natywnych launcherach (awaryjny tryb WARP `layered`, bezpośrednie przełączanie `DComp <-> SingleSwapchain`, opóźnione zwalnianie tekstur i pomijanie `presentRegister` przy DLSS FG), a także poprawia stabilność napisów nad głową z kolejnością 24 cm, ciągłość `GET_GAME_TIMER` w pauzie i wykrywanie natywnych launcherów. [Ustawienia układu](../settings.md#layout)

Domyślnie GTA VI wyświetla napisy wyłącznie do głównego wątku i przerywników filmowych — prowadzący i wiadomości w radiu, setki tekstów piosenek, rozmowy przechodniów na ulicy i komunikaty policyjne podczas pościgów nie mają żadnych napisów.

**LeonidaSub** odczytuje stan aktywnego audio i pozycje mówiących bezpośrednio w procesie gry, wyświetlając napisy na żywo dla wszystkich czterech kanałów wraz z kompaktową kartą dyspozytora policji w lewym górnym rogu. Działa na **Windows x64**, **Linux / Steam Deck** (natywna wtyczka `PengVIn` `.so` oraz Wine / Proton) i **macOS Apple Silicon** (wyłącznie tryb jednoosobowy offline, kompilacja `1.0.2.1`, PE timestamp `1794606036`).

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

| Kanał | Jak działa |
| --- | --- |
| **Nad głowami przechodniów** | Płynnie śledzi głowę mówiącego w 144 Hz, zmniejsza się i zanika wraz z odległością; rozsuwa nakładające się rozmowy z dala od celownika i oryginalnych napisów, a opcjonalnie chowa się za ścianami |
| **Radio samochodowe** | Wyświetla komentarze DJ-ów, wiadomości, audycje i reklamy na środku nad oryginalnymi napisami; korzysta z lokalnego indeksu nagrań `audio.rpf`, aby odróżniać reklamy tej samej długości i ponad dwugodzinne programy radiowe |
| **Radio policyjne + karta dyspozytora** | Na środku pod oryginalnymi napisami. Domyślnie pojawia się tylko podczas aktywnych pościgów, migających gwiazdek poszukiwań lub przy zerze gwiazdek, gdy siedzisz w radiowozie albo jesteś w zasięgu pobliskiego patrolu/funkcjonariusza — w budynkach i na zwykłych ulicach pozostaje cicho. Karta w lewym górnym rogu podsumowuje status obserwacji, szczegóły pojazdu, ubiór podejrzanego i wsparcie, a po utracie gwiazdek sama znika |
| **Przewijane teksty piosenek** | Podświetla bieżący wers po prawej stronie ekranu z płynnym przewijaniem; obsługuje oryginał, tłumaczenie lub tryb dwujęzyczny oraz opcjonalną kartę utworu i wykonawcy |

Napisy chowają się automatycznie podczas pauzy, przełączenia okna (Alt-Tab) i w przerywnikach filmowych, ale pozostają widoczne w kamerze filmowej.

---

<a id="install"></a>

## Instalacja i automatyczne aktualizacje

### Instalator Windows

1. Zainstaluj [ViceHook](https://github.com/0x000NULL/vicehook) (lub [VISE](https://github.com/letilav0/VISE)), zamknij grę i uruchom [**LeonidaSub-Setup-windows-x64.exe**](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe) ([SHA-256 i opis wydania](https://github.com/Rakanrkk/LeonidaSub/releases/latest)).
2. Instalator sam wykryje launchery i folder `mods/` (`plugins/` dla czystego VISE). Wybierz język napisów i kliknij **Install** — program ponownie użyje istniejącej bazy albo pobierze i zweryfikuje nową (~165 MiB do pobrania, ~3 GiB po rozpakowaniu), ściągnie wybrany pakiet językowy społeczności i zindeksuje lokalny plik `audio.rpf`.
3. W grze naciśnij `End`, aby podejrzeć cztery strefy (ponowne naciśnięcie zamyka podgląd), oraz `\`, aby otworzyć 6-stronicowy panel ustawień (59 opcji).

> **Offline i niestabilne łącze**: przy wolnym lub przerywanym połączeniu umieść oryginalne archiwa ZIP z napisami obok instalatora bez zmiany nazw — Setup użyje lokalnych danych i dociągnie wyłącznie brakujące fragmenty ([poradnik](../installer.md#slow-or-interrupted-connections)).

### Linux / Steam Deck (natywny `PengVIn` oraz Wine / Proton)

Natywne narzędzia i wtyczka dla Linuksa są testowane na Ubuntu 24.04 (glibc 2.39). Jeśli v1.0.1 nie uruchamia się z błędem `GLIBC_2.43`, uruchom instalator ponownie, aby zaktualizować w miejscu.

Uruchom jedno polecenie w terminalu (weryfikuje `SHA256SUMS.txt` i odpala natywny instalator dla Linuksa — Wine nie jest potrzebny do uruchomienia Setupu):

```bash
curl -fsSL https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/install.sh | sh
```

- Wykrywa natywnego **`PengVIn 0.3.2`** (`~/.config/PengVIn/config.toml` → instaluje `leonidasub/mod.toml` + `libleonidasub_pengvin.so` i włącza `.pengvin/state.toml`) oraz prefiksy Wine **Steam Proton, Flatpak, Lutris, Heroic, Bottles, umu i AmericasLauncher** (instaluje `LeonidaSub.asi` i ustawia `[overlay] in_frame=1` w `ViceHook.ini`).
- Współdzieli jedną bazę napisów między prefiksami; do uruchamiania bez interakcji dopisz `-- -s -- --yes --lang zh-Hans` lub `-- -s -- --yes --mods-folder <path> --json`.

### macOS Apple Silicon (`Florida Driving Sim` i `WinMac`)

Uruchom to samo polecenie `install.sh` co wyżej albo pobierz [`LeonidaSub-macos-arm64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-macos-arm64.zip), rozpakuj i kliknij dwukrotnie **`Install LeonidaSub.command`**.

### Instalacja przez agenta AI

Jeśli korzystasz z Claude Code, Codex, Antigravity, Cursor lub OpenCode, wyślij mu tę linię — wykona kroki z [`llms.txt`](../../llms.txt), znajdzie launchery, zainstaluje wtyczkę, pobierze bazy i sprawdzi całość poleceniem `doctor --json`:

```text
Install or update LeonidaSub for my GTA VI setup by following https://raw.githubusercontent.com/Rakanrkk/LeonidaSub/main/llms.txt and verify it with leonidasub-pack doctor --json.
```

<a id="auto-update"></a>

### Automatyczne aktualizacje

- **Sprawdzanie w tle i podmiana na żywo**: na Windows (`.asi`) oraz natywnym Linux `PengVIn` (`.so`) LeonidaSub po uruchomieniu dyskretnie sprawdza GitHub Releases w tle (maksymalnie raz na 6 godzin, aby nie spowalniać startu), weryfikuje `SHA256SUMS.txt`, podmienia pliki nawet przy włączonej grze i pokazuje powiadomienie — nowa wersja aktywuje się po przeładowaniu klawiszem `Insert` lub przy kolejnym uruchomieniu.
- **Synchronizacja pakietów językowych i zachowanie ustawień**: sprawdzanie aktualizacji odświeża również zainstalowane pakiety tłumaczeń (`zh-Hans`, `zh-Hant`, `ko`, `ru` itd.), gdy zmienią się sumy kontrolne w repozytorium źródłowym. Twój plik `LeonidaSub.toml`, bazowe `db/` oraz przełączniki `.off` / `.disabled` launchera pozostają nienaruszone.
- **Tryby i ręczna aktualizacja**: przełączaj między `Auto`, `Notify` i `Off` w `\` → **Advanced** → **Auto update** (lub **Settings → PengVIn → Mods → LeonidaSub** na Linuksie, albo przez zmienną `LEONIDASUB_DISABLE_AUTO_UPDATE=1`). Możesz też w dowolnym momencie uruchomić **Check updates**. W Wine / Proton, na macOS lub poza grą uruchom `leonidasub-pack update` w folderze modów (na Windows dostępne są też `update-leonidasub.bat` / instalator, a na Linuksie i macOS ponowne uruchomienie `install.sh`).

<details>
<summary><b>Pakiety dla launcherów (ViceHook przeciągnij-i-upuść / VISE <code>.vmod</code>) i CLI <code>leonidasub-pack</code></b></summary>

- **Upuszczenie na `install.bat` z ViceHook**: przeciągnij [`LeonidaSub-vicehook-mod.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vicehook-mod.zip) (format `vicemod.json`) na `install.bat` z ViceHook, a następnie uruchom raz `leonidasub-pack fetch ./LeonidaSub/db`, aby pobrać bazę napisów.
- **Import do VISE**: zainstaluj [`LeonidaSub-vise.vmod`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vise.vmod) (format `vise.vmod.v1`) do `plugins/` przez `vise-manage`.
- **Ręczny ZIP dla Windows**: rozpakuj [`LeonidaSub-windows-x64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-windows-x64.zip) obok `ViceHook.dll` i uruchom `install-subtitles.bat` (**1** dla wszystkich czterech kanałów, **2** bez radia policyjnego, ~30 MiB). W każdej chwili możesz też ręcznie odpalić `update-leonidasub.bat`.
- **Polecenia `leonidasub-pack`** (flaga `--help` wyświetla pełną listę parametrów):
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

## Obsługiwane platformy i launchery

Docelowy plik wykonywalny gry: **Xbox Series `1.0.2.1`** (`game_scarlett_master.exe`, PE timestamp `1794606036`; profile Series X i Series S używają tego samego pliku).

### Warstwy zgodności i launchery

| Platforma | Środowisko / launcher | Automatycznie wykrywana ścieżka | Uwagi | Domyślny backend | Status |
| --- | --- | --- | --- | --- | --- |
| **Windows x64** | **larp (LarpCity)** / **larp-more-better** / **CNF-Larp-Community** | `mods/` obok `bin/` lub `larp.exe`, `%LOCALAPPDATA%\larp\mods` | Wymuszone zamknięcie uruchamia kolejną sesję w Safe Mode (mody wyłączone); zamknij grę normalnie raz, aby to cofnąć | `dcomp` (`auto`) | Zweryfikowane |
| **Windows x64** | **VODKA** / **Vodka-RDNA** | Katalog `launcher-config.json`, `%LOCALAPPDATA%\VODKA\mods`, `%APPDATA%\app.vglalala.vodka-rdna\mods` | Zachowuje stany wtyczek `.off` / `.disabled` podczas aktualizacji | `dcomp` / `layered` | Zweryfikowane |
| **Windows x64** | **VIctory** / **VIctory-NVIDIA** / **Bogdy's VIctory** / **foxhound** | `%VICTORY_HOME%\mods`, `%LOCALAPPDATA%\victory\mods`, `mods/` obok `victory-*.exe` | Podczas nagrywania DLSS Frame Gen przez OBS Game Capture przełącz na `vicehook` + `in_frame=1` | `dcomp` (`auto`) | Zweryfikowane |
| **Windows x64** | **VISE (`letilav0/VISE`)** | `plugins/` obok `.exe` runnera (gdy obecny jest `vise_core.dll`) | Nie wkładaj drugiego `ViceHook.dll` do `mods/`; działa bezpośrednio z eksportami VISE `0.30.0-compat` | `dcomp` / `vicehook` | Wspierane, czekamy na opinie |
| **Windows x64** | **AmericasLauncher** / **VILauncher** | Odczytuje `%LOCALAPPDATA%\AmericasLauncher\config.json` i `%APPDATA%\VILauncher\settings.json` | Znajduje foldery `mods/` zarówno zarządzanych, jak i lokalnie zbudowanych runnerów | `dcomp` (`auto`) | Wspierane, czekamy na opinie |
| **Windows x64** | **ReVIctory** / **Nerr** | `mods/` w folderze gry, `%LOCALAPPDATA%\revictory\mods`, `mods/` obok `larp-nerr.exe` | ReVIctory wymaga `VICTORY_MODS=1`; Nerr wymaga opcji **Load local DLL and ASI mods** (`LARP_LOAD_MODS=1`) | `dcomp` (`auto`) | Wspierane, czekamy na opinie |
| **Windows x64** | **darner** / **Kelvaroq** / **Kovak** / **MiniXS** | `%DARNER_HOME%\mods`, `%LOCALAPPDATA%\darner\mods` lub jawna ścieżka | Kelvaroq wymaga dodania `ViceHookKelvaroq.dll` w Mods; standardowy `CNF-Larp`/`GIMZZY` wymaga `xinput1_4.dll` | `dcomp` (`auto`) | Wspierane, czekamy na opinie |
| **Linux / Steam Deck** | **Natywny `PengVIn 0.3.2`** (RADV / Vulkan) | `[title].mods` w `~/.config/PengVIn/config.toml` lub `~/.local/share/PengVIn/mods/leonidasub/` | Natywny `libleonidasub_pengvin.so` (`ABI 1.8`); ustawienia i skróty w `Pause → Settings → PengVIn → Mods` | Natywny Vulkan `Overlay` | Wspierane, czekamy na opinie |
| **Linux / Steam Deck** | **Wine / Proton / Gamescope** (Steam, Lutris, Heroic, Bottles, umu) | Skanuje prefiksy Wine launcherów i Flatpaka | Instalator dopisuje `[overlay] in_frame=1` w `ViceHook.ini`, aby uniknąć awarii D2D w Wine+DXVK i czarnych okien w Gamescope | `vicehook` (`auto`) | Wspierane, czekamy na opinie |
| **macOS (M1–M5)** | **Florida Driving Sim (FDS)** | `~/Library/Application Support/Florida Driving Sim/mods/LeonidaSub/` | Wymaga `ViceHook 0.33.0+` (mostek Metal `FdsGetModHostApi`); po aktualizacji wtyczki uruchom grę ponownie | `vicehook` (`auto`) | Wspierane, czekamy na opinie |
| **macOS (M1–M5)** | **WinMac** | `$WINMAC_DIR` lub `~/WinMac*/target/*/release/mods/` | Uruchamiaj z `WINMAC_MODS=1`; w upstreamie wymagane jest `WINMAC_GPU=d3d12` + `in_frame=1` (`WinMac-flash` obsługuje `metal`) | `vicehook` (`auto`) | Wspierane, czekamy na opinie |

> `ScarlettMac`, `Silvex` (macOS) oraz `Vesper` (Windows) nie udostępniają obecnie publicznego interfejsu do ładowania wtyczek.

### Backendy renderowania (przełączane w locie w `\` → Advanced → Renderer)

| Backend | Zasada działania | Kiedy używać | OBS Game Capture |
| --- | --- | --- | --- |
| **`auto` (domyślny)** | Dobiera się do środowiska z automatycznym fallbackiem | Na natywnym Windows używa `dcomp` (w razie potrzeby schodzi na `single_swapchain → layered → vicehook`), a na Wine/Proton, macOS FDS i WinMac automatycznie wybiera `vicehook` | Zależy od aktywnego backendu |
| **`dcomp`** | Wielowarstwowy DirectComposition | Codzienny wybór na Windows 11; osobne warstwy 144 Hz dla napisów nad głowami i tekstów piosenek, automatyczna lub stała jasność HDR paper white | Nie (użyj przechwytywania okna lub ekranu) |
| **`single_swapchain`** | Jednowarstwowy DirectComposition | Fallback dla sterowników GPU sprawiających problemy przy wielu podwarstwach | Nie |
| **`layered`** | Win32 `UpdateLayeredWindow` | Omija potoki DirectComposition i DWM Flip, zapobiegając wyblaknięciu lub migotaniu nakładki na wybranych sterownikach | Nie |
| **`vicehook`** | Pozekranowy WIC/D2D + tekstury wycinków (`createTextureFromPixels` + `releaseTexture`) | Odtwarza slot tylko przy zmianie tekstu lub stylu (zero transferów w bezruchu, przy ruchu i zanikaniu); stworzony pod Wine/Proton/Gamescope, macOS Metal i wyłączny pełny ekran | Tak (gdy ustawiono `in_frame=1` w `ViceHook.ini`) |
| **PengVIn Vulkan** (Linux `.so`) | Składanie tekstu `cosmic-text` + `Overlay::canvas_draw` | Natywny renderer Linux `PengVIn` bez zależności od czcionek Windows; poprawnie renderuje CJK, pismo tajskie, cyrylicę i łacinę | Tak (kompozytowany w klatce Vulkan gry) |

---

<a id="languages"></a>

## Języki i pakiety napisów

### 15 języków interfejsu i karty dyspozytora

Wszystkie 6 stron ustawień (59 opcji), karta dyspozytora w lewym górnym rogu (status obserwacji, środki transportu, kolory pojazdów i ubrań, klasy aut, tagi zagrożeń, wsparcie i ważne alerty), okna instalatora oraz diagnostyka obsługują 15 języków (domyślnie zgodny z językiem systemu, zmiana w pierwszym wierszu panelu):

`English (en)` · `简体中文 (zh-Hans)` · `繁體中文 (zh-Hant)` · `日本語 (ja)` · `한국어 (ko)` · `Русский (ru)` · `Français (fr)` · `Deutsch (de)` · `Italiano (it)` · `Polski (pl)` · `Português - Brasil (pt-BR)` · `Español (es)` · `Español - Latinoamérica (es-419)` · `ไทย (th)` · `Türkçe (tr)`

W językach innych niż chiński każdy kanał lub wers bez tłumaczenia wraca do czystego oryginału angielskiego (w trybie dwujęzycznym zwija się do jednej linii, żeby nie powielać angielskiego dwa razy), a nazwy ulic i pojazdów na karcie dyspozytora pozostają po angielsku.

### Bazy napisów i pakiety społeczności

Zgodne z pakietami językowymi `SPEC.md v1` z repozytorium [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) (`<db_root>/languages/<locale>/{music,radio,npc,police_unified}.sqlite`) oraz jego katalogiem online `index.json`:

| Język napisów | Tag | Radio samochodowe (`radio`) | Przechodnie (`npc`) | Radio policyjne (`police`) | Teksty piosenek (`music`) | Uwagi |
| --- | --- | --- | --- | --- | --- | --- |
| **English (SDH)** | `en` | 33 728 kwestii (100%) | 82 134 kwestii (100%) | 1 114 648 kwestii (100%) | 33 918 kwestii (100%) | Zawarte w bazowej bazie danych dla wszystkich czterech kanałów |
| **Chiński uproszczony** | `zh-Hans` | 33 728 kwestii (100%) | 82 134 kwestii (100%) | 1 114 648 kwestii (100%) | 36 213 kwestii (830 utworów, 100%) | ~1 266 723 kwestii łącznie; pobierany domyślnie |
| **Chiński tradycyjny** | `zh-Hant` | 33 728 kwestii (100%) | 82 134 kwestii (100%) | 1 114 648 kwestii (100%) | 36 213 kwestii (830 utworów, 100%) | ~1 266 723 kwestii łącznie; wybierz w instalatorze lub uruchom `leonidasub-pack fetch <db> --lang zh-Hant` |
| **Koreański (`한국어`)** | `ko` | 33 728 kwestii (100%) | 82 134 kwestii (100%) | 1 114 648 kwestii (100%) | Powrót do angielskiego | 1 230 510 kwestii (3 kanały); wybierz w instalatorze lub uruchom `leonidasub-pack fetch <db> --lang ko` |
| **Rosyjski (`Русский`)** | `ru` | 33 728 kwestii | 81 631 kwestii | 1 114 590 kwestii | 36 213 kwestii | 1 266 162 kwestie na 4 kanałach; `leonidasub-pack fetch <db> --lang ru` (nieliczne nieprzetłumaczone kwestie wracają do angielskiego) |
| **Własne pakiety** | Dowolny BCP-47 | Zależnie od pakietu | Zależnie od pakietu | Zależnie od pakietu | Zależnie od pakietu | Wrzuć do `LeonidaSub/db/languages/<locale>/`; brakujące kwestie wracają do angielskiego |

Tworzysz pakiet tłumaczenia dla innego języka? Uruchom lokalnie `leonidasub-pack verify-pack <dir_or_zip>`, aby sprawdzić tabele SQLite, klucze `meta`, kodowanie UTF-8 i znaczniki czasu — szczegóły w [CONTRIBUTING.md](../../CONTRIBUTING.md#data-and-translation).

---

<a id="controls"></a>

## Sterowanie i pad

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

| Klawisz / wejście | Akcja |
| --- | --- |
| `\` (Ukośnik wsteczny) | Otwórz lub zamknij 6-stronicowy [panel ustawień w grze](../settings.md) (`End` przełącza zakładki, `PgUp` / `PgDn` wybiera wiersze, `-` / `=` zmienia wartość lub przypisuje klawisz) |
| **Otwieranie i nawigacja padem** | **`LB + RB + krzyżak w dół`** (PS `L1 + R1 + ↓`; ustawienie można zmienić lub wyłączyć w **Shortcuts → Gamepad open**) otwiera lub zamyka panel w dowolnym momencie; przy otwartym panelu `góra/dół` wybiera wiersze, `lewo/prawo` zmienia wartości, `LB` / `RB` przełącza zakładki, `A` (Krzyżyk) zatwierdza, a `B` (Kółko) cofa/zamyka; gdy panel jest zamknięty, wejście pada nie jest ruszane |
| **Menu PengVIn** | Na natywnym Linuksie `PengVIn` opcje i skróty są też dostępne w **Settings → PengVIn → Mods → LeonidaSub** |
| `End` | Przełącz podgląd układu 4 kanałów. Przeciągnij LPM, aby przesunąć ramkę, kliknij PPM, aby przywrócić pojedynczą ramkę, naciśnij ponownie `End`, aby wyjść |
| `;` (Średnik) | Przełączaj kolejno zainstalowane języki napisów (w tym angielski SDH `en`) |
| `Page Up` | Pokaż lub ukryj wszystkie napisy |
| `Page Down` | Przełącz radio, przechodniów i policję między samym tłumaczeniem a trybem dwujęzycznym |
| `Pause` | Zapisz zrzut sondy na żywo do `LeonidaSub.probe.log` |
| `Insert` | Przeładowanie w locie wszystkich wtyczek ViceHook |

Zmiany działają od razu i zapisują się do [`LeonidaSub.toml`](../../LeonidaSub.example.toml) bez usuwania Twoich komentarzy. Na hostach obsługujących `inputOwnerPush` (`ViceHook 0.21+`) otwarcie panelu izoluje wejście, więc klawisze nawigacji nie klikają innych menu w tle.

---

<a id="performance"></a>

## Wydajność i narzut zasobów

Zaprojektowane tak, aby nie obciążać gry w gęstym tłumie, podczas 5-gwiazdkowych pościgów i szybkiego doczytywania mapy: odpytywanie audio korzysta z bezblokadowych odczytów pamięci, pomija globalne skanowanie mowy przy zerze gwiazdek i rozkłada raycasty widoczności przechodniów na kolejne klatki; jednolity indeks 1,11 mln wierszy trzyma w RAM tylko zwartą mapę wyszukiwania (~90–110 MiB narzutu RSS) i odczytuje trafione wiersze SQLite na żądanie. Szczegóły architektury opisano w [Design](../design.md).

Benchmark wewnątrz procesu na Windows x64 (`cargo test --release --locked -p leonida-probe scanner_poll_cost -- --nocapture`):

| Scenariusz | Mediana | P95 | Udział w klatce 60 FPS (16 667 µs) |
| --- | ---: | ---: | ---: |
| Tylko sprawdzenie słyszalności radia policyjnego (niepowiązane) | 0,76 µs | 0,81 µs | < 0,005% |
| Pełny odczyt (0 gwiazdek, brak aktywnego odbiornika) | 1,05 µs | 1,12 µs | < 0,007% |
| Pełny odczyt (poszukiwany, krótka odpowiedź policjanta) | 1,70 µs | 2,19 µs | 0,01% |
| Pełny odczyt (0 gwiazdek, odbiór przestrzenny z pobliskiego radiowozu/oficera) | 4,80 µs | 4,86 µs | 0,03% |
| Pełny odczyt (128 slotów, 16 pieszych + obce auto + trafienie w ostatnim slocie) | 12,03 µs | 12,90 µs | 0,07% |

Standardowe odpytywanie działa co ≥ 75 ms, podczas gdy wątek renderujący niezależnie interpoluje śledzenie głów i przewijanie tekstów w 144 Hz.

---

<a id="feedback"></a>

## Testy i zgłaszanie błędów

Popularne konfiguracje Windows są dobrze przetestowane, ale poniższe połączenia mają jeszcze ograniczone pokrycie sprzętowe — jeśli z któregoś korzystasz, mile widziane są zarówno zgłoszenia błędów, jak i potwierdzenia poprawnego działania:

- **Linux / Steam Deck**: natywny `PengVIn 0.3.2` (SteamOS / RADV) — ostrość czcionek wielojęzycznych i równość klatek; Proton / GE-Proton + Gamescope — stabilność trybu pełnoekranowego z `vicehook` (`in_frame=1`).
- **macOS Apple Silicon**: `Florida Driving Sim` (mostek Metal `ViceHook 0.33.0+`) i `WinMac` (`WINMAC_MODS=1`) — skalowanie oraz obsługa menu padem.
- **Karty graficzne, ultrawide i przechwytywanie**: AMD RDNA, Intel Arc, laptopy z dwoma GPU, proporcje 21:9 i 32:9, HDR (w tym RenoDX), DLSS / FSR Frame Generation oraz OBS Game Capture.
- **Pozostałe launchery**: czysty `VISE` (układ `plugins/`), `AmericasLauncher`, `VILauncher`, `Kelvaroq`, `ReVIctory`, `Nerr` oraz `Vodka-RDNA`.

### Eksport diagnostyki

1. W grze naciśnij `\` → **Advanced** → wybierz **Export diagnostics** i wciśnij `=` (lub uruchom Setup / `leonidasub-pack diag` poza grą).
2. Obok wtyczki powstaje plik `LeonidaSub.diag.txt` z wersjami, warstwą hosta, backendem renderowania, pakietami językowymi, stanem wszystkich 25 kotwic pamięci i ostatnimi błędami; nazwa użytkownika systemu i ścieżki prywatne są automatycznie anonimizowane.
3. Dołącz `LeonidaSub.diag.txt` (oraz zrzut ekranu przy problemach wizualnych) w [GitHub Issue](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose) lub [Discussion](https://github.com/Rakanrkk/LeonidaSub/discussions).

- Pull requesty dotyczące dopasowywania kwestii, poprawek HUD i tłumaczeń interfejsu w dowolnym z 15 języków są mile widziane — zobacz [CONTRIBUTING.md](../../CONTRIBUTING.md).
- Literówki i błędy tłumaczeń w zewnętrznych pakietach napisów zgłaszaj w upstreamie: [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/issues).

---

<a id="faq"></a>

## FAQ

<details>
<summary><b>1. Windows Defender lub antywirus oznacza instalator albo plik <code>.asi</code>?</b></summary>

Wtyczki `.asi` ładują się do procesu gry i odczytują pamięć audio, przez co niepodpisane binaria open-source regularnie wywołują ostrzeżenia heurystyczne. Każde wydanie budowane jest bezpośrednio z publicznego kodu na [GitHub Actions CI](../../.github/workflows/ci.yml) wraz z `SHA256SUMS.txt` — pobieraj pliki wyłącznie z oficjalnych [GitHub Releases](https://github.com/Rakanrkk/LeonidaSub/releases).
</details>

<details>
<summary><b>2. Naciśnięcie <code>\</code> w grze nic nie robi i nie pojawiają się żadne napisy?</b></summary>

Uruchom `leonidasub-pack doctor` do szybkiej weryfikacji albo sprawdź cztery najczęstsze przyczyny:
1. **Safe Mode w `larp`**: po crashu lub wymuszonym zamknięciu `larp` wyłącza wszystkie wtyczki przy kolejnym starcie. Zamknij grę normalnie raz i uruchom ją ponownie.
2. **Wyłączony przełącznik modów w launcherze**: `ReVIctory` wymaga `VICTORY_MODS=1`; `Nerr` wymaga **Load local DLL and ASI mods** (`LARP_LOAD_MODS=1`); macOS `WinMac` wymaga `WINMAC_MODS=1`; Linux `PengVIn` wymaga włączenia `LeonidaSub` w zakładce **Mods**.
3. **Umieszczenie plików w czystym `VISE`**: gdy obecny jest `vise_core.dll`, plik `LeonidaSub.asi` powinien trafić do `plugins/` — nie wrzucaj osobnego `ViceHook.dll` do `mods/`.
4. **Inny układ klawiatury niż US**: w niektórych układach europejskich (np. włoskim) `\` znajduje się na lewo od `1` i jest przechwytywany przez konsolę ViceHook. Ustaw `[hotkeys] panel_vk` w `LeonidaSub.toml` na `0x79` (`F10`).
</details>

<details>
<summary><b>3. OBS Game Capture nie rejestruje napisów albo na Steam Decku w Gaming Mode widać czarny prostokąt lub migotanie?</b></summary>

1. Naciśnij `\` → **Advanced** → ustaw **Renderer** na `vicehook` (na Linuksie i macOS tryb `auto` już go wybiera).
2. W pliku `ViceHook.ini` obok `ViceHook.dll` upewnij się, że znajduje się wpis:
   ```ini
   [overlay]
   in_frame=1
   ```
   Dzięki temu napisy rysują się bezpośrednio w wyświetlanej klatce gry, więc OBS Game Capture, nagrywanie Steam i Gamescope rejestrują je natywnie.
</details>

<details>
<summary><b>4. Teksty piosenek działają, ale część wypowiedzi DJ-ów, wiadomości lub reklam w radiu nie ma napisów?</b></summary>

GTA VI współdzieli te same strumienie radiowe między reklamami równej długości, wiadomościami i ponad dwugodzinnymi audycjami, dlatego LeonidaSub potrzebuje tablicy hashy z lokalnego pliku `audio.rpf`, żeby je odróżniać. Setup oraz `leonidasub-pack install / update` budują ją automatycznie; jeśli później przeniosłeś folder z grą, uruchom raz poniższe polecenie i zrestartuj grę:
```text
leonidasub-pack index-radio "D:\Games\Example\audio.rpf" "./LeonidaSub/db"
```
</details>

<details>
<summary><b>5. Na Windows 11 24H2 przezroczysta nakładka wyświetla białe bloki albo wyblakłe kolory?</b></summary>

`v0.2.8+` naprawia kompozycję między dwoma GPU i wyblaknięcie powodowane przez Windows Auto Color Management (ACM). Jeśli konkretny sterownik nadal zachowuje się niepoprawnie, naciśnij `\` → **Advanced** → przełącz **Renderer** na `layered` lub `vicehook` (działa od razu bez restartu gry).
</details>

---

## Dokumentacja

- [6-stronicowe ustawienia w grze i opis konfiguracji](../settings.md) · [简体中文](../settings.zh-CN.md)
- [Poradnik instalatora, użycia offline, naprawy i usuwania](../installer.md)
- [Architektura: od stanu audio do wyświetlenia](../design.md) · [简体中文](../design.zh-CN.md)
- [Analiza dopasowywania odtwarzania w 4 kanałach](../m0-analysis.md) · [English](../m0-analysis.en.md)
- [25 kotwic pamięci i offsetów dla wersji 1.0.2.1](../m0-offsets.en.md) · [简体中文](../m0-offsets.md)
- [Weryfikacja radia policyjnego i poradnik logów](../police.en.md) · [简体中文](../police.md)
- [Poradnik nienadzorowanej instalacji dla agentów AI (`llms.txt`)](../../llms.txt)
- [Kompilacja i wkład w projekt](../../CONTRIBUTING.md) · [简体中文](../../CONTRIBUTING.zh-CN.md)
- [Weryfikacja wydań](../releasing.md) · [Plan rozwoju](../../ROADMAP.md) · [Lista zmian](../../CHANGELOG.md)

---

## Źródła, licencje i podziękowania

LeonidaSub służy wyłącznie do trybu fabularnego offline i jest udostępniany na [licencji MIT](../../LICENSE). **To repozytorium nie zawiera żadnych binariów gry, nagrań audio, tekstów dialogów, piosenek ani plików baz napisów**; każdy element ekosystemu ma własną licencję:

| Komponent | Autor / projekt źródłowy | Licencja |
| --- | --- | --- |
| Wczesne dane napisów radia i podcastów, [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) | Richard Lew (`@liusihang`) | Zobacz repozytorium źródłowe |
| Czterokanałowe wydania baz napisów [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) i tłumaczenia społeczności [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) | Zespół LocalizationPlus (na bazie [Veyra](https://github.com/Likely7/Veyra-NRVideo) autorstwa Likely7 i społeczności) oraz tłumacze społeczności | Oprogramowanie GPL-3.0 / tłumaczenia społeczności CC BY-SA 4.0; niedystrybuowane w tym repozytorium i pobierane na żądanie przy instalacji |
| Wzorzec układu czterokanałowej nakładki, [GameSub Overlay (GSO)](https://github.com/jimokulou2-ops/gamesub-overlay) | `@jimokulou2-ops` | Zobacz repozytorium źródłowe |
| Sondy wewnątrzprocesowe w Rust, renderer z 4 backendami, wtyczka Linux `PengVIn` i instalatory dla 3 systemów | LeonidaSub | [MIT](../../LICENSE) |

LeonidaSub wyrósł z prac GSO dotyczących przygotowania baz danych, wyświetlania dwujęzycznego oraz układu panelu policyjnego. Pełną listę wersji źródłowych i licencji zależności zewnętrznych znajdziesz w [NOTICE.md](../../NOTICE.md#english).

Podziękowania dla Ethana Aldricha za [ViceHook](https://github.com/0x000NULL/vicehook), współtwórców ScriptHook VI za [GTA VI NativeDB](https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md) (CC BY 4.0), autorów `pengvin-mod` (MIT), `@zeke-chin` za typografię tekstów piosenek, wszystkich uczestników projektu tłumaczeń społeczności oraz `@life2015`, `@rimu2222`, `@3035444613a-cmyk`, `@macjasontk` i `@hl1944059072-stack` za poprawki błędów i diagnostykę.

[Kompilacja i wkład](../../CONTRIBUTING.md) · [Architektura](../design.md) · [Plan rozwoju](../../ROADMAP.md) · [Bezpieczeństwo](../../SECURITY.md)
