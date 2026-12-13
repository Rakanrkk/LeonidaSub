# Third-Party Notices & Attributions

LeonidaSub is an original, clean-room, MIT-licensed `.asi` plugin written in Rust.
This repository does not contain or redistribute game binaries, audio assets, proprietary fonts, or third-party subtitle databases.

## Core Ecosystem & ABI References

- **ViceHook** ([`0x000NULL/vicehook`](https://github.com/0x000NULL/vicehook)) — **MIT License**
  - Script hook ABI specification, `.asi` plugin lifecycle, and dynamic export table for GTA VI PC compatibility layers.
- **GTA VI NativeDB** (distributed via ViceHook `data/natives-1794606036.json`) — **CC BY 4.0**
  - Native hash registry, RAGE 9 parameter layout, and 1.0.2.1 RVA metadata.

## External Community Subtitle Datasets & Design Credits

- **Veyra-LocalizationPlus** ([`liusihang/Veyra-LocalizationPlus`](https://github.com/liusihang/Veyra-LocalizationPlus)) & **GTAVI-LocalizationPlus-Translations** ([`liusihang/GTAVI-LocalizationPlus-Translations`](https://github.com/liusihang/GTAVI-LocalizationPlus-Translations)) — **GPL-3.0 / Community Translation Packs**
  - LeonidaSub contains zero source code copied from `Veyra-LocalizationPlus`.
  - Its right-side lyrics panel layout and top-left 3-part police tactical dispatch card design were inspired by the community HUD conventions established by `Veyra-LocalizationPlus`, re-implemented clean-room in Rust + Direct2D/DirectComposition.
  - `leonidasub-pack` fetches or strips user-installed external SQLite subtitle tables from the official upstream GitHub Releases at runtime. Users are responsible for complying with the license terms of any third-party subtitle translation packs they install.
- **Kerosene** ([`ACDevkit/Kerosene`](https://github.com/ACDevkit/Kerosene)) & **VODKA / LarpCity / Darner / VIctory**
  - Compatibility testing and hotkey de-confliction across GTA VI PC compatibility layers.
