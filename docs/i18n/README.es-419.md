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
<a href="README.pl.md">Polski</a> &nbsp;&middot;&nbsp;
<a href="README.pt-BR.md">Português (Brasil)</a> &nbsp;&middot;&nbsp;
<a href="README.es.md">Español</a> &nbsp;&middot;&nbsp;
<b>Español (Latinoamérica)</b> &nbsp;&middot;&nbsp;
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

<a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe"><b>Descargar instalador para Windows</b></a> &nbsp;&middot;&nbsp;
<a href="#install">Instalar</a> &nbsp;&middot;&nbsp;
<a href="#auto-update">Actualización automática</a> &nbsp;&middot;&nbsp;
<a href="#supported-platforms">Plataformas</a> &nbsp;&middot;&nbsp;
<a href="#languages">Idiomas</a> &nbsp;&middot;&nbsp;
<a href="#controls">Controles</a> &nbsp;&middot;&nbsp;
<a href="#performance">Rendimiento</a> &nbsp;&middot;&nbsp;
<a href="#feedback">Reportes</a> &nbsp;&middot;&nbsp;
<a href="#faq">FAQ</a>

</div>

---

> **[v1.2.3](https://github.com/Rakanrkk/LeonidaSub/releases/tag/v1.2.3)** — corrige el parpadeo de `DComp` con DLSS 5 Frame Generation durante las pausas de radio/policía y los cierres inesperados de `vicehook` / `single_swapchain` / `layered` en lanzadores nativos (respaldo WARP `layered`, cambio directo `DComp <-> SingleSwapchain`, liberación diferida de texturas y omisión de `presentRegister` con DLSS FG); además mejora la estabilidad de los subtítulos flotantes con ordenamiento estable a 24 cm, continuidad de pausa con `GET_GAME_TIMER` y detección de lanzadores nativos. [Ajustes de diseño](../settings.md#layout)

De fábrica, GTA VI solo subtitula los diálogos de la historia principal y las cinemáticas: los locutores y noticias de la radio del auto, cientos de letras de canciones, las conversaciones callejeras al pasar y la radio policial durante las persecuciones suenan sin subtítulos.

**LeonidaSub** lee el estado de audio activo y la posición de quien habla directamente dentro del proceso del juego, mostrando subtítulos en tiempo real para los cuatro canales junto con una tarjeta compacta de despacho policial en la esquina superior izquierda. Funciona en **Windows x64**, **Linux / Steam Deck** (plugin nativo `PengVIn` `.so` y Wine / Proton) y **macOS Apple Silicon** (solo modo un jugador sin conexión, compilación objetivo `1.0.2.1`, marca de tiempo PE `1794606036`).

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

| Canal | Cómo funciona |
| --- | --- |
| **Sobre peatones** | Sigue con suavidad la cabeza de cada persona a 144 Hz, reduciéndose y desvaneciéndose con la distancia; separa conversaciones encimadas lejos de la mira y de los diálogos nativos, y opcionalmente se oculta detrás de paredes |
| **Radio del auto** | Muestra locuciones de DJ, noticias, charlas y anuncios centrados arriba de los subtítulos nativos; usa un índice local de `audio.rpf` para diferenciar anuncios de igual duración y programas de más de 2 horas |
| **Radio policial + Tarjeta de despacho** | Centrada debajo de los diálogos nativos. Por defecto solo aparece en persecuciones activas, búsquedas con estrellas parpadeando o con cero estrellas si vas en una patrulla o cerca de un oficial — en silencio en interiores o calles normales. La tarjeta superior izquierda resume estado visual, datos del vehículo, ropa del sospechoso y refuerzos, y se limpia automáticamente al perder las estrellas |
| **Letras con desplazamiento** | Resalta la línea que suena al lado derecho de la pantalla con desplazamiento fluido; admite texto original, traducido o bilingüe, más una tarjeta opcional con canción y artista |

Los subtítulos se ocultan automáticamente al pausar, cambiar de ventana o entrar en una cinemática, y permanecen visibles en la Cámara Cinematográfica.

---

<a id="install"></a>

## Instalación y actualización automática

### Instalador para Windows

1. Instala [ViceHook](https://github.com/0x000NULL/vicehook) (o [VISE](https://github.com/letilav0/VISE)), cierra el juego y ejecuta [**LeonidaSub-Setup-windows-x64.exe**](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe) ([SHA-256 y notas de la versión](https://github.com/Rakanrkk/LeonidaSub/releases/latest)).
2. El instalador detecta tus launchers y la carpeta `mods/` automáticamente (`plugins/` para VISE puro). Elige el idioma de subtítulos y presiona **Instalar**: reutiliza cualquier base de datos existente o descarga y verifica una (~165 MiB de descarga, ~3 GiB descomprimida), descarga el paquete de idioma comunitario elegido e indexa tu `audio.rpf` local.
3. En el juego, presiona `End` para previsualizar las cuatro zonas (vuelve a presionar para cerrar) y `\` para abrir el panel de configuración de 6 pestañas (59 opciones).

> **Uso sin conexión e internet inestable**: Si tu conexión es inestable, coloca los ZIP de subtítulos originales junto al instalador con su nombre original; aprovechará los archivos locales y solo descargará las partes faltantes ([guía](../installer.md#slow-or-interrupted-connections)).

### Linux / Steam Deck (`PengVIn` nativo y Wine / Proton)

Las herramientas y el plugin nativos de Linux están probados en Ubuntu 24.04 (glibc 2.39). Si la v1.0.1 no carga y muestra un error `GLIBC_2.43`, vuelve a ejecutar el instalador para actualizar en el mismo lugar.

Ejecuta un solo comando en la terminal (verifica `SHA256SUMS.txt` y abre el instalador nativo de Linux sin necesitar Wine):

```bash
curl -fsSL https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/install.sh | sh
```

- Detecta **`PengVIn 0.3.2`** nativo (`~/.config/PengVIn/config.toml` → instala `leonidasub/mod.toml` + `libleonidasub_pengvin.so` y activa `.pengvin/state.toml`), así como prefijos Wine de **Steam Proton, Flatpak, Lutris, Heroic, Bottles, umu y AmericasLauncher** (instala `LeonidaSub.asi` y activa `[overlay] in_frame=1` en `ViceHook.ini`).
- Comparte una sola base de subtítulos entre prefijos; agrega `-- -s -- --yes --lang zh-Hans` o `-- -s -- --yes --mods-folder <path> --json` para instalaciones automáticas.

### macOS Apple Silicon (`Florida Driving Sim` y `WinMac`)

Ejecuta el mismo comando `install.sh` de arriba, o descarga [`LeonidaSub-macos-arm64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-macos-arm64.zip), descomprímelo y haz doble clic en **`Install LeonidaSub.command`**.

### Deja que tu agente de IA lo instale

Si usas Claude Code, Codex, Antigravity, Cursor u OpenCode, mándale esta línea; seguirá [`llms.txt`](../../llms.txt) para encontrar tus launchers, instalar el plugin, bajar las bases de datos y verificar todo con `doctor --json`:

```text
Install or update LeonidaSub for my GTA VI setup by following https://raw.githubusercontent.com/Rakanrkk/LeonidaSub/main/llms.txt and verify it with leonidasub-pack doctor --json.
```

<a id="auto-update"></a>

### Actualización automática

- **Revisión en segundo plano y reemplazo en caliente**: En Windows (`.asi`) y Linux `PengVIn` nativo (`.so`), LeonidaSub revisa GitHub Releases en segundo plano después de abrir (máximo una vez cada 6 horas para no frenar el arranque), verifica `SHA256SUMS.txt`, actualiza los archivos del programa incluso con el juego abierto y muestra un aviso en pantalla; se activa al recargar con `Insert` o la próxima vez que abras el juego.
- **Sincronización de paquetes de idioma y conservación de configuración**: También actualiza los paquetes comunitarios instalados (`zh-Hans`, `zh-Hant`, `ko`, `ru`, etc.) cuando cambian las sumas de verificación del repositorio original, dejando intactos tu `LeonidaSub.toml`, la base `db/` y los estados `.off` / `.disabled` del launcher.
- **Modos y actualización manual**: Cambia entre `Auto`, `Notify` y `Off` en `\` → **Advanced** → **Auto update** (o **Settings → PengVIn → Mods → LeonidaSub** en Linux, o configurando `LEONIDASUB_DISABLE_AUTO_UPDATE=1`), o presiona **Check updates** cuando quieras. En Wine / Proton, macOS o fuera del juego, ejecuta `leonidasub-pack update` en tu carpeta de mods (o `update-leonidasub.bat` / Setup en Windows, o vuelve a correr `install.sh` en Linux y macOS).

<details>
<summary><b>Paquetes para launchers (arrastrar en ViceHook / VISE <code>.vmod</code>) y CLI <code>leonidasub-pack</code></b></summary>

- **Arrastrar a `install.bat` de ViceHook**: Arrastra [`LeonidaSub-vicehook-mod.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vicehook-mod.zip) (formato `vicemod.json`) sobre `install.bat` de ViceHook y luego ejecuta `leonidasub-pack fetch ./LeonidaSub/db` una vez para descargar la base de subtítulos.
- **Importar en VISE**: Instala [`LeonidaSub-vise.vmod`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vise.vmod) (formato `vise.vmod.v1`) en `plugins/` mediante `vise-manage`.
- **ZIP manual para Windows**: Descomprime [`LeonidaSub-windows-x64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-windows-x64.zip) junto a `ViceHook.dll` y ejecuta `install-subtitles.bat` (**1** para los cuatro canales, **2** para omitir la radio policial con ~30 MiB). También puedes correr `update-leonidasub.bat` manualmente cuando necesites.
- **Comandos de `leonidasub-pack`** (usa `--help` para ver todas las opciones):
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

## Plataformas y launchers compatibles

Ejecutable objetivo del juego: **Xbox Series `1.0.2.1`** (`game_scarlett_master.exe`, marca de tiempo PE `1794606036`; los perfiles Series X y Series S usan el mismo ejecutable).

### Capas de compatibilidad y launchers

| Plataforma | Entorno / Launcher | Ruta detectada automáticamente | Notas | Backend por defecto | Estado |
| --- | --- | --- | --- | --- | --- |
| **Windows x64** | **larp (LarpCity)** / **larp-more-better** / **CNF-Larp-Community** | `mods/` junto a `bin/` o `larp.exe`, `%LOCALAPPDATA%\larp\mods` | Si se cierra a la fuerza, la siguiente sesión abre en Modo Seguro (mods desactivados); cierra normalmente una vez para recuperarlo | `dcomp` (`auto`) | Verificado |
| **Windows x64** | **VODKA** / **Vodka-RDNA** | carpeta de `launcher-config.json`, `%LOCALAPPDATA%\VODKA\mods`, `%APPDATA%\app.vglalala.vodka-rdna\mods` | Respeta los estados `.off` / `.disabled` de los plugins al actualizar | `dcomp` / `layered` | Verificado |
| **Windows x64** | **VIctory** / **VIctory-NVIDIA** / **Bogdy's VIctory** / **foxhound** | `%VICTORY_HOME%\mods`, `%LOCALAPPDATA%\victory\mods`, `mods/` junto a `victory-*.exe` | Si grabas DLSS Frame Gen con Captura de juego de OBS, cambia a `vicehook` + `in_frame=1` | `dcomp` (`auto`) | Verificado |
| **Windows x64** | **VISE (`letilav0/VISE`)** | `plugins/` junto al `.exe` del runner (cuando existe `vise_core.dll`) | No pongas un segundo `ViceHook.dll` en `mods/`; funciona directo con las exports `0.30.0-compat` de VISE | `dcomp` / `vicehook` | Compatible, se agradecen reportes |
| **Windows x64** | **AmericasLauncher** / **VILauncher** | Lee `%LOCALAPPDATA%\AmericasLauncher\config.json` y `%APPDATA%\VILauncher\settings.json` | Encuentra carpetas `mods/` administradas y compiladas localmente | `dcomp` (`auto`) | Compatible, se agradecen reportes |
| **Windows x64** | **ReVIctory** / **Nerr** | `mods/` del juego, `%LOCALAPPDATA%\revictory\mods`, `mods/` junto a `larp-nerr.exe` | ReVIctory requiere `VICTORY_MODS=1`; Nerr requiere **Load local DLL and ASI mods** (`LARP_LOAD_MODS=1`) | `dcomp` (`auto`) | Compatible, se agradecen reportes |
| **Windows x64** | **darner** / **Kelvaroq** / **Kovak** / **MiniXS** | `%DARNER_HOME%\mods`, `%LOCALAPPDATA%\darner\mods` o ruta explícita | Kelvaroq requiere agregar `ViceHookKelvaroq.dll` en Mods; `CNF-Larp`/`GIMZZY` base requieren `xinput1_4.dll` | `dcomp` (`auto`) | Compatible, se agradecen reportes |
| **Linux / Steam Deck** | **`PengVIn 0.3.2` nativo** (RADV / Vulkan) | `[title].mods` en `~/.config/PengVIn/config.toml` o `~/.local/share/PengVIn/mods/leonidasub/` | `libleonidasub_pengvin.so` nativo (`ABI 1.8`); ajustes y atajos en `Pause → Settings → PengVIn → Mods` | `Overlay` Vulkan nativo | Compatible, se agradecen reportes |
| **Linux / Steam Deck** | **Wine / Proton / Gamescope** (Steam, Lutris, Heroic, Bottles, umu) | Escanea prefijos Wine de launchers y Flatpak | El instalador configura `[overlay] in_frame=1` en `ViceHook.ini` para evitar cierres D2D en Wine+DXVK y ventanas negras en Gamescope | `vicehook` (`auto`) | Compatible, se agradecen reportes |
| **macOS (M1–M5)** | **Florida Driving Sim (FDS)** | `~/Library/Application Support/Florida Driving Sim/mods/LeonidaSub/` | Requiere `ViceHook 0.33.0+` (puente Metal `FdsGetModHostApi`); reinicia el juego tras actualizar el plugin | `vicehook` (`auto`) | Compatible, se agradecen reportes |
| **macOS (M1–M5)** | **WinMac** | `$WINMAC_DIR` o `~/WinMac*/target/*/release/mods/` | Inicia con `WINMAC_MODS=1`; el upstream requiere `WINMAC_GPU=d3d12` + `in_frame=1` (`WinMac-flash` soporta `metal`) | `vicehook` (`auto`) | Compatible, se agradecen reportes |

> `ScarlettMac`, `Silvex` (macOS) y `Vesper` (Windows) no cuentan actualmente con una interfaz pública para cargar plugins.

### Backends de renderizado (cambio en caliente en `\` → Advanced → Renderer)

| Backend | Cómo funciona | Cuándo usarlo | Captura de juego de OBS |
| --- | --- | --- | --- |
| **`auto` (por defecto)** | Elige según el entorno con respaldo automático | Usa `dcomp` en Windows nativo (con respaldo `single_swapchain → layered → vicehook` si hace falta) y selecciona `vicehook` automáticamente en Wine/Proton, macOS FDS y WinMac | Sigue al backend activo |
| **`dcomp`** | DirectComposition multicapa | Opción ideal para el uso diario en Windows 11; usa capas dedicadas a 144 Hz para subtítulos sobre peatones y letras con desplazamiento, con blanco de papel HDR automático o fijo | No (usa Captura de ventana/pantalla) |
| **`single_swapchain`** | DirectComposition de un solo swapchain | Alternativa para drivers de GPU con problemas en subcapas múltiples | No |
| **`layered`** | Win32 `UpdateLayeredWindow` | Evita los pipelines DirectComposition y DWM Flip para esquivar colores lavados o parpadeos causados por el driver | No |
| **`vicehook`** | WIC/D2D offscreen + texturas de sub-rectángulo (`createTextureFromPixels` + `releaseTexture`) | Recrea cada ranura solo cuando cambia el texto o estilo (cero subidas en reposo, al mover o desvanecer); ideal para Wine/Proton/Gamescope, macOS Metal y pantalla completa exclusiva | Sí (con `in_frame=1` en `ViceHook.ini`) |
| **PengVIn Vulkan** (Linux `.so`) | Formateo `cosmic-text` + `Overlay::canvas_draw` | Renderizador nativo Linux `PengVIn` sin depender de fuentes de Windows; muestra CJK, tailandés, cirílico y latino con nitidez | Sí (integrado en el fotograma Vulkan del juego) |

---

<a id="languages"></a>

## Idiomas y paquetes de subtítulos

### 15 idiomas de interfaz y tarjeta de despacho

Las 6 pestañas de configuración (59 opciones), la tarjeta de despacho superior izquierda (avistamientos, medios de traslado, colores de vehículos y ropa, tipos de vehículos, etiquetas de amenaza, refuerzos y alertas graves), los cuadros del instalador y los diagnósticos están disponibles en 15 idiomas (siguen el idioma del sistema operativo por defecto o se eligen en la primera fila del panel):

`English (en)` · `简体中文 (zh-Hans)` · `繁體中文 (zh-Hant)` · `日本語 (ja)` · `한국어 (ko)` · `Русский (ru)` · `Français (fr)` · `Deutsch (de)` · `Italiano (it)` · `Polski (pl)` · `Português - Brasil (pt-BR)` · `Español (es)` · `Español - Latinoamérica (es-419)` · `ไทย (th)` · `Türkçe (tr)`

Cuando usas un idioma diferente al chino, cualquier canal o línea sin traducción vuelve al inglés original limpio (unificado en una sola línea en modo bilingüe para no repetir el inglés dos veces), y los nombres de calles y vehículos en la tarjeta de despacho permanecen en inglés.

### Bases de subtítulos y paquetes comunitarios

Compatible con los paquetes de idioma `SPEC.md v1` de [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) (`<db_root>/languages/<locale>/{music,radio,npc,police_unified}.sqlite`) y su catálogo en línea `index.json`:

| Idioma de subtítulos | Etiqueta | Radio del auto (`radio`) | Peatones (`npc`) | Radio policial (`police`) | Letras (`music`) | Notas |
| --- | --- | --- | --- | --- | --- | --- |
| **English (SDH)** | `en` | 33,728 líneas (100%) | 82,134 líneas (100%) | 1,114,648 líneas (100%) | 33,918 líneas (100%) | Incluido en la base principal para los cuatro canales |
| **Chino simplificado** | `zh-Hans` | 33,728 líneas (100%) | 82,134 líneas (100%) | 1,114,648 líneas (100%) | 36,213 líneas (830 canciones, 100%) | ~1,266,723 líneas en total; descargado por defecto |
| **Chino tradicional** | `zh-Hant` | 33,728 líneas (100%) | 82,134 líneas (100%) | 1,114,648 líneas (100%) | 36,213 líneas (830 canciones, 100%) | ~1,266,723 líneas en total; elígelo en el Setup o ejecuta `leonidasub-pack fetch <db> --lang zh-Hant` |
| **Coreano (`한국어`)** | `ko` | 33,728 líneas (100%) | 82,134 líneas (100%) | 1,114,648 líneas (100%) | Respaldo en inglés | 1,230,510 líneas (3 canales); elígelo en el Setup o ejecuta `leonidasub-pack fetch <db> --lang ko` |
| **Ruso (`Русский`)** | `ru` | 33,728 líneas | 81,631 líneas | 1,114,590 líneas | 36,213 líneas | 1,266,162 líneas en 4 canales; `leonidasub-pack fetch <db> --lang ru` (pocas líneas sin traducir salen en inglés) |
| **Paquetes personalizados** | Cualquier BCP-47 | Según el paquete | Según el paquete | Según el paquete | Según el paquete | Colócalos en `LeonidaSub/db/languages/<locale>/`; lo faltante sale en inglés |

¿Estás armando un paquete de traducción para otro idioma? Ejecuta `leonidasub-pack verify-pack <dir_or_zip>` en tu computadora para revisar tablas SQLite, claves `meta`, codificación UTF-8 y marcas de tiempo; revisa [CONTRIBUTING.md](../../CONTRIBUTING.md#data-and-translation).

---

<a id="controls"></a>

## Controles y mando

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

| Tecla / Entrada | Acción |
| --- | --- |
| `\` (Barra invertida) | Abre o cierra el [panel de configuración de 6 pestañas](../settings.md) (`End` cambia pestaña, `PgUp` / `PgDn` selecciona fila, `-` / `=` ajusta o asigna) |
| **Abrir y navegar con control** | **`LB + RB + Cruceta abajo`** (PS `L1 + R1 + ↓`; cámbialo o desactívalo en **Shortcuts → Gamepad open**) abre o cierra el panel en cualquier momento; abierto, `D-Pad ↑/↓` selecciona, `D-Pad ←/→` ajusta, `LB` / `RB` cambia pestaña, `A` (Cruz) confirma y `B` (Círculo) vuelve/cierra; queda totalmente desactivado cuando está cerrado |
| **Menú PengVIn** | En Linux `PengVIn` nativo, las opciones y atajos también están en **Settings → PengVIn → Mods → LeonidaSub** |
| `End` | Activa o desactiva la vista previa de los 4 canales. Arrastra con clic izquierdo para mover un cuadro, clic derecho para restablecerlo y presiona `End` de nuevo para salir |
| `;` (Punto y coma) | Alterna entre los idiomas de subtítulos instalados (incluido `en` English SDH) |
| `Page Up` | Muestra u oculta todos los subtítulos |
| `Page Down` | Cambia radio del auto, peatones y policía entre solo idioma traducido y bilingüe |
| `Pause` | Guarda una captura de estado en `LeonidaSub.probe.log` |
| `Insert` | Recarga en caliente de todos los plugins en ViceHook |

Los cambios se aplican al momento y se guardan en [`LeonidaSub.toml`](../../LeonidaSub.example.toml) sin borrar tus comentarios. En hosts que soportan `inputOwnerPush` (`ViceHook 0.21+`), abrir el panel aísla la entrada para no activar otros menús de trainer detrás.

---

<a id="performance"></a>

## Rendimiento y uso de recursos

Hecho para no estorbar en multitudes densas, persecuciones de 5 estrellas ni carga rápida del mapa: el sondeo de audio usa lecturas de memoria sin bloqueos, omite escaneos globales de voz con cero estrellas y reparte los raycasts de línea de visión entre fotogramas; el índice unificado de 1.11M de líneas mantiene solo un mapa compacto en RAM (~90–110 MiB de delta RSS) y lee las filas SQLite bajo demanda. Los detalles de arquitectura están en [Design](../design.md).

Benchmark interno en Windows x64 (`cargo test --release --locked -p leonida-probe scanner_poll_cost -- --nocapture`):

| Escenario | Mediana | P95 | Porción de un cuadro a 60 FPS (16,667 µs) |
| --- | ---: | ---: | ---: |
| Solo verificación de audibilidad policial (sin enlazar) | 0.76 µs | 0.81 µs | < 0.005% |
| Sondeo completo (0 estrellas, sin receptor activo) | 1.05 µs | 1.12 µs | < 0.007% |
| Sondeo completo (buscado, respuesta rápida de oficial) | 1.70 µs | 2.19 µs | 0.01% |
| Sondeo completo (0 estrellas, recepción espacial de patrulla/oficial cercano) | 4.80 µs | 4.86 µs | 0.03% |
| Sondeo completo (128 ranuras con 16 peatones + frontend de auto externo + acierto espacial en última ranura) | 12.03 µs | 12.90 µs | 0.07% |

Los sondeos regulares corren cada ≥ 75 ms mientras el hilo de renderizado interpola el seguimiento de cabeza y el desplazamiento de letras a 144 Hz por separado.

---

<a id="feedback"></a>

## Pruebas y reportes de errores

Las configuraciones comunes de Windows están bien probadas, pero la cobertura de hardware en estas combinaciones todavía es limitada; si usas alguna, tanto reportes de fallos como confirmaciones de funcionamiento son bienvenidos:

- **Linux / Steam Deck**: Nitidez de fuentes multi-escritura y fluidez de cuadros en `PengVIn 0.3.2` nativo (SteamOS / RADV); estabilidad en pantalla completa en Proton / GE-Proton + Gamescope con `vicehook` (`in_frame=1`).
- **macOS Apple Silicon**: Escalado y navegación con control en `Florida Driving Sim` (puente Metal `ViceHook 0.33.0+`) y `WinMac` (`WINMAC_MODS=1`).
- **GPU, ultrawide y captura**: AMD RDNA, Intel Arc, laptops con doble GPU, formatos 21:9 y 32:9, HDR (incluido RenoDX), DLSS / FSR Frame Generation y Captura de juego de OBS.
- **Otros launchers**: `VISE` puro (carpeta `plugins/`), `AmericasLauncher`, `VILauncher`, `Kelvaroq`, `ReVIctory`, `Nerr` y `Vodka-RDNA`.

### Exportar diagnósticos

1. En el juego, presiona `\` → **Advanced** → selecciona **Export diagnostics** y presiona `=` (o ejecuta el Setup / `leonidasub-pack diag` fuera del juego).
2. Esto guarda `LeonidaSub.diag.txt` junto al plugin con versiones, capa anfitriona, backend de renderizado, paquetes de idioma, estado de las 25 anclas de memoria y errores recientes, ocultando automáticamente tu usuario del sistema y rutas personales.
3. Adjunta `LeonidaSub.diag.txt` (más una captura si es un problema visual) en un [Issue de GitHub](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose) o [Discussion](https://github.com/Rakanrkk/LeonidaSub/discussions).

- Los pull requests para la lógica de coincidencia, ajustes de HUD y redacción de la interfaz en cualquiera de los 15 idiomas son bienvenidos; consulta [CONTRIBUTING.md](../../CONTRIBUTING.md).
- Para errores de traducción en paquetes externos de subtítulos, repórtalos en [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/issues).

---

<a id="faq"></a>

## Preguntas frecuentes (FAQ)

<details>
<summary><b>1. ¿Windows Defender o el antivirus detecta el instalador o el <code>.asi</code>?</b></summary>

Los plugins `.asi` se cargan dentro del proceso del juego y leen memoria de audio, lo que suele activar alertas heurísticas en binarios de código abierto sin firma. Cada versión se compila directo desde el código público en [GitHub Actions CI](../../.github/workflows/ci.yml) con `SHA256SUMS.txt`; descarga únicamente desde [GitHub Releases](https://github.com/Rakanrkk/LeonidaSub/releases) oficiales.
</details>

<details>
<summary><b>2. ¿Presionar <code>\</code> no hace nada en el juego y no aparecen subtítulos?</b></summary>

Ejecuta `leonidasub-pack doctor` para revisar rápido o verifica estas cuatro causas comunes:
1. **Modo Seguro de `larp`**: Tras un cierre inesperado o forzado, `larp` desactiva todos los plugins en el próximo arranque. Cierra el juego normalmente una vez y vuelve a abrirlo.
2. **Interruptor de mods apagado**: `ReVIctory` necesita `VICTORY_MODS=1`; `Nerr` necesita **Load local DLL and ASI mods** (`LARP_LOAD_MODS=1`); macOS `WinMac` necesita `WINMAC_MODS=1`; Linux `PengVIn` necesita activar `LeonidaSub` en **Mods**.
3. **Ubicación en `VISE` puro**: Cuando está `vise_core.dll`, `LeonidaSub.asi` debe ir en `plugins/`; no pongas otro `ViceHook.dll` en `mods/`.
4. **Distribución de teclado diferente a US**: En algunos teclados europeos (como el italiano), `\` queda a la izquierda del `1` y lo intercepta la consola de ViceHook. Cambia `[hotkeys] panel_vk` en `LeonidaSub.toml` a `0x79` (`F10`).
</details>

<details>
<summary><b>3. ¿La Captura de juego de OBS no captura los subtítulos o el modo Juego de Steam Deck muestra una caja negra o parpadeo?</b></summary>

1. Presiona `\` → **Advanced** → pon **Renderer** en `vicehook` (`auto` ya lo elige en Linux y macOS).
2. En `ViceHook.ini` junto a `ViceHook.dll`, revisa que tengas:
   ```ini
   [overlay]
   in_frame=1
   ```
   Así los subtítulos se dibujan directo en el cuadro del juego y OBS, la grabación de Steam y Gamescope los ven de forma nativa.
</details>

<details>
<summary><b>4. ¿Las letras de canciones funcionan, pero algunos cortes de DJ, noticias o anuncios no tienen subtítulos?</b></summary>

GTA VI reutiliza las mismas transmisiones de radio para anuncios de igual duración, noticias y programas de más de 2 horas, así que LeonidaSub necesita una tabla hash de tu `audio.rpf` local para diferenciarlos. El Setup y `leonidasub-pack install / update` la generan automáticamente; si moviste la carpeta del juego después, ejecútalo una vez y reinicia el juego:
```text
leonidasub-pack index-radio "D:\Games\Example\audio.rpf" "./LeonidaSub/db"
```
</details>

<details>
<summary><b>5. ¿La capa transparente muestra cuadros blancos o colores lavados en Windows 11 24H2?</b></summary>

`v0.2.8+` corrige la composición cross-adapter con doble GPU y el lavado de color de Windows Auto Color Management (ACM). Si un driver específico todavía falla, presiona `\` → **Advanced** → cambia **Renderer** a `layered` o `vicehook` (aplica al instante sin reiniciar).
</details>

---

## Documentación

- [Referencia de las 6 pestañas de configuración](../settings.md) · [简体中文](../settings.zh-CN.md)
- [Guía del instalador, uso sin conexión, reparación y desinstalación](../installer.md)
- [Arquitectura: del estado de audio a la presentación](../design.md) · [简体中文](../design.zh-CN.md)
- [Análisis de coincidencia de los 4 canales](../m0-analysis.md) · [English](../m0-analysis.en.md)
- [25 anclas de memoria y offsets de la build 1.0.2.1](../m0-offsets.en.md) · [简体中文](../m0-offsets.md)
- [Verificación del receptor policial y guía de registros](../police.en.md) · [简体中文](../police.md)
- [Guía de instalación sin interfaz para agentes de IA (`llms.txt`)](../../llms.txt)
- [Guía de compilación y contribución](../../CONTRIBUTING.md) · [简体中文](../../CONTRIBUTING.zh-CN.md)
- [Verificación de release](../releasing.md) · [Hoja de ruta](../../ROADMAP.md) · [Changelog](../../CHANGELOG.md)

---

## Origen, licencias y créditos

LeonidaSub es únicamente para el modo historia un jugador sin conexión y es de código abierto bajo la [Licencia MIT](../../LICENSE). **Este repositorio no contiene binarios del juego, audio, textos de diálogo, letras ni archivos de bases de datos de subtítulos**; cada parte del ecosistema tiene su propia licencia:

| Componente | Autor / Upstream | Licencia |
| --- | --- | --- |
| Datos iniciales de radio y pódcast, [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) | Richard Lew (`@liusihang`) | Ver upstream |
| Bases de datos de 4 canales, [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) y traducciones comunitarias, [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) | Equipo LocalizationPlus (basado en [Veyra](https://github.com/Likely7/Veyra-NRVideo) de Likely7 y comunidad) y traductores comunitarios | Software GPL-3.0 / traducciones comunitarias CC BY-SA 4.0; no se distribuyen en este repositorio y se descargan bajo demanda al instalar |
| Referencia de diseño del overlay de 4 canales, [GameSub Overlay (GSO)](https://github.com/jimokulou2-ops/gamesub-overlay) | `@jimokulou2-ops` | Ver upstream |
| Sondas en proceso en Rust, renderizador de 4 backends, plugin Linux `PengVIn` e instaladores para 3 sistemas | LeonidaSub | [MIT](../../LICENSE) |

LeonidaSub partió de la preparación de la base de datos, el modo bilingüe y el diseño del panel policial de GSO. La lista completa de versiones upstream y licencias de terceros está en [NOTICE.md](../../NOTICE.md#english).

Gracias a Ethan Aldrich por [ViceHook](https://github.com/0x000NULL/vicehook), a los colaboradores de ScriptHook VI detrás de [GTA VI NativeDB](https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md) (CC BY 4.0), a los autores de `pengvin-mod` (MIT), a `@zeke-chin` por la tipografía de las letras, a toda la comunidad traductora y a `@life2015`, `@rimu2222`, `@3035444613a-cmyk`, `@macjasontk` y `@hl1944059072-stack` por correcciones y diagnósticos.

[Compilar y contribuir](../../CONTRIBUTING.md) · [Arquitectura](../design.md) · [Hoja de ruta](../../ROADMAP.md) · [Seguridad](../../SECURITY.md)
