use super::{backup, game_dir, regular, same_dir, RuntimeKind, Search, HOOK};
use serde::Deserialize;
use std::{
    collections::BTreeSet,
    fs,
    path::{Component, Path, PathBuf},
};

#[derive(Default, Deserialize)]
#[serde(default)]
struct Config {
    install_dir: String,
    game_dir: String,
    selected: String,
}

fn config(launcher: &Path) -> Config {
    let read = |path: &Path| {
        let text = fs::read_to_string(path).ok()?;
        serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
    };
    let path = launcher.join("config.json");
    if matches!(path.try_exists(), Ok(false)) {
        return Config::default();
    }
    read(&path)
        .or_else(|| read(&launcher.join("config.json.bak")))
        .unwrap_or_default()
}

fn local_path(value: &str) -> Option<&Path> {
    let value = value.trim();
    let path = Path::new(value);
    (path.is_absolute()
        && !value.starts_with(r"\\")
        && !value.starts_with("//")
        && !path.components().any(|c| c == Component::ParentDir))
    .then_some(path)
}

fn named(dir: &Path, name: &str) -> bool {
    dir.file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case(name))
}

pub(super) fn engine(dir: &Path) -> bool {
    ["victory-amd.exe", "victory-nvidia.exe", "victory-intel.exe"]
        .iter()
        .any(|exe| regular(&dir.join(exe), false))
}

pub fn is_bogdy_store(path: &Path) -> bool {
    path.ancestors().any(|store| {
        let Some(base) = store.parent() else {
            return false;
        };
        if !named(store, "mods") || !named(base, "VIctoryBogdy") {
            return false;
        }
        let child = path.strip_prefix(store).ok().and_then(|p| p.iter().next());
        child.is_some_and(|n| {
            n.eq_ignore_ascii_case("own")
                || n.to_string_lossy()
                    .to_ascii_lowercase()
                    .starts_with("menu-")
        }) || (regular(&base.join("launcher"), true) && !engine(base))
    })
}

pub fn bogdy_manages_plugin(mods: &Path) -> bool {
    let marker = mods.join(".victory-launcher-own-mods.txt");
    regular(&marker, false)
        && fs::read_to_string(marker).is_ok_and(|text| {
            text.lines()
                .filter_map(|s| s.trim().split_once(' '))
                .any(|(_, file)| file.eq_ignore_ascii_case("LeonidaSub.asi"))
        })
}

pub fn bogdy_previous_mods(mods: &Path) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let Some(version) = mods.parent().filter(|v| engine(v)) else {
        return dirs;
    };
    let Some(versions) = version.parent() else {
        return dirs;
    };
    if !named(mods, "mods")
        || !version
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(version_tag)
    {
        return dirs;
    }
    let default_base = versions
        .parent()
        .filter(|p| named(p, "launcher"))
        .and_then(Path::parent)
        .filter(|p| named(p, "VIctoryBogdy"));
    let local_base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|p| p.join("VIctoryBogdy"));
    let base = default_base.or_else(|| {
        local_base.as_deref().filter(|p| {
            local_path(&config(&p.join("launcher")).install_dir)
                .is_some_and(|root| same_dir(root, versions))
        })
    });
    if let Some(base) = base {
        let store = base.join("mods");
        if regular(&store, true) {
            dirs.extend([store.join("menu-bogdy"), store.join("own")]);
        }
    }
    for entry in fs::read_dir(versions).into_iter().flatten().flatten() {
        let sibling = entry.path();
        if entry.file_name().to_str().is_some_and(version_tag)
            && regular(&sibling, true)
            && !same_dir(&sibling, version)
            && engine(&sibling)
        {
            dirs.push(sibling.join("mods"));
        }
    }
    dirs.retain(|dir| {
        regular(dir, true)
            && regular(&dir.join("LeonidaSub"), true)
            && regular(&dir.join("LeonidaSub/db"), true)
    });
    dirs.sort_by_cached_key(|dir| {
        std::cmp::Reverse(
            fs::metadata(dir.join("LeonidaSub/db"))
                .and_then(|m| m.modified())
                .ok(),
        )
    });
    dirs
}

fn version_tag(name: &str) -> bool {
    let Some(version) = name.strip_prefix('v') else {
        return false;
    };
    let core = match version.split_once('-') {
        Some((core, pre))
            if !pre.is_empty() && pre.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'.') =>
        {
            core
        }
        Some(_) => return false,
        None => version,
    };
    let mut parts = core.split('.');
    (0..3).all(|_| {
        parts
            .next()
            .is_some_and(|p| !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit()))
    }) && parts.next().is_none()
}

impl Search {
    pub(super) fn probe_bogdy(&mut self, launcher: &Path, kind: RuntimeKind) {
        let cfg = config(launcher);
        let default = launcher.join("versions");
        let roots = local_path(&cfg.install_dir)
            .into_iter()
            .chain([default.as_path()]);
        self.bogdy_versions(roots, kind, &cfg);
    }

    pub(super) fn probe_explicit_bogdy(&mut self, root: &Path) {
        if named(root, "VIctoryBogdy") && regular(&root.join("launcher"), true) {
            self.probe_bogdy(&root.join("launcher"), RuntimeKind::ViceHook);
        } else if named(root, "launcher") && root.parent().is_some_and(|p| named(p, "VIctoryBogdy"))
        {
            self.probe_bogdy(root, RuntimeKind::ViceHook);
        } else {
            self.bogdy_versions([root], RuntimeKind::ViceHook, &Config::default());
        }
    }

    fn bogdy_versions<'a>(
        &mut self,
        roots: impl IntoIterator<Item = &'a Path>,
        kind: RuntimeKind,
        cfg: &Config,
    ) {
        let game = local_path(&cfg.game_dir).and_then(game_dir);
        let mut seen = BTreeSet::new();
        for root in roots {
            if !regular(root, true) || backup(root) {
                continue;
            }
            for entry in fs::read_dir(root).into_iter().flatten().flatten() {
                let Ok(tag) = entry.file_name().into_string() else {
                    continue;
                };
                let version = entry.path();
                if !version_tag(&tag)
                    || !regular(&version, true)
                    || !engine(&version)
                    || !seen.insert(tag.clone())
                {
                    continue;
                }
                let mods = version.join("mods");
                if regular(&mods, true) && regular(&mods.join(HOOK), false) {
                    if tag == cfg.selected {
                        self.preferred_mods = Some(mods.clone());
                    }
                    self.add_candidate(mods, kind, game.clone());
                }
            }
        }
    }
}
