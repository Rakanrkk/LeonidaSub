mod bogdy;
mod ini;
mod process;

pub use bogdy::{bogdy_manages_plugin, bogdy_previous_mods, is_bogdy_store};
pub use ini::{disable_pengvin_mod, enable_pengvin_mod, ensure_vicehook_in_frame};
pub use process::running;

use leonida_core::i18n::Locale;
use object::{read::pe::PeFile64, Architecture, Object, ObjectKind};
#[cfg(windows)]
use process::launcher_dirs;
use serde::Serialize;
use std::{
    collections::BTreeMap,
    env, fs,
    path::{absolute, Path, PathBuf},
};
use thiserror::Error;

pub const GAME: &str = "game_scarlett_master.exe";
pub const HOOK: &str = "ViceHook.dll";
pub const VISE_CORE: &str = "vise_core.dll";
pub const PENGVIN_MOD_ID: &str = "leonidasub";
pub const PENGVIN_LIBRARY: &str = "libleonidasub_pengvin.so";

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
    let vise_disabled = mods.join(".disabled").join(default_name);
    if vise_disabled.is_file() {
        return vise_disabled;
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
    if !regular(mods, true) || is_bogdy_store(mods) {
        return Err(DiscoveryError::InvalidDirectory(mods.to_owned()));
    }
    if is_pure_vise_dir(mods) {
        return Ok(());
    }
    validate_vicehook_dll(&mods.join(HOOK))
}

pub fn validate_installation(target: &Installation) -> std::result::Result<(), DiscoveryError> {
    if !regular(&target.mods, true) || is_bogdy_store(&target.mods) {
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

pub(crate) fn game_dir_hint_path(base: &Path, raw: &str) -> Option<PathBuf> {
    let trimmed = raw.trim_start_matches('\u{feff}').trim().trim_matches('"');
    if trimmed.is_empty() {
        return None;
    }
    let path = base.join(trimmed);
    if path
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case(GAME))
    {
        path.parent().map(Path::to_owned)
    } else {
        Some(path)
    }
}

fn game_dir_hint(base: &Path, raw: &str) -> Option<PathBuf> {
    let path = game_dir_hint_path(base, raw)?;
    game_dir(&path)
}

pub fn associated_game(mods: &Path) -> Option<PathBuf> {
    associated_game_with_env(mods, |var| env::var(var).ok())
}

pub(crate) fn associated_game_with_env(
    mods: &Path,
    mut get_env: impl FnMut(&str) -> Option<String>,
) -> Option<PathBuf> {
    for root in mods.ancestors().take(4) {
        if let Some(game) = game_dir(root) {
            return Some(game);
        }
        if let Ok(line) = fs::read_to_string(root.join("game-dir.txt")) {
            if let Some(game) = game_dir_hint(root, &line) {
                return Some(game);
            }
        }
    }
    for root in mods.ancestors().take(4) {
        if let Ok(line) = fs::read_to_string(root.join("larp-game-dir.txt")) {
            if let Some(game) = game_dir_hint(root, &line) {
                return Some(game);
            }
        }
    }
    for var in ["LARP_GAME_DIR", "DARNER_GAME_DIR"] {
        if let Some(val) = get_env(var) {
            let trimmed = val.trim_start_matches('\u{feff}').trim().trim_matches('"');
            if Path::new(trimmed).is_absolute() {
                if let Some(game) = game_dir_hint(Path::new(""), trimmed) {
                    return Some(game);
                }
            }
        }
    }
    None
}

fn find_child_dir(parent: &Path, name: &str) -> Option<PathBuf> {
    let direct = parent.join(name);
    if regular(&direct, true) {
        return Some(direct);
    }
    #[cfg(not(windows))]
    {
        for entry in fs::read_dir(parent).into_iter().flatten().flatten() {
            if entry.file_name().eq_ignore_ascii_case(name) {
                let path = entry.path();
                if regular(&path, true) {
                    return Some(path);
                }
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
    if lower.contains("victorybogdy") || parent.is_some_and(bogdy::engine) {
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
    preferred_mods: Option<PathBuf>,
}

impl Search {
    fn add_candidate(&mut self, mods: PathBuf, kind: RuntimeKind, game: Option<PathBuf>) {
        if let Ok(id) = mods.canonicalize() {
            if is_bogdy_store(&id) {
                return;
            }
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
        self.probe_runner(root, default_kind);
        // Native-mode launchers keep the runner (vise_core.dll / ViceHook.dll) and its
        // plugins/ or mods/ directories one fixed `native/` layer below the game root.
        if !root
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("native"))
        {
            if let Some(native) =
                find_child_dir(root, "native").filter(|p| regular(p, true) && !backup(p))
            {
                self.probe_runner(&native, default_kind);
            }
        }
    }

    fn probe_runner(&mut self, root: &Path, default_kind: RuntimeKind) {
        // Pure VISE detection: runner dir has vise_core.dll -> target plugins/
        if regular(&root.join(VISE_CORE), false) {
            if let Some(plugins) = find_child_dir(root, "plugins") {
                self.add_candidate(plugins, RuntimeKind::VisePure, associated_game(root));
            }
            return;
        }
        if is_pure_vise_dir(root) {
            self.add_candidate(
                root.to_owned(),
                RuntimeKind::VisePure,
                associated_game(root),
            );
            return;
        }
        let candidates = [
            Some(root.to_owned()),
            find_child_dir(root, "mods"),
            find_child_dir(root, "bin").and_then(|bin| find_child_dir(&bin, "mods")),
        ];
        for path in candidates.into_iter().flatten() {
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
                "keystone",
                "americas",
                "vilauncher",
                "mandyhub",
                "winmac",
                "cointosser",
                "lmb",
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
            self.probe_bogdy(&local.join("VIctoryBogdy/launcher"), RuntimeKind::ViceHook);
            for dir in [
                "victory",
                "revictory",
                "VIctoryBogdy",
                "larp",
                "VODKA",
                "kelvaroq",
                "Keystone",
                "darner",
                "minixs",
                "VILauncher",
                "Mandyhub",
                "VI Launcher",
            ] {
                if dir != "darner" || env::var_os("DARNER_HOME").is_none() {
                    let p = local.join(dir);
                    self.probe(&p);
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
            self.probe_bogdy(
                &local.join("VIctoryBogdy/launcher"),
                RuntimeKind::WineProton,
            );
            let vodka_cfg = roaming.join("app.skuza.vodka").join("launcher-config.json");
            if let Ok(text) = fs::read_to_string(vodka_cfg) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                    if let Some(dir) = v
                        .pointer("/paths/modsDir")
                        .or_else(|| v.pointer("/modsDir"))
                        .and_then(|s| s.as_str())
                    {
                        if let Some(resolved) = resolve_wine_path(prefix, dir) {
                            self.probe_with_kind(&resolved, RuntimeKind::WineProton);
                        }
                    }
                }
            }
            for entry in fs::read_dir(&local).into_iter().flatten().flatten() {
                let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if matches!(
                    name.as_str(),
                    "victory"
                        | "revictory"
                        | "larp"
                        | "vodka"
                        | "darner"
                        | "minixs"
                        | "kelvaroq"
                        | "vilauncher"
                        | "mandyhub"
                        | "vi launcher"
                        | "americaslauncher"
                ) && regular(&entry.path(), true)
                {
                    let p = entry.path();
                    self.probe_with_kind(&p, RuntimeKind::WineProton);
                    if matches!(name.as_str(), "vilauncher" | "mandyhub" | "vi launcher") {
                        let target = p.join("target");
                        for sub in fs::read_dir(&target).into_iter().flatten().flatten() {
                            if regular(&sub.path(), true) {
                                self.probe_with_kind(&sub.path(), RuntimeKind::WineProton);
                            }
                        }
                    }
                    if name == "americaslauncher" {
                        self.probe_with_kind(
                            &p.join("sources/vodka/target/release"),
                            RuntimeKind::WineProton,
                        );
                    }
                }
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
        self.probe_bogdy(
            &xdg_data.join("VIctoryBogdy/launcher"),
            RuntimeKind::WineProton,
        );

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
                "LARP_GAME_DIR",
                "VICTORY_HOME",
                "DARNER_HOME",
                "DARNER_GAME_DIR",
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
        if let Some(preferred) = self.preferred_mods {
            targets.sort_by_key(|target| target.mods != preferred);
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
    let pure_vise = is_pure_vise_dir(&mods);
    if regular(&mods, true)
        && regular(&mods.join(crate::program::RECEIPT), false)
        && (pure_vise || !mods.join(HOOK).exists() || is_bogdy_store(&mods))
    {
        return Ok(Some(Installation {
            game: associated_game(&mods),
            mods,
            kind: if pure_vise {
                RuntimeKind::VisePure
            } else {
                RuntimeKind::ViceHook
            },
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
    if !regular(&root, true) || is_bogdy_store(&root) {
        return Err(DiscoveryError::InvalidDirectory(path.to_owned()));
    }
    search.probe(&root);
    if !root.join(HOOK).exists() && !is_pure_vise_dir(&root) {
        search.probe_explicit_bogdy(&root);
        search.children(&root);
    }
    if search.candidates.is_empty() {
        search.probe_explicit_pengvin(&root, xdg_config, xdg_data);
    }
    search.finish(Some(path))
}

#[allow(dead_code)]
fn resolve_wine_path(prefix: &Path, win_path: &str) -> Option<PathBuf> {
    let trimmed = win_path.trim();
    if trimmed.is_empty() || trimmed.contains('\0') {
        return None;
    }
    if trimmed.starts_with('/') {
        let path = Path::new(trimmed);
        if path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return None;
        }
        return Some(path.to_path_buf());
    }
    let bytes = trimmed.as_bytes();
    if bytes.len() < 2 || !bytes[0].is_ascii_alphabetic() || bytes[1] != b':' {
        return None;
    }
    let drive = (bytes[0] as char).to_ascii_lowercase();
    let rest = &trimmed[2..];
    if !rest.is_empty() && !rest.starts_with('\\') && !rest.starts_with('/') {
        return None;
    }
    let mut base = match drive {
        'c' => prefix.join("drive_c"),
        'z' => PathBuf::from("/"),
        other => {
            let dosdev = prefix.join("dosdevices").join(format!("{other}:"));
            if fs::symlink_metadata(&dosdev).is_ok() {
                dosdev
            } else {
                return None;
            }
        }
    };
    let normalized = rest.replace('\\', "/");
    for seg in normalized.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." || seg.contains(':') {
            return None;
        }
        base.push(seg);
    }
    Some(base)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bogdy_imports_are_not_runtime_targets_but_can_be_uninstalled() {
        let temp = tempfile::tempdir().unwrap();
        let store = temp.path().join("VIctoryBogdy/mods");
        for dir in ["menu-bogdy", "own/m1798248305-0"] {
            let cache = store.join(dir);
            fs::create_dir_all(&cache).unwrap();
            fs::write(cache.join(HOOK), b"MZ").unwrap();
            fs::write(cache.join(crate::program::RECEIPT), b"{}").unwrap();
            let mut search = Search::default();
            search.probe(&cache);
            assert!(search.finish(None).unwrap().is_empty());
            assert!(matches!(
                discover(Some(&cache)),
                Err(DiscoveryError::InvalidDirectory(_))
            ));
            assert_eq!(orphan(&cache).unwrap().unwrap().mods, cache);
        }
        let manual = temp.path().join("own/menu-bogdy");
        fs::create_dir_all(&manual).unwrap();
        fs::write(manual.join(HOOK), b"MZ").unwrap();
        assert!(matches!(
            discover(Some(&manual)),
            Err(DiscoveryError::InvalidPe(_))
        ));
    }

    #[cfg(windows)]
    #[test]
    fn bogdy_discovers_version_mods_and_respects_launcher_selection() {
        let temp = tempfile::tempdir().unwrap();
        let local = temp.path();
        let launcher = local.join("VIctoryBogdy/launcher");
        let versions = launcher.join("versions");
        let custom = local.join("游戏引擎/VIctoryBogdy");
        let game = local.join("game");
        fs::create_dir(&game).unwrap();
        fs::write(game.join(GAME), []).unwrap();
        let fixture =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/fixtures/vicehook.rs");
        assert!(std::process::Command::new("rustc")
            .current_dir(local)
            .args(["--edition=2021", "--crate-type=cdylib", "-o", HOOK])
            .arg(fixture)
            .status()
            .unwrap()
            .success());
        let install = |root: &Path, tag: &str| {
            let version = root.join(tag);
            let mods = version.join("mods");
            fs::create_dir_all(&mods).unwrap();
            fs::write(version.join("victory-amd.exe"), []).unwrap();
            fs::copy(local.join(HOOK), mods.join(HOOK)).unwrap();
            mods
        };
        let old = install(&versions, "v3.1.0");
        let default = install(&versions, "v3.1.1");
        install(&versions, "v3.1.1.kept");
        let active = install(&custom, "v3.1.1");
        let scan = || {
            let mut search = Search::default();
            search.probe_json_configs(None, Some(local));
            search.finish(None).unwrap()
        };
        assert_eq!(scan().len(), 2);
        let config = serde_json::json!({
            "install_dir": custom,
            "selected": "v3.1.1",
            "game_dir": game
        });
        fs::write(launcher.join("config.json"), format!("\u{feff}{config}")).unwrap();
        let found = scan();
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].mods, active);
        assert_eq!(found[0].game.as_ref(), Some(&game));
        assert_eq!(found[1].mods, old);
        for root in [&custom, active.parent().unwrap(), &active] {
            assert_eq!(discover(Some(root)).unwrap()[0].mods, active);
        }
        assert_eq!(discover(Some(&versions)).unwrap().len(), 2);
        assert_eq!(discover(Some(&default)).unwrap()[0].mods, default);
        fs::rename(
            launcher.join("config.json"),
            launcher.join("config.json.bak"),
        )
        .unwrap();
        fs::write(launcher.join("config.json"), b"{").unwrap();
        assert_eq!(scan(), found);
        fs::write(
            active.join(".victory-launcher-own-mods.txt"),
            format!("{} LeonidaSub.asi\n", "a".repeat(64)),
        )
        .unwrap();
        fs::write(
            active.join("LeonidaSub.toml"),
            "[general]\ndb_dir = 'my-library'\n",
        )
        .unwrap();
        let report = crate::agent_cli::run_doctor(&found[0]);
        assert_eq!(report.db_dir, Some(active.join("my-library")));
        assert!(report
            .checks
            .iter()
            .any(|check| check.name == "bogdy_import" && !check.ok));
    }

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
    fn native_wrapped_pure_vise_is_discovered_from_game_root_and_scan() {
        let temp = tempfile::tempdir().unwrap();
        let game = temp.path().join("GTAVI-native");
        let native = game.join("native");
        let plugins = native.join("plugins");
        fs::create_dir_all(&plugins).unwrap();
        fs::create_dir_all(native.join("mods")).unwrap();
        fs::create_dir_all(native.join("LeonidaSub/db")).unwrap();
        fs::write(game.join(GAME), []).unwrap();
        fs::write(game.join("audio.rpf"), []).unwrap();
        fs::write(native.join(VISE_CORE), b"vise").unwrap();
        // A VISE bridge ViceHook.dll beside vise_core.dll must not make native/ a mods target.
        fs::write(native.join(HOOK), b"bridge").unwrap();

        let canon = |p: &Path| fs::canonicalize(p).unwrap();
        for explicit in [&game, &native, &plugins] {
            let found = discover(Some(explicit)).unwrap();
            assert_eq!(found.len(), 1, "explicit {}", explicit.display());
            assert_eq!(found[0].kind, RuntimeKind::VisePure);
            assert_eq!(canon(&found[0].mods), canon(&plugins));
            assert_eq!(found[0].game.as_deref().map(canon), Some(canon(&game)));
            assert!(validate_installation(&found[0]).is_ok());
        }

        let mut probe = Search::default();
        probe.probe(&game);
        assert_eq!(probe.candidates.len(), 1);
        let probed = probe.finish(None).unwrap();
        assert_eq!(probed.len(), 1);
        assert_eq!(canon(&probed[0].mods), canon(&plugins));

        let mut children = Search::default();
        children.children(temp.path());
        let scanned = children.finish(None).unwrap();
        assert_eq!(scanned.len(), 1);
        assert_eq!(canon(&scanned[0].mods), canon(&plugins));
        assert_eq!(scanned[0].kind, RuntimeKind::VisePure);
    }

    #[test]
    fn fresh_vise_without_plugins_and_nested_native_are_not_misclassified() {
        let temp = tempfile::tempdir().unwrap();
        let game = temp.path().join("GTAVI-fresh-vise");
        let native = game.join("native");
        let nested_native = native.join("native");
        let nested_plugins = nested_native.join("plugins");
        fs::create_dir_all(&native).unwrap();
        fs::write(game.join(GAME), []).unwrap();
        fs::write(native.join(VISE_CORE), b"vise").unwrap();
        fs::write(native.join(HOOK), b"bridge").unwrap();

        let mut probe = Search::default();
        probe.probe(&game);
        assert!(probe.candidates.is_empty());

        fs::create_dir_all(&nested_plugins).unwrap();
        fs::write(nested_native.join(VISE_CORE), b"nested").unwrap();
        assert!(matches!(
            discover(Some(&native)),
            Err(DiscoveryError::NotFoundInExplicit(_))
        ));
    }

    #[cfg(windows)]
    #[test]
    fn native_wrapped_vicehook_dll_is_discovered_from_game_root() {
        let temp = tempfile::tempdir().unwrap();
        let local = temp.path();
        let game = local.join("GTAVI-VH-Native");
        let mods = game.join("native/mods");
        fs::create_dir_all(&mods).unwrap();
        fs::write(game.join(GAME), []).unwrap();
        let fixture =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/fixtures/vicehook.rs");
        let built = local.join("fixture-hook.dll");
        assert!(std::process::Command::new("rustc")
            .current_dir(local)
            .args(["--edition=2021", "--crate-type=cdylib", "-o"])
            .arg(&built)
            .arg(fixture)
            .status()
            .unwrap()
            .success());
        fs::copy(&built, mods.join(HOOK)).unwrap();

        let found = discover(Some(&game)).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kind, RuntimeKind::ViceHook);
        assert_eq!(
            fs::canonicalize(&found[0].mods).unwrap(),
            fs::canonicalize(&mods).unwrap()
        );
        assert_eq!(
            found[0]
                .game
                .as_deref()
                .map(|p| fs::canonicalize(p).unwrap()),
            Some(fs::canonicalize(&game).unwrap())
        );
        assert!(validate_installation(&found[0]).is_ok());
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
        fs::remove_file(mods.join("LeonidaSub.asi.disabled")).unwrap();
        fs::create_dir_all(mods.join(".disabled")).unwrap();
        fs::write(mods.join(".disabled/LeonidaSub.asi"), b"old").unwrap();
        assert_eq!(
            resolve_plugin_dest(mods, "LeonidaSub.asi"),
            mods.join(".disabled/LeonidaSub.asi")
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

        assert!(disable_pengvin_mod(&custom_mods).unwrap());
        let state_after = fs::read_to_string(state_dir.join("state.toml")).unwrap();
        assert!(state_after.contains("other_mod = true"));
        assert!(!state_after.contains("leonidasub"));
        assert!(!disable_pengvin_mod(&custom_mods).unwrap());
    }

    #[test]
    fn orphan_accepts_pure_vise_dir_with_receipt() {
        let temp = tempfile::tempdir().unwrap();
        let runner = temp.path().join("VISE-Runner");
        let plugins = runner.join("plugins");
        fs::create_dir_all(&plugins).unwrap();
        fs::write(runner.join(VISE_CORE), b"vise").unwrap();
        fs::write(plugins.join(crate::program::RECEIPT), b"{}").unwrap();

        let found = orphan(&plugins).unwrap().unwrap();
        assert_eq!(found.kind, RuntimeKind::VisePure);
        assert_eq!(found.mods, absolute(&plugins).unwrap());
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

    #[test]
    fn resolve_wine_path_maps_drive_c_drive_z_and_rejects_traversal() {
        let temp = tempfile::tempdir().unwrap();
        let prefix = temp.path();

        assert_eq!(
            resolve_wine_path(prefix, r"C:\Users\alice\AppData\Local\VODKA\mods"),
            Some(prefix.join("drive_c/Users/alice/AppData/Local/VODKA/mods"))
        );
        assert_eq!(
            resolve_wine_path(prefix, r"c:/Users/alice/mods"),
            Some(prefix.join("drive_c/Users/alice/mods"))
        );
        assert_eq!(
            resolve_wine_path(prefix, r"Z:\home\alice\games\mods"),
            Some(PathBuf::from("/").join("home/alice/games/mods"))
        );
        assert_eq!(
            resolve_wine_path(prefix, "/home/alice/mods"),
            Some(PathBuf::from("/home/alice/mods"))
        );
        assert_eq!(resolve_wine_path(prefix, r"C:\Users\..\escape"), None);
        assert_eq!(resolve_wine_path(prefix, "/home/../escape"), None);
        assert_eq!(resolve_wine_path(prefix, "relative/path"), None);
        assert_eq!(resolve_wine_path(prefix, ""), None);
    }

    #[test]
    fn associated_game_prefers_game_dir_txt_over_larp_and_env() {
        let temp = tempfile::tempdir().unwrap();
        let mods = temp.path().join("launcher/mods");
        let game_primary = temp.path().join("game-primary");
        let game_larp = temp.path().join("game-larp");
        let game_env = temp.path().join("game-env");
        for dir in [&mods, &game_primary, &game_larp, &game_env] {
            fs::create_dir_all(dir).unwrap();
        }
        for dir in [&game_primary, &game_larp, &game_env] {
            fs::write(dir.join(GAME), []).unwrap();
        }

        // Write larp-game-dir.txt with exe path closer to mods, and game-dir.txt on parent.
        let larp_exe = game_larp.join("Game_Scarlett_Master.EXE");
        fs::write(
            mods.join("larp-game-dir.txt"),
            format!("\u{feff}\"{}\"\r\n", larp_exe.display()),
        )
        .unwrap();
        let env_lookup =
            |var: &str| (var == "LARP_GAME_DIR").then(|| game_env.to_string_lossy().into_owned());
        // Without game-dir.txt, larp-game-dir.txt wins over env and strips exe filename.
        assert_eq!(
            associated_game_with_env(&mods, env_lookup),
            Some(game_larp.clone())
        );

        // Once game-dir.txt exists on an ancestor, it takes highest precedence.
        fs::write(
            temp.path().join("launcher/game-dir.txt"),
            format!("{}\n", game_primary.display()),
        )
        .unwrap();
        assert_eq!(
            associated_game_with_env(&mods, env_lookup),
            Some(game_primary)
        );
    }

    #[test]
    fn associated_game_falls_back_to_larp_and_darner_env_vars() {
        let temp = tempfile::tempdir().unwrap();
        let mods = temp.path().join("standalone/mods");
        let game_larp = temp.path().join("game-larp");
        let game_darner = temp.path().join("game-darner");
        for dir in [&mods, &game_larp, &game_darner] {
            fs::create_dir_all(dir).unwrap();
        }
        fs::write(game_larp.join(GAME), []).unwrap();
        fs::write(game_darner.join(GAME), []).unwrap();

        let no_env = |_: &str| None;
        assert_eq!(associated_game_with_env(&mods, no_env), None);

        let larp_env = |var: &str| {
            (var == "LARP_GAME_DIR").then(|| {
                format!(
                    "\"{}\"",
                    game_larp.join("Game_Scarlett_Master.EXE").display()
                )
            })
        };
        assert_eq!(associated_game_with_env(&mods, larp_env), Some(game_larp));

        let darner_env = |var: &str| {
            (var == "DARNER_GAME_DIR").then(|| game_darner.to_string_lossy().into_owned())
        };
        assert_eq!(
            associated_game_with_env(&mods, darner_env),
            Some(game_darner)
        );
    }

    #[test]
    fn associated_game_rejects_relative_env_var() {
        let temp = tempfile::tempdir().unwrap();
        let mods = temp.path().join("standalone/mods");
        fs::create_dir_all(&mods).unwrap();
        let rel_env = |var: &str| (var == "LARP_GAME_DIR").then(|| "relative/game".to_string());
        assert_eq!(associated_game_with_env(&mods, rel_env), None);
    }
}
