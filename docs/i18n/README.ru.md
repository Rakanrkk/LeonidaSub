<div align="center">

<img src="../assets/cover.svg" alt="LeonidaSub" width="100%">

<br/>

<a href="../../README.md">English</a> &nbsp;&middot;&nbsp;
<a href="../../README.zh-CN.md">简体中文</a> &nbsp;&middot;&nbsp;
<a href="README.zh-Hant.md">繁體中文</a> &nbsp;&middot;&nbsp;
<a href="README.ja.md">日本語</a> &nbsp;&middot;&nbsp;
<a href="README.ko.md">한국어</a> &nbsp;&middot;&nbsp;
<b>Русский</b> &nbsp;&middot;&nbsp;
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

<a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe"><b>Скачать установщик для Windows</b></a> &nbsp;&middot;&nbsp;
<a href="#install">Установка</a> &nbsp;&middot;&nbsp;
<a href="#auto-update">Автообновление</a> &nbsp;&middot;&nbsp;
<a href="#supported-platforms">Платформы</a> &nbsp;&middot;&nbsp;
<a href="#languages">Языки</a> &nbsp;&middot;&nbsp;
<a href="#controls">Управление</a> &nbsp;&middot;&nbsp;
<a href="#performance">Производительность</a> &nbsp;&middot;&nbsp;
<a href="#feedback">Обратная связь</a> &nbsp;&middot;&nbsp;
<a href="#faq">FAQ</a>

</div>

---

> **[v1.2.3](https://github.com/Rakanrkk/LeonidaSub/releases/tag/v1.2.3)** — устранено мерцание `DComp` с DLSS 5 Frame Generation в паузах между сообщениями радио и полиции, а также сбои `vicehook` / `single_swapchain` / `layered` в нативных лаунчерах (резервный WARP `layered`, прямое переключение `DComp <-> SingleSwapchain`, отложенное освобождение текстур и обход `presentRegister` под DLSS FG); улучшена стабильность надголовных субтитров со стабильной сортировкой 24 см, непрерывность `GET_GAME_TIMER` на паузе и обнаружение нативных лаунчеров. [Настройки разметки](../settings.md#layout)

По умолчанию GTA VI показывает субтитры только для сюжетных диалогов и кат-сцен — ведущие и выпуски новостей на радио, тексты сотен песен, уличные разговоры прохожих и переговоры полиции во время погонь остаются без субтитров.

**LeonidaSub** читает состояние активного аудио и координаты говорящих прямо внутри процесса игры, выводя субтитры в реальном времени по всем четырём каналам вместе с компактной карточкой полицейского диспетчера в левом верхнем углу. Поддерживаются **Windows x64**, **Linux / Steam Deck** (нативный плагин `PengVIn` `.so` и Wine / Proton) и **macOS Apple Silicon** (только офлайн-одиночная игра, сборка `1.0.2.1`, PE timestamp `1794606036`).

<p align="center">
  <img src="../assets/overview-ru.png" alt="" width="100%">
</p>

![](../assets/pedestrians.jpg)

<table>
  <tr>
    <td width="50%"><img src="../assets/crowd.jpg" alt=""></td>
    <td width="50%"><img src="../assets/dispatch.png" alt=""></td>
  </tr>
</table>

https://github.com/user-attachments/assets/746176ee-dc66-49d2-8178-fb070ba08f34

| Канал | Поведение |
| --- | --- |
| **Над головами пешеходов** | Плавно отслеживает голову говорящего на 144 Гц, уменьшаясь и затухая с расстоянием; разносит перекрывающиеся реплики подальше от прицела и штатных субтитров, при желании скрывается за стенами |
| **Автомобильное радио** | Показывает реплики диджеев, новости, ток-шоу и рекламу по центру над штатными субтитрами; использует локальный индекс записей `audio.rpf`, чтобы различать рекламу одинаковой длины и двухчасовые радиошоу |
| **Полицейская рация + карточка диспетчера** | По центру под штатными субтитрами. По умолчанию появляется только во время активной погони, мигающих звёзд поиска или при нуле звёзд, если вы в полицейской машине либо рядом с патрульной машиной/офицером — в помещениях и на обычных улицах не мешает. Карточка в левом верхнем углу кратко показывает статус обнаружения, детали транспорта, одежду подозреваемого и вызванное подкрепление, автоматически очищаясь после сброса розыска |
| **Бегущие тексты песен** | Подсвечивает текущую строку справа на экране с плавной прокруткой; поддерживает оригинал, перевод или двуязычный режим, а также опциональную карточку трека и исполнителя |

Субтитры автоматически скрываются на паузе, при сворачивании (Alt-Tab) и в кат-сценах, но остаются видны в кинематографичной камере.

---

<a id="install"></a>

## Установка и автообновление

### Установщик для Windows

1. Установите [ViceHook](https://github.com/0x000NULL/vicehook) (или [VISE](https://github.com/letilav0/VISE)), закройте игру и запустите [**LeonidaSub-Setup-windows-x64.exe**](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe) ([SHA-256 и заметки о релизе](https://github.com/Rakanrkk/LeonidaSub/releases/latest)).
2. Установщик автоматически найдёт лаунчеры и папку `mods/` (`plugins/` для чистого VISE). Выберите язык субтитров и нажмите **Install** — программа переиспользует готовую базу или скачает и проверит новую (~165 МБ загрузка, ~3 ГБ в распакованном виде), загрузит выбранный языковой пакет сообщества и проиндексирует локальный `audio.rpf`.
3. В игре нажмите `End` для предпросмотра четырёх зон (повторное нажатие закрывает) и `\` для открытия 6-страничной панели настроек (59 параметров).

> **Офлайн и нестабильное соединение**: при слабой сети положите исходные ZIP-архивы субтитров рядом с установщиком, не меняя их имена — он использует локальные данные и докачает только недостающие фрагменты ([руководство](../installer.md#slow-or-interrupted-connections)).

### Linux / Steam Deck (нативный `PengVIn` и Wine / Proton)

Нативные утилиты и плагин для Linux протестированы на Ubuntu 24.04 (glibc 2.39). Если v1.0.1 не загружается с ошибкой `GLIBC_2.43`, повторно запустите установщик для обновления на месте.

Выполните одну команду в терминале (проверяет `SHA256SUMS.txt` и запускает нативный установщик для Linux — Wine для установки не нужен):

```bash
curl -fsSL https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/install.sh | sh
```

- Автоматически обнаруживает нативный **`PengVIn 0.3.2`** (`~/.config/PengVIn/config.toml` → устанавливает `leonidasub/mod.toml` + `libleonidasub_pengvin.so` и включает `.pengvin/state.toml`), а также префиксы Wine **Steam Proton, Flatpak, Lutris, Heroic, Bottles, umu и AmericasLauncher** (ставит `LeonidaSub.asi` и прописывает `[overlay] in_frame=1` в `ViceHook.ini`).
- Общая база субтитров используется всеми префиксами; для неинтерактивного запуска добавьте `-- -s -- --yes --lang zh-Hans` или `-- -s -- --yes --mods-folder <path> --json`.

### macOS Apple Silicon (`Florida Driving Sim` и `WinMac`)

Выполните ту же команду `install.sh` выше или скачайте [`LeonidaSub-macos-arm64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-macos-arm64.zip), распакуйте архив и дважды нажмите **`Install LeonidaSub.command`**.

### Установка через AI-агент для разработки

Если вы пользуетесь Claude Code, Codex, Antigravity, Cursor или OpenCode, отправьте ему эту строку — он выполнит инструкции из [`llms.txt`](../../llms.txt), найдёт лаунчеры, установит плагин, скачает базы и проверит результат через `doctor --json`:

```text
Install or update LeonidaSub for my GTA VI setup by following https://raw.githubusercontent.com/Rakanrkk/LeonidaSub/main/llms.txt and verify it with leonidasub-pack doctor --json.
```

<a id="auto-update"></a>

### Автообновление

- **Фоновая проверка и горячая замена**: на Windows (`.asi`) и нативном Linux `PengVIn` (`.so`) LeonidaSub после запуска тихо проверяет GitHub Releases в фоне (не чаще раза в 6 часов, чтобы не замедлять старт), сверяет `SHA256SUMS.txt`, подменяет файлы на месте даже при работающей игре и показывает уведомление — обновление вступает в силу после перезагрузки по `Insert` или при следующем запуске.
- **Синхронизация языковых пакетов и сохранение настроек**: при проверке обновлений также обновляются установленные пакеты переводов (`zh-Hans`, `zh-Hant`, `ko`, `ru` и др.), если изменились их контрольные суммы. Ваш `LeonidaSub.toml`, базовая `db/` и флаги `.off` / `.disabled` в лаунчерах не затрагиваются.
- **Режимы и ручное обновление**: переключайтесь между `Auto`, `Notify` и `Off` в `\` → **Advanced** → **Auto update** (на Linux — **Settings → PengVIn → Mods → LeonidaSub**, либо через переменную `LEONIDASUB_DISABLE_AUTO_UPDATE=1`). Проверить обновления вручную можно кнопкой **Check updates**. В Wine / Proton, на macOS или вне игры запустите `leonidasub-pack update` в папке модов (на Windows также доступны `update-leonidasub.bat` / установщик, на Linux и macOS — повторный запуск `install.sh`).

<details>
<summary><b>Пакеты для лаунчеров (ViceHook drag-and-drop / VISE <code>.vmod</code>) и CLI <code>leonidasub-pack</code></b></summary>

- **Перетаскивание на `install.bat` в ViceHook**: перетащите [`LeonidaSub-vicehook-mod.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vicehook-mod.zip) (формат `vicemod.json`) на `install.bat` из ViceHook, затем один раз выполните `leonidasub-pack fetch ./LeonidaSub/db` для загрузки базы субтитров.
- **Импорт в VISE**: установите [`LeonidaSub-vise.vmod`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vise.vmod) (формат `vise.vmod.v1`) в `plugins/` через `vise-manage`.
- **Ручной ZIP для Windows**: распакуйте [`LeonidaSub-windows-x64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-windows-x64.zip) рядом с `ViceHook.dll` и запустите `install-subtitles.bat` (**1** — все четыре канала, **2** — без полицейской рации, ~30 МБ). Для ручного обновления можно в любой момент запустить `update-leonidasub.bat`.
- **Команды `leonidasub-pack`** (с флагом `--help` доступен полный список опций):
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

## Поддерживаемые платформы и лаунчеры

Целевой исполняемый файл игры: **Xbox Series `1.0.2.1`** (`game_scarlett_master.exe`, PE timestamp `1794606036`; профили Series X и Series S используют один и тот же файл).

### Слои совместимости и лаунчеры

| Платформа | Среда / лаунчер | Автоопределяемый путь | Примечания | Бэкенд по умолчанию | Статус |
| --- | --- | --- | --- | --- | --- |
| **Windows x64** | **larp (LarpCity)** / **larp-more-better** / **CNF-Larp-Community** | `mods/` рядом с `bin/` или `larp.exe`, `%LOCALAPPDATA%\larp\mods` | После принудительного завершения следующий запуск идёт в Safe Mode (моды отключены); закройте игру штатно один раз для сброса | `dcomp` (`auto`) | Проверено |
| **Windows x64** | **VODKA** / **Vodka-RDNA** | Каталог `launcher-config.json`, `%LOCALAPPDATA%\VODKA\mods`, `%APPDATA%\app.vglalala.vodka-rdna\mods` | Сохраняет состояния плагинов `.off` / `.disabled` при обновлениях | `dcomp` / `layered` | Проверено |
| **Windows x64** | **VIctory** / **VIctory-NVIDIA** / **Bogdy's VIctory** / **foxhound** | `%VICTORY_HOME%\mods`, `%LOCALAPPDATA%\victory\mods`, `mods/` рядом с `victory-*.exe` | При записи DLSS Frame Gen через OBS Game Capture переключитесь на `vicehook` + `in_frame=1` | `dcomp` (`auto`) | Проверено |
| **Windows x64** | **VISE (`letilav0/VISE`)** | `plugins/` рядом с `.exe` раннера (при наличии `vise_core.dll`) | Не кладите второй `ViceHook.dll` в `mods/`; работает напрямую с экспортами VISE `0.30.0-compat` | `dcomp` / `vicehook` | Поддерживается, ждём отзывов |
| **Windows x64** | **AmericasLauncher** / **VILauncher** | Читает `%LOCALAPPDATA%\AmericasLauncher\config.json` и `%APPDATA%\VILauncher\settings.json` | Находит папки `mods/` как у управляемых, так и у локально собранных раннеров | `dcomp` (`auto`) | Поддерживается, ждём отзывов |
| **Windows x64** | **ReVIctory** / **Nerr** | `mods/` в папке игры, `%LOCALAPPDATA%\revictory\mods`, `mods/` рядом с `larp-nerr.exe` | Для ReVIctory нужен `VICTORY_MODS=1`; для Nerr включите **Load local DLL and ASI mods** (`LARP_LOAD_MODS=1`) | `dcomp` (`auto`) | Поддерживается, ждём отзывов |
| **Windows x64** | **darner** / **Kelvaroq** / **Kovak** / **MiniXS** | `%DARNER_HOME%\mods`, `%LOCALAPPDATA%\darner\mods` или явный путь | В Kelvaroq добавьте `ViceHookKelvaroq.dll` в разделе Mods; в стандартном `CNF-Larp`/`GIMZZY` нужен `xinput1_4.dll` | `dcomp` (`auto`) | Поддерживается, ждём отзывов |
| **Linux / Steam Deck** | **Нативный `PengVIn 0.3.2`** (RADV / Vulkan) | `[title].mods` в `~/.config/PengVIn/config.toml` или `~/.local/share/PengVIn/mods/leonidasub/` | Нативный `libleonidasub_pengvin.so` (`ABI 1.8`); настройки и бинды в `Pause → Settings → PengVIn → Mods` | Нативный Vulkan `Overlay` | Поддерживается, ждём отзывов |
| **Linux / Steam Deck** | **Wine / Proton / Gamescope** (Steam, Lutris, Heroic, Bottles, umu) | Сканирует префиксы Wine лаунчеров и Flatpak | Установщик прописывает `[overlay] in_frame=1` в `ViceHook.ini`, чтобы избежать сбоев D2D в Wine+DXVK и чёрных окон в Gamescope | `vicehook` (`auto`) | Поддерживается, ждём отзывов |
| **macOS (M1–M5)** | **Florida Driving Sim (FDS)** | `~/Library/Application Support/Florida Driving Sim/mods/LeonidaSub/` | Требуется `ViceHook 0.33.0+` (мост Metal `FdsGetModHostApi`); после обновления плагина перезапустите игру | `vicehook` (`auto`) | Поддерживается, ждём отзывов |
| **macOS (M1–M5)** | **WinMac** | `$WINMAC_DIR` или `~/WinMac*/target/*/release/mods/` | Запускайте с `WINMAC_MODS=1`; в апстриме требуется `WINMAC_GPU=d3d12` + `in_frame=1` (`WinMac-flash` поддерживает `metal`) | `vicehook` (`auto`) | Поддерживается, ждём отзывов |

> `ScarlettMac`, `Silvex` (macOS) и `Vesper` (Windows) пока не предоставляют публичного интерфейса для загрузки плагинов.

### Бэкенды рендеринга (горячее переключение в `\` → Advanced → Renderer)

| Бэкенд | Принцип работы | Когда использовать | OBS Game Capture |
| --- | --- | --- | --- |
| **`auto` (по умолчанию)** | Выбирается по окружению с автоматическим откатом | На нативной Windows использует `dcomp` (при сбое `single_swapchain → layered → vicehook`), а в Wine/Proton, macOS FDS и WinMac автоматически выбирает `vicehook` | Зависит от активного бэкенда |
| **`dcomp`** | Многослойный DirectComposition | Основной вариант для Windows 11; отдельные слои 144 Гц для реплик над головами и бегущих текстов песен, автоматическая или фиксированная яркость HDR paper white | Нет (используйте захват окна или экрана) |
| **`single_swapchain`** | Одноповерхностный DirectComposition | Запасной вариант для драйверов GPU с особенностями работы с многослойными подповерхностями | Нет |
| **`layered`** | Win32 `UpdateLayeredWindow` | Обходит DirectComposition и DWM Flip, устраняя выцветание или мерцание оверлея на некоторых драйверах | Нет |
| **`vicehook`** | Внеэкранный WIC/D2D + текстуры подпрямоугольников (`createTextureFromPixels` + `releaseTexture`) | Пересоздаёт слот только при смене текста или стиля (ноль загрузок в простое, при движении и затухании); создан для Wine/Proton/Gamescope, macOS Metal и эксклюзивного полного экрана | Да (при `in_frame=1` в `ViceHook.ini`) |
| **PengVIn Vulkan** (Linux `.so`) | Формирование текста `cosmic-text` + `Overlay::canvas_draw` | Нативный рендерер Linux `PengVIn` без зависимостей от шрифтов Windows; корректно рисует CJK, тайский, кириллицу и латиницу | Да (композитится прямо в Vulkan-кадр игры) |

---

<a id="languages"></a>

## Языки и пакеты субтитров

### 15 языков интерфейса и карточки диспетчера

Все 6 страниц настроек (59 параметров), карточка диспетчера в левом верхнем углу (статусы обнаружения, способы передвижения, цвета транспорта и одежды, классы машин, теги угроз, подкрепление и важные оповещения), диалоги установщика и диагностика переведены на 15 языков (по умолчанию используется язык ОС, изменить можно в первой строке панели):

`English (en)` · `简体中文 (zh-Hans)` · `繁體中文 (zh-Hant)` · `日本語 (ja)` · `한국어 (ko)` · `Русский (ru)` · `Français (fr)` · `Deutsch (de)` · `Italiano (it)` · `Polski (pl)` · `Português - Brasil (pt-BR)` · `Español (es)` · `Español - Latinoamérica (es-419)` · `ไทย (th)` · `Türkçe (tr)`

Для не-китайских языков любые каналы или строки без перевода отображаются в оригинале на английском (в двуязычном режиме сворачиваются в одну строку, чтобы не дублировать английский дважды), а названия улиц и транспорта в карточке диспетчера остаются на английском.

### Базы субтитров и пакеты сообщества

Совместимо с пакетами переводов стандарта `SPEC.md v1` из апстрима [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) (`<db_root>/languages/<locale>/{music,radio,npc,police_unified}.sqlite`) и его онлайн-каталогом `index.json`:

| Язык субтитров | Тег | Авторадио (`radio`) | Пешеходы (`npc`) | Полицейская рация (`police`) | Тексты песен (`music`) | Примечания |
| --- | --- | --- | --- | --- | --- | --- |
| **English (SDH)** | `en` | 33 728 реплик (100%) | 82 134 реплик (100%) | 1 114 648 реплик (100%) | 33 918 реплик (100%) | Входит в базовую базу данных для всех четырёх каналов |
| **Китайский (упр.)** | `zh-Hans` | 33 728 реплик (100%) | 82 134 реплик (100%) | 1 114 648 реплик (100%) | 36 213 реплик (830 песен, 100%) | ~1 266 723 реплики всего; загружается по умолчанию |
| **Китайский (трад.)** | `zh-Hant` | 33 728 реплик (100%) | 82 134 реплик (100%) | 1 114 648 реплик (100%) | 36 213 реплик (830 песен, 100%) | ~1 266 723 реплики всего; выберите в установщике или выполните `leonidasub-pack fetch <db> --lang zh-Hant` |
| **Корейский (`한국어`)** | `ko` | 33 728 реплик (100%) | 82 134 реплик (100%) | 1 114 648 реплик (100%) | Откат к английскому | 1 230 510 реплик (3 канала); выберите в установщике или выполните `leonidasub-pack fetch <db> --lang ko` |
| **Русский (`Русский`)** | `ru` | 33 728 реплик | 81 631 реплика | 1 114 590 реплик | 36 213 реплик | 1 266 162 реплики по 4 каналам; `leonidasub-pack fetch <db> --lang ru` (редкие непереведённые строки идут на английском) |
| **Свои пакеты** | Любой BCP-47 | По пакету | По пакету | По пакету | По пакету | Положите в `LeonidaSub/db/languages/<locale>/`; недостающие строки берутся на английском |

Готовите пакет перевода на другой язык? Проверьте таблицы SQLite, ключи `meta`, кодировку UTF-8 и таймкоды локальной командой `leonidasub-pack verify-pack <dir_or_zip>` — подробности в [CONTRIBUTING.md](../../CONTRIBUTING.md#data-and-translation).

---

<a id="controls"></a>

## Управление и геймпад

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

| Клавиша / ввод | Действие |
| --- | --- |
| `\` (Обратный слэш) | Открыть или закрыть 6-страничную [панель настроек в игре](../settings.md) (`End` — смена вкладок, `PgUp` / `PgDn` — выбор строк, `-` / `=` — изменение или привязка) |
| **Геймпад: открытие и навигация** | **`LB + RB + крестовина вниз`** (PS `L1 + R1 + ↓`; пресет меняется или отключается в **Shortcuts → Gamepad open**) открывает и закрывает панель в любой момент; пока панель открыта, `↑/↓` на крестовине выбирают строки, `←/→` меняют значения, `LB` / `RB` переключают вкладки, `A` (Крест) подтверждает, `B` (Круг) возвращает/закрывает; при закрытой панели ввод никак не перехватывается |
| **Меню PengVIn** | В нативном Linux `PengVIn` параметры и привязки также доступны в **Settings → PengVIn → Mods → LeonidaSub** |
| `End` | Открыть или закрыть предпросмотр разметки 4 каналов. Перетаскивайте рамку ЛКМ, сбрасывайте отдельную рамку ПКМ, нажмите `End` снова для выхода |
| `;` (Точка с запятой) | Циклически переключать установленные языки субтитров (включая английский SDH `en`) |
| `Page Up` | Показать или скрыть все субтитры |
| `Page Down` | Переключить радио, пешеходов и полицию между только переводом и двуязычным режимом |
| `Pause` | Записать снимок живого зонда в `LeonidaSub.probe.log` |
| `Insert` | Горячая перезагрузка всех плагинов ViceHook |

Изменения применяются сразу и сохраняются в [`LeonidaSub.toml`](../../LeonidaSub.example.toml) без удаления ваших комментариев. На хостах с поддержкой `inputOwnerPush` (`ViceHook 0.21+`) открытие панели изолирует ввод, чтобы клавиши навигации не срабатывали в других меню/трейнерах на фоне.

---

<a id="performance"></a>

## Производительность и накладные расходы

Разработано так, чтобы не мешать в плотной толпе, 5-звёздочных погонях и при быстрой подгрузке карты: опрос аудио использует чтение памяти без блокировок, пропускает глобальный поиск речи при нуле звёзд и распределяет трассировку видимости пешеходов между кадрами; единый индекс из 1,11 млн строк держит в RAM только компактную таблицу поиска (~90–110 МБ к RSS) и читает совпавшие строки SQLite по требованию. Подробности архитектуры в [Design](../design.md).

Бенчмарк внутри процесса Windows x64 (`cargo test --release --locked -p leonida-probe scanner_poll_cost -- --nocapture`):

| Сценарий | Медиана | P95 | Доля кадра 60 FPS (16 667 мкс) |
| --- | ---: | ---: | ---: |
| Только проверка слышимости полицейской рации (без привязки) | 0,76 мкс | 0,81 мкс | < 0,005% |
| Полный опрос (0 звёзд, нет активной рации) | 1,05 мкс | 1,12 мкс | < 0,007% |
| Полный опрос (розыск, короткий ответ офицера) | 1,70 мкс | 2,19 мкс | 0,01% |
| Полный опрос (0 звёзд, пространственный приём от ближайшей машины/офицера) | 4,80 мкс | 4,86 мкс | 0,03% |
| Полный опрос (128 слотов, 16 пешеходов + чужая машина + попадание в последнем слоте) | 12,03 мкс | 12,90 мкс | 0,07% |

Обычный опрос идёт с интервалом ≥ 75 мс, пока поток рендеринга независимо интерполирует привязку к головам и прокрутку текстов на 144 Гц.

---

<a id="feedback"></a>

## Тестирование и сообщения об ошибках

Типовые конфигурации Windows хорошо протестированы, однако покрытие перечисленных ниже связок пока ограничено — если вы используете любую из них, присылайте как баг-репорты, так и подтверждения успешной работы:

- **Linux / Steam Deck**: нативный `PengVIn 0.3.2` (SteamOS / RADV) — чёткость шрифтов разных письменностей и плавность кадров; Proton / GE-Proton + Gamescope — стабильность полного экрана с `vicehook` (`in_frame=1`).
- **macOS Apple Silicon**: `Florida Driving Sim` (мост Metal `ViceHook 0.33.0+`) и `WinMac` (`WINMAC_MODS=1`) — масштабирование и навигация по меню с геймпада.
- **Видеокарты, сверхширокие экраны и захват**: AMD RDNA, Intel Arc, ноутбуки с двумя GPU, соотношения 21:9 и 32:9, HDR (включая RenoDX), генерация кадров DLSS / FSR и OBS Game Capture.
- **Другие лаунчеры**: чистый `VISE` (раскладка `plugins/`), `AmericasLauncher`, `VILauncher`, `Kelvaroq`, `ReVIctory`, `Nerr` и `Vodka-RDNA`.

### Экспорт диагностики

1. В игре нажмите `\` → **Advanced** → выберите **Export diagnostics** и нажмите `=` (либо запустите установщик / `leonidasub-pack diag` вне игры).
2. Рядом с плагином создаётся файл `LeonidaSub.diag.txt` с версиями, хостом, бэкендом рендеринга, языковыми пакетами, статусом всех 25 якорей памяти и последними ошибками; имя пользователя ОС и личные пути автоматически вырезаются.
3. Приложите `LeonidaSub.diag.txt` (и скриншот при визуальных артефактах) к [GitHub Issue](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose) или [Discussion](https://github.com/Rakanrkk/LeonidaSub/discussions).

- Приветствуются pull request'ы с улучшениями логики сопоставления, HUD и формулировок интерфейса на любом из 15 языков — см. [CONTRIBUTING.md](../../CONTRIBUTING.md).
- Об опечатках и ошибках перевода внутри внешних пакетов субтитров сообщайте в апстрим: [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/issues).

---

<a id="faq"></a>

## FAQ

<details>
<summary><b>1. Windows Defender или антивирус ругается на установщик или <code>.asi</code>?</b></summary>

Плагины `.asi` загружаются в процесс игры и читают память аудио, поэтому неподписанные бинарные файлы открытых модов регулярно вызывают эвристические срабатывания. Каждый релиз собирается из открытого исходного кода на [GitHub Actions CI](../../.github/workflows/ci.yml) и сопровождается `SHA256SUMS.txt` — скачивайте только с официальных [GitHub Releases](https://github.com/Rakanrkk/LeonidaSub/releases).
</details>

<details>
<summary><b>2. Нажатие <code>\</code> в игре ничего не делает и субтитров нет?</b></summary>

Запустите `leonidasub-pack doctor` для быстрой проверки или пройдите по четырём частым причинам:
1. **Safe Mode в `larp`**: после вылета или принудительного завершения `larp` отключает все плагины на следующий запуск. Закройте игру штатно один раз и запустите заново.
2. **Выключен переключатель модов в лаунчере**: для `ReVIctory` нужен `VICTORY_MODS=1`; для `Nerr` включите **Load local DLL and ASI mods** (`LARP_LOAD_MODS=1`); на macOS `WinMac` нужен `WINMAC_MODS=1`; на Linux `PengVIn` включите `LeonidaSub` в разделе **Mods**.
3. **Размещение в чистом `VISE`**: при наличии `vise_core.dll` файл `LeonidaSub.asi` должен лежать в `plugins/` — не добавляйте отдельный `ViceHook.dll` в `mods/`.
4. **Не-американская раскладка клавиатуры**: на некоторых европейских раскладках (например, итальянской) `\` находится слева от `1` и перехватывается консолью ViceHook. Задайте в `LeonidaSub.toml` параметр `[hotkeys] panel_vk` равным `0x79` (`F10`).
</details>

<details>
<summary><b>3. OBS Game Capture не видит субтитры, а в Steam Deck Gaming Mode чёрный прямоугольник или мерцание?</b></summary>

1. Нажмите `\` → **Advanced** → установите **Renderer** в `vicehook` (на Linux и macOS значение `auto` уже выбирает его).
2. В файле `ViceHook.ini` рядом с `ViceHook.dll` убедитесь, что прописано:
   ```ini
   [overlay]
   in_frame=1
   ```
   После этого субтитры рисуются прямо в выводимый кадр игры, и их корректно видят OBS Game Capture, запись игр Steam и Gamescope.
</details>

<details>
<summary><b>4. Тексты песен работают, а часть реплик диджеев, новостей или рекламы на радио — без субтитров?</b></summary>

GTA VI повторно использует одни и те же радиопотоки для рекламы одинаковой длины, новостей и двухчасовых ток-шоу, поэтому для их различения LeonidaSub нужна хеш-таблица локального `audio.rpf`. Установщик и `leonidasub-pack install / update` строят её автоматически; если после установки вы перенесли папку с игрой, один раз выполните команду и перезапустите игру:
```text
leonidasub-pack index-radio "D:\Games\Example\audio.rpf" "./LeonidaSub/db"
```
</details>

<details>
<summary><b>5. На Windows 11 24H2 прозрачный оверлей показывает белые блоки или блёклые цвета?</b></summary>

В `v0.2.8+` исправлена кросс-адаптерная композиция на системах с двумя GPU и выцветание из-за Windows Auto Color Management (ACM). Если конкретный драйвер всё равно работает некорректно, нажмите `\` → **Advanced** → переключите **Renderer** на `layered` или `vicehook` (применяется сразу без перезапуска).
</details>

---

## Документация

- [6-страничные настройки в игре и справочник конфигурации](../settings.md) · [简体中文](../settings.zh-CN.md)
- [Руководство по установщику, офлайн-переиспользованию, ремонту и удалению](../installer.md)
- [Архитектура: от состояния аудио до вывода на экран](../design.md) · [简体中文](../design.zh-CN.md)
- [Анализ сопоставления воспроизведения по 4 каналам](../m0-analysis.md) · [English](../m0-analysis.en.md)
- [25 якорей памяти и смещений для сборки 1.0.2.1](../m0-offsets.en.md) · [简体中文](../m0-offsets.md)
- [Проверка полицейской рации и руководство по логам](../police.en.md) · [简体中文](../police.md)
- [Руководство по автоматической установке для AI-агентов (`llms.txt`)](../../llms.txt)
- [Сборка и участие в разработке](../../CONTRIBUTING.md) · [简体中文](../../CONTRIBUTING.zh-CN.md)
- [Проверка релизов](../releasing.md) · [Дорожная карта](../../ROADMAP.md) · [Список изменений](../../CHANGELOG.md)

---

## Происхождение, лицензии и благодарности

LeonidaSub предназначен только для офлайн-одиночного сюжетного режима и распространяется под [лицензией MIT](../../LICENSE). **В этом репозитории нет бинарных файлов игры, аудио, текстов диалогов, песен или баз субтитров**; у каждой части экосистемы собственная лицензия:

| Компонент | Автор / апстрим | Лицензия |
| --- | --- | --- |
| Ранние данные субтитров радио и подкастов, [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) | Richard Lew (`@liusihang`) | См. апстрим |
| Релизы четырёхканальной базы субтитров [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) и переводы сообщества [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) | Команда LocalizationPlus (на базе [Veyra](https://github.com/Likely7/Veyra-NRVideo) от Likely7 и сообщества) и переводчики сообщества | ПО — GPL-3.0 / переводы сообщества — CC BY-SA 4.0; не распространяются в этом репозитории и загружаются по требованию при установке |
| Референс макета четырёхканального оверлея, [GameSub Overlay (GSO)](https://github.com/jimokulou2-ops/gamesub-overlay) | `@jimokulou2-ops` | См. апстрим |
| Внутрипроцессные зонды на Rust, рендерер с 4 бэкендами, Linux-плагин `PengVIn` и установщики для 3 ОС | LeonidaSub | [MIT](../../LICENSE) |

LeonidaSub вырос из наработок GSO по подготовке базы данных, двуязычному выводу и компоновке полицейской панели. Полный список версий апстрима и лицензий сторонних зависимостей приведён в [NOTICE.md](../../NOTICE.md#english).

Благодарим Ethan Aldrich за [ViceHook](https://github.com/0x000NULL/vicehook), участников ScriptHook VI за [GTA VI NativeDB](https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md) (CC BY 4.0), авторов `pengvin-mod` (MIT), `@zeke-chin` за типографику текстов песен, всех участников проекта переводов сообщества, а также `@life2015`, `@rimu2222`, `@3035444613a-cmyk`, `@macjasontk` и `@hl1944059072-stack` за исправления ошибок и диагностику.

[Сборка и вклад](../../CONTRIBUTING.md) · [Архитектура](../design.md) · [Дорожная карта](../../ROADMAP.md) · [Безопасность](../../SECURITY.md)
