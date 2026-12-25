//! Native Linux `PengVIn` ABI v1.8 plugin (`libleonidasub_pengvin.so`) for LeonidaSub.

pub mod abi;
pub mod host;
pub mod hud;
pub mod raster;
pub mod updater;

use abi::{
    ActionDesc, ActionId, ConfigId, HostApi, HostHandle, KeyChord, LogLevel, ModCallbacks, Overlay,
    Pad, PadChord, Utf8, BLOCK_KEYBOARD, BLOCK_PAD_NAV, PAD_A, PAD_B, PAD_DPAD_DOWN, PAD_DPAD_LEFT,
    PAD_DPAD_RIGHT, PAD_DPAD_UP, PAD_LEFT_SHOULDER, PAD_NAV_MASK, PAD_RIGHT_SHOULDER, VK_OEM_1,
    VK_OEM_5,
};
use host::PengvinHost;
use hud::PengvinHud;
use leonida_core::config::{AutoUpdateMode, ChannelDisplayMode, LeonidaConfig};
use leonida_core::controls::Chord;
use leonida_core::diag::{format_diagnostic_report, ChannelHealth, DiagnosticReportInput};
use leonida_core::i18n::{Locale, Message};
use leonida_core::panel::{Event as PanelEvent, PanelView, Settings};
use leonida_core::snapshot::HudSnapshot;
use leonida_db::SubtitleDatabase;
use leonida_probe::{LiveProbeEngine, ProbeChannelHealth, ResolvedAnchors, RuntimeHost};
use parking_lot::Mutex;
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use updater::{
    resolve_mods_dir, spawn_cleanup_old_files, spawn_update, UpdateOutcome, UpdaterTask,
};

const MODE_LABELS: [&str; 4] = ["Off", "Source Only", "Target Only", "Bilingual"];
const AUTO_UPDATE_LABELS: [&str; 3] = ["Auto", "Notify Only", "Off"];

#[derive(Default)]
struct SharedRenderState {
    config: LeonidaConfig,
    snapshot: HudSnapshot,
    panel: Option<PanelView>,
}

struct PendingActionFlags {
    toggle_panel: AtomicBool,
    toggle_enabled: AtomicBool,
    cycle_bilingual: AtomicBool,
    cycle_language: AtomicBool,
    toggle_preview: AtomicBool,
    export_diag: AtomicBool,
    check_update: AtomicBool,
}

impl Default for PendingActionFlags {
    fn default() -> Self {
        Self {
            toggle_panel: AtomicBool::new(false),
            toggle_enabled: AtomicBool::new(false),
            cycle_bilingual: AtomicBool::new(false),
            cycle_language: AtomicBool::new(false),
            toggle_preview: AtomicBool::new(false),
            export_diag: AtomicBool::new(false),
            check_update: AtomicBool::new(false),
        }
    }
}

struct ActionIds {
    panel: ActionId,
    toggle: ActionId,
    bilingual: ActionId,
    language: ActionId,
    preview: ActionId,
    export_diag: ActionId,
    check_update: ActionId,
}

struct ConfigIds {
    enabled: ConfigId,
    ui_language: ConfigId,
    subtitle_language: ConfigId,
    music_mode: ConfigId,
    radio_mode: ConfigId,
    npc_mode: ConfigId,
    police_mode: ConfigId,
    auto_update: ConfigId,
}

struct PluginState {
    host: PengvinHost,
    plugin_dir: PathBuf,
    mods_dir: PathBuf,
    config_path: PathBuf,
    db_root: PathBuf,
    config: LeonidaConfig,
    settings: Settings,
    panel_notice: Option<(Message, bool)>,
    preview_active: bool,
    installed_languages: Vec<String>,
    anchors: Option<ResolvedAnchors>,
    engine: Option<LiveProbeEngine>,
    probe_log_path: PathBuf,
    snapshot: HudSnapshot,
    db: Arc<Mutex<Option<Arc<SubtitleDatabase>>>>,
    stop_flag: Arc<AtomicBool>,
    loader_thread: Option<JoinHandle<()>>,
    cleanup_thread: Option<JoinHandle<()>>,
    updater_task: Option<UpdaterTask>,
    auto_update_started: bool,
    render_state: Arc<Mutex<SharedRenderState>>,
    hud: Mutex<PengvinHud>,
    pending: PendingActionFlags,
    action_ids: Option<ActionIds>,
    config_ids: Option<ConfigIds>,
    last_pad_buttons: u32,
}

impl PluginState {
    fn new(handle: HostHandle) -> Self {
        let base_dir = if !handle.data_dir().is_empty() {
            PathBuf::from(handle.data_dir())
        } else if !handle.mod_dir().is_empty() {
            PathBuf::from(handle.mod_dir())
        } else {
            PathBuf::from(".")
        };
        let plugin_dir = if !handle.mod_dir().is_empty() {
            PathBuf::from(handle.mod_dir())
        } else {
            base_dir.clone()
        };
        let mods_dir = resolve_mods_dir(&plugin_dir);
        let cleanup_thread = spawn_cleanup_old_files(plugin_dir.clone(), mods_dir.clone());
        let config_path = base_dir.join("LeonidaSub.toml");
        let config = load_config(&config_path);
        let db_root = config
            .general
            .db_dir
            .clone()
            .unwrap_or_else(|| base_dir.join("db"));
        let installed_languages = vec!["en".to_owned(), "zh-Hans".to_owned(), "zh-Hant".to_owned()];
        let db = Arc::new(Mutex::new(None));
        let stop_flag = Arc::new(AtomicBool::new(false));
        let loader_thread = spawn_db_loader(
            db_root.clone(),
            config.general.language.clone(),
            Arc::clone(&db),
            Arc::clone(&stop_flag),
        );
        let render_state = Arc::new(Mutex::new(SharedRenderState {
            config: config.clone(),
            snapshot: HudSnapshot::default(),
            panel: None,
        }));
        let probe_log_path = base_dir.join("LeonidaSub.probe.log");

        Self {
            host: PengvinHost::new(handle),
            plugin_dir,
            mods_dir,
            config_path,
            db_root,
            config,
            settings: Settings::default(),
            panel_notice: None,
            preview_active: false,
            installed_languages,
            anchors: None,
            engine: None,
            probe_log_path,
            snapshot: HudSnapshot::default(),
            db,
            stop_flag,
            loader_thread: Some(loader_thread),
            cleanup_thread: Some(cleanup_thread),
            updater_task: None,
            auto_update_started: false,
            render_state,
            hud: Mutex::new(PengvinHud::new()),
            pending: PendingActionFlags::default(),
            action_ids: None,
            config_ids: None,
            last_pad_buttons: 0,
        }
    }

    fn register_host_integrations(&mut self, user_ptr: usize) {
        let handle = self.host.handle();
        let raw = handle.raw();

        let register_action = |id: &str, label: &str, desc: &str, key: KeyChord| -> ActionId {
            let ad = ActionDesc {
                size: std::mem::size_of::<ActionDesc>() as u32,
                id: Utf8::new(id),
                label: Utf8::new(label),
                description: Utf8::new(desc),
                default_key: key,
                consume: true,
                default_pad: PadChord::UNBOUND,
                callback: Some(on_action_triggered),
                user: user_ptr,
            };
            unsafe { (raw.actions.register)(raw.actions.ctx, &ad) }
        };

        self.action_ids = Some(ActionIds {
            panel: register_action(
                "leonidasub.panel",
                "Toggle Settings Panel",
                "Open or close the LeonidaSub settings panel",
                KeyChord::key(VK_OEM_5),
            ),
            toggle: register_action(
                "leonidasub.toggle",
                "Toggle Subtitles",
                "Enable or disable all LeonidaSub subtitles",
                KeyChord::key(VK_OEM_1),
            ),
            bilingual: register_action(
                "leonidasub.bilingual",
                "Cycle Bilingual Mode",
                "Switch between target-only and bilingual subtitles",
                KeyChord::UNBOUND,
            ),
            language: register_action(
                "leonidasub.language",
                "Cycle Subtitle Language",
                "Switch between installed subtitle languages",
                KeyChord::UNBOUND,
            ),
            preview: register_action(
                "leonidasub.preview",
                "Toggle Layout Preview",
                "Show or hide sample subtitles for layout adjustment",
                KeyChord::UNBOUND,
            ),
            export_diag: register_action(
                "leonidasub.export_diag",
                "Export Diagnostics",
                "Write a sanitized diagnostic report to the mod data folder",
                KeyChord::UNBOUND,
            ),
            check_update: register_action(
                "leonidasub.check_update",
                "Check for Updates",
                "Check for or apply LeonidaSub updates",
                KeyChord::UNBOUND,
            ),
        });

        let ui_locales: Vec<&str> = std::iter::once("auto")
            .chain(Locale::ALL.iter().map(|l| l.bcp47()))
            .collect();
        let ui_views: Vec<Utf8> = ui_locales.iter().map(|s| Utf8::new(s)).collect();
        let ui_idx = ui_locales
            .iter()
            .position(|s| s.eq_ignore_ascii_case(&self.config.general.ui_language))
            .unwrap_or(0) as u32;

        let sub_views: Vec<Utf8> = self
            .installed_languages
            .iter()
            .map(|s| Utf8::new(s))
            .collect();
        let sub_idx = self
            .installed_languages
            .iter()
            .position(|s| s.eq_ignore_ascii_case(&self.config.general.language))
            .unwrap_or(0) as u32;

        let mode_views: [Utf8; 4] = MODE_LABELS.map(Utf8::new);

        let enabled = unsafe {
            (raw.config.register_bool)(
                raw.config.ctx,
                Utf8::new("enabled"),
                Utf8::new("Enable Subtitles"),
                Utf8::new("Master switch for all LeonidaSub channels"),
                self.config.general.enabled,
                Some(on_config_bool),
                user_ptr,
            )
        };
        let ui_language = unsafe {
            (raw.config.register_choice)(
                raw.config.ctx,
                Utf8::new("ui_language"),
                Utf8::new("Interface Language"),
                Utf8::new("Language used for the LeonidaSub HUD and settings"),
                ui_views.as_ptr(),
                ui_views.len(),
                ui_idx,
                Some(on_config_choice),
                user_ptr,
            )
        };
        let subtitle_language = unsafe {
            (raw.config.register_choice)(
                raw.config.ctx,
                Utf8::new("subtitle_language"),
                Utf8::new("Subtitle Language"),
                Utf8::new("Target language for four-channel subtitles"),
                sub_views.as_ptr(),
                sub_views.len(),
                sub_idx,
                Some(on_config_choice),
                user_ptr,
            )
        };
        let register_mode = |key: &str, label: &str, mode: ChannelDisplayMode| -> ConfigId {
            unsafe {
                (raw.config.register_choice)(
                    raw.config.ctx,
                    Utf8::new(key),
                    Utf8::new(label),
                    Utf8::new("Display mode for this subtitle channel"),
                    mode_views.as_ptr(),
                    mode_views.len(),
                    mode_to_index(mode),
                    Some(on_config_choice),
                    user_ptr,
                )
            }
        };

        let auto_update_views: [Utf8; 3] = AUTO_UPDATE_LABELS.map(Utf8::new);
        let auto_update = unsafe {
            (raw.config.register_choice)(
                raw.config.ctx,
                Utf8::new("auto_update"),
                Utf8::new("Auto Update"),
                Utf8::new("Automatic update behavior on session start"),
                auto_update_views.as_ptr(),
                auto_update_views.len(),
                auto_update_to_index(self.config.general.auto_update),
                Some(on_config_choice),
                user_ptr,
            )
        };

        self.config_ids = Some(ConfigIds {
            enabled,
            ui_language,
            subtitle_language,
            music_mode: register_mode("music_mode", "Music Lyrics", self.config.music.display),
            radio_mode: register_mode("radio_mode", "Radio Subtitles", self.config.radio.display),
            npc_mode: register_mode("npc_mode", "Pedestrian Subtitles", self.config.npc.display),
            police_mode: register_mode(
                "police_mode",
                "Police Dispatch",
                self.config.police.display,
            ),
            auto_update,
        });
    }

    fn persist_config(&self) {
        if let Ok(text) = toml::to_string_pretty(&self.config) {
            if let Some(parent) = self.config_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(&self.config_path, text);
        }
    }

    fn export_diagnostics(&self) {
        let diag_path = self
            .config_path
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."))
            .join("LeonidaSub.diag.txt");
        let channels = if let Some(anchors) = &self.anchors {
            let h = anchors.channel_health();
            vec![
                (
                    "radio_lyrics".to_owned(),
                    self.config.general.language.clone(),
                    map_health(&h.radio_lyrics),
                ),
                (
                    "pedestrians".to_owned(),
                    self.config.general.language.clone(),
                    map_health(&h.pedestrians),
                ),
                (
                    "police".to_owned(),
                    self.config.general.language.clone(),
                    map_health(&h.police),
                ),
            ]
        } else {
            Vec::new()
        };
        let input = DiagnosticReportInput {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            os_summary: "Linux Native".to_owned(),
            host_loader: "PengVIn ABI 1.8".to_owned(),
            requested_backend: "pengvin-overlay-canvas".to_owned(),
            active_backend: "pengvin-overlay-canvas".to_owned(),
            backend_fallbacks: Vec::new(),
            ui_language: self.config.general.ui_language.clone(),
            subtitle_language: self.config.general.language.clone(),
            channels,
            anchor_rvas: Vec::new(),
            probe_log_tail: Vec::new(),
            known_paths: vec![("DB_DIR".to_owned(), self.db_root.display().to_string())],
            issues_url: "https://github.com/Rakanrkk/LeonidaSub/issues".to_owned(),
        };
        let report = format_diagnostic_report(&input);
        if std::fs::write(&diag_path, report).is_ok() {
            let loc = Locale::resolve(&self.config.general.ui_language, "en");
            self.host.handle().toast(loc.text(Message::DiagSaved), 3000);
        }
    }

    fn on_tick(&mut self, _frame: u32, _dt: f64, player_ready: bool) {
        let mut changed = false;

        if self.pending.toggle_panel.swap(false, Ordering::AcqRel) {
            self.settings.open = !self.settings.open;
            let handle = self.host.handle();
            let raw = handle.raw();
            (raw.input.focus)(raw.input.ctx, self.settings.open);
        }
        if self.pending.toggle_enabled.swap(false, Ordering::AcqRel) {
            self.config.general.enabled = !self.config.general.enabled;
            changed = true;
        }
        if self.pending.cycle_bilingual.swap(false, Ordering::AcqRel) {
            for mode in [
                &mut self.config.npc.display,
                &mut self.config.radio.display,
                &mut self.config.police.display,
            ] {
                *mode = match *mode {
                    ChannelDisplayMode::TargetOnly => ChannelDisplayMode::Bilingual,
                    ChannelDisplayMode::Bilingual => ChannelDisplayMode::TargetOnly,
                    other => other,
                };
            }
            changed = true;
        }
        if self.pending.cycle_language.swap(false, Ordering::AcqRel)
            && !self.installed_languages.is_empty()
        {
            let idx = self
                .installed_languages
                .iter()
                .position(|l| l == &self.config.general.language)
                .map(|i| (i + 1) % self.installed_languages.len())
                .unwrap_or(0);
            self.config.general.language = self.installed_languages[idx].clone();
            changed = true;
        }
        if self.pending.toggle_preview.swap(false, Ordering::AcqRel) {
            self.preview_active = !self.preview_active;
        }
        if self.pending.export_diag.swap(false, Ordering::AcqRel) {
            self.export_diagnostics();
        }
        if self.pending.check_update.swap(false, Ordering::AcqRel) {
            self.trigger_update(true);
        }

        if !self.auto_update_started && self.config.general.auto_update != AutoUpdateMode::Off {
            self.auto_update_started = true;
            self.trigger_update(false);
        }
        self.poll_updater();

        if changed {
            self.persist_config();
        }

        if self.settings.open {
            let handle = self.host.handle();
            let raw = handle.raw();
            (raw.input.block_title)(raw.input.ctx, BLOCK_KEYBOARD | BLOCK_PAD_NAV);
        }

        if player_ready && self.anchors.is_none() && self.host.game_base() != 0 {
            let anchors = ResolvedAnchors::resolve(&self.host);
            self.engine = Some(LiveProbeEngine::new(
                anchors.clone(),
                self.probe_log_path.clone(),
            ));
            self.anchors = Some(anchors);
        }

        if self.config.general.enabled && player_ready {
            let db_opt = self.db.lock().clone();
            if let Some(engine) = self.engine.as_mut() {
                engine.tick(
                    &self.host,
                    db_opt.as_deref(),
                    &self.config,
                    &mut self.snapshot,
                    false,
                    self.preview_active,
                );
            }
        }

        let panel_view = if self.settings.open {
            let channels = BTreeMap::new();
            let mut view = self.settings.view(&self.config, "en", &channels);
            if let Some((msg, is_err)) = self.panel_notice {
                let loc = Locale::resolve(&self.config.general.ui_language, "en");
                view.notice = Some((loc.text(msg), is_err));
            }
            Some(view)
        } else {
            None
        };

        let mut shared = self.render_state.lock();
        shared.config = self.config.clone();
        shared.snapshot = self.snapshot.clone();
        shared.panel = panel_view;
    }

    fn on_overlay(&self, overlay: &Overlay) {
        let (cfg, snapshot, panel) = {
            let shared = self.render_state.lock();
            (
                shared.config.clone(),
                shared.snapshot.clone(),
                shared.panel.clone(),
            )
        };
        let mut hud = self.hud.lock();
        hud.render(overlay, &cfg, &snapshot, panel.as_ref());
    }

    fn on_key(&mut self, vk: u8, down: bool) -> bool {
        if !self.settings.open {
            return false;
        }
        if !down {
            return true;
        }
        self.panel_notice = None;
        let ev = self.settings.input(
            Chord {
                vk: u32::from(vk),
                mods: 0,
            },
            &mut self.config,
            &self.installed_languages,
        );
        self.apply_panel_event(ev);
        true
    }

    fn on_gamepad(&mut self, pad: &Pad) -> u32 {
        let prev = self.last_pad_buttons;
        self.last_pad_buttons = pad.buttons;
        if !self.settings.open {
            return 0;
        }
        let newly_pressed = pad.buttons & !prev;
        let mapped_vk = if (newly_pressed & PAD_DPAD_UP) != 0 {
            Some(0xCBu32)
        } else if (newly_pressed & PAD_DPAD_DOWN) != 0 {
            Some(0xCCu32)
        } else if (newly_pressed & PAD_DPAD_LEFT) != 0 {
            Some(0xCDu32)
        } else if (newly_pressed & PAD_DPAD_RIGHT) != 0 {
            Some(0xCEu32)
        } else if (newly_pressed & PAD_A) != 0 {
            Some(0xC3u32)
        } else if (newly_pressed & PAD_B) != 0 {
            Some(0xC4u32)
        } else if (newly_pressed & PAD_LEFT_SHOULDER) != 0 {
            Some(0xC8u32)
        } else if (newly_pressed & PAD_RIGHT_SHOULDER) != 0 {
            Some(0xC7u32)
        } else {
            None
        };
        if let Some(vk) = mapped_vk {
            self.panel_notice = None;
            let ev = self.settings.input(
                Chord { vk, mods: 0 },
                &mut self.config,
                &self.installed_languages,
            );
            self.apply_panel_event(ev);
        }
        PAD_NAV_MASK
    }

    fn trigger_update(&mut self, manual: bool) {
        if self.updater_task.is_some() {
            if manual {
                self.panel_notice = Some((Message::UpdateChecking, false));
                let loc = Locale::resolve(&self.config.general.ui_language, "en");
                self.host
                    .handle()
                    .toast(loc.text(Message::UpdateChecking), 2500);
            }
            return;
        }
        if manual {
            self.panel_notice = Some((Message::UpdateChecking, false));
        }
        self.updater_task = Some(spawn_update(
            self.plugin_dir.clone(),
            self.mods_dir.clone(),
            self.config.general.auto_update,
            manual,
            Arc::clone(&self.stop_flag),
        ));
    }

    fn poll_updater(&mut self) {
        let Some(task) = self.updater_task.as_ref() else {
            return;
        };
        let Some(outcome) = task.try_recv() else {
            return;
        };
        let manual = task.is_manual();
        if let Some(finished) = self.updater_task.take() {
            finished.join();
        }
        let loc = Locale::resolve(&self.config.general.ui_language, "en");
        match outcome {
            UpdateOutcome::Updated { .. } => {
                self.panel_notice = Some((Message::UpdateApplied, false));
                self.host
                    .handle()
                    .toast(loc.text(Message::UpdateApplied), 4000);
            }
            UpdateOutcome::UpdateAvailable { .. } => {
                self.panel_notice = Some((Message::UpdateAvailable, false));
                self.host
                    .handle()
                    .toast(loc.text(Message::UpdateAvailable), 4000);
            }
            UpdateOutcome::UpToDate if manual => {
                self.panel_notice = Some((Message::UpdateUpToDate, false));
                self.host
                    .handle()
                    .toast(loc.text(Message::UpdateUpToDate), 3000);
            }
            UpdateOutcome::Unavailable if manual => {
                self.panel_notice = Some((Message::UpdateUnavailable, true));
                self.host
                    .handle()
                    .toast(loc.text(Message::UpdateUnavailable), 3500);
            }
            UpdateOutcome::Failed(_) if manual => {
                self.panel_notice = Some((Message::UpdateFailed, true));
                self.host
                    .handle()
                    .toast(loc.text(Message::UpdateFailed), 3500);
            }
            UpdateOutcome::UpToDate | UpdateOutcome::Unavailable | UpdateOutcome::Failed(_) => {}
        }
    }

    fn apply_panel_event(&mut self, ev: PanelEvent) {
        match ev {
            PanelEvent::Changed => self.persist_config(),
            PanelEvent::Preview => self.preview_active = !self.preview_active,
            PanelEvent::ExportDiag => self.export_diagnostics(),
            PanelEvent::CheckUpdate => self.trigger_update(true),
            PanelEvent::None | PanelEvent::Reload | PanelEvent::Dump => {}
        }
        if !self.settings.open {
            let handle = self.host.handle();
            let raw = handle.raw();
            (raw.input.focus)(raw.input.ctx, false);
        }
    }

    fn shutdown(&mut self) {
        self.stop_flag.store(true, Ordering::Release);
        if let Some(task) = self.updater_task.take() {
            task.join();
        }
        if let Some(handle) = self.cleanup_thread.take() {
            let _ = handle.join();
        }
        if let Some(handle) = self.loader_thread.take() {
            let _ = handle.join();
        }
        self.persist_config();
    }
}

fn load_config(path: &PathBuf) -> LeonidaConfig {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| toml::from_str(&s).ok())
        .unwrap_or_default()
}

fn spawn_db_loader(
    db_root: PathBuf,
    language: String,
    slot: Arc<Mutex<Option<Arc<SubtitleDatabase>>>>,
    stop: Arc<AtomicBool>,
) -> JoinHandle<()> {
    thread::spawn(move || {
        if stop.load(Ordering::Acquire) || !db_root.is_dir() {
            return;
        }
        if let Ok(db) = SubtitleDatabase::open(&db_root, &language) {
            if !stop.load(Ordering::Acquire) {
                *slot.lock() = Some(Arc::new(db));
            }
        }
    })
}

fn map_health(h: &ProbeChannelHealth) -> ChannelHealth {
    match h {
        ProbeChannelHealth::Active => ChannelHealth::Active,
        ProbeChannelHealth::Degraded(r) => ChannelHealth::Degraded(r.clone()),
        ProbeChannelHealth::Disabled(m) => ChannelHealth::Disabled(m.clone()),
    }
}

fn mode_to_index(mode: ChannelDisplayMode) -> u32 {
    match mode {
        ChannelDisplayMode::Off => 0,
        ChannelDisplayMode::SourceOnly => 1,
        ChannelDisplayMode::TargetOnly => 2,
        ChannelDisplayMode::Bilingual => 3,
    }
}

fn index_to_mode(index: u32) -> ChannelDisplayMode {
    match index {
        0 => ChannelDisplayMode::Off,
        1 => ChannelDisplayMode::SourceOnly,
        2 => ChannelDisplayMode::TargetOnly,
        _ => ChannelDisplayMode::Bilingual,
    }
}

fn auto_update_to_index(mode: AutoUpdateMode) -> u32 {
    match mode {
        AutoUpdateMode::Auto => 0,
        AutoUpdateMode::NotifyOnly => 1,
        AutoUpdateMode::Off => 2,
    }
}

fn index_to_auto_update(index: u32) -> AutoUpdateMode {
    match index {
        0 => AutoUpdateMode::Auto,
        1 => AutoUpdateMode::NotifyOnly,
        _ => AutoUpdateMode::Off,
    }
}

unsafe extern "C" fn on_action_triggered(user: usize, id: ActionId) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if user == 0 {
            return;
        }
        let state = &*(user as *const PluginState);
        if let Some(ids) = &state.action_ids {
            if id == ids.panel {
                state.pending.toggle_panel.store(true, Ordering::Release);
            } else if id == ids.toggle {
                state.pending.toggle_enabled.store(true, Ordering::Release);
            } else if id == ids.bilingual {
                state.pending.cycle_bilingual.store(true, Ordering::Release);
            } else if id == ids.language {
                state.pending.cycle_language.store(true, Ordering::Release);
            } else if id == ids.preview {
                state.pending.toggle_preview.store(true, Ordering::Release);
            } else if id == ids.export_diag {
                state.pending.export_diag.store(true, Ordering::Release);
            } else if id == ids.check_update {
                state.pending.check_update.store(true, Ordering::Release);
            }
        }
    }));
}

unsafe extern "C" fn on_config_bool(user: usize, id: ConfigId, value: bool) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if user == 0 {
            return;
        }
        let state = &mut *(user as *mut PluginState);
        if let Some(ids) = &state.config_ids {
            if id == ids.enabled {
                state.config.general.enabled = value;
                state.persist_config();
            }
        }
    }));
}

unsafe extern "C" fn on_config_choice(user: usize, id: ConfigId, index: u32) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if user == 0 {
            return;
        }
        let state = &mut *(user as *mut PluginState);
        let Some(ids) = &state.config_ids else {
            return;
        };
        if id == ids.ui_language {
            if index == 0 {
                state.config.general.ui_language = "auto".to_owned();
            } else if let Some(loc) = Locale::ALL.get((index - 1) as usize) {
                state.config.general.ui_language = loc.bcp47().to_owned();
            }
        } else if id == ids.subtitle_language {
            if let Some(lang) = state.installed_languages.get(index as usize) {
                state.config.general.language = lang.clone();
            }
        } else if id == ids.music_mode {
            state.config.music.display = index_to_mode(index);
        } else if id == ids.radio_mode {
            state.config.radio.display = index_to_mode(index);
        } else if id == ids.npc_mode {
            state.config.npc.display = index_to_mode(index);
        } else if id == ids.police_mode {
            state.config.police.display = index_to_mode(index);
        } else if id == ids.auto_update {
            state.config.general.auto_update = index_to_auto_update(index);
        }
        state.persist_config();
    }));
}

unsafe extern "C" fn on_tick(user: usize, frame: u32, dt: f64, player_ready: bool) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if user != 0 {
            (*(user as *mut PluginState)).on_tick(frame, dt, player_ready);
        }
    }));
}

unsafe extern "C" fn on_overlay(user: usize, surface: *const Overlay) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if user != 0 && !surface.is_null() {
            (*(user as *const PluginState)).on_overlay(&*surface);
        }
    }));
}

unsafe extern "C" fn on_key(
    user: usize,
    vk: u8,
    down: bool,
    _repeats: u16,
    _modifiers: u8,
) -> bool {
    catch_unwind(AssertUnwindSafe(|| {
        if user == 0 {
            return false;
        }
        (*(user as *mut PluginState)).on_key(vk, down)
    }))
    .unwrap_or(false)
}

unsafe extern "C" fn on_gamepad(user: usize, _slot: u32, connected: bool, pad: *mut Pad) -> u32 {
    catch_unwind(AssertUnwindSafe(|| {
        if user == 0 || !connected || pad.is_null() {
            return 0;
        }
        (*(user as *mut PluginState)).on_gamepad(&*pad)
    }))
    .unwrap_or(0)
}

unsafe extern "C" fn on_shutdown(user: usize) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if user != 0 {
            let mut boxed = Box::from_raw(user as *mut PluginState);
            boxed.shutdown();
        }
    }));
}

/// PengVIn native Linux mod entry point (`pengvin_mod_entry`).
///
/// # Safety
/// `host` must point to a valid host-pinned `HostApi` and `callbacks` to a writable `ModCallbacks`.
#[no_mangle]
pub unsafe extern "C" fn pengvin_mod_entry(
    host: *const HostApi,
    callbacks: *mut ModCallbacks,
) -> bool {
    catch_unwind(AssertUnwindSafe(|| {
        if callbacks.is_null() {
            return false;
        }
        let Some(handle) = HostHandle::from_raw(host) else {
            return false;
        };
        handle.log(LogLevel::Info, "LeonidaSub PengVIn plugin initializing");
        let mut plugin = Box::new(PluginState::new(handle));
        let user_ptr = (&mut *plugin as *mut PluginState) as usize;
        plugin.register_host_integrations(user_ptr);
        let raw_ptr = Box::into_raw(plugin) as usize;

        let cb = &mut *callbacks;
        cb.user = raw_ptr;
        cb.tick = Some(on_tick);
        cb.overlay = Some(on_overlay);
        cb.on_key = Some(on_key);
        cb.on_gamepad = Some(on_gamepad);
        cb.shutdown = Some(on_shutdown);
        true
    }))
    .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abi::*;
    use crate::hud::test_overlay::{make_mock_overlay, MockOverlayState};
    use std::sync::atomic::AtomicU32;

    #[test]
    fn pengvin_mod_entry_tick_overlay_shutdown_roundtrip() {
        static ACTIONS_REGISTERED: AtomicU32 = AtomicU32::new(0);
        static CONFIGS_REGISTERED: AtomicU32 = AtomicU32::new(0);

        unsafe extern "C" fn log(_: usize, _: u8, _: Utf8) {}
        unsafe extern "C" fn toast(_: usize, _: Utf8, _: u32) {}
        unsafe extern "C" fn reg_action(_: usize, _: *const ActionDesc) -> ActionId {
            ACTIONS_REGISTERED.fetch_add(1, Ordering::Relaxed) + 1
        }
        unsafe extern "C" fn reg_bool(
            _: usize,
            _: Utf8,
            _: Utf8,
            _: Utf8,
            _: bool,
            _: Option<ConfigBoolFn>,
            _: usize,
        ) -> ConfigId {
            CONFIGS_REGISTERED.fetch_add(1, Ordering::Relaxed) + 1
        }
        unsafe extern "C" fn reg_int(
            _: usize,
            _: Utf8,
            _: Utf8,
            _: Utf8,
            _: i64,
            _: i64,
            _: i64,
            _: i64,
            _: Option<ConfigIntFn>,
            _: usize,
        ) -> ConfigId {
            1
        }
        unsafe extern "C" fn reg_float(
            _: usize,
            _: Utf8,
            _: Utf8,
            _: Utf8,
            _: f64,
            _: f64,
            _: f64,
            _: f64,
            _: Option<ConfigFloatFn>,
            _: usize,
        ) -> ConfigId {
            1
        }
        unsafe extern "C" fn reg_choice(
            _: usize,
            _: Utf8,
            _: Utf8,
            _: Utf8,
            _: *const Utf8,
            _: usize,
            _: u32,
            _: Option<ConfigChoiceFn>,
            _: usize,
        ) -> ConfigId {
            CONFIGS_REGISTERED.fetch_add(1, Ordering::Relaxed) + 1
        }
        unsafe extern "C" fn reg_button(
            _: usize,
            _: Utf8,
            _: Utf8,
            _: Utf8,
            _: Option<ConfigButtonFn>,
            _: usize,
        ) -> ConfigId {
            1
        }
        extern "C" fn get_bool(_: usize, _: ConfigId) -> bool {
            true
        }
        extern "C" fn set_bool(_: usize, _: ConfigId, _: bool) -> bool {
            true
        }
        extern "C" fn get_int(_: usize, _: ConfigId) -> i64 {
            0
        }
        extern "C" fn set_int(_: usize, _: ConfigId, _: i64) -> bool {
            true
        }
        extern "C" fn get_float(_: usize, _: ConfigId) -> f64 {
            0.0
        }
        extern "C" fn set_float(_: usize, _: ConfigId, _: f64) -> bool {
            true
        }
        extern "C" fn get_choice(_: usize, _: ConfigId) -> u32 {
            0
        }
        extern "C" fn set_choice(_: usize, _: ConfigId, _: u32) -> bool {
            true
        }
        unsafe extern "C" fn resolve(_: Utf8) -> u64 {
            0
        }
        extern "C" fn exists(_: u64) -> bool {
            false
        }
        unsafe extern "C" fn invoke(
            _: u64,
            _: *const u64,
            _: usize,
            _: *mut u64,
            _: usize,
        ) -> bool {
            false
        }
        extern "C" fn on_script_thread() -> bool {
            true
        }
        extern "C" fn script_thread() -> usize {
            0
        }
        unsafe extern "C" fn mem_read(_: usize, _: *mut u8, _: usize) -> bool {
            false
        }
        unsafe extern "C" fn mem_write(_: usize, _: *const u8, _: usize) -> bool {
            false
        }
        extern "C" fn mem_is_readable(_: usize, _: usize) -> bool {
            false
        }
        unsafe extern "C" fn mem_find(_: usize, _: usize, _: Utf8) -> usize {
            0
        }
        unsafe extern "C" fn mem_call(
            _: usize,
            _: *const u64,
            _: usize,
            _: *mut u64,
            _: *mut u32,
        ) -> bool {
            false
        }
        extern "C" fn tls_block() -> usize {
            0
        }
        extern "C" fn win32_tid() -> u32 {
            1
        }
        unsafe extern "C" fn stage_patch(
            _: usize,
            _: usize,
            _: *const u8,
            _: *const u8,
            _: usize,
        ) -> bool {
            false
        }
        unsafe extern "C" fn stage_entry(
            _: usize,
            _: usize,
            _: *const u8,
            _: usize,
            _: Option<unsafe extern "C" fn(usize, *mut u8)>,
            _: Option<unsafe extern "C" fn(usize, *mut u8)>,
            _: usize,
            _: *const u64,
        ) -> bool {
            false
        }
        unsafe extern "C" fn stage_call(
            _: usize,
            _: usize,
            _: usize,
            _: Option<unsafe extern "C" fn(usize, *mut u8)>,
            _: Option<unsafe extern "C" fn(usize, *mut u8)>,
            _: usize,
            _: *const u64,
            _: bool,
        ) -> bool {
            false
        }
        unsafe extern "C" fn install_detour(
            _: usize,
            _: usize,
            _: *const u8,
            _: usize,
            _: usize,
            _: *mut usize,
        ) -> bool {
            false
        }
        unsafe extern "C" fn remove_detour(_: usize, _: usize) -> bool {
            false
        }
        extern "C" fn trampoline_for(_: usize) -> usize {
            0
        }
        unsafe extern "C" fn alloc_near_stub(_: *const u8, _: usize) -> usize {
            0
        }
        extern "C" fn focus(_: usize, _: bool) -> bool {
            true
        }
        extern "C" fn block_title(_: usize, _: u32) {}
        extern "C" fn is_key_down(_: u8) -> bool {
            false
        }
        unsafe extern "C" fn pad_state(_: u32, _: *mut Pad) -> bool {
            false
        }
        extern "C" fn pad_vendor(_: u32) -> u8 {
            0
        }
        unsafe extern "C" fn pointer_pos(_: *mut f32, _: *mut f32) -> bool {
            false
        }
        extern "C" fn set_cursor_visible(_: usize, _: bool) {}
        extern "C" fn window_focused() -> bool {
            true
        }
        unsafe extern "C" fn is_down(_: usize, _: ActionId) -> bool {
            false
        }
        unsafe extern "C" fn get_binding(
            _: usize,
            _: ActionId,
            _: *mut KeyChord,
            _: *mut PadChord,
        ) -> bool {
            false
        }
        unsafe extern "C" fn format_binding(_: usize, _: ActionId, _: *mut u8, _: usize) -> usize {
            0
        }
        unsafe extern "C" fn run_guarded(
            _: usize,
            _: unsafe extern "C" fn(usize),
            _: usize,
            _: *mut u32,
            _: *mut usize,
        ) -> bool {
            false
        }
        unsafe extern "C" fn current_script_thread(_: usize) -> usize {
            0
        }
        unsafe extern "C" fn register_script_observer(
            _: usize,
            _: Option<unsafe extern "C" fn(usize, usize, u32) -> bool>,
            _: usize,
        ) -> u64 {
            0
        }
        unsafe extern "C" fn unregister_script_observer(_: usize, _: u64) -> bool {
            false
        }
        unsafe extern "C" fn patch_live(
            _: usize,
            _: usize,
            _: *const u8,
            _: *const u8,
            _: usize,
        ) -> bool {
            false
        }
        unsafe extern "C" fn output_size(_: usize, w: *mut u32, h: *mut u32) {
            *w = 1920;
            *h = 1080;
        }

        let tmp = std::env::temp_dir().join("leonidasub_pengvin_test");
        let _ = std::fs::create_dir_all(&tmp);
        let dir_str = tmp.to_string_lossy().into_owned();

        let host_api = HostApi {
            abi_version: ABI_VERSION,
            size: std::mem::size_of::<HostApi>() as u32,
            title_base: 0,
            title_image_size: 0,
            title_timestamp: 1794606036,
            mod_id: Utf8::new("leonidasub"),
            data_dir: Utf8::new(&dir_str),
            ctx: 0,
            log,
            toast,
            actions: ActionsApi {
                ctx: 0,
                register: reg_action,
            },
            config: ConfigApi {
                ctx: 0,
                register_bool: reg_bool,
                register_int: reg_int,
                register_float: reg_float,
                register_choice: reg_choice,
                register_button: reg_button,
                get_bool,
                set_bool,
                get_int,
                set_int,
                get_float,
                set_float,
                get_choice,
                set_choice,
            },
            natives: NativesApi {
                resolve,
                exists,
                invoke,
                on_script_thread,
                script_thread,
            },
            memory: MemoryApi {
                read: mem_read,
                write: mem_write,
                is_readable: mem_is_readable,
                find_pattern: mem_find,
                call_win64: mem_call,
                title_tls_block: tls_block,
                win32_tid,
            },
            hooks: HooksApi {
                ctx: 0,
                stage_patch,
                stage_entry,
                stage_call,
                install_detour,
                remove_detour,
                trampoline_for,
                alloc_near_stub,
            },
            input: InputApi {
                ctx: 0,
                focus,
                block_title,
                is_key_down,
                pad_state,
                pad_vendor,
                pointer_pos,
                set_cursor_visible,
                window_focused,
            },
            audio: OpaqueTable::default(),
            events: OpaqueTable::default(),
            world: OpaqueTable::default(),
            mod_dir: Utf8::new(&dir_str),
            actions_ext: ActionsExtApi {
                ctx: 0,
                is_down,
                get_binding,
                format_binding,
            },
            memory_ext: MemoryExtApi {
                ctx: 0,
                run_guarded,
                current_script_thread,
                register_script_observer,
                unregister_script_observer,
                patch_live,
                output_size,
            },
            gpu_ext: OpaqueTable::default(),
            fibers: OpaqueTable::default(),
            draw2d: OpaqueTable::default(),
            input_ext: OpaqueTable::default(),
            natives_ext: OpaqueTable::default(),
            texture_layers: OpaqueTable::default(),
            screens: OpaqueTable::default(),
            programs: OpaqueTable::default(),
            register_command: None,
            title_dir: Utf8::empty(),
            session: OpaqueTable::default(),
            regions: RegionsApi::unsupported(0),
            detours: OpaqueTable::default(),
            code: OpaqueTable::default(),
            input_more: OpaqueTable::default(),
            pause_menu: OpaqueTable::default(),
            native_watch: OpaqueTable::default(),
            keyboard: OpaqueTable::default(),
            net: OpaqueTable::default(),
            saves: OpaqueTable::default(),
            detours_more: OpaqueTable::default(),
            window: OpaqueTable::default(),
            http: OpaqueTable::default(),
            phone: OpaqueTable::default(),
            files: OpaqueTable::default(),
        };

        let mut cbs = ModCallbacks::default();
        let ok = unsafe { pengvin_mod_entry(&host_api, &mut cbs) };
        assert!(ok);
        assert_ne!(cbs.user, 0);
        assert!(ACTIONS_REGISTERED.load(Ordering::Relaxed) >= 7);
        assert!(CONFIGS_REGISTERED.load(Ordering::Relaxed) >= 8);

        let ov_state = MockOverlayState::default();
        let overlay = make_mock_overlay(&ov_state);
        unsafe {
            (cbs.tick.unwrap())(cbs.user, 1, 0.016, false);
            (cbs.overlay.unwrap())(cbs.user, &overlay);
            (cbs.shutdown.unwrap())(cbs.user);
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
