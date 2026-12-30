<div align="center">

<img src="../assets/cover.svg" alt="LeonidaSub" width="100%">

<br/>

<a href="../../README.md">English</a> &nbsp;&middot;&nbsp;
<a href="../../README.zh-CN.md">简体中文</a> &nbsp;&middot;&nbsp;
<a href="README.zh-Hant.md">繁體中文</a> &nbsp;&middot;&nbsp;
<a href="README.ja.md">日本語</a> &nbsp;&middot;&nbsp;
<a href="README.ko.md">한국어</a> &nbsp;&middot;&nbsp;
<a href="README.ru.md">Русский</a> &nbsp;&middot;&nbsp;
<b>Français</b> &nbsp;&middot;&nbsp;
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

<a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe"><b>Télécharger l'installeur Windows</b></a> &nbsp;&middot;&nbsp;
<a href="#install">Installation</a> &nbsp;&middot;&nbsp;
<a href="#auto-update">Mise à jour auto</a> &nbsp;&middot;&nbsp;
<a href="#supported-platforms">Plateformes</a> &nbsp;&middot;&nbsp;
<a href="#languages">Langues</a> &nbsp;&middot;&nbsp;
<a href="#controls">Commandes</a> &nbsp;&middot;&nbsp;
<a href="#performance">Performances</a> &nbsp;&middot;&nbsp;
<a href="#feedback">Retours</a> &nbsp;&middot;&nbsp;
<a href="#faq">FAQ</a>

</div>

---

> **[v1.2.3](https://github.com/Rakanrkk/LeonidaSub/releases/tag/v1.2.3)** — corrige le scintillement `DComp` avec DLSS 5 Frame Generation pendant les pauses radio/police et les plantages `vicehook` / `single_swapchain` / `layered` sur les lanceurs natifs (secours WARP `layered`, bascule directe `DComp <-> SingleSwapchain`, libération différée des textures et contournement de `presentRegister` sous DLSS FG), ainsi que la stabilité des sous-titres aériens avec tri stable à 24 cm, la continuité en pause de `GET_GAME_TIMER` et la détection des lanceurs natifs. [Options de disposition](../settings.md#layout)

Par défaut, GTA VI ne sous-titre que les dialogues de l'histoire principale et les cinématiques — les animateurs radio et bulletins d'info, des centaines de paroles de chansons, les discussions de rue croisées en marchant et les communications radio de la police pendant les poursuites restent sans sous-titres.

**LeonidaSub** lit directement l'état audio actif et la position des interlocuteurs dans le processus du jeu pour afficher en temps réel les sous-titres des quatre canaux, accompagnés d'une fiche de dispatch police compacte en haut à gauche. Compatible **Windows x64**, **Linux / Steam Deck** (plugin natif `PengVIn` `.so` et Wine / Proton) et **macOS Apple Silicon** (solo hors ligne uniquement, build cible `1.0.2.1`, horodatage PE `1794606036`).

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

| Canal | Comportement |
| --- | --- |
| **Piétons au-dessus de la tête** | Suit fluidement la tête de chaque interlocuteur à 144 Hz avec réduction et fondu selon la distance ; décale les conversations superposées pour dégager le réticule et les dialogues natifs, et peut se masquer derrière les murs |
| **Radio de voiture** | Affiche les interventions DJ, infos, talk-shows et pubs centrés au-dessus des dialogues natifs ; s'appuie sur un index local `audio.rpf` pour distinguer les pubs de même durée et les émissions de plus de 2 heures |
| **Radio police + fiche de dispatch** | Centrée sous les dialogues natifs. Par défaut, n'apparaît que lors d'une poursuite active, d'une recherche (étoiles clignotantes), ou à zéro étoile dans un véhicule de police / à portée d'une patrouille ou d'un agent — silencieuse en intérieur et dans les rues ordinaires. La fiche en haut à gauche résume l'état de repérage, le véhicule, la tenue des suspects et les renforts, puis s'efface automatiquement à la perte des étoiles |
| **Paroles défilantes** | Met en surbrillance la ligne chantée sur la droite de l'écran avec défilement fluide ; prend en charge les modes original, traduit ou bilingue, plus une fiche titre/artiste optionnelle |

Les sous-titres se masquent automatiquement en pause, lors d'un Alt+Tab ou en cinématique, et restent visibles en mode caméra cinématique.

---

<a id="install"></a>

## Installation et mise à jour automatique

### Installeur Windows

1. Installez [ViceHook](https://github.com/0x000NULL/vicehook) (ou [VISE](https://github.com/letilav0/VISE)), fermez le jeu et lancez [**LeonidaSub-Setup-windows-x64.exe**](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe) ([SHA-256 et notes de version](https://github.com/Rakanrkk/LeonidaSub/releases/latest)).
2. L'installeur détecte automatiquement vos lanceurs et votre dossier `mods/` (`plugins/` pour VISE pur). Choisissez la langue des sous-titres et cliquez sur **Install** : il réutilise toute base existante ou en télécharge et vérifie une (~165 Mio téléchargés, ~3 Gio décompressés), récupère le pack communautaire sélectionné et indexe le `audio.rpf` local.
3. En jeu, appuyez sur `End` pour prévisualiser les quatre zones (appuyez à nouveau pour fermer) et sur `\` pour ouvrir le panneau de paramètres à 6 onglets (59 options).

> **Hors ligne et connexions instables** : sur une connexion instable, placez les ZIP de sous-titres amont à côté de l'installeur avec leurs noms d'origine ; il réutilisera les données locales et ne téléchargera que les segments manquants ([guide](../installer.md#slow-or-interrupted-connections)).

### Linux / Steam Deck (`PengVIn` natif et Wine / Proton)

Les outils et le plugin Linux natifs sont testés sur Ubuntu 24.04 (glibc 2.39). Si la v1.0.1 échoue avec une erreur `GLIBC_2.43`, relancez l'installeur pour mettre à jour sur place.

Exécutez une seule commande dans le terminal (vérifie `SHA256SUMS.txt` et lance l'installeur Linux natif — aucun Wine requis pour l'installation) :

```bash
curl -fsSL https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/install.sh | sh
```

- Détecte **`PengVIn 0.3.2`** natif (`~/.config/PengVIn/config.toml` → installe `leonidasub/mod.toml` + `libleonidasub_pengvin.so` et active `.pengvin/state.toml`) ainsi que les préfixes Wine **Steam Proton, Flatpak, Lutris, Heroic, Bottles, umu et AmericasLauncher** (installe `LeonidaSub.asi` et définit `[overlay] in_frame=1` dans `ViceHook.ini`).
- Partage une seule base de sous-titres entre tous les préfixes ; ajoutez `-- -s -- --yes --lang zh-Hans` ou `-- -s -- --yes --mods-folder <path> --json` pour un déploiement non interactif.

### macOS Apple Silicon (`Florida Driving Sim` et `WinMac`)

Lancez la même commande `install.sh` ci-dessus, ou téléchargez [`LeonidaSub-macos-arm64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-macos-arm64.zip), extrayez-le et double-cliquez sur **`Install LeonidaSub.command`**.

### Installation par un agent IA de code

Si vous utilisez Claude Code, Codex, Antigravity, Cursor ou OpenCode, envoyez-lui cette ligne — il suivra [`llms.txt`](../../llms.txt) pour détecter vos lanceurs, installer le plugin, récupérer les bases et tout vérifier avec `doctor --json` :

```text
Install or update LeonidaSub for my GTA VI setup by following https://raw.githubusercontent.com/Rakanrkk/LeonidaSub/main/llms.txt and verify it with leonidasub-pack doctor --json.
```

<a id="auto-update"></a>

### Mise à jour automatique

- **Vérification en arrière-plan et remplacement à chaud** : sur Windows (`.asi`) et Linux natif `PengVIn` (`.so`), LeonidaSub vérifie discrètement GitHub Releases en arrière-plan après le lancement (limité à une fois toutes les 6 heures pour garder un démarrage rapide), vérifie `SHA256SUMS.txt`, remplace les binaires sur place même jeu ouvert et affiche une notification en jeu — actif au rechargement via `Insert` ou au lancement suivant.
- **Synchro des packs de langue et préservation de la config** : la vérification met aussi à jour les packs communautaires installés (`zh-Hans`, `zh-Hant`, `ko`, `ru`, etc.) dès que leurs sommes de contrôle amont changent, sans toucher à `LeonidaSub.toml`, à la base `db/` ni aux états `.off` / `.disabled` du lanceur.
- **Modes et mise à jour manuelle** : choisissez `Auto`, `Notify` ou `Off` dans `\` → **Advanced** → **Auto update** (ou **Settings → PengVIn → Mods → LeonidaSub** sous Linux, ou via `LEONIDASUB_DISABLE_AUTO_UPDATE=1`), ou lancez **Check updates** à tout moment. Sous Wine / Proton, macOS ou hors du jeu, exécutez `leonidasub-pack update` dans votre dossier de mods (ou `update-leonidasub.bat` / l'installeur sous Windows, ou relancez `install.sh` sous Linux et macOS).

<details>
<summary><b>Paquets lanceur (glisser-déposer ViceHook / VISE <code>.vmod</code>) et CLI <code>leonidasub-pack</code></b></summary>

- **Glisser sur `install.bat` de ViceHook** : déposez [`LeonidaSub-vicehook-mod.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vicehook-mod.zip) (format `vicemod.json`) sur `install.bat` de ViceHook, puis lancez une fois `leonidasub-pack fetch ./LeonidaSub/db` pour récupérer la base de sous-titres.
- **Importer dans VISE** : installez [`LeonidaSub-vise.vmod`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vise.vmod) (format `vise.vmod.v1`) dans `plugins/` via `vise-manage`.
- **ZIP Windows manuel** : extrayez [`LeonidaSub-windows-x64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-windows-x64.zip) à côté de `ViceHook.dll` et lancez `install-subtitles.bat` (**1** pour les quatre canaux, **2** pour ignorer la radio police à ~30 Mio). Vous pouvez aussi lancer `update-leonidasub.bat` manuellement à tout moment.
- **Commandes `leonidasub-pack`** (`--help` pour toutes les options) :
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

## Plateformes et lanceurs pris en charge

Exécutable cible du jeu : **Xbox Series `1.0.2.1`** (`game_scarlett_master.exe`, horodatage PE `1794606036` ; les profils Series X et Series S utilisent le même exécutable).

### Couches de compatibilité et lanceurs

| Plateforme | Runtime / Lanceur | Chemin détecté automatiquement | Notes | Backend par défaut | Statut |
| --- | --- | --- | --- | --- | --- |
| **Windows x64** | **larp (LarpCity)** / **larp-more-better** / **CNF-Larp-Community** | `mods/` à côté de `bin/` ou `larp.exe`, `%LOCALAPPDATA%\larp\mods` | Un arrêt forcé lance la session suivante en mode sans échec (mods désactivés) ; fermez normalement une fois pour rétablir | `dcomp` (`auto`) | Vérifié |
| **Windows x64** | **VODKA** / **Vodka-RDNA** | Dossier de `launcher-config.json`, `%LOCALAPPDATA%\VODKA\mods`, `%APPDATA%\app.vglalala.vodka-rdna\mods` | Préserve les états `.off` / `.disabled` des plugins lors des mises à jour | `dcomp` / `layered` | Vérifié |
| **Windows x64** | **VIctory** / **VIctory-NVIDIA** / **Bogdy's VIctory** / **foxhound** | `%VICTORY_HOME%\mods`, `%LOCALAPPDATA%\victory\mods`, `mods/` à côté de `victory-*.exe` | Pour capturer DLSS Frame Gen via OBS Game Capture, passez sur `vicehook` + `in_frame=1` | `dcomp` (`auto`) | Vérifié |
| **Windows x64** | **VISE (`letilav0/VISE`)** | `plugins/` à côté de l'`.exe` du runner (si `vise_core.dll` est présent) | Ne placez pas de second `ViceHook.dll` dans `mods/` ; fonctionne directement avec les exports VISE `0.30.0-compat` | `dcomp` / `vicehook` | Pris en charge, retours bienvenus |
| **Windows x64** | **AmericasLauncher** / **VILauncher** | Analyse `%LOCALAPPDATA%\AmericasLauncher\config.json` et `%APPDATA%\VILauncher\settings.json` | Détecte les dossiers `mods/` des runners gérés et compilés localement | `dcomp` (`auto`) | Pris en charge, retours bienvenus |
| **Windows x64** | **ReVIctory** / **Nerr** | `mods/` du dossier du jeu, `%LOCALAPPDATA%\revictory\mods`, `mods/` à côté de `larp-nerr.exe` | ReVIctory requiert `VICTORY_MODS=1` ; Nerr requiert **Load local DLL and ASI mods** (`LARP_LOAD_MODS=1`) | `dcomp` (`auto`) | Pris en charge, retours bienvenus |
| **Windows x64** | **darner** / **Kelvaroq** / **Kovak** / **MiniXS** | `%DARNER_HOME%\mods`, `%LOCALAPPDATA%\darner\mods` ou chemin explicite | Kelvaroq requiert l'ajout de `ViceHookKelvaroq.dll` dans Mods ; `CNF-Larp`/`GIMZZY` d'origine requièrent `xinput1_4.dll` | `dcomp` (`auto`) | Pris en charge, retours bienvenus |
| **Linux / Steam Deck** | **`PengVIn 0.3.2` natif** (RADV / Vulkan) | `[title].mods` dans `~/.config/PengVIn/config.toml` ou `~/.local/share/PengVIn/mods/leonidasub/` | `libleonidasub_pengvin.so` natif (`ABI 1.8`) ; options et raccourcis dans `Pause → Settings → PengVIn → Mods` | Vulkan `Overlay` natif | Pris en charge, retours bienvenus |
| **Linux / Steam Deck** | **Wine / Proton / Gamescope** (Steam, Lutris, Heroic, Bottles, umu) | Analyse les préfixes Wine du lanceur et Flatpak | L'installeur définit `[overlay] in_frame=1` dans `ViceHook.ini` pour éviter les plantages D2D sous Wine+DXVK et les fenêtres noires Gamescope | `vicehook` (`auto`) | Pris en charge, retours bienvenus |
| **macOS (M1–M5)** | **Florida Driving Sim (FDS)** | `~/Library/Application Support/Florida Driving Sim/mods/LeonidaSub/` | Requiert `ViceHook 0.33.0+` (pont Metal `FdsGetModHostApi`) ; redémarrez le jeu après une mise à jour du plugin | `vicehook` (`auto`) | Pris en charge, retours bienvenus |
| **macOS (M1–M5)** | **WinMac** | `$WINMAC_DIR` ou `~/WinMac*/target/*/release/mods/` | Lancer avec `WINMAC_MODS=1` ; l'amont requiert `WINMAC_GPU=d3d12` + `in_frame=1` (`WinMac-flash` gère `metal`) | `vicehook` (`auto`) | Pris en charge, retours bienvenus |

> `ScarlettMac`, `Silvex` (macOS) et `Vesper` (Windows) n'exposent pas actuellement d'interface publique de chargement de plugins.

### Backends de rendu (changeables à chaud dans `\` → Advanced → Renderer)

| Backend | Fonctionnement | Quand l'utiliser | OBS Game Capture |
| --- | --- | --- | --- |
| **`auto` (défaut)** | Sélection selon l'environnement avec repli automatique | Utilise `dcomp` sous Windows natif (repli `single_swapchain → layered → vicehook` si besoin) et choisit automatiquement `vicehook` sous Wine/Proton, macOS FDS et WinMac | Selon le backend actif |
| **`dcomp`** | DirectComposition multicouche | Choix recommandé sous Windows 11 ; couches dédiées à 144 Hz pour les piétons et paroles défilantes, avec blanc papier HDR auto ou fixe (nits) | Non (utiliser Capture de fenêtre/écran) |
| **`single_swapchain`** | DirectComposition à swapchain unique | Repli pour les pilotes GPU présentant des anomalies de sous-couches | Non |
| **`layered`** | Win32 `UpdateLayeredWindow` | Contourne DirectComposition et le pipeline DWM Flip pour éviter le délavage ou le scintillement liés à certains pilotes | Non |
| **`vicehook`** | WIC/D2D hors écran + textures sous-rectangulaires (`createTextureFromPixels` + `releaseTexture`) | Recrée un emplacement uniquement quand le texte ou le style change (zéro upload au repos, en mouvement ou en fondu) ; conçu pour Wine/Proton/Gamescope, macOS Metal et le plein écran exclusif | Oui (si `in_frame=1` dans `ViceHook.ini`) |
| **PengVIn Vulkan** (Linux `.so`) | Mise en forme `cosmic-text` + `Overlay::canvas_draw` | Moteur Linux natif `PengVIn` sans dépendance aux polices Windows ; gère proprement les écritures CJK, thaï, cyrillique et latine | Oui (composité dans l'image Vulkan du jeu) |

---

<a id="languages"></a>

## Langues et packs de sous-titres

### 15 langues d'interface et de fiche de dispatch

Les 6 onglets de paramètres (59 options), la fiche de dispatch en haut à gauche (repérage, mode de déplacement, couleurs véhicule/tenue, classes de véhicules, menaces, renforts et alertes majeures), l'installeur et les diagnostics gèrent 15 langues (langue du système par défaut, sélectionnable sur la première ligne du panneau) :

`English (en)` · `简体中文 (zh-Hans)` · `繁體中文 (zh-Hant)` · `日本語 (ja)` · `한국어 (ko)` · `Русский (ru)` · `Français (fr)` · `Deutsch (de)` · `Italiano (it)` · `Polski (pl)` · `Português - Brasil (pt-BR)` · `Español (es)` · `Español - Latinoamérica (es-419)` · `ไทย (th)` · `Türkçe (tr)`

Dans les langues autres que le chinois, tout canal ou ligne sans traduction bascule sur l'anglais d'origine (replié sur une seule ligne en mode bilingue pour éviter de dupliquer l'anglais), et les noms de rues et de véhicules sur la fiche de dispatch restent en anglais.

### Bases de sous-titres et packs communautaires

Compatible avec les packs de langue `SPEC.md v1` du projet amont [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) (`<db_root>/languages/<locale>/{music,radio,npc,police_unified}.sqlite`) et son catalogue en ligne `index.json` :

| Langue des sous-titres | Balise | Radio voiture (`radio`) | Piétons (`npc`) | Radio police (`police`) | Paroles (`music`) | Notes |
| --- | --- | --- | --- | --- | --- | --- |
| **Anglais (SDH)** | `en` | 33 728 répliques (100 %) | 82 134 répliques (100 %) | 1 114 648 répliques (100 %) | 33 918 répliques (100 %) | Inclus dans la base de base sur les quatre canaux |
| **Chinois simplifié** | `zh-Hans` | 33 728 répliques (100 %) | 82 134 répliques (100 %) | 1 114 648 répliques (100 %) | 36 213 répliques (830 titres, 100 %) | ~1 266 723 répliques au total ; téléchargé par défaut |
| **Chinois traditionnel** | `zh-Hant` | 33 728 répliques (100 %) | 82 134 répliques (100 %) | 1 114 648 répliques (100 %) | 36 213 répliques (830 titres, 100 %) | ~1 266 723 répliques au total ; sélectionner dans l'installeur ou `leonidasub-pack fetch <db> --lang zh-Hant` |
| **Coréen (`한국어`)** | `ko` | 33 728 répliques (100 %) | 82 134 répliques (100 %) | 1 114 648 répliques (100 %) | Repli en anglais | 1 230 510 répliques (3 canaux) ; sélectionner dans l'installeur ou `leonidasub-pack fetch <db> --lang ko` |
| **Russe (`Русский`)** | `ru` | 33 728 répliques | 81 631 répliques | 1 114 590 répliques | 36 213 répliques | 1 266 162 répliques sur 4 canaux ; `leonidasub-pack fetch <db> --lang ru` (rares lignes non traduites en anglais) |
| **Packs personnalisés** | Tout BCP-47 | Selon le pack | Selon le pack | Selon le pack | Selon le pack | Déposer dans `LeonidaSub/db/languages/<locale>/` ; lignes manquantes en anglais |

Vous créez un pack pour une autre langue ? Exécutez `leonidasub-pack verify-pack <dir_or_zip>` en local pour contrôler les tables SQLite, les clés `meta`, l'encodage UTF-8 et les horodatages — voir [CONTRIBUTING.md](../../CONTRIBUTING.md#data-and-translation).

---

<a id="controls"></a>

## Commandes et manette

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

| Touche / Entrée | Action |
| --- | --- |
| `\` (Barre oblique inversée) | Ouvrir ou fermer le [panneau de paramètres en jeu](../settings.md) à 6 onglets (`End` change d'onglet, `PgUp` / `PgDn` sélectionnent une ligne, `-` / `=` ajustent ou réassignent) |
| **Ouverture et navigation manette** | **`LB + RB + croix directionnelle Bas`** (PS `L1 + R1 + ↓` ; modifiable ou désactivable dans **Shortcuts → Gamepad open**) ouvre ou ferme le panneau à tout moment ; une fois ouvert, `Haut/Bas` sélectionne la ligne, `Gauche/Droite` ajuste, `LB` / `RB` change d'onglet, `A` (Croix) valide et `B` (Rond) revient/ferme ; totalement inactif quand le panneau est fermé |
| **Menu PengVIn** | Sous Linux natif `PengVIn`, les options et raccourcis sont aussi accessibles dans **Settings → PengVIn → Mods → LeonidaSub** |
| `End` | Basculer l'aperçu de disposition des 4 canaux. Clic gauche + glisser pour déplacer un cadre, clic droit pour réinitialiser ce cadre, rappuyer sur `End` pour quitter |
| `;` (Point-virgule) | Faire défiler les langues de sous-titres installées (dont `en` anglais SDH) |
| `Page Up` | Afficher ou masquer tous les sous-titres |
| `Page Down` | Basculer radio voiture, piétons et police entre langue cible seule et bilingue |
| `Pause` | Écrire un instantané de sonde dans `LeonidaSub.probe.log` |
| `Insert` | Rechargement à chaud ViceHook de tous les plugins |

Les modifications s'appliquent immédiatement et sont enregistrées dans [`LeonidaSub.toml`](../../LeonidaSub.example.toml) sans supprimer vos commentaires. Sur les hôtes compatibles `inputOwnerPush` (`ViceHook 0.21+`), l'ouverture du panneau isole les entrées pour éviter d'actionner d'autres menus de trainer en arrière-plan.

---

<a id="performance"></a>

## Performances et empreinte mémoire

Conçu pour rester imperceptible dans les foules denses, les poursuites à 5 étoiles et le streaming de carte à haute vitesse : l'interrogation audio lit la mémoire sans verrou, ignore les scans globaux à zéro étoile et répartit les raycasts de visibilité piétons sur plusieurs images ; l'index unifié de 1,11 M d'entrées ne conserve qu'une table compacte en RAM (~90–110 Mio RSS supplémentaires) et lit les lignes SQLite à la demande. Les détails d'architecture sont dans [Design](../design.md).

Benchmark interne Windows x64 (`cargo test --release --locked -p leonida-probe scanner_poll_cost -- --nocapture`) :

| Scénario | Médiane | P95 | Part d'une image à 60 FPS (16 667 µs) |
| --- | ---: | ---: | ---: |
| Vérification d'audibilité police seule (non liée) | 0,76 µs | 0,81 µs | < 0,005 % |
| Interrogation complète (0 étoile, aucun récepteur actif) | 1,05 µs | 1,12 µs | < 0,007 % |
| Interrogation complète (recherché, réponse radio ponctuelle d'agent) | 1,70 µs | 2,19 µs | 0,01 % |
| Interrogation complète (0 étoile, réception spatiale patrouille/agent proche) | 4,80 µs | 4,86 µs | 0,03 % |
| Interrogation complète (128 emplacements, 16 piétons + radio autre véhicule + dernier emplacement spatial) | 12,03 µs | 12,90 µs | 0,07 % |

Les interrogations régulières s'exécutent à ≥ 75 ms d'intervalle tandis que le thread de rendu interpole indépendamment le suivi de tête et le défilement des paroles à 144 Hz.

---

<a id="feedback"></a>

## Tests et signalement de bugs

Les configurations Windows courantes sont largement testées, mais les retours matériels restent limités sur les combinaisons ci-dessous — si vous en utilisez une, vos signalements de bugs comme vos confirmations de bon fonctionnement sont les bienvenus :

- **Linux / Steam Deck** : netteté des polices multi-écritures et fluidité d'image sur `PengVIn 0.3.2` natif (SteamOS / RADV) ; stabilité plein écran Proton / GE-Proton + Gamescope avec `vicehook` (`in_frame=1`).
- **macOS Apple Silicon** : mise à l'échelle et navigation manette sur `Florida Driving Sim` (pont Metal `ViceHook 0.33.0+`) et `WinMac` (`WINMAC_MODS=1`).
- **GPU, ultra-large et capture** : AMD RDNA, Intel Arc, PC portables bi-GPU, formats 21:9 et 32:9, HDR (dont RenoDX), DLSS / FSR Frame Generation et OBS Game Capture.
- **Autres lanceurs** : `VISE` pur (`plugins/`), `AmericasLauncher`, `VILauncher`, `Kelvaroq`, `ReVIctory`, `Nerr` et `Vodka-RDNA`.

### Exporter le diagnostic

1. En jeu, appuyez sur `\` → **Advanced** → sélectionnez **Export diagnostics** puis appuyez sur `=` (ou lancez l'installeur / `leonidasub-pack diag` hors du jeu).
2. Le fichier `LeonidaSub.diag.txt` est créé à côté du plugin : il consigne les versions, la couche hôte, le backend de rendu, les packs de langue, l'état des 25 ancres mémoire et les erreurs récentes, tout en masquant automatiquement votre nom d'utilisateur OS et vos chemins personnels.
3. Joignez `LeonidaSub.diag.txt` (et une capture en cas de bug visuel) à une [issue GitHub](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose) ou une [discussion](https://github.com/Rakanrkk/LeonidaSub/discussions).

- Les pull requests sur la logique de correspondance, le HUD ou la formulation de l'interface dans l'une des 15 langues sont les bienvenues — voir [CONTRIBUTING.md](../../CONTRIBUTING.md).
- Pour corriger des fautes dans les packs de sous-titres externes, signalez-les en amont sur [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/issues).

---

<a id="faq"></a>

## FAQ

<details>
<summary><b>1. Windows Defender ou un antivirus signale l'installeur ou le fichier <code>.asi</code> ?</b></summary>

Les plugins `.asi` se chargent dans le processus du jeu et lisent la mémoire audio, ce qui déclenche fréquemment des alertes heuristiques sur des binaires open source non signés. Chaque version est compilée publiquement depuis les sources via [GitHub Actions CI](../../.github/workflows/ci.yml) avec `SHA256SUMS.txt` — passez uniquement par les [GitHub Releases](https://github.com/Rakanrkk/LeonidaSub/releases) officielles.
</details>

<details>
<summary><b>2. Appuyer sur <code>\</code> ne fait rien en jeu et aucun sous-titre n'apparaît ?</b></summary>

Lancez `leonidasub-pack doctor` pour un contrôle rapide, ou vérifiez ces quatre causes courantes :
1. **Mode sans échec de `larp`** : après un plantage ou un arrêt forcé, `larp` désactive tous les plugins au lancement suivant. Quittez le jeu normalement une fois puis relancez-le.
2. **Interrupteur de mods désactivé** : `ReVIctory` nécessite `VICTORY_MODS=1` ; `Nerr` nécessite **Load local DLL and ASI mods** (`LARP_LOAD_MODS=1`) ; macOS `WinMac` nécessite `WINMAC_MODS=1` ; Linux `PengVIn` nécessite d'activer `LeonidaSub` dans **Mods**.
3. **Emplacement `VISE` pur** : lorsque `vise_core.dll` est présent, `LeonidaSub.asi` va dans `plugins/` — ne placez pas de second `ViceHook.dll` dans `mods/`.
4. **Disposition clavier non-US** : sur certains claviers européens (comme l'italien), `\` se trouve à gauche de `1` et est intercepté par la console ViceHook. Réglez `[hotkeys] panel_vk` dans `LeonidaSub.toml` sur `0x79` (`F10`).
</details>

<details>
<summary><b>3. OBS Game Capture ne capture pas les sous-titres, ou le mode Jeu du Steam Deck affiche un cadre noir / scintille ?</b></summary>

1. Appuyez sur `\` → **Advanced** → passez **Renderer** sur `vicehook` (`auto` le choisit déjà sous Linux et macOS).
2. Dans `ViceHook.ini` à côté de `ViceHook.dll`, vérifiez la présence de :
   ```ini
   [overlay]
   in_frame=1
   ```
   Les sous-titres sont alors dessinés directement dans l'image du jeu et capturés nativement par OBS Game Capture, l'enregistrement Steam et Gamescope.
</details>

<details>
<summary><b>4. Les paroles fonctionnent, mais certains passages DJ radio, bulletins d'info ou pubs n'ont pas de sous-titres ?</b></summary>

GTA VI réutilise les mêmes flux radio pour des pubs de même durée, des bulletins et des émissions de plus de 2 heures : LeonidaSub a donc besoin d'une table de hachage de votre `audio.rpf` local pour les distinguer. L'installeur et `leonidasub-pack install / update` la génèrent automatiquement ; si vous avez déplacé le dossier du jeu depuis, exécutez une fois puis redémarrez le jeu :
```text
leonidasub-pack index-radio "D:\Games\Example\audio.rpf" "./LeonidaSub/db"
```
</details>

<details>
<summary><b>5. L'overlay transparent affiche des blocs blancs ou des couleurs délavées sous Windows 11 24H2 ?</b></summary>

La `v0.2.8+` corrige la composition inter-adaptateurs bi-GPU et le délavage lié à la gestion automatique des couleurs (ACM) de Windows. Si un pilote précis pose encore problème, appuyez sur `\` → **Advanced** → passez **Renderer** sur `layered` ou `vicehook` (effet immédiat sans redémarrage).
</details>

---

## Documentation

- [Guide complet des paramètres (6 onglets) et de la configuration](../settings.md) · [简体中文](../settings.zh-CN.md)
- [Guide d'installation, réutilisation hors ligne, réparation et désinstallation](../installer.md)
- [Architecture : de l'état audio à l'affichage](../design.md) · [简体中文](../design.zh-CN.md)
- [Analyse de correspondance de lecture sur 4 canaux](../m0-analysis.md) · [English](../m0-analysis.en.md)
- [Build 1.0.2.1 : 25 ancres mémoire et offsets](../m0-offsets.en.md) · [简体中文](../m0-offsets.md)
- [Guide de vérification et journaux du récepteur police](../police.en.md) · [简体中文](../police.md)
- [Guide d'installation autonome pour agent IA (`llms.txt`)](../../llms.txt)
- [Guide de compilation et de contribution](../../CONTRIBUTING.md) · [简体中文](../../CONTRIBUTING.zh-CN.md)
- [Vérification des releases](../releasing.md) · [Feuille de route](../../ROADMAP.md) · [Journal des modifications](../../CHANGELOG.md)

---

## Origines, licences et crédits

LeonidaSub est strictement destiné au mode solo hors ligne et est publié sous [licence MIT](../../LICENSE). **Ce dépôt ne contient aucun binaire du jeu, fichier audio, texte de dialogue, parole ni base de sous-titres** ; chaque élément de l'écosystème conserve sa propre licence :

| Composant | Auteur / Projet amont | Licence |
| --- | --- | --- |
| Premières données de sous-titres radio et podcast, [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) | Richard Lew (`@liusihang`) | Voir projet amont |
| Bases de sous-titres 4 canaux, [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) et traductions communautaires, [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) | Équipe LocalizationPlus (basé sur [Veyra](https://github.com/Likely7/Veyra-NRVideo) de Likely7 et la communauté) et traducteurs communautaires | Logiciel GPL-3.0 / traductions communautaires CC BY-SA 4.0 ; non redistribués dans ce dépôt, téléchargés à la demande lors de l'installation |
| Référence de disposition de l'overlay 4 canaux, [GameSub Overlay (GSO)](https://github.com/jimokulou2-ops/gamesub-overlay) | `@jimokulou2-ops` | Voir projet amont |
| Sondes in-process Rust, moteur 4 backends, plugin Linux `PengVIn` et installeurs 3 OS | LeonidaSub | [MIT](../../LICENSE) |

LeonidaSub est parti de la préparation de base, de l'affichage bilingue et de la mise en page du panneau police de GSO. La liste complète des versions amont et des licences tierces figure dans [NOTICE.md](../../NOTICE.md#english).

Merci à Ethan Aldrich pour [ViceHook](https://github.com/0x000NULL/vicehook), aux contributeurs de ScriptHook VI derrière [GTA VI NativeDB](https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md) (CC BY 4.0), aux auteurs de `pengvin-mod` (MIT), à `@zeke-chin` pour la typographie des paroles, à toute la communauté de traduction, ainsi qu'à `@life2015`, `@rimu2222`, `@3035444613a-cmyk`, `@macjasontk` et `@hl1944059072-stack` pour leurs correctifs et diagnostics.

[Compiler et contribuer](../../CONTRIBUTING.md) · [Architecture](../design.md) · [Feuille de route](../../ROADMAP.md) · [Sécurité](../../SECURITY.md)
