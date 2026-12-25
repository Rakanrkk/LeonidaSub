use super::*;
use std::env;
use std::fs::File;
use std::io::Write;
use std::process::Command;

const SCENARIO: &str = "LEONIDASUB_SELF_UPDATE_TEST";
const TEST_UPDATER: &str = "LEONIDASUB_TEST_UPDATER";
const FINISH: &[&str] = &[
    "--exact",
    "update::tests::self_update::finish",
    "--nocapture",
];

pub(in crate::update) fn helper_args<'a>(default: &'a [&'a str]) -> &'a [&'a str] {
    if env::var_os(TEST_UPDATER).is_some() {
        default
    } else {
        FINISH
    }
}

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Result<Self> {
        let dir = env::temp_dir().join(format!("LeonidaSub 自更新 & {}", transaction_id()?));
        fs::create_dir(&dir)?;
        Ok(Self(dir))
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn finish() {
    let result = crate::run(&["--finish-update".into()]);
    if env::var_os(CLEANUP_ID).is_some() {
        result.unwrap();
    } else {
        assert!(result.is_err());
        assert!(crate::run(&["--finish-update".into(), "some-file".into()]).is_err());
    }
}

#[test]
fn replaces_running_exe_and_removes_only_its_own_backup() -> Result<()> {
    let exe = env::current_exe()?;
    if let Ok(mode) = env::var(SCENARIO) {
        assert_eq!(exe.file_name().unwrap(), UPDATER);
        let id = transaction_id()?;
        let backup = exe.with_file_name(format!("{UPDATER}.old_{id}"));
        let part = exe.with_file_name("updater.part");
        let digest = (mode == "commit")
            .then(|| program::digest(&part))
            .transpose()?;
        let staged = vec![
            (exe.clone(), TempFileGuard(part)),
            (
                exe.with_file_name(RECEIPT),
                TempFileGuard(exe.with_file_name("receipt.part")),
            ),
        ];
        let result = replace_staged(staged, &id, digest.as_deref());
        match mode.as_str() {
            "rollback" => {
                assert!(result.is_err());
                assert!(!backup.exists());
            }
            "blocked" => {
                assert!(result
                    .unwrap_err()
                    .to_string()
                    .contains("could not roll back"));
                assert!(backup.is_file());
            }
            _ => {
                result?;
                assert!(backup.exists(), "previous image must still be mapped");
            }
        }
        return Ok(());
    }

    let new_exe = env::var_os(TEST_UPDATER)
        .map(PathBuf::from)
        .unwrap_or(exe.clone());
    let new_hash = program::digest(&new_exe)?;
    for mode in ["commit", "rollback", "blocked"] {
        let temp = TestDir::new()?;
        let root = &temp.0;
        let old = root.join(UPDATER);
        fs::copy(&exe, &old)?;
        File::options()
            .append(true)
            .open(&old)?
            .write_all(b"older build")?;
        let original = program::digest(&old)?;
        assert_ne!(original, new_hash);
        if mode == "blocked" {
            fs::create_dir(root.join("updater.part"))?;
        } else {
            fs::copy(&new_exe, root.join("updater.part"))?;
        }
        if mode == "commit" {
            let files = program::Files::from([(UPDATER.to_owned(), new_hash.clone())]);
            fs::write(
                root.join("receipt.part"),
                program::receipt(CURRENT_VERSION, &files)?,
            )?;
        }
        let keep = [
            "leonidasub-pack.exe.old_42_123",
            "other.exe.old_42_123",
            "LeonidaSub.toml",
        ];
        for name in keep {
            fs::write(root.join(name), b"keep")?;
        }
        let output = Command::new(&old)
            .args([
                "--exact",
                "update::tests::self_update::replaces_running_exe_and_removes_only_its_own_backup",
                "--nocapture",
            ])
            .env(SCENARIO, mode)
            .output()?;
        assert!(output.status.success(), "{mode}: {output:?}");
        assert!(output.stderr.is_empty(), "{mode}: {output:?}");
        for name in keep {
            assert_eq!(fs::read(root.join(name))?, b"keep");
        }
        let expected_len = keep.len() + 1 + usize::from(mode != "rollback");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(6);
        let mut entries = loop {
            let mut current = fs::read_dir(root)?
                .map(|e| e.unwrap().file_name())
                .collect::<Vec<_>>();
            current.sort();
            if mode != "commit"
                || current.len() == expected_len
                || std::time::Instant::now() >= deadline
            {
                break current;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        };
        entries.sort();
        if mode == "blocked" {
            assert!(old.is_dir());
            let backup = entries
                .iter()
                .find(|n| {
                    n.to_string_lossy().starts_with("leonidasub-pack.exe.old_") && *n != keep[0]
                })
                .unwrap();
            assert_eq!(program::digest(&root.join(backup))?, original);
        } else {
            let expected = if mode == "commit" {
                &new_hash
            } else {
                &original
            };
            assert_eq!(&program::digest(&old)?, expected);
            assert_eq!(root.join(RECEIPT).exists(), mode == "commit");
        }
        assert_eq!(
            entries.len(),
            keep.len() + 1 + usize::from(mode != "rollback"),
            "{mode}: {entries:?}"
        );
    }
    Ok(())
}

#[test]
fn leaves_existing_backup_untouched_on_collision() -> Result<()> {
    let temp = TestDir::new()?;
    let old = temp.0.join(UPDATER);
    let backup = temp.0.join(format!("{UPDATER}.old_1_2"));
    let part = temp.0.join("updater.part");
    fs::write(&old, b"current")?;
    fs::write(&backup, b"keep")?;
    fs::write(&part, b"new")?;
    assert!(replace_staged(vec![(old.clone(), TempFileGuard(part))], "1_2", None).is_err());
    assert_eq!(fs::read(old)?, b"current");
    assert_eq!(fs::read(backup)?, b"keep");
    Ok(())
}

#[test]
fn refuses_unverified_replacements_and_unrelated_handles() -> Result<()> {
    let temp = TestDir::new()?;
    let exe = temp.0.join(UPDATER);
    fs::copy(env::current_exe()?, &exe)?;
    let id = transaction_id()?;
    let outside = temp.0.join("other");
    fs::create_dir(&outside)?;
    let other = outside.join(format!("{UPDATER}.old_{id}"));
    let previous = temp.0.join(format!("{UPDATER}.old_12_34"));
    for file in [other, previous] {
        fs::write(&file, b"preserve")?;
        assert!(defer_cleanup(&exe, open_running_updater(&file)?, &id, Some("incorrect")).is_err());
        let output = Command::new(&exe)
            .args(FINISH)
            .env(CLEANUP_ID, &id)
            .stdin(open_running_updater(&file)?)
            .output()?;
        assert!(!output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("unexpected update backup handle"),
            "{output:?}"
        );
        assert_eq!(fs::read(&file)?, b"preserve");
    }
    Ok(())
}
