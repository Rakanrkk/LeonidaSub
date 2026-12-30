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
<b>Português (Brasil)</b> &nbsp;&middot;&nbsp;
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

<a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe"><b>Baixar Instalador para Windows</b></a> &nbsp;&middot;&nbsp;
<a href="#install">Instalar</a> &nbsp;&middot;&nbsp;
<a href="#auto-update">Atualização automática</a> &nbsp;&middot;&nbsp;
<a href="#supported-platforms">Plataformas</a> &nbsp;&middot;&nbsp;
<a href="#languages">Idiomas</a> &nbsp;&middot;&nbsp;
<a href="#controls">Controles</a> &nbsp;&middot;&nbsp;
<a href="#performance">Desempenho</a> &nbsp;&middot;&nbsp;
<a href="#feedback">Feedback</a> &nbsp;&middot;&nbsp;
<a href="#faq">FAQ</a>

</div>

---

> **[v1.2.3](https://github.com/Rakanrkk/LeonidaSub/releases/tag/v1.2.3)** — corrige a piscada de `DComp` com DLSS 5 Frame Generation nas pausas de rádio/polícia e travamentos de `vicehook` / `single_swapchain` / `layered` em launchers nativos (alternativa WARP `layered`, troca direta `DComp <-> SingleSwapchain`, liberação adiada de texturas e desvio de `presentRegister` sob DLSS FG), além de melhorar a estabilidade das legendas sobre a cabeça com ordenação estável de 24 cm, continuidade de pausa em `GET_GAME_TIMER` e detecção de launchers nativos. [Configurações de layout](../settings.md#layout)

Por padrão, o GTA VI legenda apenas os diálogos da história principal e as cutscenes — locutores de rádio, boletins de notícias, centenas de letras de músicas, conversas de rua pelas quais você passa e comunicações do rádio da polícia durante perseguições ficam sem legendas.

O **LeonidaSub** lê o estado de áudio ativo e a posição dos falantes diretamente dentro do processo do jogo, exibindo legendas em tempo real para os quatro canais junto com um cartão compacto de despacho policial no canto superior esquerdo. Funciona em **Windows x64**, **Linux / Steam Deck** (plugin nativo `PengVIn` `.so` e Wine / Proton) e **macOS Apple Silicon** (apenas modo história offline, compilação alvo `1.0.2.1`, timestamp PE `1794606036`).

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

| Canal | Como funciona |
| --- | --- |
| **Acima dos pedestres** | Acompanha suavemente a cabeça de cada falante a 144 Hz, reduzindo e esmaecendo conforme a distância; distribui conversas sobrepostas longe da mira e dos diálogos nativos, e pode ser ocultado atrás de paredes |
| **Rádio do carro** | Exibe falas de DJs, notícias, programas de debate e anúncios centralizados acima das legendas nativas; usa um índice local de `audio.rpf` para diferenciar anúncios de mesma duração e programas com mais de 2 horas |
| **Rádio da polícia + Cartão de despacho** | Centralizado abaixo dos diálogos nativos. Por padrão aparece apenas em perseguições ativas, buscas com estrelas piscando ou com zero estrelas dentro de uma viatura / ao alcance de uma patrulha próxima — mantendo silêncio em ambientes internos ou ruas comuns. O cartão no canto superior esquerdo resume status visual, dados do veículo, roupas do suspeito e reforços, limpando automaticamente quando as estrelas somem |
| **Letras com rolagem** | Destaca o verso cantado no momento na lateral direita da tela com rolagem suave; aceita exibição original, traduzida ou bilíngue, além de um cartão opcional com faixa e artista |

As legendas se ocultam automaticamente ao pausar, alternar de janela ou entrar em uma cutscene, e permanecem visíveis na Câmera Cinematográfica.

---

<a id="install"></a>

## Instalação e atualização automática

### Instalador para Windows

1. Instale o [ViceHook](https://github.com/0x000NULL/vicehook) (ou [VISE](https://github.com/letilav0/VISE)), feche o jogo e execute [**LeonidaSub-Setup-windows-x64.exe**](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe) ([SHA-256 e notas da versão](https://github.com/Rakanrkk/LeonidaSub/releases/latest)).
2. O instalador encontra seus launchers e a pasta `mods/` automaticamente (`plugins/` para VISE puro). Escolha o idioma das legendas e clique em **Instalar** — ele reaproveita qualquer banco de dados existente ou baixa e verifica um (~165 MiB de download, ~3 GiB descompactado), baixa o pacote de idioma da comunidade escolhido e indexa o `audio.rpf` local.
3. No jogo, pressione `End` para pré-visualizar as quatro regiões (pressione novamente para fechar) e `\` para abrir o painel de configurações com 6 abas (59 opções).

> **Reaproveitamento offline e rede instável**: Em conexões instáveis, coloque os ZIPs de legendas do upstream ao lado do instalador com os nomes originais; ele reaproveita os dados locais e baixa apenas as partes faltantes ([guia](../installer.md#slow-or-interrupted-connections)).

### Linux / Steam Deck (`PengVIn` nativo e Wine / Proton)

As ferramentas e o plugin nativos para Linux são testados no Ubuntu 24.04 (glibc 2.39). Se a v1.0.1 falhar ao carregar com erro `GLIBC_2.43`, execute o instalador novamente para atualizar no local.

Execute um único comando no terminal (verifica `SHA256SUMS.txt` e executa o instalador nativo para Linux — não precisa de Wine para rodar o Setup):

```bash
curl -fsSL https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/install.sh | sh
```

- Detecta o **`PengVIn 0.3.2`** nativo (`~/.config/PengVIn/config.toml` → instala `leonidasub/mod.toml` + `libleonidasub_pengvin.so` e ativa `.pengvin/state.toml`), além de prefixos Wine de **Steam Proton, Flatpak, Lutris, Heroic, Bottles, umu e AmericasLauncher** (instala `LeonidaSub.asi` e define `[overlay] in_frame=1` no `ViceHook.ini`).
- Compartilha um único banco de dados de legendas entre prefixos; acrescente `-- -s -- --yes --lang zh-Hans` ou `-- -s -- --yes --mods-folder <path> --json` para instalação não interativa.

### macOS Apple Silicon (`Florida Driving Sim` e `WinMac`)

Execute o mesmo comando `install.sh` acima, ou baixe [`LeonidaSub-macos-arm64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-macos-arm64.zip), extraia e dê um clique duplo em **`Install LeonidaSub.command`**.

### Deixe seu agente de IA instalar

Se você usa Claude Code, Codex, Antigravity, Cursor ou OpenCode, envie esta linha — ele seguirá o [`llms.txt`](../../llms.txt) para localizar seus launchers, instalar o plugin, baixar os bancos de dados e validar tudo com `doctor --json`:

```text
Install or update LeonidaSub for my GTA VI setup by following https://raw.githubusercontent.com/Rakanrkk/LeonidaSub/main/llms.txt and verify it with leonidasub-pack doctor --json.
```

<a id="auto-update"></a>

### Atualização automática

- **Verificação em segundo plano e troca a quente**: No Windows (`.asi`) e no Linux `PengVIn` nativo (`.so`), o LeonidaSub verifica o GitHub Releases discretamente em segundo plano após iniciar (limitado a uma vez a cada 6 horas para manter a inicialização rápida), valida `SHA256SUMS.txt`, substitui os arquivos do programa mesmo com o jogo aberto e mostra um aviso na tela — ativo ao recarregar com `Insert` ou na próxima abertura.
- **Sincronização de pacotes de idioma e preservação de config**: As verificações também atualizam os pacotes de tradução instalados (`zh-Hans`, `zh-Hant`, `ko`, `ru`, etc.) quando os checksums do upstream mudam, mantendo intactos seu `LeonidaSub.toml`, a base `db/` e os estados `.off` / `.disabled` do launcher.
- **Modos e atualização manual**: Alterne entre `Auto`, `Notify` e `Off` em `\` → **Advanced** → **Auto update** (ou **Settings → PengVIn → Mods → LeonidaSub** no Linux, ou defina `LEONIDASUB_DISABLE_AUTO_UPDATE=1`), ou acione **Check updates** quando quiser. No Wine / Proton, macOS ou fora do jogo, execute `leonidasub-pack update` na pasta de mods (ou `update-leonidasub.bat` / Setup no Windows, ou rode `install.sh` novamente no Linux e macOS).

<details>
<summary><b>Pacotes para launchers (ViceHook arrastar e soltar / VISE <code>.vmod</code>) e CLI <code>leonidasub-pack</code></b></summary>

- **Arrastar para o `install.bat` do ViceHook**: Arraste [`LeonidaSub-vicehook-mod.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vicehook-mod.zip) (formato `vicemod.json`) sobre o `install.bat` do ViceHook e depois execute `leonidasub-pack fetch ./LeonidaSub/db` uma vez para baixar o banco de legendas.
- **Importar no VISE**: Instale [`LeonidaSub-vise.vmod`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vise.vmod) (formato `vise.vmod.v1`) em `plugins/` via `vise-manage`.
- **ZIP manual para Windows**: Extraia [`LeonidaSub-windows-x64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-windows-x64.zip) ao lado de `ViceHook.dll` e execute `install-subtitles.bat` (**1** para os quatro canais, **2** para pular o rádio da polícia com ~30 MiB). Você também pode rodar `update-leonidasub.bat` manualmente quando quiser.
- **Comandos `leonidasub-pack`** (use `--help` para ver todas as opções):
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

## Plataformas e launchers compatíveis

Executável alvo do jogo: **Xbox Series `1.0.2.1`** (`game_scarlett_master.exe`, timestamp PE `1794606036`; os perfis Series X e Series S usam o mesmo executável).

### Camadas de compatibilidade e launchers

| Plataforma | Runtime / Launcher | Caminho detectado automaticamente | Observações | Backend padrão | Status |
| --- | --- | --- | --- | --- | --- |
| **Windows x64** | **larp (LarpCity)** / **larp-more-better** / **CNF-Larp-Community** | `mods/` ao lado de `bin/` ou `larp.exe`, `%LOCALAPPDATA%\larp\mods` | Fechar à força inicia a próxima sessão em Modo de Segurança (mods desativados); feche normalmente uma vez para recuperar | `dcomp` (`auto`) | Verificado |
| **Windows x64** | **VODKA** / **Vodka-RDNA** | pasta de `launcher-config.json`, `%LOCALAPPDATA%\VODKA\mods`, `%APPDATA%\app.vglalala.vodka-rdna\mods` | Preserva estados `.off` / `.disabled` dos plugins durante atualizações | `dcomp` / `layered` | Verificado |
| **Windows x64** | **VIctory** / **VIctory-NVIDIA** / **Bogdy's VIctory** / **foxhound** | `%VICTORY_HOME%\mods`, `%LOCALAPPDATA%\victory\mods`, `mods/` ao lado de `victory-*.exe` | Ao gravar DLSS Frame Gen via Captura de Jogo do OBS, mude para `vicehook` + `in_frame=1` | `dcomp` (`auto`) | Verificado |
| **Windows x64** | **VISE (`letilav0/VISE`)** | `plugins/` ao lado do `.exe` do runner (quando `vise_core.dll` está presente) | Não coloque um segundo `ViceHook.dll` em `mods/`; funciona direto com as exports `0.30.0-compat` do VISE | `dcomp` / `vicehook` | Suportado, feedback bem-vindo |
| **Windows x64** | **AmericasLauncher** / **VILauncher** | Lê `%LOCALAPPDATA%\AmericasLauncher\config.json` e `%APPDATA%\VILauncher\settings.json` | Encontra pastas `mods/` tanto gerenciadas quanto compiladas localmente | `dcomp` (`auto`) | Suportado, feedback bem-vindo |
| **Windows x64** | **ReVIctory** / **Nerr** | `mods/` da pasta do jogo, `%LOCALAPPDATA%\revictory\mods`, `mods/` ao lado de `larp-nerr.exe` | ReVIctory exige `VICTORY_MODS=1`; Nerr exige **Load local DLL and ASI mods** (`LARP_LOAD_MODS=1`) | `dcomp` (`auto`) | Suportado, feedback bem-vindo |
| **Windows x64** | **darner** / **Kelvaroq** / **Kovak** / **MiniXS** | `%DARNER_HOME%\mods`, `%LOCALAPPDATA%\darner\mods`, ou caminho explícito | Kelvaroq exige adicionar `ViceHookKelvaroq.dll` em Mods; `CNF-Larp`/`GIMZZY` padrão exigem `xinput1_4.dll` | `dcomp` (`auto`) | Suportado, feedback bem-vindo |
| **Linux / Steam Deck** | **`PengVIn 0.3.2` nativo** (RADV / Vulkan) | `[title].mods` em `~/.config/PengVIn/config.toml` ou `~/.local/share/PengVIn/mods/leonidasub/` | `libleonidasub_pengvin.so` nativo (`ABI 1.8`); opções e atalhos ficam em `Pause → Settings → PengVIn → Mods` | `Overlay` Vulkan nativo | Suportado, feedback bem-vindo |
| **Linux / Steam Deck** | **Wine / Proton / Gamescope** (Steam, Lutris, Heroic, Bottles, umu) | Vasculha prefixos Wine de launchers e Flatpak | O instalador define `[overlay] in_frame=1` no `ViceHook.ini` para evitar falhas de D2D no Wine+DXVK e janelas pretas no Gamescope | `vicehook` (`auto`) | Suportado, feedback bem-vindo |
| **macOS (M1–M5)** | **Florida Driving Sim (FDS)** | `~/Library/Application Support/Florida Driving Sim/mods/LeonidaSub/` | Exige `ViceHook 0.33.0+` (bridge Metal `FdsGetModHostApi`); reinicie o jogo após atualizar o plugin | `vicehook` (`auto`) | Suportado, feedback bem-vindo |
| **macOS (M1–M5)** | **WinMac** | `$WINMAC_DIR` ou `~/WinMac*/target/*/release/mods/` | Inicie com `WINMAC_MODS=1`; o upstream exige `WINMAC_GPU=d3d12` + `in_frame=1` (`WinMac-flash` suporta `metal`) | `vicehook` (`auto`) | Suportado, feedback bem-vindo |

> `ScarlettMac`, `Silvex` (macOS) e `Vesper` (Windows) atualmente não expõem uma interface pública para carregamento de plugins.

### Backends de renderização (troca a quente em `\` → Advanced → Renderer)

| Backend | Como funciona | Quando usar | Captura de Jogo do OBS |
| --- | --- | --- | --- |
| **`auto` (padrão)** | Escolhe conforme o ambiente com fallback automático | Usa `dcomp` no Windows nativo (com fallback `single_swapchain → layered → vicehook` se necessário) e escolhe `vicehook` automaticamente no Wine/Proton, macOS FDS e WinMac | Segue o backend ativo |
| **`dcomp`** | DirectComposition multicamada | Opção ideal para o dia a dia no Windows 11; usa camadas dedicadas a 144 Hz para legendas acima dos pedestres e letras com rolagem, com branco de papel HDR automático ou fixo | Não (use Captura de Janela/Tela) |
| **`single_swapchain`** | DirectComposition com swapchain único | Alternativa para drivers de GPU com bugs em subcamadas multimídia | Não |
| **`layered`** | Win32 `UpdateLayeredWindow` | Contorna os pipelines DirectComposition e DWM Flip para evitar cores lavadas ou cintilação causadas por drivers | Não |
| **`vicehook`** | WIC/D2D offscreen + texturas de sub-retângulo (`createTextureFromPixels` + `releaseTexture`) | Recria cada slot apenas quando o texto ou estilo muda (zero uploads em repouso, durante movimento ou fade); feito para Wine/Proton/Gamescope, macOS Metal e tela cheia exclusiva | Sim (quando `in_frame=1` está definido no `ViceHook.ini`) |
| **PengVIn Vulkan** (Linux `.so`) | Formatação `cosmic-text` + `Overlay::canvas_draw` | Renderizador nativo Linux `PengVIn` sem dependências de fontes do Windows; exibe CJK, tailandês, cirílico e alfabeto latino com nitidez | Sim (composto dentro do frame Vulkan do jogo) |

---

<a id="languages"></a>

## Idiomas e pacotes de legendas

### 15 idiomas de interface e cartão de despacho

Todas as 6 abas de configurações (59 opções), o cartão de despacho no canto superior esquerdo (avistamentos, meios de locomoção, cores de veículos e roupas, categorias de veículos, marcações de ameaça, reforços e alertas graves), os diálogos do instalador e os diagnósticos suportam 15 idiomas (seguem o idioma do sistema operacional por padrão ou podem ser escolhidos na primeira linha do painel):

`English (en)` · `简体中文 (zh-Hans)` · `繁體中文 (zh-Hant)` · `日本語 (ja)` · `한국어 (ko)` · `Русский (ru)` · `Français (fr)` · `Deutsch (de)` · `Italiano (it)` · `Polski (pl)` · `Português - Brasil (pt-BR)` · `Español (es)` · `Español - Latinoamérica (es-419)` · `ไทย (th)` · `Türkçe (tr)`

Ao usar um idioma diferente do chinês, qualquer canal ou fala sem tradução recorre ao texto original em inglês limpo (colapsado em uma única linha no modo bilíngue em vez de duplicar o inglês), e os nomes de ruas e veículos no cartão de despacho permanecem em inglês.

### Bancos de legendas e pacotes da comunidade

Compatível com os pacotes de idioma `SPEC.md v1` do upstream [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) (`<db_root>/languages/<locale>/{music,radio,npc,police_unified}.sqlite`) e seu catálogo online `index.json`:

| Idioma das legendas | Tag | Rádio do carro (`radio`) | Pedestres (`npc`) | Rádio da polícia (`police`) | Letras (`music`) | Observações |
| --- | --- | --- | --- | --- | --- | --- |
| **English (SDH)** | `en` | 33.728 falas (100%) | 82.134 falas (100%) | 1.114.648 falas (100%) | 33.918 falas (100%) | Incluído na base de dados nos quatro canais |
| **Chinês Simplificado** | `zh-Hans` | 33.728 falas (100%) | 82.134 falas (100%) | 1.114.648 falas (100%) | 36.213 falas (830 músicas, 100%) | ~1.266.723 falas no total; baixado por padrão |
| **Chinês Tradicional** | `zh-Hant` | 33.728 falas (100%) | 82.134 falas (100%) | 1.114.648 falas (100%) | 36.213 falas (830 músicas, 100%) | ~1.266.723 falas no total; selecione no Setup ou rode `leonidasub-pack fetch <db> --lang zh-Hant` |
| **Coreano (`한국어`)** | `ko` | 33.728 falas (100%) | 82.134 falas (100%) | 1.114.648 falas (100%) | Fallback para inglês | 1.230.510 falas (3 canais); selecione no Setup ou rode `leonidasub-pack fetch <db> --lang ko` |
| **Russo (`Русский`)** | `ru` | 33.728 falas | 81.631 falas | 1.114.590 falas | 36.213 falas | 1.266.162 falas nos 4 canais; `leonidasub-pack fetch <db> --lang ru` (poucas linhas não traduzidas ficam em inglês) |
| **Pacotes personalizados** | Qualquer BCP-47 | Conforme o pacote | Conforme o pacote | Conforme o pacote | Conforme o pacote | Coloque em `LeonidaSub/db/languages/<locale>/`; falas faltantes exibem inglês |

Está criando um pacote de tradução para outro idioma? Rode `leonidasub-pack verify-pack <dir_or_zip>` localmente para verificar tabelas SQLite, chaves `meta`, codificação UTF-8 e timestamps — consulte [CONTRIBUTING.md](../../CONTRIBUTING.md#data-and-translation).

---

<a id="controls"></a>

## Controles e gamepad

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

| Tecla / Entrada | Ação |
| --- | --- |
| `\` (Barra invertida) | Abre ou fecha o [painel de configurações de 6 abas](../settings.md) (`End` troca de aba, `PgUp` / `PgDn` seleciona linhas, `-` / `=` ajusta ou vincula) |
| **Abrir e navegar com controle** | **`LB + RB + Direcional para baixo`** (PS `L1 + R1 + ↓`; troque o atalho ou desative em **Shortcuts → Gamepad open**) abre ou fecha o painel a qualquer momento; com ele aberto, `D-Pad ↑/↓` seleciona, `D-Pad ←/→` ajusta, `LB` / `RB` troca de aba, `A` (Cruz) confirma e `B` (Círculo) volta/fecha; fica totalmente inativo quando fechado |
| **Menu PengVIn** | No Linux `PengVIn` nativo, as opções e atalhos também ficam em **Settings → PengVIn → Mods → LeonidaSub** |
| `End` | Alterna a pré-visualização dos 4 canais. Arraste com o botão esquerdo para mover um quadro, clique com o direito para restaurá-lo e pressione `End` novamente para sair |
| `;` (Ponto e vírgula) | Alterna entre os idiomas de legenda instalados (incluindo `en` English SDH) |
| `Page Up` | Mostra ou oculta todas as legendas |
| `Page Down` | Alterna rádio do carro, pedestres e polícia entre apenas idioma alvo e bilíngue |
| `Pause` | Salva um snapshot de diagnóstico em `LeonidaSub.probe.log` |
| `Insert` | Recarrega todos os plugins no ViceHook |

As alterações entram em vigor na hora e são salvas em [`LeonidaSub.toml`](../../LeonidaSub.example.toml) sem apagar seus comentários. Em hosts com suporte a `inputOwnerPush` (`ViceHook 0.21+`), abrir o painel isola a entrada para que as teclas de navegação não acionem outros menus de trainer atrás dele.

---

<a id="performance"></a>

## Desempenho e consumo de recursos

Projetado para não atrapalhar em multidões densas, perseguições de 5 estrelas ou carregamento rápido do mapa: a leitura de áudio usa acesso à memória sem locks, ignora varreduras globais de fala com zero estrelas e distribui os raycasts de linha de visão dos pedestres entre os quadros; o índice unificado de 1,11M de falas mantém apenas um mapa compacto na RAM (~90–110 MiB de delta RSS) e lê as linhas SQLite correspondentes sob demanda. Detalhes da arquitetura estão em [Design](../design.md).

Benchmark em processo no Windows x64 (`cargo test --release --locked -p leonida-probe scanner_poll_cost -- --nocapture`):

| Cenário | Mediana | P95 | Parcela de um quadro a 60 FPS (16.667 µs) |
| --- | ---: | ---: | ---: |
| Apenas verificação de audibilidade do rádio policial (sem vínculo) | 0,76 µs | 0,81 µs | < 0,005% |
| Varredura completa (0 estrelas, sem receptor ativo) | 1,05 µs | 1,12 µs | < 0,007% |
| Varredura completa (procurado, resposta única de policial) | 1,70 µs | 2,19 µs | 0,01% |
| Varredura completa (0 estrelas, recepção espacial de viatura/policial próximo) | 4,80 µs | 4,86 µs | 0,03% |
| Varredura completa (128 slots com 16 pedestres + frontend de carro externo + acerto espacial no último slot) | 12,03 µs | 12,90 µs | 0,07% |

As varreduras regulares rodam em intervalos ≥ 75 ms, enquanto a thread de renderização interpola o rastreamento de cabeça e a rolagem de letras a 144 Hz de forma independente.

---

<a id="feedback"></a>

## Testes e relatos de bugs

Configurações comuns no Windows já estão bem testadas, mas a cobertura de hardware nas combinações abaixo ainda é limitada — se você usa alguma delas, tanto relatos de problemas quanto confirmações de funcionamento são muito bem-vindos:

- **Linux / Steam Deck**: Nitidez de fontes multi-escrita e frame pacing no `PengVIn 0.3.2` nativo (SteamOS / RADV); estabilidade em tela cheia no Proton / GE-Proton + Gamescope com `vicehook` (`in_frame=1`).
- **macOS Apple Silicon**: Escala e navegação por controle no `Florida Driving Sim` (bridge Metal `ViceHook 0.33.0+`) e `WinMac` (`WINMAC_MODS=1`).
- **GPUs, ultrawide e captura**: AMD RDNA, Intel Arc, notebooks com GPU híbrida, proporções 21:9 e 32:9, HDR (incluindo RenoDX), DLSS / FSR Frame Generation e Captura de Jogo do OBS.
- **Outros launchers**: `VISE` puro (layout `plugins/`), `AmericasLauncher`, `VILauncher`, `Kelvaroq`, `ReVIctory`, `Nerr` e `Vodka-RDNA`.

### Exportando diagnósticos

1. No jogo, pressione `\` → **Advanced** → selecione **Export diagnostics** e pressione `=` (ou execute o Setup / `leonidasub-pack diag` fora do jogo).
2. Isso gera `LeonidaSub.diag.txt` ao lado do plugin — registrando versões, camada host, backend de renderização, pacotes de idioma, status das 25 âncoras de memória e erros recentes, removendo automaticamente seu nome de usuário do sistema e caminhos pessoais.
3. Anexe `LeonidaSub.diag.txt` (mais uma captura de tela em caso de problema visual) em uma [Issue do GitHub](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose) ou [Discussion](https://github.com/Rakanrkk/LeonidaSub/discussions).

- Pull requests para lógica de correspondência, ajustes de HUD e redação da interface em qualquer um dos 15 idiomas são bem-vindos — veja [CONTRIBUTING.md](../../CONTRIBUTING.md).
- Para erros de tradução em pacotes externos de legendas, reporte no upstream em [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/issues).

---

<a id="faq"></a>

## Perguntas frequentes (FAQ)

<details>
<summary><b>1. O Windows Defender ou o antivírus sinalizou o instalador ou o <code>.asi</code>?</b></summary>

Plugins `.asi` carregam dentro do processo do jogo e leem a memória de áudio, o que costuma gerar alertas heurísticos em binários open-source sem assinatura digital. Cada versão é compilada diretamente a partir do código público no [GitHub Actions CI](../../.github/workflows/ci.yml) com `SHA256SUMS.txt` — baixe apenas dos [GitHub Releases](https://github.com/Rakanrkk/LeonidaSub/releases) oficiais.
</details>

<details>
<summary><b>2. Pressionar <code>\</code> não faz nada no jogo e nenhuma legenda aparece?</b></summary>

Execute `leonidasub-pack doctor` para uma checagem rápida ou confira estas quatro causas comuns:
1. **Modo de Segurança do `larp`**: Após um travamento ou fechamento forçado, o `larp` desativa todos os plugins na inicialização seguinte. Saia do jogo normalmente uma vez e abra novamente.
2. **Opção de mods desligada no launcher**: `ReVIctory` exige `VICTORY_MODS=1`; `Nerr` exige **Load local DLL and ASI mods** (`LARP_LOAD_MODS=1`); macOS `WinMac` exige `WINMAC_MODS=1`; Linux `PengVIn` exige ativar `LeonidaSub` em **Mods**.
3. **Posição da pasta no `VISE` puro**: Quando `vise_core.dll` está presente, `LeonidaSub.asi` deve ficar em `plugins/` — não coloque outro `ViceHook.dll` dentro de `mods/`.
4. **Layout de teclado diferente do padrão US**: Em alguns layouts europeus (como o italiano), a tecla `\` fica à esquerda do `1` e é capturada pelo console do ViceHook. Em `LeonidaSub.toml`, defina `[hotkeys] panel_vk` como `0x79` (`F10`).
</details>

<details>
<summary><b>3. A Captura de Jogo do OBS não mostra as legendas, ou o Modo Jogo do Steam Deck exibe caixa preta ou cintilação?</b></summary>

1. Pressione `\` → **Advanced** → defina **Renderer** como `vicehook` (`auto` já faz isso no Linux e no macOS).
2. No `ViceHook.ini` ao lado de `ViceHook.dll`, confirme que você tem:
   ```ini
   [overlay]
   in_frame=1
   ```
   As legendas passam a ser desenhadas diretamente no frame exibido, ficando visíveis nativamente na Captura de Jogo do OBS, na gravação do Steam e no Gamescope.
</details>

<details>
<summary><b>4. As letras de música funcionam, mas alguns trechos de DJ, notícias ou anúncios ficam sem legenda?</b></summary>

O GTA VI reutiliza os mesmos streams de rádio entre anúncios de duração igual, notícias e programas de mais de 2 horas, então o LeonidaSub precisa de uma tabela de hash do seu `audio.rpf` local para diferenciá-los. O Setup e `leonidasub-pack install / update` criam isso automaticamente; se você moveu a pasta do jogo depois, rode uma vez e reinicie o jogo:
```text
leonidasub-pack index-radio "D:\Games\Example\audio.rpf" "./LeonidaSub/db"
```
</details>

<details>
<summary><b>5. O overlay transparente exibe blocos brancos ou cores lavadas no Windows 11 24H2?</b></summary>

A `v0.2.8+` corrige composição cross-adapter em notebooks com GPU dupla e perda de cor do Windows Auto Color Management (ACM). Se um driver específico ainda apresentar problema, pressione `\` → **Advanced** → mude **Renderer** para `layered` ou `vicehook` (aplica na hora, sem reiniciar).
</details>

---

## Documentação

- [Referência das 6 abas de configurações e configuração](../settings.md) · [简体中文](../settings.zh-CN.md)
- [Guia do instalador, uso offline, reparo e remoção](../installer.md)
- [Arquitetura: do estado de áudio à exibição](../design.md) · [简体中文](../design.zh-CN.md)
- [Análise de correspondência dos 4 canais](../m0-analysis.md) · [English](../m0-analysis.en.md)
- [25 âncoras de memória e offsets da build 1.0.2.1](../m0-offsets.en.md) · [简体中文](../m0-offsets.md)
- [Verificação do receptor policial e guia de logs](../police.en.md) · [简体中文](../police.md)
- [Guia de instalação sem interface para agentes de IA (`llms.txt`)](../../llms.txt)
- [Guia de compilação e contribuição](../../CONTRIBUTING.md) · [简体中文](../../CONTRIBUTING.zh-CN.md)
- [Verificação de release](../releasing.md) · [Roadmap](../../ROADMAP.md) · [Changelog](../../CHANGELOG.md)

---

## Origem, licenças e créditos

O LeonidaSub é apenas para o modo história single-player offline e tem código aberto sob a [Licença MIT](../../LICENSE). **Este repositório não contém binários do jogo, áudio, textos de diálogo, letras nem arquivos de banco de dados de legendas**; cada componente do ecossistema possui sua própria licença:

| Componente | Autor / Upstream | Licença |
| --- | --- | --- |
| Dados iniciais de legendas de rádio e podcasts, [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) | Richard Lew (`@liusihang`) | Consulte o upstream |
| Releases do banco de legendas de 4 canais, [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) e traduções da comunidade, [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) | Equipe LocalizationPlus (baseado no [Veyra](https://github.com/Likely7/Veyra-NRVideo) de Likely7 e comunidade) e tradutores voluntários | Software GPL-3.0 / traduções da comunidade CC BY-SA 4.0; não distribuído neste repositório e baixado sob demanda na instalação |
| Referência de layout do overlay de 4 canais, [GameSub Overlay (GSO)](https://github.com/jimokulou2-ops/gamesub-overlay) | `@jimokulou2-ops` | Consulte o upstream |
| Sondas em processo em Rust, renderizador de 4 backends, plugin Linux `PengVIn` e instaladores para 3 sistemas | LeonidaSub | [MIT](../../LICENSE) |

O LeonidaSub partiu da preparação de banco de dados, exibição bilíngue e layout do painel policial do GSO. A lista completa de versões upstream e licenças de dependências de terceiros está em [NOTICE.md](../../NOTICE.md#english).

Agradecimentos a Ethan Aldrich pelo [ViceHook](https://github.com/0x000NULL/vicehook), aos contribuidores do ScriptHook VI por trás do [GTA VI NativeDB](https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md) (CC BY 4.0), aos autores de `pengvin-mod` (MIT), a `@zeke-chin` pela tipografia das letras, a todos no projeto comunitário de tradução e a `@life2015`, `@rimu2222`, `@3035444613a-cmyk`, `@macjasontk` e `@hl1944059072-stack` por correções e diagnósticos.

[Compilar e contribuir](../../CONTRIBUTING.md) · [Arquitetura](../design.md) · [Roadmap](../../ROADMAP.md) · [Segurança](../../SECURITY.md)
