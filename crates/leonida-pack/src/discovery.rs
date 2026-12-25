use crate::TempFileGuard;
use anyhow::{ensure, Result};
use leonida_core::i18n::Locale;
use object::{read::pe::PeFile64, Architecture, Object, ObjectKind};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    env, fs,
    io::Write,
    path::{absolute, Path, PathBuf},
};
use thiserror::Error;
use toml_edit::{value, DocumentMut};

pub const GAME: &str = "game_scarlett_master.exe";
pub const HOOK: &str = "ViceHook.dll";
pub const VISE_CORE: &str = "vise_core.dll";
pub const PENGVIN_MOD_ID: &str = "leonidasub";
pub const PENGVIN_LIBRARY: &str = "libleonidasub_pengvin.so";

const LAYERS: &[&str] = &[
    "larp.exe",
    "larp-nerr.exe",
    "vodka.exe",
    "victory.exe",
    "victory-amd.exe",
    "victory-nvidia.exe",
    "victory-intel.exe",
    "darner.exe",
    "kelvaroq-engine.exe",
    "kovak.exe",
    "minixs.exe",
    "leonida.exe",
    "winmac.exe",
];

pub const REQUIRED_VICEHOOK_EXPORTS: &[&str] = &[
    "scriptRegister",
    "scriptUnregister",
    "scriptWait",
    "nativeInit",
    "nativePush64",
    "nativeCall",
    "nativeExists",
    "keyboardHandlerRegister",
    "keyboardHandlerUnregister",
    "blockGameInput",
    "drawRect",
    "drawText",
    "createTexture",
    "drawImage",
    "showNotification",
    "getGameVersion",
    "getHookVersion",
    "logLine",
    "getGameBase",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeKind {
    ViceHook,
    VisePure,
    PengVIn,
    WineProton,
    FloridaDrivingSim,
    WinMac,
    Keystone,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Installation {
    pub game: Option<PathBuf>,
    pub mods: PathBuf,
    pub kind: RuntimeKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub launcher: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hints: Vec<String>,
}

#[derive(Debug, Error)]
pub enum DiscoveryError {
    #[error("Invalid mods directory or symlink: {0}")]
    InvalidDirectory(PathBuf),
    #[error("Missing valid {0}")]
    MissingHook(PathBuf),
    #[error("Cannot read {path}: {source}")]
    ReadHook {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("ViceHook.dll is not a valid 64-bit PE file: {0}")]
    InvalidPe(String),
    #[error("Windows x64 ViceHook.dll is required")]
    WrongArchitecture,
    #[error("ViceHook.dll is missing required exports: {0}")]
    MissingExports(String),
    #[error("No compatible ViceHook.dll or supported runtime found in {0}")]
    NotFoundInExplicit(PathBuf),
    #[error("Invalid path: {0}")]
    Io(#[from] std::io::Error),
}

impl DiscoveryError {
    pub fn localize(&self, locale: Locale) -> String {
        match locale {
            Locale::ZhHans => match self {
                Self::InvalidDirectory(p) => format!("无效的插件目录或目录链接：{}", p.display()),
                Self::MissingHook(p) => format!("找不到有效的 {}", p.display()),
                Self::ReadHook { path, source } => {
                    format!("无法读取 {}：{source}", path.display())
                }
                Self::InvalidPe(detail) => {
                    format!("ViceHook.dll 不是有效的 64 位 PE 文件：{detail}")
                }
                Self::WrongArchitecture => "需要 Windows x64 版 ViceHook.dll".to_string(),
                Self::MissingExports(names) => format!("ViceHook.dll 缺少接口 {names}"),
                Self::NotFoundInExplicit(p) => {
                    format!("{} 内没有 ViceHook.dll 或受支持的运行环境", p.display())
                }
                Self::Io(err) => format!("路径访问失败：{err}"),
            },
            Locale::ZhHant => match self {
                Self::InvalidDirectory(p) => format!("無效的外掛目錄或符號連結：{}", p.display()),
                Self::MissingHook(p) => format!("找不到有效的 {}", p.display()),
                Self::ReadHook { path, source } => {
                    format!("無法讀取 {}：{source}", path.display())
                }
                Self::InvalidPe(detail) => {
                    format!("ViceHook.dll 不是有效的 64 位元 PE 檔案：{detail}")
                }
                Self::WrongArchitecture => "需要 Windows x64 版 ViceHook.dll".to_string(),
                Self::MissingExports(names) => format!("ViceHook.dll 缺少介面 {names}"),
                Self::NotFoundInExplicit(p) => {
                    format!("{} 內沒有 ViceHook.dll 或支援的執行環境", p.display())
                }
                Self::Io(err) => format!("路徑存取失敗：{err}"),
            },
            Locale::Ja => match self {
                Self::InvalidDirectory(p) => {
                    format!("無効な mods フォルダまたはリンク: {}", p.display())
                }
                Self::MissingHook(p) => format!("有効な {} が見つかりません", p.display()),
                Self::ReadHook { path, source } => {
                    format!("{} を読み込めません: {source}", path.display())
                }
                Self::InvalidPe(detail) => {
                    format!("ViceHook.dll は有効な 64-bit PE ではありません: {detail}")
                }
                Self::WrongArchitecture => "Windows x64 版 ViceHook.dll が必要です".to_string(),
                Self::MissingExports(names) => {
                    format!("ViceHook.dll に必要なエクスポートがありません: {names}")
                }
                Self::NotFoundInExplicit(p) => format!(
                    "{} に ViceHook.dll または対応ランタイムがありません",
                    p.display()
                ),
                Self::Io(err) => format!("パスエラー: {err}"),
            },
            Locale::Ko => match self {
                Self::InvalidDirectory(p) => {
                    format!("유효하지 않은 모드 폴더 또는 링크: {}", p.display())
                }
                Self::MissingHook(p) => format!("유효한 {} 파일을 찾을 수 없습니다", p.display()),
                Self::ReadHook { path, source } => {
                    format!("{} 읽기 실패: {source}", path.display())
                }
                Self::InvalidPe(detail) => {
                    format!("ViceHook.dll이 올바른 64비트 PE 파일이 아닙니다: {detail}")
                }
                Self::WrongArchitecture => "Windows x64용 ViceHook.dll이 필요합니다".to_string(),
                Self::MissingExports(names) => {
                    format!("ViceHook.dll에 필수 내보내기가 없습니다: {names}")
                }
                Self::NotFoundInExplicit(p) => format!(
                    "{}에서 ViceHook.dll 또는 지원 런타임을 찾을 수 없습니다",
                    p.display()
                ),
                Self::Io(err) => format!("경로 오류: {err}"),
            },
            Locale::Ru => match self {
                Self::InvalidDirectory(p) => {
                    format!("Недопустимая папка модов или ссылка: {}", p.display())
                }
                Self::MissingHook(p) => format!("Не найден корректный файл {}", p.display()),
                Self::ReadHook { path, source } => {
                    format!("Не удалось прочитать {}: {source}", path.display())
                }
                Self::InvalidPe(detail) => {
                    format!("ViceHook.dll не является корректным 64-битным PE: {detail}")
                }
                Self::WrongArchitecture => {
                    "Требуется 64-битная версия ViceHook.dll для Windows".to_string()
                }
                Self::MissingExports(names) => {
                    format!("В ViceHook.dll отсутствуют экспорты: {names}")
                }
                Self::NotFoundInExplicit(p) => format!(
                    "В {} не найден ViceHook.dll или поддерживаемый загрузчик",
                    p.display()
                ),
                Self::Io(err) => format!("Ошибка пути: {err}"),
            },
            Locale::Fr => match self {
                Self::InvalidDirectory(p) => {
                    format!("Dossier mods invalide ou lien symbolique : {}", p.display())
                }
                Self::MissingHook(p) => format!("Fichier valide introuvable : {}", p.display()),
                Self::ReadHook { path, source } => {
                    format!("Impossible de lire {} : {source}", path.display())
                }
                Self::InvalidPe(detail) => {
                    format!("ViceHook.dll n'est pas un fichier PE 64 bits valide : {detail}")
                }
                Self::WrongArchitecture => "ViceHook.dll Windows x64 requis".to_string(),
                Self::MissingExports(names) => {
                    format!("Exports requis manquants dans ViceHook.dll : {names}")
                }
                Self::NotFoundInExplicit(p) => format!(
                    "Aucun ViceHook.dll ou environnement compatible trouvé dans {}",
                    p.display()
                ),
                Self::Io(err) => format!("Erreur d'accès : {err}"),
            },
            Locale::De => match self {
                Self::InvalidDirectory(p) => {
                    format!("Ungültiger Mods-Ordner oder Symlink: {}", p.display())
                }
                Self::MissingHook(p) => format!("Gültige Datei nicht gefunden: {}", p.display()),
                Self::ReadHook { path, source } => {
                    format!("{} konnte nicht gelesen werden: {source}", path.display())
                }
                Self::InvalidPe(detail) => {
                    format!("ViceHook.dll ist keine gültige 64-Bit-PE-Datei: {detail}")
                }
                Self::WrongArchitecture => "Windows x64 ViceHook.dll erforderlich".to_string(),
                Self::MissingExports(names) => format!("Fehlende Exporte in ViceHook.dll: {names}"),
                Self::NotFoundInExplicit(p) => format!(
                    "Kein ViceHook.dll oder unterstützter Loader in {} gefunden",
                    p.display()
                ),
                Self::Io(err) => format!("Pfadfehler: {err}"),
            },
            Locale::It => match self {
                Self::InvalidDirectory(p) => {
                    format!("Cartella mods non valida o symlink: {}", p.display())
                }
                Self::MissingHook(p) => format!("File valido mancante: {}", p.display()),
                Self::ReadHook { path, source } => {
                    format!("Impossibile leggere {}: {source}", path.display())
                }
                Self::InvalidPe(detail) => {
                    format!("ViceHook.dll non è un file PE a 64 bit valido: {detail}")
                }
                Self::WrongArchitecture => "È richiesto ViceHook.dll per Windows x64".to_string(),
                Self::MissingExports(names) => {
                    format!("Esportazioni mancanti in ViceHook.dll: {names}")
                }
                Self::NotFoundInExplicit(p) => format!(
                    "Nessun ViceHook.dll o runtime supportato trovato in {}",
                    p.display()
                ),
                Self::Io(err) => format!("Errore percorso: {err}"),
            },
            Locale::Pl => match self {
                Self::InvalidDirectory(p) => {
                    format!("Nieprawidłowy katalog modów lub link: {}", p.display())
                }
                Self::MissingHook(p) => format!("Brak prawidłowego pliku {}", p.display()),
                Self::ReadHook { path, source } => {
                    format!("Nie można odczytać {}: {source}", path.display())
                }
                Self::InvalidPe(detail) => {
                    format!("ViceHook.dll nie jest prawidłowym plikiem PE 64-bit: {detail}")
                }
                Self::WrongArchitecture => {
                    "Wymagany jest plik ViceHook.dll dla Windows x64".to_string()
                }
                Self::MissingExports(names) => {
                    format!("Brakujące eksporty w ViceHook.dll: {names}")
                }
                Self::NotFoundInExplicit(p) => format!(
                    "Nie znaleziono ViceHook.dll ani obsługiwanego środowiska w {}",
                    p.display()
                ),
                Self::Io(err) => format!("Błąd ścieżki: {err}"),
            },
            Locale::PtBr => match self {
                Self::InvalidDirectory(p) => {
                    format!("Pasta de mods inválida ou link simbólico: {}", p.display())
                }
                Self::MissingHook(p) => format!("Arquivo válido ausente: {}", p.display()),
                Self::ReadHook { path, source } => {
                    format!("Não foi possível ler {}: {source}", path.display())
                }
                Self::InvalidPe(detail) => {
                    format!("ViceHook.dll não é um arquivo PE 64-bit válido: {detail}")
                }
                Self::WrongArchitecture => "É necessário ViceHook.dll para Windows x64".to_string(),
                Self::MissingExports(names) => {
                    format!("Exportações ausentes em ViceHook.dll: {names}")
                }
                Self::NotFoundInExplicit(p) => format!(
                    "Nenhum ViceHook.dll ou runtime compatível encontrado em {}",
                    p.display()
                ),
                Self::Io(err) => format!("Erro de caminho: {err}"),
            },
            Locale::Es | Locale::Es419 => match self {
                Self::InvalidDirectory(p) => format!(
                    "Carpeta de mods no válida o enlace simbólico: {}",
                    p.display()
                ),
                Self::MissingHook(p) => format!("Falta archivo válido: {}", p.display()),
                Self::ReadHook { path, source } => {
                    format!("No se puede leer {}: {source}", path.display())
                }
                Self::InvalidPe(detail) => {
                    format!("ViceHook.dll no es un archivo PE de 64 bits válido: {detail}")
                }
                Self::WrongArchitecture => "Se requiere ViceHook.dll para Windows x64".to_string(),
                Self::MissingExports(names) => {
                    format!("Faltan exportaciones en ViceHook.dll: {names}")
                }
                Self::NotFoundInExplicit(p) => format!(
                    "No se encontró ViceHook.dll ni un entorno compatible en {}",
                    p.display()
                ),
                Self::Io(err) => format!("Error de ruta: {err}"),
            },
            Locale::Th => match self {
                Self::InvalidDirectory(p) => {
                    format!("โฟลเดอร์ mods ไม่ถูกต้องหรือเป็นลิงก์: {}", p.display())
                }
                Self::MissingHook(p) => format!("ไม่พบไฟล์ที่ถูกต้อง: {}", p.display()),
                Self::ReadHook { path, source } => {
                    format!("ไม่สามารถอ่าน {}: {source}", path.display())
                }
                Self::InvalidPe(detail) => {
                    format!("ViceHook.dll ไม่ใช่ไฟล์ PE 64-bit ที่ถูกต้อง: {detail}")
                }
                Self::WrongArchitecture => "ต้องใช้ ViceHook.dll รุ่น Windows x64".to_string(),
                Self::MissingExports(names) => format!("ViceHook.dll ขาดอินเทอร์เฟซที่จำเป็น: {names}"),
                Self::NotFoundInExplicit(p) => {
                    format!("ไม่พบ ViceHook.dll หรือตัวโหลดที่รองรับใน {}", p.display())
                }
                Self::Io(err) => format!("ข้อผิดพลาดของเส้นทาง: {err}"),
            },
            Locale::Tr => match self {
                Self::InvalidDirectory(p) => {
                    format!("Geçersiz mods klasörü veya sembolik bağ: {}", p.display())
                }
                Self::MissingHook(p) => format!("Geçerli dosya bulunamadı: {}", p.display()),
                Self::ReadHook { path, source } => {
                    format!("{} okunamadı: {source}", path.display())
                }
                Self::InvalidPe(detail) => {
                    format!("ViceHook.dll geçerli bir 64-bit PE dosyası değil: {detail}")
                }
                Self::WrongArchitecture => "Windows x64 ViceHook.dll gerekli".to_string(),
                Self::MissingExports(names) => {
                    format!("ViceHook.dll içinde eksik dışa aktarımlar: {names}")
                }
                Self::NotFoundInExplicit(p) => format!(
                    "{} içinde ViceHook.dll veya desteklenen çalışma zamanı bulunamadı",
                    p.display()
                ),
                Self::Io(err) => format!("Yol hatası: {err}"),
            },
            Locale::En => self.to_string(),
        }
    }
}

pub fn regular(path: &Path, directory: bool) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| {
        #[cfg(windows)]
        let link = {
            use std::os::windows::fs::MetadataExt;
            use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
            meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0
        };
        #[cfg(not(windows))]
        let link = meta.is_symlink();
        !link
            && if directory {
                meta.is_dir()
            } else {
                meta.is_file()
            }
    })
}

pub fn is_pure_vise_dir(mods: &Path) -> bool {
    let parent_has_vise = mods
        .parent()
        .is_some_and(|p| regular(&p.join(VISE_CORE), false));
    let same_has_vise = regular(&mods.join(VISE_CORE), false);
    if parent_has_vise
        && mods
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("plugins"))
    {
        return true;
    }
    same_has_vise && !regular(&mods.join(HOOK), false)
}

pub fn resolve_plugin_dest(mods: &Path, default_name: &str) -> PathBuf {
    let enabled = mods.join(default_name);
    if enabled.is_file() {
        return enabled;
    }
    for suffix in [".off", ".disabled"] {
        let disabled = mods.join(format!("{default_name}{suffix}"));
        if disabled.is_file() {
            return disabled;
        }
    }
    enabled
}

pub fn validate_vicehook_dll(hook: &Path) -> std::result::Result<(), DiscoveryError> {
    if !regular(hook, false) {
        return Err(DiscoveryError::MissingHook(hook.to_owned()));
    }
    let bytes = fs::read(hook).map_err(|source| DiscoveryError::ReadHook {
        path: hook.to_owned(),
        source,
    })?;
    let pe = PeFile64::parse(&*bytes).map_err(|e| DiscoveryError::InvalidPe(e.to_string()))?;
    if pe.architecture() != Architecture::X86_64 || pe.kind() != ObjectKind::Dynamic {
        return Err(DiscoveryError::WrongArchitecture);
    }
    let mut missing = REQUIRED_VICEHOOK_EXPORTS.to_vec();
    let exports = pe
        .exports()
        .map_err(|e| DiscoveryError::InvalidPe(e.to_string()))?;
    for export in exports {
        if let Some(name) = export
            .map_err(|e| DiscoveryError::InvalidPe(e.to_string()))?
            .name()
            .name()
        {
            missing.retain(|item| item.as_bytes() != name);
        }
    }
    if !missing.is_empty() {
        return Err(DiscoveryError::MissingExports(missing.join(", ")));
    }
    Ok(())
}

pub fn validate(mods: &Path) -> std::result::Result<(), DiscoveryError> {
    if !regular(mods, true) {
        return Err(DiscoveryError::InvalidDirectory(mods.to_owned()));
    }
    if is_pure_vise_dir(mods) {
        return Ok(());
    }
    validate_vicehook_dll(&mods.join(HOOK))
}

pub fn validate_installation(target: &Installation) -> std::result::Result<(), DiscoveryError> {
    if !regular(&target.mods, true) {
        return Err(DiscoveryError::InvalidDirectory(target.mods.clone()));
    }
    match target.kind {
        RuntimeKind::VisePure | RuntimeKind::PengVIn | RuntimeKind::FloridaDrivingSim => Ok(()),
        RuntimeKind::ViceHook
        | RuntimeKind::WineProton
        | RuntimeKind::WinMac
        | RuntimeKind::Keystone => {
            if is_pure_vise_dir(&target.mods) {
                Ok(())
            } else {
                validate_vicehook_dll(&target.mods.join(HOOK))
            }
        }
    }
}

pub fn game_dir(path: &Path) -> Option<PathBuf> {
    let root = if path.file_name()?.eq_ignore_ascii_case(GAME) {
        path.parent()?
    } else {
        path
    };
    regular(&root.join(GAME), false).then(|| root.to_owned())
}

pub fn associated_game(mods: &Path) -> Option<PathBuf> {
    for root in mods.ancestors().take(4) {
        if let Some(game) = game_dir(root) {
            return Some(game);
        }
        if let Ok(line) = fs::read_to_string(root.join("game-dir.txt")) {
            let path = Path::new(line.trim_start_matches('\u{feff}').trim().trim_matches('"'));
            if let Some(game) = game_dir(&root.join(path)) {
                return Some(game);
            }
        }
    }
    None
}

fn backup(path: &Path) -> bool {
    path.iter().any(|part| {
        let name = part.to_string_lossy().to_ascii_lowercase();
        name.contains("backup")
            || name.contains("备份")
            || name.ends_with(".bak")
            || name == "$recycle.bin"
    })
}

fn infer_launcher_and_hints(mods: &Path, kind: RuntimeKind) -> (Option<String>, Vec<String>) {
    let lower = mods.to_string_lossy().to_ascii_lowercase();
    let mut hints = Vec::new();
    let parent = mods.parent();

    if kind == RuntimeKind::VisePure {
        return (Some("VISE".to_string()), hints);
    }
    if kind == RuntimeKind::PengVIn {
        return (Some("PengVIn".to_string()), hints);
    }
    if kind == RuntimeKind::FloridaDrivingSim {
        return (Some("Florida Driving Sim".to_string()), hints);
    }
    if kind == RuntimeKind::WinMac {
        hints.push("Set WINMAC_MODS=1 (and WINMAC_GPU=d3d12 for overlay support)".to_string());
        return (Some("WinMac".to_string()), hints);
    }
    if kind == RuntimeKind::WineProton {
        hints.push("Ensure ViceHook.ini has [overlay] in_frame=1 under Wine/Proton".to_string());
        return (Some("Wine/Proton".to_string()), hints);
    }

    if parent.is_some_and(|p| p.join("larp-nerr.exe").is_file()) || lower.contains("nerr") {
        hints.push("Enable local ASI loading (LARP_LOAD_MODS=1) in Nerr".to_string());
        return (Some("Nerr".to_string()), hints);
    }
    if lower.contains("revictory") {
        hints.push("Set VICTORY_MODS=1 to load mods in ReVIctory".to_string());
        return (Some("ReVIctory".to_string()), hints);
    }
    if parent.is_some_and(|p| p.join("kelvaroq-engine.exe").is_file())
        || mods.join("ViceHookKelvaroq.dll").is_file()
        || lower.contains("kelvaroq")
    {
        hints.push("Add ViceHookKelvaroq.dll on the Kelvaroq Mods page".to_string());
        return (Some("Kelvaroq".to_string()), hints);
    }
    if lower.contains("vodka-rdna") {
        return (Some("Vodka-RDNA".to_string()), hints);
    }
    if lower.contains("vodka") {
        return (Some("VODKA".to_string()), hints);
    }
    if lower.contains("victorybogdy")
        || parent.is_some_and(|p| {
            p.join("victory-amd.exe").is_file()
                || p.join("victory-nvidia.exe").is_file()
                || p.join("victory-intel.exe").is_file()
        })
    {
        return (Some("Bogdy's VIctory".to_string()), hints);
    }
    if lower.contains("victory") {
        return (Some("VIctory".to_string()), hints);
    }
    if lower.contains("darner") {
        return (Some("darner".to_string()), hints);
    }
    if lower.contains("kovak") {
        return (Some("Kovak".to_string()), hints);
    }
    if lower.contains("minixs") {
        return (Some("MiniXS".to_string()), hints);
    }
    if mods.join(".keystone").exists() || lower.contains("keystone") || lower.contains("leonida") {
        return (Some("Keystone".to_string()), hints);
    }
    if lower.contains("larp") {
        return (Some("larp".to_string()), hints);
    }
    (None, hints)
}

#[derive(Default)]
struct Search {
    candidates: BTreeMap<PathBuf, (PathBuf, RuntimeKind, Option<PathBuf>)>,
    games: BTreeMap<PathBuf, PathBuf>,
}

impl Search {
    fn add_candidate(&mut self, mods: PathBuf, kind: RuntimeKind, game: Option<PathBuf>) {
        if let Ok(id) = mods.canonicalize() {
            self.candidates.entry(id).or_insert((mods, kind, game));
        }
    }

    fn probe(&mut self, root: &Path) {
        self.probe_with_kind(root, RuntimeKind::ViceHook);
    }

    fn probe_with_kind(&mut self, root: &Path, default_kind: RuntimeKind) {
        if let Some(game) = game_dir(root) {
            if let Ok(id) = game.canonicalize() {
                self.games.insert(id, game);
            }
        }
        // Pure VISE detection: runner dir has vise_core.dll -> target plugins/
        if regular(&root.join(VISE_CORE), false) {
            let plugins = root.join("plugins");
            if regular(&plugins, true) {
                self.add_candidate(plugins, RuntimeKind::VisePure, associated_game(root));
                return;
            }
        }
        if is_pure_vise_dir(root) {
            self.add_candidate(
                root.to_owned(),
                RuntimeKind::VisePure,
                associated_game(root),
            );
            return;
        }
        for path in [root.to_owned(), root.join("mods"), root.join("bin/mods")] {
            if regular(&path.join(HOOK), false) {
                let kind = if path.join(".keystone").exists() {
                    RuntimeKind::Keystone
                } else {
                    default_kind
                };
                self.add_candidate(path, kind, None);
            }
        }
    }

    fn children(&mut self, parent: &Path) {
        for entry in fs::read_dir(parent).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if ![
                "gta",
                "grand theft auto",
                "侠盗",
                "larp",
                "vodka",
                "victory",
                "darner",
                "kelvaroq",
                "kovak",
                "minixs",
                "vise",
                "leonida",
                "americas",
                "vilauncher",
                "mandyhub",
                "winmac",
            ]
            .iter()
            .any(|tag| name.contains(tag))
            {
                continue;
            }
            let root = entry.path();
            if regular(&root, true) && !backup(&root) {
                self.probe(&root);
                for layer in [
                    "larp", "vodka", "victory", "darner", "kelvaroq", "kovak", "minixs", "vise",
                    "plugins",
                ] {
                    let child = root.join(layer);
                    if regular(&child, true) {
                        self.probe(&child);
                    }
                }
            }
        }
    }

    #[allow(dead_code)]
    fn probe_json_configs(&mut self, appdata: Option<&Path>, local_appdata: Option<&Path>) {
        // VODKA: %APPDATA%\app.skuza.vodka\launcher-config.json -> paths.modsDir
        if let Some(roaming) = appdata {
            let vodka_cfg = roaming.join("app.skuza.vodka").join("launcher-config.json");
            if let Ok(text) = fs::read_to_string(vodka_cfg) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                    if let Some(dir) = v
                        .pointer("/paths/modsDir")
                        .or_else(|| v.pointer("/modsDir"))
                        .and_then(|s| s.as_str())
                    {
                        self.probe(Path::new(dir));
                    }
                }
            }
            // Vodka-RDNA
            self.probe(&roaming.join("app.vglalala.vodka-rdna"));
            // Kovak
            self.probe(&roaming.join("app.kovak"));
            // VILauncher settings.json -> install_dir
            let vi_cfg = roaming.join("VILauncher").join("settings.json");
            if let Ok(text) = fs::read_to_string(vi_cfg) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                    if let Some(dir) = v.get("install_dir").and_then(|s| s.as_str()) {
                        let root = Path::new(dir);
                        self.probe(root);
                        self.children(root);
                    }
                }
            }
        }
        // AmericasLauncher: %LOCALAPPDATA%\AmericasLauncher\config.json
        if let Some(local) = local_appdata {
            let am_cfg = local.join("AmericasLauncher").join("config.json");
            if let Ok(text) = fs::read_to_string(am_cfg) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                    for key in ["VodkaInstallDir", "CustomRunnersDir"] {
                        if let Some(dir) = v.get(key).and_then(|s| s.as_str()) {
                            let p = Path::new(dir);
                            self.probe(p);
                            self.children(p);
                        }
                    }
                }
            }
            self.probe(&local.join("AmericasLauncher/sources/vodka/target/release"));
            for dir in [
                "victory",
                "revictory",
                "VIctoryBogdy",
                "larp",
                "VODKA",
                "darner",
                "minixs",
                "VILauncher",
                "Mandyhub",
                "VI Launcher",
            ] {
                if dir != "darner" || env::var_os("DARNER_HOME").is_none() {
                    let p = local.join(dir);
                    self.probe(&p);
                    if dir == "VIctoryBogdy" {
                        self.children(&p.join("launcher/versions"));
                    }
                    if matches!(dir, "VILauncher" | "Mandyhub" | "VI Launcher") {
                        self.children(&p.join("target"));
                    }
                }
            }
        }
    }

    #[allow(dead_code)]
    fn probe_pengvin_config(&mut self, xdg_config: &Path, xdg_data: &Path) {
        if let Some(inst) = discover_pengvin_in(xdg_config, xdg_data) {
            self.add_candidate(inst.mods, RuntimeKind::PengVIn, inst.game);
        }
    }

    #[allow(dead_code)]
    fn probe_wine_prefix(&mut self, prefix: &Path) {
        let drive_c = prefix.join("drive_c");
        if !regular(&drive_c, true) {
            return;
        }
        let users = drive_c.join("users");
        for user_entry in fs::read_dir(&users).into_iter().flatten().flatten() {
            let user_dir = user_entry.path();
            if !regular(&user_dir, true) {
                continue;
            }
            let local = user_dir.join("AppData/Local");
            let roaming = user_dir.join("AppData/Roaming");
            for layer in ["victory", "revictory", "larp", "VODKA", "darner", "minixs"] {
                self.probe_with_kind(&local.join(layer), RuntimeKind::WineProton);
            }
            self.probe_with_kind(
                &roaming.join("app.vglalala.vodka-rdna"),
                RuntimeKind::WineProton,
            );
            self.probe_with_kind(&roaming.join("app.kovak"), RuntimeKind::WineProton);
        }
    }

    #[allow(dead_code)]
    fn probe_linux(&mut self, home: &Path, xdg_config: &Path, xdg_data: &Path) {
        self.probe_pengvin_config(xdg_config, xdg_data);

        let mut prefixes = Vec::new();
        if let Some(wp) = env::var_os("WINEPREFIX").map(PathBuf::from) {
            prefixes.push(wp);
        }
        prefixes.push(home.join(".wine"));

        for steam_compat in [
            home.join(".steam/steam/steamapps/compatdata"),
            home.join(".local/share/Steam/steamapps/compatdata"),
            home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam/steamapps/compatdata"),
        ] {
            for entry in fs::read_dir(steam_compat).into_iter().flatten().flatten() {
                prefixes.push(entry.path().join("pfx"));
            }
        }
        for lutris_yml in fs::read_dir(xdg_config.join("lutris/games"))
            .into_iter()
            .flatten()
            .flatten()
        {
            if lutris_yml
                .path()
                .extension()
                .is_some_and(|e| e == "yml" || e == "yaml")
            {
                if let Ok(text) = fs::read_to_string(lutris_yml.path()) {
                    for line in text.lines() {
                        let trimmed = line.trim();
                        if let Some(rest) = trimmed.strip_prefix("prefix:") {
                            let p = rest.trim().trim_matches(['"', '\'']);
                            if !p.is_empty() {
                                prefixes.push(PathBuf::from(p));
                            }
                        }
                    }
                }
            }
        }
        for container in [
            home.join("Games"),
            home.join("Games/umu"),
            xdg_data.join("umu"),
            xdg_data.join("bottles/bottles"),
            home.join(".var/app/com.usebottles.bottles/data/bottles/bottles"),
        ] {
            for entry in fs::read_dir(container).into_iter().flatten().flatten() {
                prefixes.push(entry.path());
            }
        }
        for heroic_base in [
            home.join("Games/Heroic/Prefixes"),
            home.join(".var/app/com.heroicgameslauncher.hgl/Games/Heroic/Prefixes"),
        ] {
            for outer in fs::read_dir(heroic_base).into_iter().flatten().flatten() {
                for inner in fs::read_dir(outer.path()).into_iter().flatten().flatten() {
                    prefixes.push(inner.path());
                }
            }
        }
        for dedicated in [
            xdg_data.join("AmericasLauncher/prefix"),
            xdg_data.join("VILauncher/proton/pfx"),
            xdg_data.join("larp/pfx/pfx"),
        ] {
            prefixes.push(dedicated);
        }

        for pfx in prefixes {
            self.probe_wine_prefix(&pfx);
        }
    }

    #[allow(dead_code)]
    fn probe_macos(&mut self, home: &Path) {
        for inst in discover_macos_in(
            home,
            env::var_os("WINMAC_DIR").map(PathBuf::from).as_deref(),
        ) {
            self.add_candidate(inst.mods, inst.kind, inst.game);
        }
    }

    fn system(&mut self) {
        #[cfg(windows)]
        {
            let appdata = env::var_os("APPDATA").map(PathBuf::from);
            let local_appdata = env::var_os("LOCALAPPDATA").map(PathBuf::from);
            self.probe_json_configs(appdata.as_deref(), local_appdata.as_deref());

            for var in [
                "LARP_MODS_DIR",
                "VICTORY_HOME",
                "DARNER_HOME",
                "GTA6_EXE_PATH",
            ] {
                if let Some(path) = env::var_os(var)
                    .map(PathBuf::from)
                    .filter(|p| p.is_absolute())
                {
                    self.probe(if path.is_file() {
                        path.parent().unwrap_or(&path)
                    } else {
                        &path
                    });
                }
            }
            for dir in [
                env::current_exe()
                    .ok()
                    .and_then(|p| p.parent().map(PathBuf::from)),
                env::current_dir().ok(),
            ]
            .into_iter()
            .flatten()
            {
                if !backup(&dir) {
                    self.probe(&dir);
                    self.children(&dir);
                }
            }
            for root in launcher_dirs() {
                if !backup(&root) {
                    self.probe(&root);
                    if root
                        .file_name()
                        .is_some_and(|name| name.eq_ignore_ascii_case("bin"))
                    {
                        if let Some(parent) = root.parent() {
                            self.probe(parent);
                        }
                    }
                }
            }
            if let Some(user) = env::var_os("USERPROFILE").map(PathBuf::from) {
                for dir in ["", "Desktop", "Downloads", "Documents", "Games"] {
                    self.children(&user.join(dir));
                }
            }
            self.scan_windows_drives();
        }

        #[cfg(target_os = "linux")]
        {
            if let Some(home) = env::var_os("HOME").map(PathBuf::from) {
                let xdg_config = env::var_os("XDG_CONFIG_HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| home.join(".config"));
                let xdg_data = env::var_os("XDG_DATA_HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| home.join(".local/share"));
                self.probe_linux(&home, &xdg_config, &xdg_data);
            }
        }

        #[cfg(target_os = "macos")]
        {
            if let Some(home) = env::var_os("HOME").map(PathBuf::from) {
                self.probe_macos(&home);
            }
        }
    }

    #[cfg(windows)]
    fn scan_windows_drives(&mut self) {
        use std::ffi::OsString;
        use std::os::windows::ffi::OsStringExt;
        use windows::core::PCWSTR;
        use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};

        let drives = unsafe { GetLogicalDrives() };
        for letter in b'A'..=b'Z' {
            let name = [letter as u16, b':' as u16, b'\\' as u16, 0];
            if drives & (1 << (letter - b'A')) == 0
                || unsafe { GetDriveTypeW(PCWSTR(name.as_ptr())) } != 3
            {
                continue;
            }
            let drive = PathBuf::from(OsString::from_wide(&name[..3]));
            for dir in [
                "",
                "Game",
                "Games",
                "XboxGames",
                "游戏",
                "游戏库",
                "SteamLibrary/steamapps/common",
            ] {
                self.children(&drive.join(dir));
            }
        }
    }

    fn finish(
        self,
        explicit: Option<&Path>,
    ) -> std::result::Result<Vec<Installation>, DiscoveryError> {
        let mut targets = Vec::new();
        let mut invalid = None;
        for (mods, kind, preset_game) in self.candidates.into_values() {
            let candidate = Installation {
                game: preset_game.or_else(|| {
                    associated_game(&mods).or_else(|| {
                        (self.games.len() == 1)
                            .then(|| self.games.values().next().cloned())
                            .flatten()
                    })
                }),
                mods: mods.clone(),
                kind,
                launcher: None,
                hints: Vec::new(),
            };
            if let Err(err) = validate_installation(&candidate) {
                invalid = Some(err);
                continue;
            }
            let (launcher, hints) = infer_launcher_and_hints(&mods, kind);
            targets.push(Installation {
                launcher,
                hints,
                ..candidate
            });
        }
        if targets.is_empty() {
            if let Some(err) = invalid {
                return Err(err);
            }
            if let Some(path) = explicit {
                return Err(DiscoveryError::NotFoundInExplicit(path.to_owned()));
            }
        }
        Ok(targets)
    }
}

fn pengvin_config_from_dir(xdg_config: &Path) -> Option<(Option<PathBuf>, Option<PathBuf>)> {
    let config_path = xdg_config.join("PengVIn").join("config.toml");
    let text = fs::read_to_string(&config_path).ok()?;
    let parsed = text.parse::<toml::Value>().ok();
    let game = parsed
        .as_ref()
        .and_then(|v| v.get("game"))
        .and_then(|v| v.as_str())
        .map(PathBuf::from);
    let mods = parsed
        .as_ref()
        .and_then(|v| v.get("title"))
        .and_then(|v| v.get("mods"))
        .and_then(|v| v.as_str())
        .map(PathBuf::from);
    Some((game, mods))
}

pub fn discover_pengvin_in(xdg_config: &Path, xdg_data: &Path) -> Option<Installation> {
    let config_path = xdg_config.join("PengVIn").join("config.toml");
    let default_mods = xdg_data.join("PengVIn").join("mods");
    let has_binary = xdg_data.join("PengVIn/current/pengvin").is_file();

    let (game, mods_root) = if let Some((game, mods)) = pengvin_config_from_dir(xdg_config) {
        (game, mods.unwrap_or_else(|| default_mods.clone()))
    } else if has_binary || regular(&default_mods, true) {
        (None, default_mods)
    } else {
        return None;
    };

    if !regular(&mods_root, true) && !config_path.is_file() && !has_binary {
        return None;
    }
    Some(Installation {
        game,
        mods: mods_root,
        kind: RuntimeKind::PengVIn,
        launcher: Some("PengVIn".to_string()),
        hints: Vec::new(),
    })
}

fn xdg_dirs_from_env() -> (Option<PathBuf>, Option<PathBuf>) {
    let home = env::var_os("HOME").map(PathBuf::from);
    let xdg_config = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|h| h.join(".config")));
    let xdg_data = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|h| h.join(".local/share")));
    (xdg_config, xdg_data)
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => absolute(a).ok() == absolute(b).ok(),
    }
}

fn is_pengvin_mods_dir(root: &Path) -> bool {
    if regular(&root.join(".pengvin"), true)
        || regular(&root.join(PENGVIN_MOD_ID).join("mod.toml"), false)
        || regular(&root.join(PENGVIN_MOD_ID).join(PENGVIN_LIBRARY), false)
    {
        return true;
    }
    fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .any(|entry| {
            let dir = entry.path();
            let manifest = dir.join("mod.toml");
            if !regular(&dir, true) || !regular(&manifest, false) {
                return false;
            }
            fs::read_to_string(&manifest)
                .ok()
                .and_then(|text| text.parse::<toml::Value>().ok())
                .is_some_and(|val| {
                    val.get("library").and_then(|v| v.as_str()).is_some()
                        || val.get("abi").and_then(|v| v.as_str()).is_some()
                })
        })
}

impl Search {
    fn probe_explicit_pengvin(
        &mut self,
        root: &Path,
        xdg_config: Option<&Path>,
        xdg_data: Option<&Path>,
    ) {
        let configured = match (xdg_config, xdg_data) {
            (Some(cfg), Some(data)) => {
                discover_pengvin_in(cfg, data).map(|inst| (inst.mods, inst.game))
            }
            (Some(cfg), None) => {
                pengvin_config_from_dir(cfg).and_then(|(game, mods)| mods.map(|m| (m, game)))
            }
            (None, Some(data)) => {
                let default_mods = data.join("PengVIn").join("mods");
                (data.join("PengVIn/current/pengvin").is_file() || regular(&default_mods, true))
                    .then_some((default_mods, None))
            }
            (None, None) => None,
        };
        if let Some((mods_path, game)) = configured {
            if same_dir(&mods_path, root) {
                self.add_candidate(root.to_owned(), RuntimeKind::PengVIn, game);
                return;
            }
            let child_mods = root.join("mods");
            if regular(&child_mods, true) && same_dir(&mods_path, &child_mods) {
                self.add_candidate(child_mods, RuntimeKind::PengVIn, game);
                return;
            }
        }
        if is_pengvin_mods_dir(root) {
            self.add_candidate(root.to_owned(), RuntimeKind::PengVIn, None);
            return;
        }
        let child_mods = root.join("mods");
        if regular(&child_mods, true) && is_pengvin_mods_dir(&child_mods) {
            self.add_candidate(child_mods, RuntimeKind::PengVIn, None);
        }
    }
}

fn write_atomic_regular(path: &Path, bytes: &[u8]) -> Result<()> {
    ensure!(
        !path.exists() || regular(path, false),
        "refusing to write non-regular file: {}",
        path.display()
    );
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let (guard, mut file) = TempFileGuard::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&guard.0, path)?;
    Ok(())
}

#[derive(Clone, Copy)]
enum IniEncoding {
    Utf8,
    Utf8Bom,
    Utf16LeBom,
    Utf16BeBom,
}

fn decode_ini(bytes: &[u8]) -> Result<(IniEncoding, String)> {
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        ensure!(rest.len() % 2 == 0, "invalid UTF-16 LE ViceHook.ini");
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| u16::from_le_bytes(c))
            .collect();
        return Ok((IniEncoding::Utf16LeBom, String::from_utf16(&units)?));
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        ensure!(rest.len() % 2 == 0, "invalid UTF-16 BE ViceHook.ini");
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| u16::from_be_bytes(c))
            .collect();
        return Ok((IniEncoding::Utf16BeBom, String::from_utf16(&units)?));
    }
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return Ok((IniEncoding::Utf8Bom, String::from_utf8(rest.to_vec())?));
    }
    Ok((IniEncoding::Utf8, String::from_utf8(bytes.to_vec())?))
}

fn encode_ini(encoding: IniEncoding, text: &str) -> Vec<u8> {
    match encoding {
        IniEncoding::Utf8 => text.as_bytes().to_vec(),
        IniEncoding::Utf8Bom => {
            let mut out = Vec::with_capacity(3 + text.len());
            out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
            out.extend_from_slice(text.as_bytes());
            out
        }
        IniEncoding::Utf16LeBom => {
            let mut out = vec![0xFF, 0xFE];
            for u in text.encode_utf16() {
                out.extend_from_slice(&u.to_le_bytes());
            }
            out
        }
        IniEncoding::Utf16BeBom => {
            let mut out = vec![0xFE, 0xFF];
            for u in text.encode_utf16() {
                out.extend_from_slice(&u.to_be_bytes());
            }
            out
        }
    }
}

pub fn enable_pengvin_mod(mods_root: &Path) -> Result<PathBuf> {
    let state_dir = mods_root.join(".pengvin");
    fs::create_dir_all(&state_dir)?;
    let state_path = state_dir.join("state.toml");
    let mut doc = if state_path.exists() {
        ensure!(
            regular(&state_path, false),
            "refusing to read non-regular file: {}",
            state_path.display()
        );
        fs::read_to_string(&state_path)?.parse::<DocumentMut>()?
    } else {
        DocumentMut::new()
    };
    doc[PENGVIN_MOD_ID] = value(true);
    write_atomic_regular(&state_path, doc.to_string().as_bytes())?;
    Ok(state_path)
}

pub fn ensure_vicehook_in_frame(ini_path: &Path) -> Result<bool> {
    if !ini_path.exists() {
        write_atomic_regular(ini_path, b"[overlay]\nin_frame=1\n")?;
        return Ok(true);
    }
    ensure!(
        regular(ini_path, false),
        "refusing to modify non-regular file: {}",
        ini_path.display()
    );

    let raw_bytes = fs::read(ini_path)?;
    let (encoding, body) = decode_ini(&raw_bytes)?;
    let line_ending = if body.contains("\r\n") { "\r\n" } else { "\n" };

    let mut in_overlay = false;
    let mut overlay_header_idx = None;
    let mut overlay_end_idx = None;
    let lines: Vec<&str> = body.lines().collect();

    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_overlay {
                overlay_end_idx = Some(idx);
                in_overlay = false;
            }
            let section = trimmed[1..trimmed.len() - 1].trim();
            if section.eq_ignore_ascii_case("overlay") {
                in_overlay = true;
                overlay_header_idx = Some(idx);
            }
            continue;
        }
        if in_overlay {
            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
                continue;
            }
            if let Some((k, _)) = trimmed.split_once('=') {
                if k.trim().eq_ignore_ascii_case("in_frame") {
                    return Ok(false);
                }
            }
        }
    }

    let mut out_lines: Vec<String> = lines.into_iter().map(String::from).collect();
    if let Some(header_idx) = overlay_header_idx {
        let insert_at = overlay_end_idx.unwrap_or(out_lines.len());
        let pos = if insert_at > header_idx + 1 {
            insert_at
        } else {
            header_idx + 1
        };
        out_lines.insert(pos, "in_frame=1".to_string());
    } else {
        if !out_lines.is_empty() && !out_lines.last().is_some_and(|l| l.is_empty()) {
            out_lines.push(String::new());
        }
        out_lines.push("[overlay]".to_string());
        out_lines.push("in_frame=1".to_string());
    }

    let mut result = out_lines.join(line_ending);
    result.push_str(line_ending);
    write_atomic_regular(ini_path, &encode_ini(encoding, &result))?;
    Ok(true)
}

pub fn discover_macos_in(home: &Path, winmac_env: Option<&Path>) -> Vec<Installation> {
    let mut found = Vec::new();
    let fds_root = home.join("Library/Application Support/Florida Driving Sim");
    if regular(&fds_root, true) {
        let mods = fds_root.join("mods/LeonidaSub");
        found.push(Installation {
            game: None,
            mods,
            kind: RuntimeKind::FloridaDrivingSim,
            launcher: Some("Florida Driving Sim".to_string()),
            hints: Vec::new(),
        });
    }

    let mut winmac_roots = Vec::new();
    if let Some(dir) = winmac_env {
        winmac_roots.push(dir.to_owned());
    }
    for base in [
        home.to_owned(),
        home.join("Downloads"),
        home.join("Desktop"),
        home.join("Applications"),
    ] {
        for entry in fs::read_dir(base).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if name.starts_with("winmac") && regular(&entry.path(), true) {
                winmac_roots.push(entry.path());
            }
        }
    }
    for root in winmac_roots {
        let target_dir = root.join("target");
        for triple in fs::read_dir(target_dir).into_iter().flatten().flatten() {
            let mods = triple.path().join("release/mods");
            if regular(&mods.join(HOOK), false) {
                found.push(Installation {
                    game: associated_game(&mods),
                    mods,
                    kind: RuntimeKind::WinMac,
                    launcher: Some("WinMac".to_string()),
                    hints: vec![
                        "Set WINMAC_MODS=1 (and WINMAC_GPU=d3d12 for overlay support)".to_string(),
                    ],
                });
            }
        }
    }
    found
}

pub fn orphan(path: &Path) -> std::result::Result<Option<Installation>, DiscoveryError> {
    let mods = absolute(path)?;
    if regular(&mods, true)
        && regular(&mods.join(crate::program::RECEIPT), false)
        && !mods.join(HOOK).exists()
        && !is_pure_vise_dir(&mods)
    {
        return Ok(Some(Installation {
            game: associated_game(&mods),
            mods,
            kind: RuntimeKind::ViceHook,
            launcher: None,
            hints: Vec::new(),
        }));
    }
    Ok(None)
}

pub fn discover(explicit: Option<&Path>) -> std::result::Result<Vec<Installation>, DiscoveryError> {
    if let Some(path) = explicit {
        let (xdg_config, xdg_data) = xdg_dirs_from_env();
        discover_explicit_with_xdg(path, xdg_config.as_deref(), xdg_data.as_deref())
    } else {
        let mut search = Search::default();
        search.system();
        search.finish(None)
    }
}

fn discover_explicit_with_xdg(
    path: &Path,
    xdg_config: Option<&Path>,
    xdg_data: Option<&Path>,
) -> std::result::Result<Vec<Installation>, DiscoveryError> {
    let mut search = Search::default();
    let root = absolute(path)?;
    if !regular(&root, true) {
        return Err(DiscoveryError::InvalidDirectory(path.to_owned()));
    }
    search.probe(&root);
    if !root.join(HOOK).exists() && !is_pure_vise_dir(&root) {
        search.children(&root);
    }
    if search.candidates.is_empty() {
        search.probe_explicit_pengvin(&root, xdg_config, xdg_data);
    }
    search.finish(Some(path))
}

#[cfg(windows)]
fn launcher_dirs() -> Vec<PathBuf> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows::{
        core::{w, PWSTR},
        Win32::{Foundation::ERROR_SUCCESS, System::Registry::*},
    };

    let mut dirs = Vec::new();
    unsafe {
        let mut key = HKEY::default();
        let cache =
            w!("Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\Shell\\MuiCache");
        if RegOpenKeyExW(HKEY_CURRENT_USER, cache, 0, KEY_QUERY_VALUE, &mut key) != ERROR_SUCCESS {
            return dirs;
        }
        let mut buf = vec![0u16; 16384];
        for i in 0.. {
            let mut len = buf.len() as u32;
            if RegEnumValueW(
                key,
                i,
                PWSTR(buf.as_mut_ptr()),
                &mut len,
                None,
                None,
                None,
                None,
            ) != ERROR_SUCCESS
            {
                break;
            }
            let value = OsString::from_wide(&buf[..len as usize]);
            let path = Path::new(&value);
            let Some(exe) = path.file_stem() else {
                continue;
            };
            if path.is_absolute()
                && (exe.eq_ignore_ascii_case(GAME)
                    || LAYERS.iter().any(|file| exe.eq_ignore_ascii_case(file)))
            {
                let file = path.with_file_name(exe);
                if file.is_file() {
                    if let Some(dir) = path.parent() {
                        dirs.push(dir.to_owned());
                    }
                }
            }
        }
        let _ = RegCloseKey(key);
    }
    dirs
}

#[cfg(windows)]
fn wide_path(buf: &[u16]) -> PathBuf {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    PathBuf::from(OsString::from_wide(
        &buf[..buf.iter().position(|&c| c == 0).unwrap_or(buf.len())],
    ))
}

#[cfg(windows)]
fn process_image(pid: u32) -> Option<PathBuf> {
    use windows::{
        core::PWSTR,
        Win32::{
            Foundation::CloseHandle,
            System::Threading::{
                OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT,
                PROCESS_QUERY_LIMITED_INFORMATION,
            },
        },
    };
    let mut buf = vec![0u16; 32768];
    let mut len = buf.len() as u32;
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let result = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(process);
        result.ok()?;
    }
    Some(wide_path(&buf[..len as usize]))
}

#[cfg(windows)]
pub fn running(target: &Installation) -> bool {
    use windows::Win32::{Foundation::CloseHandle, System::Diagnostics::ToolHelp::*};

    let game = target.game.as_ref().map(|dir| dir.join(GAME));
    let hook = target.mods.join(HOOK);
    let same = |a: &Path, b: &Path| {
        a == b
            || matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x.as_os_str().eq_ignore_ascii_case(y.as_os_str()))
    };
    unsafe {
        let Ok(processes) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return false;
        };
        let mut proc = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut next = Process32FirstW(processes, &mut proc);
        let mut found = false;
        while !found && next.is_ok() {
            let name = wide_path(&proc.szExeFile);
            let is_game = name.as_os_str().eq_ignore_ascii_case(GAME);
            if is_game
                && game.as_ref().is_some_and(|exe| {
                    process_image(proc.th32ProcessID).is_none_or(|path| same(&path, exe))
                })
            {
                found = true;
                break;
            }
            if is_game
                || LAYERS
                    .iter()
                    .any(|exe| name.as_os_str().eq_ignore_ascii_case(exe))
            {
                if let Ok(modules) = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, proc.th32ProcessID)
                {
                    let mut module = MODULEENTRY32W {
                        dwSize: size_of::<MODULEENTRY32W>() as u32,
                        ..Default::default()
                    };
                    let mut more = Module32FirstW(modules, &mut module);
                    while !found && more.is_ok() {
                        let path = wide_path(&module.szExePath);
                        if let Some(file) = path.file_name() {
                            found = (file.eq_ignore_ascii_case(HOOK) && same(&path, &hook))
                                || (file.eq_ignore_ascii_case(GAME)
                                    && game.as_ref().is_some_and(|p| same(&path, p)));
                        }
                        more = Module32NextW(modules, &mut module);
                    }
                    let _ = CloseHandle(modules);
                }
            }
            next = Process32NextW(processes, &mut proc);
        }
        let _ = CloseHandle(processes);
        found
    }
}

#[cfg(not(windows))]
pub fn running(_target: &Installation) -> bool {
    let _ = LAYERS;
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pure_vise_targets_plugins_without_requiring_vicehook_dll() {
        let temp = tempfile::tempdir().unwrap();
        let runner = temp.path().join("VISE-Runner");
        let plugins = runner.join("plugins");
        fs::create_dir_all(&plugins).unwrap();
        fs::write(runner.join(VISE_CORE), b"vise").unwrap();

        let found = discover(Some(&runner)).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kind, RuntimeKind::VisePure);
        assert_eq!(found[0].mods, plugins);
        assert!(!plugins.join(HOOK).exists());
        assert!(validate(&plugins).is_ok());
    }

    #[test]
    fn disabled_plugin_suffix_is_preserved_in_place() {
        let temp = tempfile::tempdir().unwrap();
        let mods = temp.path();
        assert_eq!(
            resolve_plugin_dest(mods, "LeonidaSub.asi"),
            mods.join("LeonidaSub.asi")
        );
        fs::write(mods.join("LeonidaSub.asi.off"), b"old").unwrap();
        assert_eq!(
            resolve_plugin_dest(mods, "LeonidaSub.asi"),
            mods.join("LeonidaSub.asi.off")
        );
        fs::remove_file(mods.join("LeonidaSub.asi.off")).unwrap();
        fs::write(mods.join("LeonidaSub.asi.disabled"), b"old").unwrap();
        assert_eq!(
            resolve_plugin_dest(mods, "LeonidaSub.asi"),
            mods.join("LeonidaSub.asi.disabled")
        );
    }

    #[test]
    fn vicehook_ini_preserves_bom_comments_and_explicit_in_frame_zero() {
        let temp = tempfile::tempdir().unwrap();
        let ini = temp.path().join("ViceHook.ini");

        // Case 1: explicit in_frame=0 must never be overwritten
        let with_zero = "\u{feff}# user comment\r\n[overlay]\r\n; keep off\r\nin_frame=0\r\n[other]\r\nfoo=bar\r\n";
        fs::write(&ini, with_zero).unwrap();
        assert!(!ensure_vicehook_in_frame(&ini).unwrap());
        assert_eq!(fs::read_to_string(&ini).unwrap(), with_zero);

        // Case 2: missing in_frame in existing [overlay] appends non-destructively with BOM preserved
        let missing_key = "\u{feff}# header\n[overlay]\nscale=1.0\n[keys]\nreload=45\n";
        fs::write(&ini, missing_key).unwrap();
        assert!(ensure_vicehook_in_frame(&ini).unwrap());
        let updated = fs::read_to_string(&ini).unwrap();
        assert!(updated.starts_with('\u{feff}'));
        assert!(updated.contains("# header"));
        assert!(updated.contains("scale=1.0"));
        assert!(updated.contains("in_frame=1"));
        assert!(updated.contains("[keys]\nreload=45"));
    }

    #[test]
    fn pengvin_discovery_and_state_toml_merge_preserves_other_mods() {
        let temp = tempfile::tempdir().unwrap();
        let xdg_config = temp.path().join("config");
        let xdg_data = temp.path().join("data");
        let custom_mods = temp.path().join("my-pengvin-mods");
        let game = temp.path().join("GTAVI");
        fs::create_dir_all(xdg_config.join("PengVIn")).unwrap();
        fs::create_dir_all(&custom_mods).unwrap();
        fs::write(
            xdg_config.join("PengVIn/config.toml"),
            format!(
                "game = {:?}\n[title]\nmods = {:?}\n",
                game.to_string_lossy(),
                custom_mods.to_string_lossy()
            ),
        )
        .unwrap();

        let inst = discover_pengvin_in(&xdg_config, &xdg_data).unwrap();
        assert_eq!(inst.kind, RuntimeKind::PengVIn);
        assert_eq!(inst.mods, custom_mods);
        assert_eq!(inst.game, Some(game));

        let state_dir = custom_mods.join(".pengvin");
        fs::create_dir_all(&state_dir).unwrap();
        fs::write(state_dir.join("state.toml"), "other_mod = true\n").unwrap();

        enable_pengvin_mod(&custom_mods).unwrap();
        let state = fs::read_to_string(state_dir.join("state.toml")).unwrap();
        assert!(state.contains("other_mod = true"));
        assert!(state.contains("leonidasub = true"));
    }

    #[test]
    fn macos_discovery_finds_fds_and_winmac() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path();
        fs::create_dir_all(home.join("Library/Application Support/Florida Driving Sim")).unwrap();
        let found = discover_macos_in(home, None);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kind, RuntimeKind::FloridaDrivingSim);
        assert!(found[0]
            .mods
            .ends_with(Path::new("Florida Driving Sim/mods/LeonidaSub")));
    }

    #[test]
    fn explicit_discover_detects_pengvin_markers_and_rejects_empty_dir() {
        let temp = tempfile::tempdir().unwrap();

        let empty = temp.path().join("empty");
        fs::create_dir_all(&empty).unwrap();
        assert!(matches!(
            discover(Some(&empty)),
            Err(DiscoveryError::NotFoundInExplicit(_))
        ));

        let with_state = temp.path().join("pengvin-state");
        fs::create_dir_all(with_state.join(".pengvin")).unwrap();
        let found_state = discover(Some(&with_state)).unwrap();
        assert_eq!(found_state.len(), 1);
        assert_eq!(found_state[0].kind, RuntimeKind::PengVIn);
        assert_eq!(found_state[0].mods, absolute(&with_state).unwrap());

        let with_mod = temp.path().join("pengvin-mod");
        fs::create_dir_all(with_mod.join(PENGVIN_MOD_ID)).unwrap();
        fs::write(
            with_mod.join(PENGVIN_MOD_ID).join("mod.toml"),
            "name = \"LeonidaSub\"\nlibrary = \"libleonidasub_pengvin.so\"\nabi = \"1.8\"\n",
        )
        .unwrap();
        let found_mod = discover(Some(&with_mod)).unwrap();
        assert_eq!(found_mod.len(), 1);
        assert_eq!(found_mod[0].kind, RuntimeKind::PengVIn);
        assert_eq!(found_mod[0].mods, absolute(&with_mod).unwrap());
    }

    #[test]
    fn explicit_discover_matches_pengvin_config_mods_without_markers() {
        let temp = tempfile::tempdir().unwrap();
        let xdg_config = temp.path().join("config");
        let xdg_data = temp.path().join("data");
        let mods_dir = temp.path().join("pengvin-mods");
        let game_dir = temp.path().join("GTAVI");
        fs::create_dir_all(xdg_config.join("PengVIn")).unwrap();
        fs::create_dir_all(mods_dir.join("LeonidaSub/db")).unwrap();
        fs::write(
            xdg_config.join("PengVIn/config.toml"),
            format!(
                "game = {:?}\n[title]\nmods = {:?}\n",
                game_dir.to_string_lossy(),
                mods_dir.to_string_lossy()
            ),
        )
        .unwrap();

        let found =
            discover_explicit_with_xdg(&mods_dir, Some(&xdg_config), Some(&xdg_data)).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kind, RuntimeKind::PengVIn);
        assert_eq!(found[0].mods, absolute(&mods_dir).unwrap());
        assert_eq!(found[0].game, Some(game_dir));
    }

    #[test]
    fn discovery_errors_localize_for_all_15_locales() {
        let err = DiscoveryError::WrongArchitecture;
        for locale in Locale::ALL {
            let text = err.localize(locale);
            assert!(!text.trim().is_empty(), "{locale:?}");
        }
    }
}
