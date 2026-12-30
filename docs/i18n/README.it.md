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
<b>Italiano</b> &nbsp;&middot;&nbsp;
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

<a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe"><b>Scarica l'installer Windows</b></a> &nbsp;&middot;&nbsp;
<a href="#install">Installazione</a> &nbsp;&middot;&nbsp;
<a href="#auto-update">Aggiornamento auto</a> &nbsp;&middot;&nbsp;
<a href="#supported-platforms">Piattaforme</a> &nbsp;&middot;&nbsp;
<a href="#languages">Lingue</a> &nbsp;&middot;&nbsp;
<a href="#controls">Comandi</a> &nbsp;&middot;&nbsp;
<a href="#performance">Prestazioni</a> &nbsp;&middot;&nbsp;
<a href="#feedback">Segnalazioni</a> &nbsp;&middot;&nbsp;
<a href="#faq">FAQ</a>

</div>

---

> **[v1.2.3](https://github.com/Rakanrkk/LeonidaSub/releases/tag/v1.2.3)** — risolve lo sfarfallio `DComp` con DLSS 5 Frame Generation nelle pause di radio/polizia e i crash di `vicehook` / `single_swapchain` / `layered` sui launcher nativi (fallback WARP `layered`, passaggio diretto `DComp <-> SingleSwapchain`, rilascio differito delle texture ed esclusione di `presentRegister` con DLSS FG), oltre a stabilità dei sottotitoli sopra la testa con ordinamento stabile a 24 cm, continuità in pausa con `GET_GAME_TIMER` e rilevamento dei launcher nativi. [Impostazioni layout](../settings.md#layout)

Di base, GTA VI sottotitola solo i dialoghi della storia principale e i filmati — speaker radiofonici e notiziari, centinaia di testi musicali, conversazioni in strada e comunicazioni radio della polizia durante gli inseguimenti restano senza sottotitoli.

**LeonidaSub** legge direttamente lo stato audio attivo e le posizioni di chi parla all'interno del processo di gioco, portando su schermo i sottotitoli in tempo reale per tutti e quattro i canali insieme a una scheda compatta della centrale di polizia in alto a sinistra. Funziona su **Windows x64**, **Linux / Steam Deck** (plugin nativo `PengVIn` `.so` e Wine / Proton) e **macOS Apple Silicon** (solo giocatore singolo offline, build target `1.0.2.1`, timestamp PE `1794606036`).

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

| Canale | Comportamento |
| --- | --- |
| **Passanti sopra la testa** | Segue fluidamente la testa di ogni interlocutore a 144 Hz, ridimensionando e sfumando con la distanza; sfalsa le conversazioni sovrapposte lontano dal mirino e dai dialoghi nativi e può nascondersi dietro i muri |
| **Autoradio** | Mostra DJ, notiziari, talk show e pubblicità centrati sopra i dialoghi nativi; usa un indice locale `audio.rpf` per distinguere spot della stessa durata e programmi radio di oltre 2 ore |
| **Radio polizia + scheda di dispatch** | Centrata sotto i dialoghi nativi. Di base appare solo durante inseguimenti attivi, ricerche (stelle lampeggianti) o a zero stelle a bordo di un'auto della polizia / a portata di una pattuglia o un agente — silenziosa in interni e strade normali. La scheda in alto a sinistra riassume avvistamento, veicolo, abbigliamento sospetti e rinforzi, sparendo automaticamente quando calano le stelle |
| **Testi a scorrimento** | Evidenzia la riga cantata sul lato destro dello schermo con scorrimento fluido; supporta originale, tradotto o bilingue più una scheda brano/artista opzionale |

I sottotitoli si nascondono automaticamente in pausa, con Alt+Tab o nei filmati, e restano visibili in modalità telecamera cinematografica.

---

<a id="install"></a>

## Installazione e aggiornamento automatico

### Installer Windows

1. Installa [ViceHook](https://github.com/0x000NULL/vicehook) (o [VISE](https://github.com/letilav0/VISE)), chiudi il gioco e avvia [**LeonidaSub-Setup-windows-x64.exe**](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe) ([SHA-256 e note di rilascio](https://github.com/Rakanrkk/LeonidaSub/releases/latest)).
2. Il setup rileva automaticamente i tuoi launcher e la cartella `mods/` (`plugins/` per VISE puro). Scegli la lingua dei sottotitoli e clicca su **Install**: riutilizza eventuali database esistenti o ne scarica e verifica uno (~165 MiB di download, ~3 GiB estratti), recupera il pacchetto lingua della community e indicizza il file locale `audio.rpf`.
3. In gioco, premi `End` per vedere l'anteprima delle quattro aree (premi di nuovo per chiudere) e `\` per aprire il pannello impostazioni a 6 schede (59 opzioni).

> **Offline e connessioni instabili**: su connessioni instabili, metti gli ZIP di sottotitoli upstream accanto al Setup con i loro nomi originali; verranno riutilizzati i dati locali e scaricate solo le parti mancanti ([guida](../installer.md#slow-or-interrupted-connections)).

### Linux / Steam Deck (`PengVIn` nativo e Wine / Proton)

Gli strumenti e il plugin Linux nativi sono testati su Ubuntu 24.04 (glibc 2.39). Se la v1.0.1 non si carica con un errore `GLIBC_2.43`, riesegui l'installer per aggiornare sul posto.

Esegui un solo comando nel terminale (verifica `SHA256SUMS.txt` e avvia l'installer Linux nativo — non serve Wine per il Setup):

```bash
curl -fsSL https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/install.sh | sh
```

- Rileva **`PengVIn 0.3.2`** nativo (`~/.config/PengVIn/config.toml` → installa `leonidasub/mod.toml` + `libleonidasub_pengvin.so` e abilita `.pengvin/state.toml`) oltre ai prefissi Wine di **Steam Proton, Flatpak, Lutris, Heroic, Bottles, umu e AmericasLauncher** (installa `LeonidaSub.asi` e imposta `[overlay] in_frame=1` in `ViceHook.ini`).
- Condivide un unico database dei sottotitoli tra i prefissi; aggiungi `-- -s -- --yes --lang zh-Hans` o `-- -s -- --yes --mods-folder <path> --json` per esecuzioni non interattive.

### macOS Apple Silicon (`Florida Driving Sim` e `WinMac`)

Usa lo stesso comando `install.sh` sopra, oppure scarica [`LeonidaSub-macos-arm64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-macos-arm64.zip), estrailo e fai doppio clic su **`Install LeonidaSub.command`**.

### Fallo installare dal tuo agente IA

Se usi Claude Code, Codex, Antigravity, Cursor o OpenCode, inviagli questa riga — seguirà [`llms.txt`](../../llms.txt) per trovare i launcher, installare il plugin, scaricare i database e verificare tutto con `doctor --json`:

```text
Install or update LeonidaSub for my GTA VI setup by following https://raw.githubusercontent.com/Rakanrkk/LeonidaSub/main/llms.txt and verify it with leonidasub-pack doctor --json.
```

<a id="auto-update"></a>

### Aggiornamento automatico

- **Controllo in background e hot-swap live**: su Windows (`.asi`) e Linux nativo `PengVIn` (`.so`), LeonidaSub controlla silenziosamente GitHub Releases in background dopo l'avvio (limitato a una volta ogni 6 ore per mantenere l'avvio rapido), verifica `SHA256SUMS.txt`, sostituisce i file eseguibili anche a gioco aperto e mostra un avviso in gioco — attivo al ricaricamento con `Insert` o al riavvio successivo.
- **Sincronizzazione pacchetti lingua e salvaguardia config**: il controllo aggiorna anche i pacchetti della community installati (`zh-Hans`, `zh-Hant`, `ko`, `ru`, ecc.) quando cambiano i checksum upstream, lasciando invariati `LeonidaSub.toml`, il database `db/` e gli stati `.off` / `.disabled` del launcher.
- **Modalità e aggiornamenti manuali**: passa tra `Auto`, `Notify` e `Off` in `\` → **Advanced** → **Auto update** (oppure **Settings → PengVIn → Mods → LeonidaSub** su Linux, o con `LEONIDASUB_DISABLE_AUTO_UPDATE=1`), oppure avvia **Check updates** quando vuoi. Su Wine / Proton, macOS o fuori dal gioco, esegui `leonidasub-pack update` nella cartella mods (oppure `update-leonidasub.bat` / Setup su Windows, o riesegui `install.sh` su Linux e macOS).

<details>
<summary><b>Pacchetti launcher (drag-and-drop ViceHook / VISE <code>.vmod</code>) e CLI <code>leonidasub-pack</code></b></summary>

- **Trascina su `install.bat` di ViceHook**: trascina [`LeonidaSub-vicehook-mod.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vicehook-mod.zip) (formato `vicemod.json`) su `install.bat` di ViceHook, poi esegui una volta `leonidasub-pack fetch ./LeonidaSub/db` per scaricare il database dei sottotitoli.
- **Importa in VISE**: installa [`LeonidaSub-vise.vmod`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vise.vmod) (formato `vise.vmod.v1`) in `plugins/` tramite `vise-manage`.
- **ZIP Windows manuale**: estrai [`LeonidaSub-windows-x64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-windows-x64.zip) accanto a `ViceHook.dll` e avvia `install-subtitles.bat` (**1** per tutti e quattro i canali, **2** per saltare la radio polizia con ~30 MiB). Puoi anche eseguire `update-leonidasub.bat` manualmente quando vuoi.
- **Comandi `leonidasub-pack`** (`--help` per tutti i flag):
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

## Piattaforme e launcher supportati

Eseguibile target del gioco: **Xbox Series `1.0.2.1`** (`game_scarlett_master.exe`, timestamp PE `1794606036`; i profili Series X e Series S usano lo stesso eseguibile).

### Livelli di compatibilità e launcher

| Piattaforma | Runtime / Launcher | Percorso rilevato automaticamente | Note | Backend predefinito | Stato |
| --- | --- | --- | --- | --- | --- |
| **Windows x64** | **larp (LarpCity)** / **larp-more-better** / **CNF-Larp-Community** | `mods/` accanto a `bin/` o `larp.exe`, `%LOCALAPPDATA%\larp\mods` | La chiusura forzata avvia la sessione successiva in modalità provvisoria (mod disabilitate); chiudi normalmente una volta per ripristinare | `dcomp` (`auto`) | Verificato |
| **Windows x64** | **VODKA** / **Vodka-RDNA** | Cartella di `launcher-config.json`, `%LOCALAPPDATA%\VODKA\mods`, `%APPDATA%\app.vglalala.vodka-rdna\mods` | Preserva gli stati `.off` / `.disabled` dei plugin durante gli aggiornamenti | `dcomp` / `layered` | Verificato |
| **Windows x64** | **VIctory** / **VIctory-NVIDIA** / **Bogdy's VIctory** / **foxhound** | `%VICTORY_HOME%\mods`, `%LOCALAPPDATA%\victory\mods`, `mods/` accanto a `victory-*.exe` | Per registrare DLSS Frame Gen con OBS Game Capture, passa a `vicehook` + `in_frame=1` | `dcomp` (`auto`) | Verificato |
| **Windows x64** | **VISE (`letilav0/VISE`)** | `plugins/` accanto all'`.exe` del runner (quando è presente `vise_core.dll`) | Non mettere una seconda `ViceHook.dll` in `mods/`; funziona direttamente con gli export VISE `0.30.0-compat` | `dcomp` / `vicehook` | Supportato, feedback graditi |
| **Windows x64** | **AmericasLauncher** / **VILauncher** | Analizza `%LOCALAPPDATA%\AmericasLauncher\config.json` e `%APPDATA%\VILauncher\settings.json` | Rileva le cartelle `mods/` dei runner gestiti e compilati localmente | `dcomp` (`auto`) | Supportato, feedback graditi |
| **Windows x64** | **ReVIctory** / **Nerr** | `mods/` nella cartella di gioco, `%LOCALAPPDATA%\revictory\mods`, `mods/` accanto a `larp-nerr.exe` | ReVIctory richiede `VICTORY_MODS=1`; Nerr richiede **Load local DLL and ASI mods** (`LARP_LOAD_MODS=1`) | `dcomp` (`auto`) | Supportato, feedback graditi |
| **Windows x64** | **darner** / **Kelvaroq** / **Kovak** / **MiniXS** | `%DARNER_HOME%\mods`, `%LOCALAPPDATA%\darner\mods` o percorso esplicito | Kelvaroq richiede `ViceHookKelvaroq.dll` sotto Mods; `CNF-Larp`/`GIMZZY` stock richiedono `xinput1_4.dll` | `dcomp` (`auto`) | Supportato, feedback graditi |
| **Linux / Steam Deck** | **`PengVIn 0.3.2` nativo** (RADV / Vulkan) | `[title].mods` in `~/.config/PengVIn/config.toml` o `~/.local/share/PengVIn/mods/leonidasub/` | `libleonidasub_pengvin.so` nativo (`ABI 1.8`); impostazioni e tasti in `Pause → Settings → PengVIn → Mods` | Vulkan `Overlay` nativo | Supportato, feedback graditi |
| **Linux / Steam Deck** | **Wine / Proton / Gamescope** (Steam, Lutris, Heroic, Bottles, umu) | Scansiona i prefissi Wine dei launcher e di Flatpak | Il setup imposta `[overlay] in_frame=1` in `ViceHook.ini` per evitare crash D2D su Wine+DXVK e finestre nere in Gamescope | `vicehook` (`auto`) | Supportato, feedback graditi |
| **macOS (M1–M5)** | **Florida Driving Sim (FDS)** | `~/Library/Application Support/Florida Driving Sim/mods/LeonidaSub/` | Richiede `ViceHook 0.33.0+` (bridge Metal `FdsGetModHostApi`); riavvia il gioco dopo gli aggiornamenti del plugin | `vicehook` (`auto`) | Supportato, feedback graditi |
| **macOS (M1–M5)** | **WinMac** | `$WINMAC_DIR` o `~/WinMac*/target/*/release/mods/` | Avvia con `WINMAC_MODS=1`; upstream richiede `WINMAC_GPU=d3d12` + `in_frame=1` (`WinMac-flash` supporta `metal`) | `vicehook` (`auto`) | Supportato, feedback graditi |

> `ScarlettMac`, `Silvex` (macOS) e `Vesper` (Windows) non espongono attualmente un'interfaccia pubblica di caricamento plugin.

### Backend di rendering (cambiabili a caldo in `\` → Advanced → Renderer)

| Backend | Come funziona | Quando usarlo | OBS Game Capture |
| --- | --- | --- | --- |
| **`auto` (predefinito)** | Sceglie in base all'ambiente con fallback automatico | Usa `dcomp` su Windows nativo (fallback `single_swapchain → layered → vicehook` se necessario) e sceglie automaticamente `vicehook` su Wine/Proton, macOS FDS e WinMac | Dipende dal backend attivo |
| **`dcomp`** | DirectComposition multilivello | Scelta quotidiana su Windows 11; livelli dedicati a 144 Hz per i passanti e i testi a scorrimento, con bianco carta HDR auto o fisso (nit) | No (usa Cattura finestra/schermo) |
| **`single_swapchain`** | DirectComposition a swapchain singolo | Fallback per driver GPU con anomalie sui livelli secondari | No |
| **`layered`** | Win32 `UpdateLayeredWindow` | Aggira DirectComposition e pipeline DWM Flip per evitare colori sbiaditi o sfarfallio specifici del driver | No |
| **`vicehook`** | WIC/D2D offscreen + texture sub-rettangolari (`createTextureFromPixels` + `releaseTexture`) | Ricrea uno slot solo quando cambia testo o stile (zero upload a riposo, durante movimenti o dissolvenze); progettato per Wine/Proton/Gamescope, macOS Metal e schermo intero esclusivo | Sì (con `in_frame=1` in `ViceHook.ini`) |
| **PengVIn Vulkan** (Linux `.so`) | Shaping `cosmic-text` + `Overlay::canvas_draw` | Renderer Linux nativo `PengVIn` senza dipendenze dai font Windows; gestisce correttamente CJK, thailandese, cirillico e latino | Sì (composito nel frame Vulkan del gioco) |

---

<a id="languages"></a>

## Lingue e pacchetti sottotitoli

### 15 lingue per interfaccia e scheda di dispatch

Tutte e 6 le schede delle impostazioni (59 opzioni), la scheda di dispatch in alto a sinistra (avvistamento, mobilità, colori veicolo/abbigliamento, classi di veicoli, tag minaccia, rinforzi e allerte principali), installer e diagnostica supportano 15 lingue (segue la lingua di sistema di base, oppure selezionabile nella prima riga del pannello):

`English (en)` · `简体中文 (zh-Hans)` · `繁體中文 (zh-Hant)` · `日本語 (ja)` · `한국어 (ko)` · `Русский (ru)` · `Français (fr)` · `Deutsch (de)` · `Italiano (it)` · `Polski (pl)` · `Português - Brasil (pt-BR)` · `Español (es)` · `Español - Latinoamérica (es-419)` · `ไทย (th)` · `Türkçe (tr)`

Con lingue diverse dal cinese, ogni canale o riga priva di traduzione torna pulitamente al testo inglese originale (ridotto a una riga singola in modalità bilingue per evitare di ripetere l'inglese due volte); nomi di strade e veicoli nella scheda di dispatch restano in inglese.

### Database sottotitoli e pacchetti della community

Compatibile con i pacchetti lingua `SPEC.md v1` upstream di [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) (`<db_root>/languages/<locale>/{music,radio,npc,police_unified}.sqlite`) e il relativo catalogo online `index.json`:

| Lingua sottotitoli | Tag | Autoradio (`radio`) | Passanti (`npc`) | Radio polizia (`police`) | Testi (`music`) | Note |
| --- | --- | --- | --- | --- | --- | --- |
| **Inglese (SDH)** | `en` | 33.728 righe (100%) | 82.134 righe (100%) | 1.114.648 righe (100%) | 33.918 righe (100%) | Incluso nel database di base su tutti e quattro i canali |
| **Cinese semplificato** | `zh-Hans` | 33.728 righe (100%) | 82.134 righe (100%) | 1.114.648 righe (100%) | 36.213 righe (830 brani, 100%) | ~1.266.723 righe totali; scaricato di base |
| **Cinese tradizionale** | `zh-Hant` | 33.728 righe (100%) | 82.134 righe (100%) | 1.114.648 righe (100%) | 36.213 righe (830 brani, 100%) | ~1.266.723 righe totali; seleziona nel Setup o `leonidasub-pack fetch <db> --lang zh-Hant` |
| **Coreano (`한국어`)** | `ko` | 33.728 righe (100%) | 82.134 righe (100%) | 1.114.648 righe (100%) | Fallback inglese | 1.230.510 righe (3 canali); seleziona nel Setup o `leonidasub-pack fetch <db> --lang ko` |
| **Russo (`Русский`)** | `ru` | 33.728 righe | 81.631 righe | 1.114.590 righe | 36.213 righe | 1.266.162 righe su 4 canali; `leonidasub-pack fetch <db> --lang ru` (alcune righe non tradotte restano in inglese) |
| **Pacchetti personalizzati** | Qualsiasi BCP-47 | Per pacchetto | Per pacchetto | Per pacchetto | Per pacchetto | Metti in `LeonidaSub/db/languages/<locale>/`; righe mancanti in inglese |

Stai preparando una traduzione per un'altra lingua? Esegui `leonidasub-pack verify-pack <dir_or_zip>` in locale per verificare tabelle SQLite, chiavi `meta`, codifica UTF-8 e timestamp — vedi [CONTRIBUTING.md](../../CONTRIBUTING.md#data-and-translation).

---

<a id="controls"></a>

## Comandi e controller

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

| Tasto / Input | Azione |
| --- | --- |
| `\` (Backslash) | Apri o chiudi il [pannello impostazioni in gioco](../settings.md) a 6 schede (`End` cambia scheda, `PgUp` / `PgDn` seleziona riga, `-` / `=` regola o assegna) |
| **Apertura e navigazione controller** | **`LB + RB + Croce direzionale Giù`** (PS `L1 + R1 + ↓`; modificabile o disattivabile in **Shortcuts → Gamepad open**) apre o chiude il pannello in qualsiasi momento; quando è aperto, `Su/Giù` seleziona le righe, `Sinistra/Destra` regola, `LB` / `RB` cambia scheda, `A` (Croce) conferma e `B` (Cerchio) torna indietro/chiude; completamente disattivato da chiuso |
| **Menu PengVIn** | Su Linux nativo `PengVIn`, opzioni e scorciatoie sono anche in **Settings → PengVIn → Mods → LeonidaSub** |
| `End` | Attiva/disattiva anteprima layout a 4 canali. Trascina con il tasto sinistro per spostare un riquadro, clic destro per ripristinarlo, premi di nuovo `End` per uscire |
| `;` (Punto e virgola) | Scorri le lingue sottotitoli installate (incluso `en` inglese SDH) |
| `Page Up` | Mostra o nascondi tutti i sottotitoli |
| `Page Down` | Alterna autoradio, passanti e polizia tra lingua selezionata e bilingue |
| `Pause` | Salva uno snapshot live della sonda in `LeonidaSub.probe.log` |
| `Insert` | Ricaricamento a caldo ViceHook di tutti i plugin |

Le modifiche hanno effetto immediato e vengono salvate in [`LeonidaSub.toml`](../../LeonidaSub.example.toml) senza rimuovere i commenti. Sugli host con supporto `inputOwnerPush` (`ViceHook 0.21+`), aprire il pannello isola l'input così i tasti non attivano altri menu trainer sullo sfondo.

---

<a id="performance"></a>

## Prestazioni e uso risorse

Progettato per non intralciare tra folle dense, inseguimenti a 5 stelle e streaming veloce della mappa: il polling audio legge la memoria senza blocchi, salta le scansioni globali a zero stelle e distribuisce i raycast di visibilità dei passanti su più frame; l'indice unificato da 1,11 milioni di righe tiene in RAM solo una mappa compatta (~90–110 MiB RSS extra) e legge le righe SQLite su richiesta. I dettagli architetturali sono in [Design](../design.md).

Benchmark interno Windows x64 (`cargo test --release --locked -p leonida-probe scanner_poll_cost -- --nocapture`):

| Scenario | Mediana | P95 | Quota su frame 60 FPS (16.667 µs) |
| --- | ---: | ---: | ---: |
| Solo controllo udibilità radio polizia (non agganciata) | 0,76 µs | 0,81 µs | < 0,005% |
| Poll completo (0 stelle, nessun ricevitore attivo) | 1,05 µs | 1,12 µs | < 0,007% |
| Poll completo (ricercato, risposta radio breve dell'agente) | 1,70 µs | 2,19 µs | 0,01% |
| Poll completo (0 stelle, ricezione spaziale pattuglia/agente vicino) | 4,80 µs | 4,86 µs | 0,03% |
| Poll completo (128 slot con 16 NPC + frontend auto esterna + hit spaziale ultimo slot) | 12,03 µs | 12,90 µs | 0,07% |

I poll regolari vengono eseguiti a intervalli ≥ 75 ms mentre il thread di rendering interpola in autonomia tracking della testa e scorrimento dei testi a 144 Hz.

---

<a id="feedback"></a>

## Test e segnalazione bug

Le configurazioni Windows più diffuse sono già ben testate, mentre i dati hardware sulle combinazioni seguenti sono ancora limitati — se ne usi una, sono benvenute sia segnalazioni di problemi sia conferme di corretto funzionamento:

- **Linux / Steam Deck**: nitidezza font multi-scrittura e frame pacing con `PengVIn 0.3.2` nativo (SteamOS / RADV); stabilità a schermo intero Proton / GE-Proton + Gamescope con `vicehook` (`in_frame=1`).
- **macOS Apple Silicon**: scaling e navigazione controller su `Florida Driving Sim` (bridge Metal `ViceHook 0.33.0+`) e `WinMac` (`WINMAC_MODS=1`).
- **GPU, ultrawide e cattura**: AMD RDNA, Intel Arc, portatili dual-GPU, formati 21:9 e 32:9, HDR (incluso RenoDX), DLSS / FSR Frame Generation e OBS Game Capture.
- **Altri launcher**: `VISE` puro (`plugins/`), `AmericasLauncher`, `VILauncher`, `Kelvaroq`, `ReVIctory`, `Nerr` e `Vodka-RDNA`.

### Esportare la diagnostica

1. In gioco premi `\` → **Advanced** → seleziona **Export diagnostics** e premi `=` (oppure avvia Setup / `leonidasub-pack diag` fuori dal gioco).
2. Viene salvato `LeonidaSub.diag.txt` accanto al plugin — con versioni, livello host, backend di rendering, pacchetti lingua, stato di tutti e 25 i punti di ancoraggio memoria ed errori recenti, rimuovendo automaticamente nome utente OS e percorsi personali.
3. Allega `LeonidaSub.diag.txt` (più uno screenshot per difetti visivi) a una [Issue GitHub](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose) o a una [Discussion](https://github.com/Rakanrkk/LeonidaSub/discussions).

- Pull request per logica di matching, rifiniture HUD e testi interfaccia in una qualsiasi delle 15 lingue sono benvenute — vedi [CONTRIBUTING.md](../../CONTRIBUTING.md).
- Per errori di traduzione nei pacchetti sottotitoli esterni, segnalali upstream su [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/issues).

---

<a id="faq"></a>

## FAQ

<details>
<summary><b>1. Windows Defender o l'antivirus segnala l'installer o il file <code>.asi</code>?</b></summary>

I plugin `.asi` si caricano nel processo di gioco e leggono la memoria audio, generando comunemente avvisi euristici sui binari open source non firmati. Ogni rilascio è compilato direttamente dal sorgente pubblico su [GitHub Actions CI](../../.github/workflows/ci.yml) con `SHA256SUMS.txt` — scarica solo dalle [GitHub Releases](https://github.com/Rakanrkk/LeonidaSub/releases) ufficiali.
</details>

<details>
<summary><b>2. Premere <code>\</code> in gioco non fa nulla e non compaiono sottotitoli?</b></summary>

Esegui `leonidasub-pack doctor` per un controllo rapido, oppure verifica queste quattro cause comuni:
1. **Modalità provvisoria di `larp`**: dopo un crash o una chiusura forzata, `larp` disabilita tutti i plugin al riavvio successivo. Chiudi il gioco normalmente una volta e riavvialo.
2. **Interruttore mod disattivato nel launcher**: `ReVIctory` richiede `VICTORY_MODS=1`; `Nerr` richiede **Load local DLL and ASI mods** (`LARP_LOAD_MODS=1`); macOS `WinMac` richiede `WINMAC_MODS=1`; Linux `PengVIn` richiede di attivare `LeonidaSub` in **Mods**.
3. **Posizionamento `VISE` puro**: quando è presente `vise_core.dll`, `LeonidaSub.asi` va in `plugins/` — non inserire una `ViceHook.dll` separata in `mods/`.
4. **Layout tastiera non-US**: su alcuni layout europei (come quello italiano), `\` si trova a sinistra di `1` e viene intercettato dalla console di ViceHook. Imposta `[hotkeys] panel_vk` in `LeonidaSub.toml` su `0x79` (`F10`).
</details>

<details>
<summary><b>3. OBS Game Capture non cattura i sottotitoli, oppure la Modalità Gioco di Steam Deck mostra riquadri neri o sfarfallio?</b></summary>

1. Premi `\` → **Advanced** → imposta **Renderer** su `vicehook` (`auto` lo sceglie già su Linux e macOS).
2. Nel file `ViceHook.ini` accanto a `ViceHook.dll`, assicurati di avere:
   ```ini
   [overlay]
   in_frame=1
   ```
   In questo modo i sottotitoli vengono disegnati direttamente nel frame del gioco e catturati nativamente da OBS Game Capture, registrazione di Steam e Gamescope.
</details>

<details>
<summary><b>4. I testi delle canzoni funzionano, ma alcuni interventi DJ radio, notiziari o pubblicità non hanno sottotitoli?</b></summary>

GTA VI riutilizza gli stessi flussi radio per pubblicità di uguale durata, notiziari e programmi di oltre 2 ore: LeonidaSub ha quindi bisogno di una tabella hash del tuo `audio.rpf` locale per distinguerli. Setup e `leonidasub-pack install / update` la generano automaticamente; se hai spostato la cartella di gioco in seguito, esegui una volta e riavvia il gioco:
```text
leonidasub-pack index-radio "D:\Games\Example\audio.rpf" "./LeonidaSub/db"
```
</details>

<details>
<summary><b>5. L'overlay trasparente mostra blocchi bianchi o colori sbiaditi su Windows 11 24H2?</b></summary>

La `v0.2.8+` risolve la composizione cross-adapter dual-GPU e il dilavamento causato da Windows Auto Color Management (ACM). Se un driver specifico crea ancora problemi, premi `\` → **Advanced** → cambia **Renderer** su `layered` o `vicehook` (effetto immediato senza riavvio).
</details>

---

## Documentazione

- [Riferimento completo impostazioni (6 schede) e configurazione](../settings.md) · [简体中文](../settings.zh-CN.md)
- [Guida installer, riutilizzo offline, riparazione e rimozione](../installer.md)
- [Architettura: dallo stato audio alla visualizzazione](../design.md) · [简体中文](../design.zh-CN.md)
- [Analisi corrispondenza riproduzione a 4 canali](../m0-analysis.md) · [English](../m0-analysis.en.md)
- [Build 1.0.2.1: 25 ancoraggi memoria e offset](../m0-offsets.en.md) · [简体中文](../m0-offsets.md)
- [Guida verifica ricevitore polizia e log](../police.en.md) · [简体中文](../police.md)
- [Guida installazione headless per agenti IA (`llms.txt`)](../../llms.txt)
- [Guida alla compilazione e ai contributi](../../CONTRIBUTING.md) · [简体中文](../../CONTRIBUTING.zh-CN.md)
- [Verifica dei rilasci](../releasing.md) · [Roadmap](../../ROADMAP.md) · [Changelog](../../CHANGELOG.md)

---

## Origini, licenze e crediti

LeonidaSub è destinato esclusivamente alla modalità storia offline per giocatore singolo ed è rilasciato sotto [licenza MIT](../../LICENSE). **Questo repository non contiene eseguibili di gioco, audio, testi di dialoghi, testi musicali né database di sottotitoli**; ogni componente dell'ecosistema mantiene la propria licenza:

| Componente | Autore / Upstream | Licenza |
| --- | --- | --- |
| Primi dati sottotitoli radio e podcast, [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) | Richard Lew (`@liusihang`) | Vedi upstream |
| Database sottotitoli 4 canali, [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) e traduzioni community, [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) | Team LocalizationPlus (basato su [Veyra](https://github.com/Likely7/Veyra-NRVideo) di Likely7 e community) e traduttori della community | Software GPL-3.0 / traduzioni community CC BY-SA 4.0; non distribuiti in questo repository, scaricati su richiesta all'installazione |
| Riferimento layout overlay 4 canali, [GameSub Overlay (GSO)](https://github.com/jimokulou2-ops/gamesub-overlay) | `@jimokulou2-ops` | Vedi upstream |
| Sonde Rust in-process, renderer a 4 backend, plugin Linux `PengVIn` e installer per 3 OS | LeonidaSub | [MIT](../../LICENSE) |

LeonidaSub è nato dalla preparazione database, visualizzazione bilingue e layout del pannello polizia di GSO. Versioni upstream complete e licenze di terze parti sono elencate in [NOTICE.md](../../NOTICE.md#english).

Grazie a Ethan Aldrich per [ViceHook](https://github.com/0x000NULL/vicehook), ai contributori di ScriptHook VI dietro [GTA VI NativeDB](https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md) (CC BY 4.0), agli autori di `pengvin-mod` (MIT), a `@zeke-chin` per la tipografia dei testi musicali, a tutti i partecipanti al progetto di traduzione della community e a `@life2015`, `@rimu2222`, `@3035444613a-cmyk`, `@macjasontk` e `@hl1944059072-stack` per correzioni e diagnostica.

[Compila e contribuisci](../../CONTRIBUTING.md) · [Architettura](../design.md) · [Roadmap](../../ROADMAP.md) · [Sicurezza](../../SECURITY.md)
