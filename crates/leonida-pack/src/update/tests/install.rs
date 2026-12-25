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

fn tar_gz_fixture(entries: &[(&str, &[u8])]) -> Vec<u8> {
    use flate2::{write::GzEncoder, Compression};
    use std::io::Write;

    let mut tar = Vec::new();
    for &(name, body) in entries {
        assert!(name.len() < 100);
        let mut header = [0u8; 512];
        header[..name.len()].copy_from_slice(name.as_bytes());
        header[100..108].copy_from_slice(b"0000644\0");
        header[108..116].copy_from_slice(b"0000000\0");
        header[116..124].copy_from_slice(b"0000000\0");
        let size = format!("{:011o}\0", body.len());
        header[124..136].copy_from_slice(size.as_bytes());
        header[136..148].copy_from_slice(b"00000000000\0");
        header[148..156].copy_from_slice(b"        ");
        header[156] = b'0';
        header[257..263].copy_from_slice(b"ustar\0");
        header[263..265].copy_from_slice(b"00");
        let sum: u32 = header.iter().map(|&b| u32::from(b)).sum();
        let chksum = format!("{sum:06o}\0 ");
        header[148..156].copy_from_slice(chksum.as_bytes());
        tar.extend_from_slice(&header);
        tar.extend_from_slice(body);
        let rem = body.len() % 512;
        if rem != 0 {
            tar.resize(tar.len() + (512 - rem), 0);
        }
    }
    tar.resize(tar.len() + 1024, 0);

    let mut enc = GzEncoder::new(Vec::new(), Compression::default());
    enc.write_all(&tar).unwrap();
    enc.finish().unwrap()
}

#[test]
fn linux_tar_gz_updates_pengvin_nested_so_preserves_enabled_and_records_version() {
    let temp = TestDir::new("pengvin_update");
    let mods = &temp.0;
    let mod_dir = mods.join(discovery::PENGVIN_MOD_ID);
    fs::create_dir_all(&mod_dir).unwrap();
    fs::write(mod_dir.join(discovery::PENGVIN_LIBRARY), b"old-so").unwrap();
    fs::write(
        mod_dir.join("mod.toml"),
        "name = \"LeonidaSub\"\nversion = \"0.9.0\"\nenabled = true\n",
    )
    .unwrap();
    fs::write(mod_dir.join("leonidasub-pack"), b"old-pack").unwrap();

    assert_eq!(detect_target_platform(mods), TargetPlatform::LinuxX64);
    assert_eq!(installed_version(mods).unwrap(), "0.9.0");

    let archive = tar_gz_fixture(&[
        (
            "pengvin/leonidasub/libleonidasub_pengvin.so",
            b"new-pengvin-so",
        ),
        (
            "pengvin/leonidasub/mod.toml",
            b"name = \"LeonidaSub\"\nversion = \"1.0.0\"\nenabled = false\n",
        ),
        ("leonidasub-pack", b"new-pack-elf"),
        ("LeonidaSub.example.toml", b"[general]\n"),
    ]);

    install_linux_tar_gz(mods, &archive, "v1.0.0", true).unwrap();

    assert_eq!(
        fs::read(mod_dir.join(discovery::PENGVIN_LIBRARY)).unwrap(),
        b"new-pengvin-so"
    );
    assert_eq!(
        fs::read(mod_dir.join("leonidasub-pack")).unwrap(),
        b"new-pack-elf"
    );
    let mod_toml = fs::read_to_string(mod_dir.join("mod.toml")).unwrap();
    assert!(mod_toml.contains("version = \"1.0.0\""), "{mod_toml}");
    assert!(mod_toml.contains("enabled = true"), "{mod_toml}");
    assert_eq!(installed_version(mods).unwrap(), "1.0.0");
    assert!(install_linux_tar_gz(mods, &archive, "v0.9.9", true).is_err());

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(mod_dir.join(discovery::PENGVIN_LIBRARY))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o755
        );
        assert_eq!(
            fs::metadata(mod_dir.join("leonidasub-pack"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o755
        );
    }
}

#[test]
fn linux_tar_gz_updates_wine_proton_asi_and_pack() {
    let temp = TestDir::new("wine_update");
    let mods = &temp.0;
    fs::write(mods.join("LeonidaSub.asi"), b"old-asi").unwrap();
    fs::write(mods.join("leonidasub-pack"), b"old-pack").unwrap();

    let archive = tar_gz_fixture(&[
        ("LeonidaSub.asi", b"new-asi"),
        ("leonidasub-pack", b"new-pack"),
        ("LeonidaSub.example.toml", b"[general]\n"),
    ]);

    install_linux_tar_gz(mods, &archive, "v1.0.0", true).unwrap();
    assert_eq!(fs::read(mods.join("LeonidaSub.asi")).unwrap(), b"new-asi");
    assert_eq!(fs::read(mods.join("leonidasub-pack")).unwrap(), b"new-pack");
    assert_eq!(installed_version(mods).unwrap(), "1.0.0");
}

#[test]
fn installed_version_supports_pure_vise_and_disabled_asi() {
    let temp = TestDir::new("vise_disabled");
    let root = &temp.0;
    fs::write(root.join(discovery::VISE_CORE), b"vise").unwrap();
    fs::create_dir_all(root.join("plugins")).unwrap();
    let plugin = root.join("plugins").join("LeonidaSub.asi.off");
    fs::write(&plugin, b"disabled-plugin").unwrap();
    let hash = program::digest(&plugin).unwrap();
    let files = program::Files::from([("LeonidaSub.asi".to_owned(), hash)]);
    fs::write(
        root.join(RECEIPT),
        program::receipt("0.9.8", &files).unwrap(),
    )
    .unwrap();

    assert_eq!(installed_version(root).unwrap(), "0.9.8");
}

#[test]
fn macos_archive_updates_pack_asi_receipt_and_prevents_downgrade() {
    let temp = TestDir::new("macos_update");
    let mods = &temp.0;
    let zip = fixture(&[
        "LeonidaSub.asi",
        "leonidasub-pack",
        "LeonidaSub.example.toml",
        "LeonidaSub.toml",
    ]);
    install_macos_archive(mods, &zip, "v1.0.0", true).unwrap();
    assert_eq!(installed_version(mods).unwrap(), "1.0.0");
    assert!(install_macos_archive(mods, &zip, "v0.9.0", true).is_err());

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(mods.join("leonidasub-pack"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o755
        );
    }
}

#[test]
fn fds_leonidasub_dirname_is_not_misdetected_as_pengvin() {
    let temp = TestDir::new("fds_dirname");
    let fds_mods = temp.0.join("mods").join("LeonidaSub");
    fs::create_dir_all(&fds_mods).unwrap();
    fs::write(fds_mods.join("LeonidaSub.asi"), b"asi").unwrap();

    assert!(!is_pengvin_target(&fds_mods));
    assert_eq!(normalize_update_mods_dir(&fds_mods), fds_mods);
    #[cfg(target_os = "macos")]
    assert_eq!(
        detect_target_platform(&fds_mods),
        TargetPlatform::MacosArm64
    );
    #[cfg(windows)]
    assert_eq!(
        detect_target_platform(&fds_mods),
        TargetPlatform::WindowsX64
    );
}

#[test]
fn normalize_update_mods_dir_lifts_pengvin_mod_subdir() {
    let temp = TestDir::new("pengvin_norm");
    let mods = temp.0.join("mods");
    let mod_dir = mods.join(discovery::PENGVIN_MOD_ID);
    fs::create_dir_all(&mod_dir).unwrap();
    fs::write(mod_dir.join(discovery::PENGVIN_LIBRARY), b"so").unwrap();

    assert_eq!(normalize_update_mods_dir(&mod_dir), mods);
    assert!(is_pengvin_target(&mods));
}

#[test]
fn loopback_http_validation_rejects_userinfo_spoof() {
    assert!(is_loopback_http("http://127.0.0.1:8080/latest"));
    assert!(is_loopback_http("http://localhost:9000/a/b"));
    assert!(!is_loopback_http("http://localhost:80@evil.com/latest"));
    assert!(!is_loopback_http("http://127.0.0.1:80@evil.com/latest"));
    assert!(!is_loopback_http("http://localhost:notaport/latest"));
    assert!(!is_loopback_http("http://localhost.evil.com:8080/latest"));
    assert!(validate_release_url("http://localhost:80@evil.com/latest", true).is_err());
    assert!(validate_release_url("https://user@evil.com/latest", false).is_err());
}

#[test]
fn macos_and_linux_archives_reject_missing_plugin_binary() {
    let temp = TestDir::new("missing_plugin");
    let mods = &temp.0;
    let empty_macos = fixture(&["leonidasub-pack", "LeonidaSub.example.toml"]);
    assert!(install_macos_archive(mods, &empty_macos, "v1.0.0", true).is_err());

    let empty_linux = tar_gz_fixture(&[("leonidasub-pack", b"elf")]);
    assert!(install_linux_tar_gz(mods, &empty_linux, "v1.0.0", true).is_err());
}

#[test]
fn snapshot_read_supports_cross_platform_keys_and_disabled_asi() {
    let temp = TestDir::new("snap_cross");
    let root = &temp.0;
    let asi_off = root.join("LeonidaSub.asi.off");
    fs::write(&asi_off, b"disabled-plugin").unwrap();
    let hash = program::digest(&asi_off).unwrap();
    let files = program::Files::from([
        ("LeonidaSub.asi".to_owned(), hash.clone()),
        ("leonidasub-pack".to_owned(), "a".repeat(64)),
    ]);
    fs::write(
        root.join(RECEIPT),
        program::receipt("1.0.0", &files).unwrap(),
    )
    .unwrap();

    let snap = Snapshot::read(root).unwrap();
    assert_eq!(snap.files.get("LeonidaSub.asi"), Some(&hash));
    assert_eq!(snap.version.as_deref(), Some("1.0.0"));
}
