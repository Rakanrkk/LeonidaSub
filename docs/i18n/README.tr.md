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
<a href="README.es-419.md">Español (Latinoamérica)</a> &nbsp;&middot;&nbsp;
<a href="README.th.md">ไทย</a> &nbsp;&middot;&nbsp;
<b>Türkçe</b>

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

<a href="https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe"><b>Windows Kurulumunu İndir</b></a> &nbsp;&middot;&nbsp;
<a href="#install">Kurulum</a> &nbsp;&middot;&nbsp;
<a href="#auto-update">Otomatik Güncelleme</a> &nbsp;&middot;&nbsp;
<a href="#supported-platforms">Platformlar</a> &nbsp;&middot;&nbsp;
<a href="#languages">Diller</a> &nbsp;&middot;&nbsp;
<a href="#controls">Kontroller</a> &nbsp;&middot;&nbsp;
<a href="#performance">Performans</a> &nbsp;&middot;&nbsp;
<a href="#feedback">Geri Bildirim</a> &nbsp;&middot;&nbsp;
<a href="#faq">SSS</a>

</div>

---

> **[v1.2.3](https://github.com/Rakanrkk/LeonidaSub/releases/tag/v1.2.3)** — radyo/polis anons boşluklarında DLSS 5 Frame Generation ile oluşan `DComp` titremesini ve yerel başlatıcılardaki `vicehook` / `single_swapchain` / `layered` çökmelerini giderir (WARP `layered` yedeği, yerinde `DComp <-> SingleSwapchain` geçişi, gecikmeli doku serbest bırakma ve DLSS FG için `presentRegister` atlama); ayrıca baş üstü altyazı kararlılığı ve 24 cm sabit sıralama, `GET_GAME_TIMER` duraklama sürekliliği ve yerel başlatıcı algılama ekler. [Yerleşim ayarları](../settings.md#layout)

GTA VI varsayılan olarak yalnızca ana hikâye diyaloglarını ve ara sahneleri altyazılar; araç radyosu sunucuları ile haber bültenleri, yüzlerce şarkının sözleri, yanından geçtiğiniz sokak sohbetleri ve kovalamaca sırasındaki polis telsizi konuşmaları altyazısız kalır.

**LeonidaSub**, aktif ses durumunu ve konuşmacı konumlarını doğrudan oyun süreci içinden okur; dört kanalın tamamı için gerçek zamanlı altyazıları ve sol üstte kompakt bir polis sevk kartını ekrana getirir. **Windows x64**, **Linux / Steam Deck** (yerel `PengVIn` `.so` eklentisi ve Wine / Proton) ve **macOS Apple Silicon** üzerinde çalışır (yalnızca çevrimdışı tek oyunculu, hedef sürüm `1.0.2.1`, PE timestamp `1794606036`).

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

| Kanal | Davranış |
| --- | --- |
| **Yaya Baş Üstü** | Konuşmacının başını 144 Hz'de akıcı biçimde takip eder, mesafeye göre küçülüp solar; çakışan konuşmaları nişangâh ve yerel altyazılardan uzağa dağıtır, isteğe bağlı olarak duvarların arkasında gizlenir |
| **Araç Radyosu** | DJ sohbetlerini, haberleri, talk şovları ve reklamları yerel diyalogların üzerinde ortalı gösterir; aynı uzunluktaki reklamları ve 2 saati aşan radyo programlarını ayırt etmek için yerel `audio.rpf` kayıt dizinini kullanır |
| **Polis Telsizi + Sevk Kartı** | Yerel diyalogların altında ortalıdır. Varsayılan olarak yalnızca aktif kovalamacalarda, yanıp sönen arama yıldızlarında veya sıfır yıldızda bir polis aracındayken ya da yakındaki devriye/memur menzilindeyken görünür; kapalı mekânlarda ve sıradan sokaklarda sessiz kalır. Sol üstteki kart görüş durumunu, araç bilgilerini, şüpheli kıyafetini ve destek birimlerini özetler, yıldızlar düşünce otomatik temizlenir |
| **Kayan Şarkı Sözleri** | Çalan satırı ekranın sağ tarafında akıcı kaydırmayla vurgular; orijinal, çeviri veya çift dilli görünüm ile isteğe bağlı parça/sanatçı kartını destekler |

Altyazılar duraklatma ekranında, Alt-Tab yapıldığında ve ara sahnelerde otomatik gizlenir; Sinematik Kamera modunda ise görünür kalır.

---

<a id="install"></a>

## Kurulum ve Otomatik Güncelleme

### Windows Kurulum Programı

1. [ViceHook](https://github.com/0x000NULL/vicehook) (veya [VISE](https://github.com/letilav0/VISE)) kurun, oyunu kapatın ve [**LeonidaSub-Setup-windows-x64.exe**](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-Setup-windows-x64.exe) dosyasını çalıştırın ([SHA-256 ve sürüm notları](https://github.com/Rakanrkk/LeonidaSub/releases/latest)).
2. Kurulum başlatıcılarınızı ve `mods/` klasörünü otomatik bulur (saf VISE için `plugins/`). Altyazı dilinizi seçin ve **Install**'a tıklayın; mevcut veritabanını yeniden kullanır ya da indirip doğrular (~165 MiB indirme, açıldığında ~3 GiB), seçtiğiniz topluluk dil paketini çeker ve yerel `audio.rpf` dosyasını dizinler.
3. Oyunda dört bölgeyi önizlemek için `End` tuşuna (kapatmak için tekrar), 6 sayfalık ayar panelini (59 seçenek) açmak için `\` tuşuna basın.

> **Çevrimdışı ve Kararsız Bağlantı**: Bağlantınız kesiliyorsa kaynak altyazı ZIP dosyalarını orijinal adlarıyla kurulum dosyasının yanına bırakın; Setup yerel veriyi kullanıp yalnızca eksik aralıkları indirir ([rehber](../installer.md#slow-or-interrupted-connections)).

### Linux / Steam Deck (Yerel `PengVIn` ve Wine / Proton)

Yerel Linux araçları ve eklentisi Ubuntu 24.04 (glibc 2.39) üzerinde test edilmiştir. v1.0.1 sürümü `GLIBC_2.43` hatasıyla yüklenemiyorsa yerinde yükseltmek için kurulum betiğini yeniden çalıştırın.

Terminalde tek bir komut çalıştırın (`SHA256SUMS.txt` doğrulaması yapar ve yerel Linux kurulumunu başlatır — kurulum için Wine gerekmez):

```bash
curl -fsSL https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/install.sh | sh
```

- Yerel **`PengVIn 0.3.2`** (`~/.config/PengVIn/config.toml` → `leonidasub/mod.toml` + `libleonidasub_pengvin.so` kurar ve `.pengvin/state.toml` dosyasını etkinleştirir) ile **Steam Proton, Flatpak, Lutris, Heroic, Bottles, umu ve AmericasLauncher** Wine öneklerini otomatik algılar (`LeonidaSub.asi` kurar ve `ViceHook.ini` içine `[overlay] in_frame=1` yazar).
- Tek bir altyazı veritabanını önekler arasında paylaşır; etkileşimsiz kurulum için `-- -s -- --yes --lang zh-Hans` veya `-- -s -- --yes --mods-folder <path> --json` ekleyin.

### macOS Apple Silicon (`Florida Driving Sim` ve `WinMac`)

Yukarıdaki aynı `install.sh` komutunu çalıştırın ya da [`LeonidaSub-macos-arm64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-macos-arm64.zip) dosyasını indirip açın ve **`Install LeonidaSub.command`** dosyasına çift tıklayın.

### Yapay Zekâ Kodlama Ajanınıza Kurdurun

Claude Code, Codex, Antigravity, Cursor veya OpenCode kullanıyorsanız şu satırı gönderin; [`llms.txt`](../../llms.txt) dosyasını izleyerek başlatıcılarınızı bulur, eklentiyi kurar, veritabanlarını indirir ve `doctor --json` ile doğrular:

```text
Install or update LeonidaSub for my GTA VI setup by following https://raw.githubusercontent.com/Rakanrkk/LeonidaSub/main/llms.txt and verify it with leonidasub-pack doctor --json.
```

<a id="auto-update"></a>

### Otomatik Güncelleme

- **Arka plan kontrolü ve sıcak değişim**: Windows (`.asi`) ve yerel Linux `PengVIn` (`.so`) sürümlerinde LeonidaSub, açılıştan sonra arka planda GitHub Releases'ı sessizce kontrol eder (başlangıcı yavaşlatmamak için 6 saatte bir sınırlandırılmıştır), `SHA256SUMS.txt` doğrulaması yapar, oyun çalışırken bile program dosyalarını yerinde değiştirir ve oyun içi bildirim gösterir — güncelleme `Insert` ile yeniden yüklemede veya sonraki açılışta etkinleşir.
- **Dil paketi eşitleme ve ayar koruma**: Güncelleme kontrolleri, yukarı akış sağlama toplamları değiştiğinde kurulu topluluk çeviri paketlerini (`zh-Hans`, `zh-Hant`, `ko`, `ru` vb.) de yeniler; `LeonidaSub.toml` dosyanıza, temel `db/` klasörüne ve başlatıcı `.off` / `.disabled` anahtarlarınıza dokunmaz.
- **Modlar ve elle güncelleme**: `\` → **Advanced** → **Auto update** altından (Linux'ta **Settings → PengVIn → Mods → LeonidaSub**, veya `LEONIDASUB_DISABLE_AUTO_UPDATE=1` ortam değişkeniyle) `Auto`, `Notify` ve `Off` arasında geçiş yapın ya da dilediğiniz zaman **Check updates** seçeneğini çalıştırın. Wine / Proton, macOS veya oyun dışında mods klasöründe `leonidasub-pack update` çalıştırabilirsiniz (Windows'ta `update-leonidasub.bat` / Setup, Linux ve macOS'ta `install.sh` tekrar çalıştırmak da günceller).

<details>
<summary><b>Başlatıcı Paketleri (ViceHook Sürükle-Bırak / VISE <code>.vmod</code>) ve <code>leonidasub-pack</code> CLI</b></summary>

- **ViceHook `install.bat` üzerine bırakma**: [`LeonidaSub-vicehook-mod.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vicehook-mod.zip) (`vicemod.json` biçimi) dosyasını ViceHook'un `install.bat` dosyasına sürükleyin, ardından altyazı veritabanı için bir kez `leonidasub-pack fetch ./LeonidaSub/db` çalıştırın.
- **VISE içine aktarma**: [`LeonidaSub-vise.vmod`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-vise.vmod) (`vise.vmod.v1` biçimi) dosyasını `vise-manage` ile `plugins/` klasörüne kurun.
- **Elle Windows ZIP**: [`LeonidaSub-windows-x64.zip`](https://github.com/Rakanrkk/LeonidaSub/releases/latest/download/LeonidaSub-windows-x64.zip) arşivini `ViceHook.dll` yanına açıp `install-subtitles.bat` çalıştırın (**1** dört kanalın tamamı, **2** polis telsizi olmadan ~30 MiB). İstediğiniz zaman `update-leonidasub.bat` çalıştırarak elle güncelleyebilirsiniz.
- **`leonidasub-pack` komutları** (tüm parametreler için `--help` verin):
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

## Desteklenen Platformlar ve Başlatıcılar

Hedef oyun yürütülebilir dosyası: **Xbox Series `1.0.2.1`** (`game_scarlett_master.exe`, PE timestamp `1794606036`; Series X ve Series S profilleri aynı dosyayı kullanır).

### Uyumluluk Katmanları ve Başlatıcılar

| Platform | Çalışma Zamanı / Başlatıcı | Otomatik Algılanan Yol | Notlar | Varsayılan Arka Uç | Durum |
| --- | --- | --- | --- | --- | --- |
| **Windows x64** | **larp (LarpCity)** / **larp-more-better** / **CNF-Larp-Community** | `bin/` veya `larp.exe` yanındaki `mods/`, `%LOCALAPPDATA%\larp\mods` | Zorla kapatmak bir sonraki açılışı Safe Mode'a (modlar kapalı) geçirir; düzeltmek için oyunu bir kez normal kapatın | `dcomp` (`auto`) | Doğrulandı |
| **Windows x64** | **VODKA** / **Vodka-RDNA** | `launcher-config.json` dizini, `%LOCALAPPDATA%\VODKA\mods`, `%APPDATA%\app.vglalala.vodka-rdna\mods` | Güncellemelerde `.off` / `.disabled` eklenti durumlarını korur | `dcomp` / `layered` | Doğrulandı |
| **Windows x64** | **VIctory** / **VIctory-NVIDIA** / **Bogdy's VIctory** / **foxhound** | `%VICTORY_HOME%\mods`, `%LOCALAPPDATA%\victory\mods`, `victory-*.exe` yanındaki `mods/` | DLSS Frame Gen'i OBS Game Capture ile kaydederken `vicehook` + `in_frame=1` kullanın | `dcomp` (`auto`) | Doğrulandı |
| **Windows x64** | **VISE (`letilav0/VISE`)** | Çalıştırıcı `.exe` yanındaki `plugins/` (`vise_core.dll` mevcutsa) | `mods/` içine ikinci bir `ViceHook.dll` koymayın; VISE `0.30.0-compat` dışa aktarımlarıyla doğrudan çalışır | `dcomp` / `vicehook` | Destekleniyor, geri bildirim bekleniyor |
| **Windows x64** | **AmericasLauncher** / **VILauncher** | `%LOCALAPPDATA%\AmericasLauncher\config.json` ve `%APPDATA%\VILauncher\settings.json` dosyalarını okur | Hem yönetilen hem de yerel derlenen çalıştırıcıların `mods/` klasörlerini bulur | `dcomp` (`auto`) | Destekleniyor, geri bildirim bekleniyor |
| **Windows x64** | **ReVIctory** / **Nerr** | Oyun klasörü `mods/`, `%LOCALAPPDATA%\revictory\mods`, `larp-nerr.exe` yanındaki `mods/` | ReVIctory için `VICTORY_MODS=1`; Nerr için **Load local DLL and ASI mods** (`LARP_LOAD_MODS=1`) gerekir | `dcomp` (`auto`) | Destekleniyor, geri bildirim bekleniyor |
| **Windows x64** | **darner** / **Kelvaroq** / **Kovak** / **MiniXS** | `%DARNER_HOME%\mods`, `%LOCALAPPDATA%\darner\mods` veya açık yol | Kelvaroq'ta Mods altına `ViceHookKelvaroq.dll` eklenmelidir; stok `CNF-Larp`/`GIMZZY` için `xinput1_4.dll` gerekir | `dcomp` (`auto`) | Destekleniyor, geri bildirim bekleniyor |
| **Linux / Steam Deck** | **Yerel `PengVIn 0.3.2`** (RADV / Vulkan) | `~/.config/PengVIn/config.toml` içindeki `[title].mods` veya `~/.local/share/PengVIn/mods/leonidasub/` | Yerel `libleonidasub_pengvin.so` (`ABI 1.8`); ayarlar ve tuş atamaları `Pause → Settings → PengVIn → Mods` altındadır | Yerel Vulkan `Overlay` | Destekleniyor, geri bildirim bekleniyor |
| **Linux / Steam Deck** | **Wine / Proton / Gamescope** (Steam, Lutris, Heroic, Bottles, umu) | Başlatıcı ve Flatpak Wine öneklerini tarar | Kurulum, Wine+DXVK D2D çökmelerini ve Gamescope siyah pencerelerini önlemek için `ViceHook.ini` içine `[overlay] in_frame=1` ekler | `vicehook` (`auto`) | Destekleniyor, geri bildirim bekleniyor |
| **macOS (M1–M5)** | **Florida Driving Sim (FDS)** | `~/Library/Application Support/Florida Driving Sim/mods/LeonidaSub/` | `ViceHook 0.33.0+` (`FdsGetModHostApi` Metal köprüsü) gerektirir; eklenti güncellemelerinden sonra oyunu yeniden başlatın | `vicehook` (`auto`) | Destekleniyor, geri bildirim bekleniyor |
| **macOS (M1–M5)** | **WinMac** | `$WINMAC_DIR` veya `~/WinMac*/target/*/release/mods/` | `WINMAC_MODS=1` ile başlatın; yukarı akış `WINMAC_GPU=d3d12` + `in_frame=1` gerektirir (`WinMac-flash` `metal` destekler) | `vicehook` (`auto`) | Destekleniyor, geri bildirim bekleniyor |

> `ScarlettMac`, `Silvex` (macOS) ve `Vesper` (Windows) şu anda herkese açık bir eklenti yükleme arayüzü sunmamaktadır.

### Render Arka Uçları (`\` → Advanced → Renderer içinden anında değiştirilebilir)

| Arka Uç | Nasıl Çalışır | Ne Zaman Kullanılır | OBS Game Capture |
| --- | --- | --- | --- |
| **`auto` (varsayılan)** | Ortama göre otomatik seçer ve yedekler | Yerel Windows'ta `dcomp` kullanır (gerekirse `single_swapchain → layered → vicehook` sırasına düşer); Wine/Proton, macOS FDS ve WinMac'te otomatik `vicehook` seçer | Etkin arka uca bağlıdır |
| **`dcomp`** | Çok katmanlı DirectComposition | Günlük Windows 11 tercihi; baş üstü altyazılar ve kayan şarkı sözleri için ayrı 144 Hz katmanlar çalıştırır, otomatik veya sabit nit HDR paper white destekler | Hayır (Pencere/Ekran Yakalama kullanın) |
| **`single_swapchain`** | Tek swapchain DirectComposition | Çok yüzeyli alt katmanlarda sorun yaşayan GPU sürücüleri için yedek seçenek | Hayır |
| **`layered`** | Win32 `UpdateLayeredWindow` | Sürücü kaynaklı solukluk veya titreşimi önlemek için DirectComposition ve DWM Flip hatlarını atlar | Hayır |
| **`vicehook`** | Ekran dışı WIC/D2D + alt dikdörtgen dokuları (`createTextureFromPixels` + `releaseTexture`) | Yalnızca metin veya stil değiştiğinde bir yuvayı yeniden oluşturur (boşta, hareket veya solma sırasında sıfır yükleme); Wine/Proton/Gamescope, macOS Metal ve özel tam ekran için tasarlanmıştır | Evet (`ViceHook.ini` içinde `in_frame=1` varsa) |
| **PengVIn Vulkan** (Linux `.so`) | `cosmic-text` şekillendirme + `Overlay::canvas_draw` | Windows yazı tipi bağımlılığı olmayan yerel Linux `PengVIn` işleyicisi; CJK, Tayca, Kiril ve Latin alfabelerini temiz biçimde çizer | Evet (oyunun Vulkan karesi içinde birleştirilir) |

---

<a id="languages"></a>

## Diller ve Altyazı Paketleri

### 15 Arayüz ve Sevk Kartı Dili

6 ayar sayfasının tamamı (59 seçenek), sol üstteki sevk kartı (görüş durumları, ulaşım biçimleri, araç/kıyafet renkleri, araç sınıfları, tehdit etiketleri, destek birimleri ve kritik uyarılar), kurulum pencereleri ve tanılama 15 dili destekler (varsayılan olarak işletim sistemi dilini izler, panelin ilk satırından değiştirilebilir):

`English (en)` · `简体中文 (zh-Hans)` · `繁體中文 (zh-Hant)` · `日本語 (ja)` · `한국어 (ko)` · `Русский (ru)` · `Français (fr)` · `Deutsch (de)` · `Italiano (it)` · `Polski (pl)` · `Português - Brasil (pt-BR)` · `Español (es)` · `Español - Latinoamérica (es-419)` · `ไทย (th)` · `Türkçe (tr)`

Çince dışındaki dillerde çevirisi olmayan her kanal veya satır temiz orijinal İngilizceye döner (çift dilli modda İngilizceyi iki kez tekrarlamamak için tek satıra iner) ve sevk kartındaki sokak/araç adları İngilizce kalır.

### Altyazı Veritabanları ve Topluluk Paketleri

Yukarı akış [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) `SPEC.md v1` dil paketleriyle (`<db_root>/languages/<locale>/{music,radio,npc,police_unified}.sqlite`) ve çevrimiçi `index.json` kataloğuyla uyumludur:

| Altyazı Dili | Etiket | Araç Radyosu (`radio`) | Yayalar (`npc`) | Polis Telsizi (`police`) | Şarkı Sözleri (`music`) | Notlar |
| --- | --- | --- | --- | --- | --- | --- |
| **English (SDH)** | `en` | 33.728 replik (%100) | 82.134 replik (%100) | 1.114.648 replik (%100) | 33.918 replik (%100) | Dört kanal için temel veritabanına dahildir |
| **Basitleştirilmiş Çince** | `zh-Hans` | 33.728 replik (%100) | 82.134 replik (%100) | 1.114.648 replik (%100) | 36.213 replik (830 şarkı, %100) | Toplam ~1.266.723 replik; varsayılan olarak indirilir |
| **Geleneksel Çince** | `zh-Hant` | 33.728 replik (%100) | 82.134 replik (%100) | 1.114.648 replik (%100) | 36.213 replik (830 şarkı, %100) | Toplam ~1.266.723 replik; Setup'tan seçin veya `leonidasub-pack fetch <db> --lang zh-Hant` çalıştırın |
| **Korece (`한국어`)** | `ko` | 33.728 replik (%100) | 82.134 replik (%100) | 1.114.648 replik (%100) | İngilizceye döner | Toplam 1.230.510 replik (3 kanal); Setup'tan seçin veya `leonidasub-pack fetch <db> --lang ko` çalıştırın |
| **Rusça (`Русский`)** | `ru` | 33.728 replik | 81.631 replik | 1.114.590 replik | 36.213 replik | 4 kanalda toplam 1.266.162 replik; `leonidasub-pack fetch <db> --lang ru` (az sayıda çevrilmemiş satır İngilizce görünür) |
| **Özel Paketler** | Herhangi bir BCP-47 | Pakete göre | Pakete göre | Pakete göre | Pakete göre | `LeonidaSub/db/languages/<locale>/` içine bırakın; eksik satırlar İngilizceye döner |

Başka bir dil için çeviri paketi mi hazırlıyorsunuz? SQLite tablolarını, `meta` anahtarlarını, UTF-8 kodlamasını ve zaman damgalarını doğrulamak için yerelde `leonidasub-pack verify-pack <dir_or_zip>` çalıştırın — ayrıntılar [CONTRIBUTING.md](../../CONTRIBUTING.md#data-and-translation) içinde.

---

<a id="controls"></a>

## Kontroller ve Oyun Kumandası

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

| Tuş / Giriş | Eylem |
| --- | --- |
| `\` (Ters eğik çizgi) | 6 sayfalık [oyun içi ayar panelini](../settings.md) açar veya kapatır (`End` sekme değiştirir, `PgUp` / `PgDn` satır seçer, `-` / `=` ayarlar veya tuş atar) |
| **Kumanda ile Açma ve Gezinme** | **`LB + RB + Yön Tuşu Aşağı`** (PS `L1 + R1 + ↓`; **Shortcuts → Gamepad open** altından önayar değiştirilebilir veya kapatılabilir) paneli her an açıp kapatır; açıkken `Yukarı/Aşağı` satır seçer, `Sol/Sağ` ayar değiştirir, `LB` / `RB` sekme değiştirir, `A` (Çarpı) onaylar, `B` (Daire) geri döner/kapatır; kapalıyken kumanda girişine hiç dokunulmaz |
| **PengVIn Menüsü** | Yerel Linux `PengVIn` üzerinde seçenekler ve tuş atamaları **Settings → PengVIn → Mods → LeonidaSub** altında da bulunur |
| `End` | 4 kanallı yerleşim önizlemesini aç/kapat. Çerçeveyi taşımak için sol tıkla sürükle, tek çerçeveyi sıfırlamak için sağ tıkla, çıkmak için `End` tuşuna tekrar bas |
| `;` (Noktalı virgül) | Kurulu altyazı dilleri arasında geçiş yap (`en` İngilizce SDH dahil) |
| `Page Up` | Tüm altyazıları göster veya gizle |
| `Page Down` | Araç radyosu, yayalar ve polisi yalnızca hedef dil ile çift dilli mod arasında değiştir |
| `Pause` | `LeonidaSub.probe.log` dosyasına canlı probe anlık görüntüsü yaz |
| `Insert` | Tüm ViceHook eklentilerini sıcak yeniden yükle |

Değişiklikler anında uygulanır ve yorumlarınız silinmeden [`LeonidaSub.toml`](../../LeonidaSub.example.toml) dosyasına kaydedilir. `inputOwnerPush` destekleyen sunucularda (`ViceHook 0.21+`) panel açıldığında giriş yalıtılır; böylece gezinme tuşları arkadaki diğer menüleri tetiklemez.

---

<a id="performance"></a>

## Performans ve Kaynak Tüketimi

Yoğun kalabalıklarda, 5 yıldızlı kovalamacalarda ve hızlı harita akışında oyunun önüne geçmeyecek şekilde tasarlanmıştır: ses yoklaması kilitsiz bellek okumaları kullanır, sıfır yıldızda genel konuşma taramalarını atlar ve yaya görüş hattı ışın atımlarını karelere yayar; 1,11 milyon satırlık birleşik konuşma dizini RAM'de yalnızca kompakt bir arama haritası tutar (~90–110 MiB RSS artışı) ve eşleşen SQLite satırlarını gerektiğinde okur. Mimari ayrıntılar [Design](../design.md) belgesindedir.

Süreç içi Windows x64 kıyaslaması (`cargo test --release --locked -p leonida-probe scanner_poll_cost -- --nocapture`):

| Senaryo | Medyan | P95 | 60 FPS Kare Payı (16.667 µs) |
| --- | ---: | ---: | ---: |
| Yalnızca polis alıcısı duyulabilirlik kontrolü (bağlı değil) | 0,76 µs | 0,81 µs | < %0,005 |
| Tam yoklama (0 yıldız, etkin alıcı yok) | 1,05 µs | 1,12 µs | < %0,007 |
| Tam yoklama (aranıyor, memur tek seferlik yanıt) | 1,70 µs | 2,19 µs | %0,01 |
| Tam yoklama (0 yıldız, yakındaki devriye/memur uzamsal alım) | 4,80 µs | 4,86 µs | %0,03 |
| Tam yoklama (128 yuva, 16 yaya + yabancı araç + son yuvada uzamsal eşleşme) | 12,03 µs | 12,90 µs | %0,07 |

Düzenli yoklamalar ≥ 75 ms aralıklarla çalışırken işleme iş parçacığı baş takibini ve şarkı sözü kaydırmasını bağımsız olarak 144 Hz'de enterpole eder.

---

<a id="feedback"></a>

## Test ve Hata Bildirimleri

Yaygın Windows kurulumları iyice test edilmiştir; aşağıdaki kombinasyonlardaki donanım kapsamı ise hâlâ sınırlıdır. Bunlardan birini kullanıyorsanız hem hata bildirimleri hem de sorunsuz çalıştığına dair onaylar çok değerlidir:

- **Linux / Steam Deck**: Yerel `PengVIn 0.3.2` (SteamOS / RADV) çok alfabeli yazı tipi netliği ve kare temposu; Proton / GE-Proton + Gamescope üzerinde `vicehook` (`in_frame=1`) tam ekran kararlılığı.
- **macOS Apple Silicon**: `Florida Driving Sim` (`ViceHook 0.33.0+` Metal köprüsü) ve `WinMac` (`WINMAC_MODS=1`) ölçekleme ve kumanda ile menü gezinmesi.
- **GPU'lar, Ultra Geniş Ekranlar ve Kayıt**: AMD RDNA, Intel Arc, çift GPU'lu dizüstüler, 21:9 ve 32:9 ultra geniş oranlar, HDR (RenoDX dahil), DLSS / FSR Frame Generation ve OBS Game Capture.
- **Diğer Başlatıcılar**: Saf `VISE` (`plugins/` düzeni), `AmericasLauncher`, `VILauncher`, `Kelvaroq`, `ReVIctory`, `Nerr` ve `Vodka-RDNA`.

### Tanılama Dışa Aktarma

1. Oyunda `\` → **Advanced** → **Export diagnostics** seçip `=` tuşuna basın (veya oyun dışında Setup / `leonidasub-pack diag` çalıştırın).
2. Eklentinin yanına `LeonidaSub.diag.txt` kaydedilir; sürümleri, sunucu katmanını, render arka ucunu, dil paketlerini, 25 bellek çıpasının tamamını ve son hataları içerir, işletim sistemi kullanıcı adını ve kişisel yolları otomatik temizler.
3. `LeonidaSub.diag.txt` dosyasını (görsel hatalarda ekran görüntüsüyle birlikte) bir [GitHub Issue](https://github.com/Rakanrkk/LeonidaSub/issues/new/choose) veya [Discussion](https://github.com/Rakanrkk/LeonidaSub/discussions) içine ekleyin.

- Eşleştirme mantığı, HUD iyileştirmeleri ve 15 dilin herhangi birindeki arayüz ifadeleri için pull request'ler memnuniyetle kabul edilir — bkz. [CONTRIBUTING.md](../../CONTRIBUTING.md).
- Harici altyazı paketlerindeki çeviri hatalarını yukarı akışa bildirin: [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations/issues).

---

<a id="faq"></a>

## SSS

<details>
<summary><b>1. Windows Defender veya antivirüs kurulumu ya da <code>.asi</code> dosyasını uyarı olarak işaretliyor mu?</b></summary>

`.asi` eklentileri oyun sürecine yüklenir ve ses belleğini okur; bu nedenle imzasız açık kaynak mod dosyaları sıklıkla sezgisel uyarılara takılır. Her sürüm doğrudan açık kaynaktan [GitHub Actions CI](../../.github/workflows/ci.yml) üzerinde `SHA256SUMS.txt` ile derlenir — yalnızca resmi [GitHub Releases](https://github.com/Rakanrkk/LeonidaSub/releases) sayfasından indirin.
</details>

<details>
<summary><b>2. Oyunda <code>\</code> tuşuna basmak hiçbir şey yapmıyor ve altyazı çıkmıyor mu?</b></summary>

Hızlı kontrol için `leonidasub-pack doctor` çalıştırın veya şu dört yaygın nedene bakın:
1. **`larp` Safe Mode**: Çökme veya zorla kapatma sonrası `larp` bir sonraki açılışta tüm eklentileri kapatır. Oyundan bir kez normal çıkıp tekrar başlatın.
2. **Başlatıcı mod anahtarı kapalı**: `ReVIctory` için `VICTORY_MODS=1`; `Nerr` için **Load local DLL and ASI mods** (`LARP_LOAD_MODS=1`); macOS `WinMac` için `WINMAC_MODS=1`; Linux `PengVIn` için **Mods** altında `LeonidaSub` açık olmalıdır.
3. **Saf `VISE` klasör yerleşimi**: `vise_core.dll` mevcutsa `LeonidaSub.asi` dosyası `plugins/` içine konmalıdır — `mods/` içine ayrı bir `ViceHook.dll` eklemeyin.
4. **ABD dışı klavye düzeni**: Bazı Avrupa düzenlerinde (örneğin İtalyanca) `\` tuşu `1`'in solundadır ve ViceHook konsolu tarafından yakalanır. `LeonidaSub.toml` içinde `[hotkeys] panel_vk` değerini `0x79` (`F10`) yapın.
</details>

<details>
<summary><b>3. OBS Game Capture altyazıları görmüyor veya Steam Deck Gaming Mode'da siyah kutu/titreme mi var?</b></summary>

1. `\` → **Advanced** → **Renderer** ayarını `vicehook` yapın (Linux ve macOS'ta `auto` bunu zaten seçer).
2. `ViceHook.dll` yanındaki `ViceHook.ini` dosyasında şu satırların olduğundan emin olun:
   ```ini
   [overlay]
   in_frame=1
   ```
   Böylece altyazılar doğrudan sunulan oyun karesine çizilir ve OBS Game Capture, Steam Oyun Kaydı ile Gamescope tarafından doğal olarak görünür.
</details>

<details>
<summary><b>4. Şarkı sözleri çalışıyor ama bazı radyo DJ bölümlerinde, haberlerde veya reklamlarda altyazı yok mu?</b></summary>

GTA VI aynı radyo akışlarını eşit uzunluktaki reklamlar, haberler ve 2 saati aşan talk şovlar arasında yeniden kullanır; bu yüzden LeonidaSub'ın bunları ayırt etmek için yerel `audio.rpf` karma tablosuna ihtiyacı vardır. Kurulum ve `leonidasub-pack install / update` bunu otomatik oluşturur; oyun klasörünüzü sonradan taşıdıysanız bir kez çalıştırıp oyunu yeniden başlatın:
```text
leonidasub-pack index-radio "D:\Games\Example\audio.rpf" "./LeonidaSub/db"
```
</details>

<details>
<summary><b>5. Windows 11 24H2 üzerinde saydam kaplama beyaz bloklar veya soluk renkler mi gösteriyor?</b></summary>

`v0.2.8+`, çift GPU çapraz bağdaştırıcı birleştirmeyi ve Windows Auto Color Management (ACM) solukluğunu düzeltir. Belirli bir sürücü hâlâ sorun çıkarırsa `\` → **Advanced** → **Renderer** seçeneğini `layered` veya `vicehook` olarak değiştirin (yeniden başlatmadan anında uygulanır).
</details>

---

## Belgeler

- [Oyun İçi 6 Sayfalık Ayarlar ve Yapılandırma Başvurusu](../settings.md) · [简体中文](../settings.zh-CN.md)
- [Kurulum, Çevrimdışı Yeniden Kullanım, Onarım ve Kaldırma Rehberi](../installer.md)
- [Mimari: Ses Durumundan Sunuma](../design.md) · [简体中文](../design.zh-CN.md)
- [4 Kanallı Oynatma Eşleştirme Analizi](../m0-analysis.md) · [English](../m0-analysis.en.md)
- [Sürüm 1.0.2.1 25 Bellek Çıpası ve Ofsetleri](../m0-offsets.en.md) · [简体中文](../m0-offsets.md)
- [Polis Alıcısı Doğrulama ve Günlük Rehberi](../police.en.md) · [简体中文](../police.md)
- [Yapay Zekâ Ajanı Katılımsız Kurulum Rehberi (`llms.txt`)](../../llms.txt)
- [Derleme ve Katkı Rehberi](../../CONTRIBUTING.md) · [简体中文](../../CONTRIBUTING.zh-CN.md)
- [Sürüm Doğrulama](../releasing.md) · [Yol Haritası](../../ROADMAP.md) · [Değişiklik Günlüğü](../../CHANGELOG.md)

---

## Kökenler, Lisanslar ve Teşekkürler

LeonidaSub yalnızca çevrimdışı tek oyunculu hikâye modu içindir ve [MIT Lisansı](../../LICENSE) altında açık kaynak olarak sunulur. **Bu depo hiçbir oyun ikili dosyası, ses, diyalog metni, şarkı sözü veya altyazı veritabanı dosyası içermez**; ekosistemin her parçası kendi lisansına sahiptir:

| Bileşen | Yazar / Yukarı Akış | Lisans |
| --- | --- | --- |
| Erken radyo ve podcast altyazı verileri, [GTAVI-Radio-ZH](https://github.com/liusihang/GTAVI-Radio-ZH) | Richard Lew (`@liusihang`) | Yukarı akışa bakın |
| Dört kanallı altyazı veritabanı sürümleri, [GameSub / LocalizationPlus](https://github.com/liusihang/Veyra-LocalizationPlus) ve topluluk çevirileri, [GTAVI-LocalizationPlus-Translations](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations) | LocalizationPlus ekibi (Likely7 ve topluluk tarafından geliştirilen [Veyra](https://github.com/Likely7/Veyra-NRVideo) üzerine) ve topluluk çevirmenleri | Yazılım GPL-3.0 / topluluk çevirileri CC BY-SA 4.0; bu depoda dağıtılmaz ve kurulum sırasında talep üzerine indirilir |
| Dört kanallı kaplama düzeni referansı, [GameSub Overlay (GSO)](https://github.com/jimokulou2-ops/gamesub-overlay) | `@jimokulou2-ops` | Yukarı akışa bakın |
| Rust süreç içi yoklamalar, 4 arka uçlu işleyici, Linux `PengVIn` eklentisi ve 3 işletim sistemi kurucusu | LeonidaSub | [MIT](../../LICENSE) |

LeonidaSub, GSO'nun veritabanı hazırlama, çift dilli gösterim ve polis paneli düzeninden doğmuştur. Tüm yukarı akış sürümleri ve üçüncü taraf bağımlılık lisansları [NOTICE.md](../../NOTICE.md#english) içinde listelenmektedir.

[ViceHook](https://github.com/0x000NULL/vicehook) için Ethan Aldrich'e, [GTA VI NativeDB](https://github.com/modpapi/scripthook-vi/blob/505c54aa90cecba32b4bcf3b325e5c89a20ca0d6/nativedb/README.md) (CC BY 4.0) için ScriptHook VI katkıcılarına, `pengvin-mod` (MIT) yazarlarına, şarkı sözü tipografisi için `@zeke-chin`'e, topluluk çeviri projesindeki herkese ve hata düzeltmeleri ile tanılamalar için `@life2015`, `@rimu2222`, `@3035444613a-cmyk`, `@macjasontk` ve `@hl1944059072-stack`'e teşekkürler.

[Derleme ve katkı](../../CONTRIBUTING.md) · [Mimari](../design.md) · [Yol Haritası](../../ROADMAP.md) · [Güvenlik](../../SECURITY.md)
