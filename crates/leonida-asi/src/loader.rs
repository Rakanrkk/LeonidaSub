//! Worker callbacks hold a module reference and never access the script or the overlay.

use anyhow::{bail, Result};
use leonida_core::config::LeonidaConfig;
use leonida_db::SubtitleDatabase;
use leonida_probe::ProbeLogger;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use windows::Win32::Foundation::{FreeLibrary, HMODULE};
use windows::Win32::System::Threading::{
    CallbackMayRunLong, FreeLibraryWhenCallbackReturns, TrySubmitThreadpoolCallback,
    PTP_CALLBACK_INSTANCE,
};

#[derive(Clone, Debug, Eq, PartialEq)]
struct Source {
    asi_dir: PathBuf,
    explicit_dir: Option<PathBuf>,
    language: String,
}

impl Source {
    fn open(&self, replacing: bool) -> Result<SubtitleDatabase> {
        let dir = self
            .explicit_dir
            .clone()
            .or_else(|| {
                LeonidaConfig::db_search_paths(&self.asi_dir)
                    .find(|p| p.is_dir() && !leonida_db::discover_languages(p).is_empty())
            })
            .ok_or_else(|| {
                anyhow::anyhow!("no subtitle directory found (configure general.db_dir)")
            })?;
        if replacing
            && !leonida_db::discover_languages(&dir)
                .iter()
                .any(|language| language.eq_ignore_ascii_case(&self.language))
        {
            bail!("requested language not available in this pack");
        }
        let db = SubtitleDatabase::open(&dir, &self.language)?;
        let stats = &db.stats;
        if stats.music_cues == 0
            && stats.radio_cues == 0
            && stats.npc_cues == 0
            && !stats.police_loaded
        {
            bail!("no subtitle channels found");
        }
        Ok(db)
    }
}

struct Work<F> {
    module: HMODULE,
    run: F,
}

unsafe extern "system" fn run<F: FnOnce() + Send + 'static>(
    instance: PTP_CALLBACK_INSTANCE,
    context: *mut c_void,
) {
    let work = Box::from_raw(context.cast::<Work<F>>());
    FreeLibraryWhenCallbackReturns(instance, work.module);
    let _ = CallbackMayRunLong(instance);
    (work.run)();
}

fn submit<F: FnOnce() + Send + 'static>(job: F) -> Result<()> {
    let module = super::retain_module()?;
    let work = Box::into_raw(Box::new(Work { module, run: job }));
    unsafe {
        if let Err(e) = TrySubmitThreadpoolCallback(Some(run::<F>), Some(work.cast()), None) {
            drop(Box::from_raw(work));
            let _ = FreeLibrary(module);
            return Err(e.into());
        }
    }
    Ok(())
}

struct Pending {
    source: Source,
    result: Receiver<Result<SubtitleDatabase>>,
}

impl Pending {
    fn start(source: &Source, replacing: bool) -> Result<Self> {
        let (send, result) = mpsc::sync_channel(1);
        let work = source.clone();
        submit(move || {
            let _ = send.send(work.open(replacing));
        })?;
        Ok(Self {
            source: source.clone(),
            result,
        })
    }
}

#[derive(Default)]
pub(super) struct Loader {
    pub(super) active: Option<SubtitleDatabase>,
    wanted: Option<Source>,
    pending: Option<Pending>,
}

impl Loader {
    pub(super) fn request(&mut self, cfg: &LeonidaConfig, asi_dir: &Path) {
        self.wanted = Some(Source {
            asi_dir: asi_dir.to_path_buf(),
            explicit_dir: cfg.general.db_dir.as_ref().map(|dir| asi_dir.join(dir)),
            language: cfg.general.language.clone(),
        });
    }

    fn accept(&mut self, db: SubtitleDatabase, log: &mut ProbeLogger) {
        let s = &db.stats;
        log.line(&format!(
            "DB Ready: lang={} avail={:?} music={}/{} radio={}/{} npc={}/{} police={}/{} ({}ms)",
            s.active_language,
            s.available_languages,
            s.music_tracks,
            s.music_cues,
            s.radio_tracks,
            s.radio_cues,
            s.npc_tracks,
            s.npc_cues,
            s.police_loaded,
            s.police_tracks,
            s.load_ms
        ));
        if s.channel_languages
            .values()
            .any(|l| l != &s.active_language)
        {
            log.line(&format!("DB Languages: {:?}", s.channel_languages));
        }
        if let Some(retired) = self.active.replace(db) {
            let _ = submit(move || drop(retired));
        }
    }

    pub(super) fn poll(&mut self, log: &mut ProbeLogger) -> bool {
        if let Some(pending) = &self.pending {
            let result = match pending.result.try_recv() {
                Err(TryRecvError::Empty) => return false,
                Err(TryRecvError::Disconnected) => Err(anyhow::anyhow!("database worker stopped")),
                Ok(result) => result,
            };
            let current = self.wanted.as_ref() == Some(&pending.source);
            self.pending = None;
            if current {
                self.wanted = None;
                match result {
                    Ok(db) => {
                        self.accept(db, log);
                        return true;
                    }
                    Err(e) => log.line(&format!("DB: load failed: {e:#}")),
                }
            } else if let Ok(retired) = result {
                let _ = submit(move || drop(retired));
            }
        }
        if let Some(source) = self.wanted.as_ref() {
            log.line(&format!("DB: loading subtitles ({})", source.language));
            match Pending::start(source, self.active.is_some()) {
                Ok(work) => self.pending = Some(work),
                Err(e) => {
                    self.wanted = None;
                    log.line(&format!("DB: load failed: {e:#}"));
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configured_library_is_relative_to_the_loaded_plugin() {
        let mut loader = Loader::default();
        let mut cfg = LeonidaConfig::default();
        let root = std::env::temp_dir().join("VIctoryBogdy/launcher/versions");
        let mods = root.join("v3.1.1/mods");
        let relative = PathBuf::from("LeonidaSub/db");
        let absolute = root.join("shared");
        for (configured, expected) in [
            (Some(relative.clone()), Some(mods.join(relative))),
            (Some(absolute.clone()), Some(absolute)),
            (None, None),
        ] {
            cfg.general.db_dir = configured;
            loader.request(&cfg, &mods);
            assert_eq!(loader.wanted.take().unwrap().explicit_dir, expected);
        }
    }
}
