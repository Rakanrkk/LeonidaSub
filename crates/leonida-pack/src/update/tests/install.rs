use super::*;

struct TestDir(PathBuf);

impl TestDir {
    fn new(tag: &str) -> Self {
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("leonida_update_{tag}_{id}"));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fixture(names: &[&str]) -> Vec<u8> {
    let mut data = Vec::new();
    let mut cd = Vec::new();
    for name in names {
        let body = name.as_bytes();
        let mut crc = flate2::Crc::new();
        crc.update(body);
        let offset = data.len() as u32;
        let mut header = [0u8; 30];
        header[..4].copy_from_slice(b"PK\x03\x04");
        header[14..18].copy_from_slice(&crc.sum().to_le_bytes());
        header[18..22].copy_from_slice(&(body.len() as u32).to_le_bytes());
        header[22..26].copy_from_slice(&(body.len() as u32).to_le_bytes());
        header[26..28].copy_from_slice(&(name.len() as u16).to_le_bytes());
        data.extend_from_slice(&header);
        data.extend_from_slice(name.as_bytes());
        data.extend_from_slice(body);
        cd.extend_from_slice(b"PK\x01\x02\0\0");
        cd.extend_from_slice(&header[4..]);
        cd.extend_from_slice(&[0; 10]);
        cd.extend_from_slice(&offset.to_le_bytes());
        cd.extend_from_slice(name.as_bytes());
    }
    let start = data.len() as u32;
    data.extend_from_slice(&cd);
    data.extend_from_slice(b"PK\x05\x06\0\0\0\0");
    data.extend_from_slice(&(names.len() as u16).to_le_bytes());
    data.extend_from_slice(&(names.len() as u16).to_le_bytes());
    data.extend_from_slice(&(cd.len() as u32).to_le_bytes());
    data.extend_from_slice(&start.to_le_bytes());
    data.extend_from_slice(&[0; 2]);
    data
}

const ASSETS: &[&str] = &[
    "LeonidaSub.asi",
    "leonidasub-pack.exe",
    "install-subtitles.bat",
    "update-leonidasub.bat",
    "LeonidaSub.example.toml",
    "LeonidaSub.toml",
    "README.md",
];

fn check_upgrade(zip: &[u8]) {
    let temp = TestDir::new("upgrade");
    let root = &temp.0;
    fs::create_dir_all(root.join("LeonidaSub/db")).unwrap();
    let preserved = [
        "LeonidaSub.toml",
        "LeonidaSub/db/custom.sqlite",
        "other.asi.old_123",
        "README.md",
    ];
    for name in preserved {
        fs::write(root.join(name), b"custom").unwrap();
    }
    fs::write(root.join("LeonidaSub.asi"), b"old plugin").unwrap();
    fs::write(root.join("leonidasub-pack.exe"), b"old updater").unwrap();
    assert!(install_archive(root, zip, CURRENT_VERSION).is_err());
    assert_eq!(
        fs::read(root.join("LeonidaSub.asi")).unwrap(),
        b"old plugin"
    );
    let old = Snapshot::read(root).unwrap();
    fs::write(
        root.join(RECEIPT),
        program::receipt("0.1.5", &old.files).unwrap(),
    )
    .unwrap();
    assert_eq!(installed_version(root).unwrap(), "0.1.5");
    install_archive(root, zip, CURRENT_VERSION).unwrap();
    let installed = Snapshot::read(root).unwrap();
    assert_eq!(installed.recorded, installed.files);
    assert_eq!(installed.version.as_deref(), Some(CURRENT_VERSION));
    assert!(install_archive(root, zip, "0.1.5").is_err());
    for name in preserved {
        assert_eq!(fs::read(root.join(name)).unwrap(), b"custom", "{name}");
    }
    for name in &ASSETS[..5] {
        let data = fs::read(root.join(name)).unwrap();
        assert!(!data.is_empty() && !data.starts_with(b"old "), "{name}");
    }
    fs::remove_file(root.join("LeonidaSub.toml")).unwrap();
    install_archive(root, zip, CURRENT_VERSION).unwrap();
    assert!(root.join("LeonidaSub.toml").is_file());
}

#[test]
fn preserves_config_db_and_unrelated_mod_files() {
    check_upgrade(&fixture(ASSETS));
}

#[test]
fn rejects_incomplete_or_corrupt_archive_before_replacement() {
    let temp = TestDir::new("reject");
    let plugin = temp.0.join("LeonidaSub.asi");
    fs::write(&plugin, b"installed").unwrap();
    let mut damaged = fixture(ASSETS);
    damaged[30 + ASSETS[0].len()] ^= 0x01;
    for zip in [fixture(&ASSETS[1..]), damaged] {
        assert!(install_archive(&temp.0, &zip, CURRENT_VERSION).is_err());
        assert_eq!(fs::read(&plugin).unwrap(), b"installed");
        assert_eq!(fs::read_dir(&temp.0).unwrap().count(), 1);
    }
}

#[test]
fn never_extracts_nested_names_or_unrelated_files() {
    let temp = TestDir::new("paths");
    let root = temp.0.join("mods");
    fs::create_dir(&root).unwrap();
    let mut names = ASSETS.to_vec();
    names.extend(["extras/other.txt", "..\\outside.txt", "unrelated.dll"]);
    let _ = install_archive(&root, &fixture(&names), CURRENT_VERSION);
    for path in ["other.txt", "../outside.txt", "unrelated.dll"] {
        assert!(!root.join(path).exists(), "{path}");
    }
}

#[test]
fn blocked_update_keeps_original_plugin_and_utility() {
    let temp = TestDir::new("blocked");
    let root = &temp.0;
    fs::write(root.join("LeonidaSub.asi"), b"original").unwrap();
    fs::create_dir(root.join("leonidasub-pack.exe")).unwrap();
    assert!(install_archive(root, &fixture(ASSETS), CURRENT_VERSION).is_err());
    assert_eq!(fs::read(root.join("LeonidaSub.asi")).unwrap(), b"original");
    assert!(root.join("leonidasub-pack.exe").is_dir());
    assert_eq!(fs::read_dir(root).unwrap().count(), 2);
}

#[test]
fn failed_final_rename_rolls_back_prior_replacements() {
    let temp = TestDir::new("rollback");
    let plugin = temp.0.join("LeonidaSub.asi");
    let updater = temp.0.join("leonidasub-pack.exe");
    let part = temp.0.join("plugin.part");
    fs::write(&plugin, b"old plugin").unwrap();
    fs::write(&updater, b"old updater").unwrap();
    fs::write(&part, b"new plugin").unwrap();
    let staged = vec![
        (plugin.clone(), TempFileGuard(part)),
        (updater.clone(), TempFileGuard(temp.0.join("missing"))),
    ];
    assert!(replace_staged(staged, "test", None).is_err());
    assert_eq!(fs::read(plugin).unwrap(), b"old plugin");
    assert_eq!(fs::read(updater).unwrap(), b"old updater");
    assert_eq!(fs::read_dir(&temp.0).unwrap().count(), 2);
}

fn release_zip(dir: &Path) -> Vec<u8> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(dir);
    let zip = "LeonidaSub-windows-x64.zip";
    let sums = fs::read_to_string(root.join("SHA256SUMS.txt")).unwrap();
    let bytes = fs::read(root.join(zip)).unwrap();
    assert_eq!(parse_sha256_for(&sums, zip).unwrap(), sha256_hex(&bytes));
    bytes
}

#[test]
fn installs_packaged_release() {
    let Some(dir) = std::env::var_os("LEONIDASUB_TEST_RELEASE_DIR") else {
        return;
    };
    let bytes = release_zip(Path::new(&dir));
    check_upgrade(&bytes);

    let Some(legacy) = std::env::var_os("LEONIDASUB_TEST_LEGACY_DIR") else {
        return;
    };
    let temp = TestDir::new("legacy");
    let root = &temp.0;
    install_archive(root, &release_zip(Path::new(&legacy)), CURRENT_VERSION).unwrap();
    fs::remove_file(root.join(RECEIPT)).unwrap();
    let before = Snapshot::read(root).unwrap();
    assert_eq!(before.files.len(), 5);
    assert_eq!(before.files, before.legacy);
    let known: std::collections::BTreeMap<String, program::Files> =
        serde_json::from_str(include_str!("../../legacy-files.json")).unwrap();
    let detected = installed_version(root).unwrap();
    for (name, digest) in &before.files {
        assert_eq!(known[&detected].get(name), Some(digest), "{name}");
    }

    fs::create_dir_all(root.join("LeonidaSub/db")).unwrap();
    let keep = [
        "LeonidaSub.toml",
        "LeonidaSub/db/custom.sqlite",
        "other.asi",
    ];
    for name in keep {
        fs::write(root.join(name), name).unwrap();
    }
    install_archive(root, &bytes, CURRENT_VERSION).unwrap();
    let after = Snapshot::read(root).unwrap();
    assert_eq!(after.version.as_deref(), Some(CURRENT_VERSION));
    assert_eq!(after.recorded, after.files);
    assert_ne!(after.files, before.files, "use two distinct packages");
    for name in keep {
        assert_eq!(fs::read(root.join(name)).unwrap(), name.as_bytes());
    }
}
