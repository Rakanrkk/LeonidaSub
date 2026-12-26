//! Native Linux `PengVIn` ABI v1.8 plugin (`libleonidasub_pengvin.so`) for LeonidaSub.

pub mod abi;
pub mod host;
pub mod hud;
mod layout;
pub mod raster;
pub mod updater;

use abi::{
    ActionDesc, ActionId, ConfigId, HostApi, HostHandle, KeyChord, LogLevel, ModCallbacks, Overlay,
    Pad, PadChord, Utf8, BLOCK_KEYBOARD, BLOCK_PAD_NAV, MOD_ALT, MOD_CTRL, MOD_SHIFT, PAD_A, PAD_B,
    PAD_DPAD_DOWN, PAD_DPAD_LEFT, PAD_DPAD_RIGHT, PAD_DPAD_UP, PAD_LEFT_SHOULDER, PAD_MENU,
    PAD_NAV_MASK, PAD_RIGHT_SHOULDER, PAD_VIEW, PAD_X, PAD_Y, VK_END, VK_NEXT, VK_OEM_1, VK_OEM_5,
    VK_PRIOR,
};
use host::PengvinHost;
use hud::PengvinHud;
use leonida_core::config::{AutoUpdateMode, ChannelDisplayMode, ConfigWatcher, LeonidaConfig};
use leonida_core::controls::{Chord, ALT, CTRL, SHIFT};
use leonida_core::diag::{format_diagnostic_report, ChannelHealth, DiagnosticReportInput};
use leonida_core::i18n::{Locale, Message};
use leonida_core::panel::{Event as PanelEvent, PanelView, Settings};
use leonida_core::placement::Edit;
use leonida_core::snapshot::HudSnapshot;
use leonida_db::SubtitleDatabase;
use leonida_probe::{LiveProbeEngine, ProbeChannelHealth, ResolvedAnchors, RuntimeHost};
use parking_lot::Mutex;
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread::{self, JoinHandle};
use updater::{
    resolve_mods_dir, spawn_cleanup_old_files, spawn_update, UpdateOutcome, UpdaterTask,
};

const MODE_LABELS: [&str; 4] = ["Off", "Source Only", "Target Only", "Bilingual"];
const AUTO_UPDATE_LABELS: [&str; 3] = ["Auto", "Notify Only", "Off"];

#[derive(Default)]
struct SharedRenderState {
    config: LeonidaConfig,
    output_size: (f32, f32),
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

enum PendingConfig {
    Bool(ConfigId, bool),
    Choice(ConfigId, u32),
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

struct PluginRuntime {
    config: LeonidaConfig,
    saved: LeonidaConfig,
    layout: layout::Editor,
    settings: Settings,
    panel_notice: Option<(Message, bool)>,
    preview_active: bool,
    anchors: Option<ResolvedAnchors>,
    engine: Option<LiveProbeEngine>,
    snapshot: HudSnapshot,
    loader_threads: Vec<JoinHandle<()>>,
    cleanup_thread: Option<JoinHandle<()>>,
    updater_task: Option<UpdaterTask>,
    auto_update_started: bool,
    last_pad_buttons: u32,
    suppressed_pad: u32,
    suppressed_keys: [bool; 256],
}

struct PluginState {
    host: PengvinHost,
    plugin_dir: PathBuf,
    mods_dir: PathBuf,
    config_path: PathBuf,
    db_root: PathBuf,
    installed_languages: Vec<String>,
    probe_log_path: PathBuf,
    db: Arc<Mutex<Option<Arc<SubtitleDatabase>>>>,
    db_notices: Arc<Mutex<Vec<(LogLevel, String)>>>,
    db_generation: Arc<AtomicU64>,
    stop_flag: Arc<AtomicBool>,
    render_state: Arc<Mutex<SharedRenderState>>,
    hud: Mutex<PengvinHud>,
    pending: PendingActionFlags,
    pending_config: Mutex<Vec<PendingConfig>>,
    action_ids: OnceLock<ActionIds>,
    config_ids: OnceLock<ConfigIds>,
    runtime: Mutex<PluginRuntime>,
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
        let config_path = resolve_config_path(&base_dir, &plugin_dir, &mods_dir);
        let config = LeonidaConfig::load_or_default(&config_path).unwrap_or_else(|err| {
            handle.log(
                LogLevel::Warn,
                &format!("Loading LeonidaSub.toml failed: {err}"),
            );
            LeonidaConfig::default()
        });
        let db_root = resolve_db_root(&config, &base_dir, &plugin_dir, &mods_dir);
        let installed_languages = discover_installed_languages(&db_root);
        let db = Arc::new(Mutex::new(None));
        let db_notices = Arc::new(Mutex::new(Vec::new()));
        let db_generation = Arc::new(AtomicU64::new(1));
        let stop_flag = Arc::new(AtomicBool::new(false));
        let loader_thread = spawn_db_loader(
            db_root.clone(),
            config.general.language.clone(),
            1,
            Arc::clone(&db_generation),
            Arc::clone(&db),
            Arc::clone(&db_notices),
            Arc::clone(&stop_flag),
        );
        let render_state = Arc::new(Mutex::new(SharedRenderState {
            config: config.clone(),
            output_size: (0., 0.),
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
            installed_languages,
            probe_log_path,
            db,
            db_notices,
            db_generation,
            stop_flag,
            render_state,
            hud: Mutex::new(PengvinHud::new()),
            pending: PendingActionFlags::default(),
            pending_config: Mutex::new(Vec::new()),
            action_ids: OnceLock::new(),
            config_ids: OnceLock::new(),
            runtime: Mutex::new(PluginRuntime {
                saved: config.clone(),
                layout: layout::Editor::default(),
                config,
                settings: Settings::default(),
                panel_notice: None,
                preview_active: false,
                anchors: None,
                engine: None,
                snapshot: HudSnapshot::default(),
                loader_threads: vec![loader_thread],
                cleanup_thread: Some(cleanup_thread),
                updater_task: None,
                auto_update_started: false,
                last_pad_buttons: 0,
                suppressed_pad: 0,
                suppressed_keys: [false; 256],
            }),
        }
    }

    fn register_host_integrations(&self, user_ptr: usize) {
        let config = self.runtime.lock().config.clone();
        let handle = self.host.handle();
        let raw = handle.raw();

        let register_action =
            |id: &str, label: &str, desc: &str, key: KeyChord, consume: bool| -> ActionId {
                let ad = ActionDesc {
                    size: std::mem::size_of::<ActionDesc>() as u32,
                    id: Utf8::new(id),
                    label: Utf8::new(label),
                    description: Utf8::new(desc),
                    default_key: key,
                    consume,
                    default_pad: PadChord::UNBOUND,
                    callback: Some(on_action_triggered),
                    user: user_ptr,
                };
                unsafe { (raw.actions.register)(raw.actions.ctx, &ad) }
            };

        let _ = self.action_ids.set(ActionIds {
            panel: register_action(
                "leonidasub.panel",
                "Toggle Settings Panel",
                "Open or close the LeonidaSub settings panel",
                KeyChord::key(VK_OEM_5),
                true,
            ),
            toggle: register_action(
                "leonidasub.toggle",
                "Toggle Subtitles",
                "Enable or disable all LeonidaSub subtitles",
                KeyChord::key(VK_PRIOR),
                false,
            ),
            bilingual: register_action(
                "leonidasub.bilingual",
                "Cycle Bilingual Mode",
                "Switch between target-only and bilingual subtitles",
                KeyChord::key(VK_NEXT),
                false,
            ),
            language: register_action(
                "leonidasub.language",
                "Cycle Subtitle Language",
                "Switch between installed subtitle languages",
                KeyChord::key(VK_OEM_1),
                false,
            ),
            preview: register_action(
                "leonidasub.preview",
                "Toggle Layout Preview",
                "Show or hide sample subtitles for layout adjustment",
                KeyChord::key(VK_END),
                false,
            ),
            export_diag: register_action(
                "leonidasub.export_diag",
                "Export Diagnostics",
                "Write a sanitized diagnostic report to the mod data folder",
                KeyChord::UNBOUND,
                true,
            ),
            check_update: register_action(
                "leonidasub.check_update",
                "Check for Updates",
                "Check for or apply LeonidaSub updates",
                KeyChord::UNBOUND,
                true,
            ),
        });

        let ui_locales: Vec<&str> = std::iter::once("auto")
            .chain(Locale::ALL.iter().map(|l| l.bcp47()))
            .collect();
        let ui_views: Vec<Utf8> = ui_locales.iter().map(|s| Utf8::new(s)).collect();
        let ui_idx = ui_locales
            .iter()
            .position(|s| s.eq_ignore_ascii_case(&config.general.ui_language))
            .unwrap_or(0) as u32;

        let sub_views: Vec<Utf8> = self
            .installed_languages
            .iter()
            .map(|s| Utf8::new(s))
            .collect();
        let sub_idx = self
            .installed_languages
            .iter()
            .position(|s| s.eq_ignore_ascii_case(&config.general.language))
            .unwrap_or(0) as u32;

        let mode_views: [Utf8; 4] = MODE_LABELS.map(Utf8::new);

        let enabled = unsafe {
            (raw.config.register_bool)(
                raw.config.ctx,
                Utf8::new("enabled"),
                Utf8::new("Enable Subtitles"),
                Utf8::new("Master switch for all LeonidaSub channels"),
                config.general.enabled,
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
                auto_update_to_index(config.general.auto_update),
                Some(on_config_choice),
                user_ptr,
            )
        };

        let _ = self.config_ids.set(ConfigIds {
            enabled,
            ui_language,
            subtitle_language,
            music_mode: register_mode("music_mode", "Music Lyrics", config.music.display),
            radio_mode: register_mode("radio_mode", "Radio Subtitles", config.radio.display),
            npc_mode: register_mode("npc_mode", "Pedestrian Subtitles", config.npc.display),
            police_mode: register_mode("police_mode", "Police Dispatch", config.police.display),
            auto_update,
        });
    }

    fn persist_config(&self, rt: &mut PluginRuntime) -> bool {
        let result = LeonidaConfig::save_default_if_missing(&self.config_path).and_then(|_| {
            ConfigWatcher::new(self.config_path.clone()).persist(&rt.saved, &rt.config)
        });
        if let Err(err) = result {
            rt.config = rt.saved.clone();
            rt.settings.save_failed();
            let locale = Locale::resolve(&rt.config.general.ui_language, "en");
            self.host
                .handle()
                .toast(locale.text(Message::SaveError), 3000);
            self.host.handle().log(
                LogLevel::Warn,
                &format!("Saving LeonidaSub.toml failed: {err}"),
            );
            return false;
        }
        rt.saved = rt.config.clone();
        true
    }

    fn export_diagnostics(&self, rt: &PluginRuntime) {
        let diag_path = self
            .config_path
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."))
            .join("LeonidaSub.diag.txt");
        let channels = if let Some(anchors) = &rt.anchors {
            let h = anchors.channel_health();
            vec![
                (
                    "radio_lyrics".to_owned(),
                    rt.config.general.language.clone(),
                    map_health(&h.radio_lyrics),
                ),
                (
                    "pedestrians".to_owned(),
                    rt.config.general.language.clone(),
                    map_health(&h.pedestrians),
                ),
                (
                    "police".to_owned(),
                    rt.config.general.language.clone(),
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
            ui_language: rt.config.general.ui_language.clone(),
            subtitle_language: rt.config.general.language.clone(),
            channels,
            anchor_rvas: Vec::new(),
            probe_log_tail: Vec::new(),
            known_paths: vec![("DB_DIR".to_owned(), self.db_root.display().to_string())],
            issues_url: "https://github.com/Rakanrkk/LeonidaSub/issues".to_owned(),
        };
        let report = format_diagnostic_report(&input);
        if std::fs::write(&diag_path, report).is_ok() {
            let loc = Locale::resolve(&rt.config.general.ui_language, "en");
            self.host.handle().toast(loc.text(Message::DiagSaved), 3000);
        }
    }

    fn drain_pending_config(&self, config: &mut LeonidaConfig) -> (bool, bool) {
        let queued = std::mem::take(&mut *self.pending_config.lock());
        if queued.is_empty() {
            return (false, false);
        }
        let Some(ids) = self.config_ids.get() else {
            return (false, false);
        };
        apply_pending_config_items(queued, ids, &self.installed_languages, config)
    }

    fn reload_db(&self, rt: &mut PluginRuntime) {
        rt.loader_threads.retain(|h| !h.is_finished());
        if let Some(engine) = rt.engine.as_mut() {
            engine.reset_for_database();
        }
        let next_gen = self.db_generation.fetch_add(1, Ordering::AcqRel) + 1;
        rt.loader_threads.push(spawn_db_loader(
            self.db_root.clone(),
            rt.config.general.language.clone(),
            next_gen,
            Arc::clone(&self.db_generation),
            Arc::clone(&self.db),
            Arc::clone(&self.db_notices),
            Arc::clone(&self.stop_flag),
        ));
    }

    fn on_tick(&self, _frame: u32, _dt: f64, player_ready: bool) {
        let mut rt = self.runtime.lock();
        for (level, msg) in std::mem::take(&mut *self.db_notices.lock()) {
            self.host.handle().log(level, &msg);
        }
        let (mut changed, mut language_changed) = self.drain_pending_config(&mut rt.config);

        if self.pending.toggle_panel.swap(false, Ordering::AcqRel) {
            if rt.settings.open {
                rt.settings.dismiss();
            } else {
                rt.settings.open = true;
            }
            let handle = self.host.handle();
            let raw = handle.raw();
            (raw.input.focus)(raw.input.ctx, rt.settings.open);
        }
        let toggle_enabled = self.pending.toggle_enabled.swap(false, Ordering::AcqRel);
        let cycle_bilingual = self.pending.cycle_bilingual.swap(false, Ordering::AcqRel);
        let cycle_language = self.pending.cycle_language.swap(false, Ordering::AcqRel);
        let toggle_preview = self.pending.toggle_preview.swap(false, Ordering::AcqRel);
        if !rt.settings.open {
            if toggle_enabled {
                rt.config.general.enabled = !rt.config.general.enabled;
                changed = true;
            }
            if cycle_bilingual {
                let cfg = &mut rt.config;
                for mode in [
                    &mut cfg.npc.display,
                    &mut cfg.radio.display,
                    &mut cfg.police.display,
                ] {
                    *mode = match *mode {
                        ChannelDisplayMode::TargetOnly => ChannelDisplayMode::Bilingual,
                        ChannelDisplayMode::Bilingual => ChannelDisplayMode::TargetOnly,
                        other => other,
                    };
                }
                changed = true;
            }
            if cycle_language && !self.installed_languages.is_empty() {
                let idx = self
                    .installed_languages
                    .iter()
                    .position(|l| l == &rt.config.general.language)
                    .map(|i| (i + 1) % self.installed_languages.len())
                    .unwrap_or(0);
                let next_lang = self.installed_languages[idx].clone();
                if next_lang != rt.config.general.language {
                    rt.config.general.language = next_lang;
                    language_changed = true;
                }
                changed = true;
            }
            if toggle_preview {
                rt.preview_active = !rt.preview_active;
            }
        }
        if self.pending.export_diag.swap(false, Ordering::AcqRel) {
            self.export_diagnostics(&rt);
        }
        if self.pending.check_update.swap(false, Ordering::AcqRel) {
            self.trigger_update(&mut rt, true);
        }

        if !rt.auto_update_started {
            rt.auto_update_started = true;
            let env_disabled =
                std::env::var_os("LEONIDASUB_DISABLE_AUTO_UPDATE").is_some_and(|v| v == "1");
            if rt.config.general.auto_update != AutoUpdateMode::Off && !env_disabled {
                self.trigger_update(&mut rt, false);
            }
        }
        self.poll_updater(&mut rt);

        if changed && !self.persist_config(&mut rt) {
            language_changed = false;
        }
        if language_changed {
            self.reload_db(&mut rt);
        }

        if rt.settings.open {
            let handle = self.host.handle();
            let raw = handle.raw();
            (raw.input.block_title)(raw.input.ctx, BLOCK_KEYBOARD | BLOCK_PAD_NAV);
        }

        if player_ready && rt.anchors.is_none() && self.host.game_base() != 0 {
            let anchors = ResolvedAnchors::resolve(&self.host);
            rt.engine = Some(LiveProbeEngine::new(
                anchors.clone(),
                self.probe_log_path.clone(),
            ));
            rt.anchors = Some(anchors);
        }

        if (rt.config.general.enabled && player_ready) || rt.preview_active {
            let db_opt = self.db.lock().clone();
            let preview_active = rt.preview_active;
            let PluginRuntime {
                engine,
                config,
                snapshot,
                ..
            } = &mut *rt;
            if let Some(engine) = engine.as_mut().filter(|_| player_ready) {
                engine.tick(
                    &self.host,
                    db_opt.as_deref(),
                    config,
                    snapshot,
                    false,
                    preview_active,
                );
            } else if preview_active {
                let loc = Locale::resolve(&config.general.ui_language, "en");
                *snapshot = HudSnapshot {
                    visible: true,
                    probe_status: Some(format!("LeonidaSub  ·  {}", loc.text(Message::Preview))),
                    ..Default::default()
                };
                leonida_probe::engine::fill_smoke_preview_snapshot_for_locale(
                    snapshot,
                    config.npc.native_subtitle_size,
                    loc,
                );
            } else {
                *snapshot = HudSnapshot::default();
            }
        } else {
            rt.snapshot = HudSnapshot::default();
        }

        let panel_view = if rt.settings.open {
            let db_guard = self.db.lock();
            let empty = BTreeMap::new();
            let channels = db_guard
                .as_ref()
                .map(|db| &db.stats.channel_languages)
                .unwrap_or(&empty);
            let mut view = rt.settings.view(&rt.config, "en", channels);
            if let Some((msg, is_err)) = rt.panel_notice {
                let loc = Locale::resolve(&rt.config.general.ui_language, "en");
                view.notice = Some((loc.text(msg), is_err));
            }
            Some(view)
        } else {
            None
        };

        let output_size = self.render_state.lock().output_size;
        let editing = rt.preview_active && !rt.settings.open;
        let mut draw_config = rt.config.clone();
        let (cursor, edit) = rt.layout.update(
            self.host.handle().raw(),
            &draw_config,
            output_size,
            editing,
            panel_view.is_some(),
        );
        rt.snapshot.layout_cursor = cursor;
        match edit {
            Edit::Preview(position) => position.apply(&mut draw_config),
            Edit::Save(position) => {
                position.apply(&mut rt.config);
                self.persist_config(&mut rt);
                draw_config = rt.config.clone();
            }
            Edit::Cancel | Edit::Idle => (),
        }
        if rt.preview_active {
            draw_config.general.enabled = true;
            if draw_config.render.opacity <= 0.01 {
                draw_config.render.opacity = 1.0;
            }
        }
        let mut shared = self.render_state.lock();
        shared.config = draw_config;
        shared.snapshot = rt.snapshot.clone();
        shared.panel = panel_view;
    }

    fn on_overlay(&self, overlay: &Overlay) {
        let (cfg, snapshot, panel) = {
            let mut shared = self.render_state.lock();
            shared.output_size = (overlay.width, overlay.height);
            (
                shared.config.clone(),
                shared.snapshot.clone(),
                shared.panel.clone(),
            )
        };
        let mut hud = self.hud.lock();
        hud.render(overlay, &cfg, &snapshot, panel.as_ref());
    }

    fn on_key(&self, vk: u8, down: bool, modifiers: u8) -> bool {
        let mut rt = self.runtime.lock();
        let key = usize::from(vk);
        if !down {
            return std::mem::take(&mut rt.suppressed_keys[key]) || rt.settings.open;
        }
        if !rt.settings.open {
            if rt.preview_active && vk == 0x1b && modifiers == 0 {
                rt.preview_active = false;
                rt.layout.release(self.host.handle().raw(), false);
                rt.suppressed_keys[key] = true;
            }
            return rt.suppressed_keys[key];
        }
        rt.suppressed_keys[key] = true;
        rt.panel_notice = None;
        let prev_lang = rt.config.general.language.clone();
        let PluginRuntime {
            settings, config, ..
        } = &mut *rt;
        let ev = settings.input(
            Chord {
                vk: u32::from(vk),
                mods: map_pengvin_mods(modifiers),
            },
            config,
            &self.installed_languages,
        );
        let lang_changed = prev_lang != rt.config.general.language;
        self.apply_panel_event(&mut rt, ev, lang_changed);
        true
    }

    fn on_gamepad(&self, pad: &Pad) -> u32 {
        let mut rt = self.runtime.lock();
        let prev = rt.last_pad_buttons;
        rt.last_pad_buttons = pad.buttons;
        let suppressed = rt.suppressed_pad;
        rt.suppressed_pad &= pad.buttons;
        let newly_pressed = pad.buttons & !prev;
        let prev_xi = map_pengvin_pad_to_xinput(prev);
        let curr_xi = map_pengvin_pad_to_xinput(pad.buttons);
        if leonida_core::controls::pad_chord_triggered(
            prev_xi,
            curr_xi,
            rt.config.hotkeys.panel_pad_mask,
        ) {
            if rt.settings.open {
                rt.settings.dismiss();
            } else {
                rt.settings.open = true;
            }
            rt.panel_notice = None;
            let handle = self.host.handle();
            let raw = handle.raw();
            (raw.input.focus)(raw.input.ctx, rt.settings.open);
            rt.suppressed_pad = pad.buttons & PAD_NAV_MASK;
            return PAD_NAV_MASK;
        }
        if !rt.settings.open {
            if rt.preview_active && newly_pressed & PAD_B != 0 {
                rt.preview_active = false;
                rt.layout.release(self.host.handle().raw(), false);
                rt.suppressed_pad |= PAD_B;
            }
            return suppressed | rt.suppressed_pad;
        }
        rt.suppressed_pad = pad.buttons & PAD_NAV_MASK;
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
            Some(0xC7u32)
        } else if (newly_pressed & PAD_RIGHT_SHOULDER) != 0 {
            Some(0xC8u32)
        } else {
            None
        };
        if let Some(vk) = mapped_vk {
            rt.panel_notice = None;
            let prev_lang = rt.config.general.language.clone();
            let PluginRuntime {
                settings, config, ..
            } = &mut *rt;
            let ev = settings.input(Chord { vk, mods: 0 }, config, &self.installed_languages);
            let lang_changed = prev_lang != rt.config.general.language;
            self.apply_panel_event(&mut rt, ev, lang_changed);
        }
        PAD_NAV_MASK
    }

    fn trigger_update(&self, rt: &mut PluginRuntime, manual: bool) {
        if rt.updater_task.is_some() {
            if manual {
                rt.panel_notice = Some((Message::UpdateChecking, false));
                let loc = Locale::resolve(&rt.config.general.ui_language, "en");
                self.host
                    .handle()
                    .toast(loc.text(Message::UpdateChecking), 2500);
            }
            return;
        }
        if manual {
            rt.panel_notice = Some((Message::UpdateChecking, false));
        }
        rt.updater_task = Some(spawn_update(
            self.plugin_dir.clone(),
            self.mods_dir.clone(),
            rt.config.general.auto_update,
            manual,
            Arc::clone(&self.stop_flag),
        ));
    }

    fn poll_updater(&self, rt: &mut PluginRuntime) {
        let Some(task) = rt.updater_task.as_ref() else {
            return;
        };
        let Some(outcome) = task.try_recv() else {
            return;
        };
        let manual = task.is_manual();
        if let Some(finished) = rt.updater_task.take() {
            finished.join();
        }
        let loc = Locale::resolve(&rt.config.general.ui_language, "en");
        match outcome {
            UpdateOutcome::Updated { .. } => {
                rt.panel_notice = Some((Message::UpdateApplied, false));
                self.host
                    .handle()
                    .toast(loc.text(Message::UpdateApplied), 4000);
            }
            UpdateOutcome::UpdateAvailable { .. } => {
                rt.panel_notice = Some((Message::UpdateAvailable, false));
                self.host
                    .handle()
                    .toast(loc.text(Message::UpdateAvailable), 4000);
            }
            UpdateOutcome::UpToDate if manual => {
                rt.panel_notice = Some((Message::UpdateUpToDate, false));
                self.host
                    .handle()
                    .toast(loc.text(Message::UpdateUpToDate), 3000);
            }
            UpdateOutcome::Unavailable if manual => {
                rt.panel_notice = Some((Message::UpdateUnavailable, true));
                self.host
                    .handle()
                    .toast(loc.text(Message::UpdateUnavailable), 3500);
            }
            UpdateOutcome::Failed(err) => {
                self.host
                    .handle()
                    .log(LogLevel::Warn, &format!("Updater: failed: {err}"));
                if manual {
                    rt.panel_notice = Some((Message::UpdateFailed, true));
                    self.host
                        .handle()
                        .toast(loc.text(Message::UpdateFailed), 3500);
                }
            }
            UpdateOutcome::UpToDate | UpdateOutcome::Unavailable => {}
        }
    }

    fn apply_panel_event(&self, rt: &mut PluginRuntime, ev: PanelEvent, language_changed: bool) {
        match ev {
            PanelEvent::Changed => {
                if self.persist_config(rt) && language_changed {
                    self.reload_db(rt);
                }
            }
            PanelEvent::Preview => rt.preview_active = !rt.preview_active,
            PanelEvent::EditLayout => rt.preview_active = true,
            PanelEvent::ExportDiag => self.export_diagnostics(rt),
            PanelEvent::CheckUpdate => self.trigger_update(rt, true),
            PanelEvent::None | PanelEvent::Reload | PanelEvent::Dump => {}
        }
        if !rt.settings.open {
            let handle = self.host.handle();
            let raw = handle.raw();
            (raw.input.focus)(raw.input.ctx, false);
        }
    }

    fn shutdown(&self) {
        self.stop_flag.store(true, Ordering::Release);
        let (updater_task, cleanup_thread, loader_threads) = {
            let mut rt = self.runtime.lock();
            rt.layout.release(self.host.handle().raw(), false);
            if rt.settings.open {
                let input = self.host.handle().raw().input;
                (input.focus)(input.ctx, false);
            }
            (
                rt.updater_task.take(),
                rt.cleanup_thread.take(),
                std::mem::take(&mut rt.loader_threads),
            )
        };
        if let Some(task) = updater_task {
            task.join();
        }
        if let Some(handle) = cleanup_thread {
            let _ = handle.join();
        }
        for handle in loader_threads {
            let _ = handle.join();
        }
    }
}

fn resolve_config_path(base_dir: &Path, plugin_dir: &Path, mods_dir: &Path) -> PathBuf {
    for candidate in [
        base_dir.join("LeonidaSub.toml"),
        plugin_dir.join("LeonidaSub.toml"),
        mods_dir.join("LeonidaSub.toml"),
    ] {
        if candidate.is_file() {
            return candidate;
        }
    }
    base_dir.join("LeonidaSub.toml")
}

fn resolve_db_root(
    config: &LeonidaConfig,
    base_dir: &Path,
    plugin_dir: &Path,
    mods_dir: &Path,
) -> PathBuf {
    if let Some(dir) = &config.general.db_dir {
        return dir.clone();
    }
    if base_dir != plugin_dir && base_dir.join("db").is_dir() {
        return base_dir.join("db");
    }
    for candidate in [
        mods_dir.join("LeonidaSub").join("db"),
        plugin_dir.join("db"),
        mods_dir.join("leonidasub").join("db"),
        mods_dir.join("db"),
    ] {
        if candidate.is_dir() {
            return candidate;
        }
    }
    if mods_dir.join("LeonidaSub").is_dir() {
        mods_dir.join("LeonidaSub").join("db")
    } else {
        base_dir.join("db")
    }
}

fn discover_installed_languages(db_root: &Path) -> Vec<String> {
    let mut out = vec!["en".to_owned()];
    for lang in leonida_db::discover_languages(db_root) {
        if !lang.eq_ignore_ascii_case("en") {
            out.push(lang);
        }
    }
    out
}

fn apply_pending_config_items(
    queued: Vec<PendingConfig>,
    ids: &ConfigIds,
    installed_languages: &[String],
    config: &mut LeonidaConfig,
) -> (bool, bool) {
    let mut changed = false;
    let mut language_changed = false;
    for item in queued {
        match item {
            PendingConfig::Bool(id, value) => {
                if id == ids.enabled {
                    config.general.enabled = value;
                    changed = true;
                }
            }
            PendingConfig::Choice(id, index) => {
                if id == ids.ui_language {
                    if index == 0 {
                        config.general.ui_language = "auto".to_owned();
                        changed = true;
                    } else if let Some(loc) = Locale::ALL.get((index - 1) as usize) {
                        config.general.ui_language = loc.bcp47().to_owned();
                        changed = true;
                    }
                } else if id == ids.subtitle_language {
                    if let Some(lang) = installed_languages.get(index as usize) {
                        if config.general.language != *lang {
                            config.general.language = lang.clone();
                            language_changed = true;
                        }
                        changed = true;
                    }
                } else if id == ids.music_mode {
                    config.music.display = index_to_mode(index);
                    changed = true;
                } else if id == ids.radio_mode {
                    config.radio.display = index_to_mode(index);
                    changed = true;
                } else if id == ids.npc_mode {
                    config.npc.display = index_to_mode(index);
                    changed = true;
                } else if id == ids.police_mode {
                    config.police.display = index_to_mode(index);
                    changed = true;
                } else if id == ids.auto_update {
                    config.general.auto_update = index_to_auto_update(index);
                    changed = true;
                }
            }
        }
    }
    (changed, language_changed)
}

fn map_pengvin_mods(modifiers: u8) -> u8 {
    let mut mods = 0u8;
    if (modifiers & MOD_CTRL) != 0 {
        mods |= CTRL;
    }
    if (modifiers & MOD_SHIFT) != 0 {
        mods |= SHIFT;
    }
    if (modifiers & MOD_ALT) != 0 {
        mods |= ALT;
    }
    mods
}

fn map_pengvin_pad_to_xinput(buttons: u32) -> u16 {
    use leonida_core::controls::{
        XINPUT_A, XINPUT_B, XINPUT_BACK, XINPUT_DPAD_DOWN, XINPUT_DPAD_LEFT, XINPUT_DPAD_RIGHT,
        XINPUT_DPAD_UP, XINPUT_LEFT_SHOULDER, XINPUT_RIGHT_SHOULDER, XINPUT_START, XINPUT_X,
        XINPUT_Y,
    };
    const MAP: [(u32, u16); 12] = [
        (PAD_DPAD_UP, XINPUT_DPAD_UP),
        (PAD_DPAD_DOWN, XINPUT_DPAD_DOWN),
        (PAD_DPAD_LEFT, XINPUT_DPAD_LEFT),
        (PAD_DPAD_RIGHT, XINPUT_DPAD_RIGHT),
        (PAD_MENU, XINPUT_START),
        (PAD_VIEW, XINPUT_BACK),
        (PAD_LEFT_SHOULDER, XINPUT_LEFT_SHOULDER),
        (PAD_RIGHT_SHOULDER, XINPUT_RIGHT_SHOULDER),
        (PAD_A, XINPUT_A),
        (PAD_B, XINPUT_B),
        (PAD_X, XINPUT_X),
        (PAD_Y, XINPUT_Y),
    ];
    let mut out = 0u16;
    for (src, dst) in MAP {
        if (buttons & src) != 0 {
            out |= dst;
        }
    }
    out
}

fn spawn_db_loader(
    db_root: PathBuf,
    language: String,
    my_gen: u64,
    generation: Arc<AtomicU64>,
    slot: Arc<Mutex<Option<Arc<SubtitleDatabase>>>>,
    notices: Arc<Mutex<Vec<(LogLevel, String)>>>,
    stop: Arc<AtomicBool>,
) -> JoinHandle<()> {
    thread::spawn(move || {
        if stop.load(Ordering::Acquire)
            || generation.load(Ordering::Acquire) != my_gen
            || !db_root.is_dir()
        {
            return;
        }
        match SubtitleDatabase::open(&db_root, &language) {
            Ok(db) => {
                let stored = {
                    let mut guard = slot.lock();
                    if !stop.load(Ordering::Acquire) && generation.load(Ordering::Acquire) == my_gen
                    {
                        *guard = Some(Arc::new(db));
                        true
                    } else {
                        false
                    }
                };
                if stored {
                    notices.lock().push((
                        LogLevel::Info,
                        format!("DB Ready: lang={language} path={}", db_root.display()),
                    ));
                }
            }
            Err(err) => {
                if !stop.load(Ordering::Acquire) && generation.load(Ordering::Acquire) == my_gen {
                    notices.lock().push((
                        LogLevel::Warn,
                        format!("DB Load Failed: lang={language} err={err:#}"),
                    ));
                }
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
        if let Some(ids) = state.action_ids.get() {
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
        let state = &*(user as *const PluginState);
        state
            .pending_config
            .lock()
            .push(PendingConfig::Bool(id, value));
    }));
}

unsafe extern "C" fn on_config_choice(user: usize, id: ConfigId, index: u32) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if user == 0 {
            return;
        }
        let state = &*(user as *const PluginState);
        state
            .pending_config
            .lock()
            .push(PendingConfig::Choice(id, index));
    }));
}

unsafe extern "C" fn on_tick(user: usize, frame: u32, dt: f64, player_ready: bool) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if user != 0 {
            (*(user as *const PluginState)).on_tick(frame, dt, player_ready);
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

unsafe extern "C" fn on_key(user: usize, vk: u8, down: bool, _repeats: u16, modifiers: u8) -> bool {
    catch_unwind(AssertUnwindSafe(|| {
        if user == 0 {
            return false;
        }
        (*(user as *const PluginState)).on_key(vk, down, modifiers)
    }))
    .unwrap_or(false)
}

unsafe extern "C" fn on_gamepad(user: usize, _slot: u32, connected: bool, pad: *mut Pad) -> u32 {
    catch_unwind(AssertUnwindSafe(|| {
        if user == 0 || !connected || pad.is_null() {
            return 0;
        }
        (*(user as *const PluginState)).on_gamepad(&*pad)
    }))
    .unwrap_or(0)
}

unsafe extern "C" fn on_shutdown(user: usize) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if user != 0 {
            let boxed = Box::from_raw(user as *mut PluginState);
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
        let plugin = Box::new(PluginState::new(handle));
        let raw_ptr = Box::into_raw(plugin);
        (*raw_ptr).register_host_integrations(raw_ptr as usize);

        let cb = &mut *callbacks;
        cb.user = raw_ptr as usize;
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
    use std::time::{Duration, Instant};

    fn minimal_cue_sqlite_bytes() -> Vec<u8> {
        let mut buf = vec![0u8; 2048];
        const RUNS: &[(usize, &[u8])] = &[
            (
                0x0,
                &[
                    83, 81, 76, 105, 116, 101, 32, 102, 111, 114, 109, 97, 116, 32, 51, 0, 2, 0, 1,
                    1, 0, 64, 32, 32,
                ],
            ),
            (0x1b, &[4]),
            (0x1f, &[4]),
            (0x2b, &[2]),
            (0x2f, &[4]),
            (0x3b, &[1]),
            (
                0x5f,
                &[
                    4, 0, 46, 149, 201, 13, 1, 248, 0, 3, 0, 197, 0, 1, 69, 1, 183, 0, 197,
                ],
            ),
            (
                0xc5,
                &[
                    126, 3, 7, 23, 37, 37, 1, 129, 63, 116, 97, 98, 108, 101, 115, 117, 98, 116,
                    105, 116, 108, 101, 95, 99, 117, 101, 115, 117, 98, 116, 105, 116, 108, 101,
                    95, 99, 117, 101, 4, 67, 82, 69, 65, 84, 69, 32, 84, 65, 66, 76, 69, 32, 115,
                    117, 98, 116, 105, 116, 108, 101, 95, 99, 117, 101, 40, 97, 117, 100, 105, 111,
                    95, 105, 100, 32, 84, 69, 88, 84, 44, 32, 97, 32, 82, 69, 65, 76, 44, 32, 98,
                    32, 82, 69, 65, 76, 44, 32, 115, 114, 99, 32, 84, 69, 88, 84, 44, 32, 122, 104,
                    32, 84, 69, 88, 84, 44, 32, 115, 112, 101, 97, 107, 101, 114, 32, 84, 69, 88,
                    84, 41, 112, 1, 7, 23, 45, 45, 1, 129, 19, 116, 97, 98, 108, 101, 115, 117, 98,
                    116, 105, 116, 108, 101, 95, 115, 111, 117, 114, 99, 101, 115, 115, 117, 98,
                    116, 105, 116, 108, 101, 95, 115, 111, 117, 114, 99, 101, 115, 2, 67, 82, 69,
                    65, 84, 69, 32, 84, 65, 66, 76, 69, 32, 115, 117, 98, 116, 105, 116, 108, 101,
                    95, 115, 111, 117, 114, 99, 101, 115, 40, 99, 97, 110, 111, 110, 105, 99, 97,
                    108, 95, 115, 111, 117, 114, 99, 101, 95, 105, 100, 32, 84, 69, 88, 84, 32, 80,
                    82, 73, 77, 65, 82, 89, 32, 75, 69, 89, 41, 63, 2, 6, 23, 83, 45, 1, 0, 105,
                    110, 100, 101, 120, 115, 113, 108, 105, 116, 101, 95, 97, 117, 116, 111, 105,
                    110, 100, 101, 120, 95, 115, 117, 98, 116, 105, 116, 108, 101, 95, 115, 111,
                    117, 114, 99, 101, 115, 95, 49, 115, 117, 98, 116, 105, 116, 108, 101, 95, 115,
                    111, 117, 114, 99, 101, 115, 3,
                ],
            ),
            (0x1fb, &[8]),
            (0x200, &[13]),
            (0x204, &[1, 1, 250, 0, 1, 250]),
            (0x3fa, &[4, 1, 2, 17, 97, 49, 10]),
            (0x404, &[1, 1, 250, 0, 1, 250]),
            (0x5fa, &[5, 3, 17, 9, 97, 49, 13]),
            (0x604, &[1, 1, 241, 0, 1, 241]),
            (
                0x7f1,
                &[13, 1, 7, 17, 8, 9, 17, 17, 13, 97, 49, 104, 105, 111, 107],
            ),
        ];
        for &(offset, bytes) in RUNS {
            buf[offset..offset + bytes.len()].copy_from_slice(bytes);
        }
        buf
    }

    type RecordedAction = (ActionId, KeyChord, bool, ActionFn, usize);

    #[derive(Default)]
    struct TestHostHooks {
        next_action: AtomicU32,
        next_config: AtomicU32,
        actions: Mutex<BTreeMap<String, RecordedAction>>,
        panel_action: Mutex<Option<(ActionId, ActionFn, usize)>>,
        enabled_cb: Mutex<Option<(ConfigId, ConfigBoolFn, usize)>>,
        sub_lang_cb: Mutex<Option<(ConfigId, ConfigChoiceFn, usize)>>,
    }

    #[test]
    fn pengvin_mod_entry_loads_mixed_case_db_handles_callbacks_and_draws_overlay() {
        static POINTER: Mutex<(f32, f32, u32)> = Mutex::new((960., 800., 0));
        static FOCUSED: AtomicBool = AtomicBool::new(true);
        static CAPTURED: AtomicBool = AtomicBool::new(false);
        static CURSOR: AtomicBool = AtomicBool::new(false);
        static BLOCKED: AtomicU32 = AtomicU32::new(0);
        unsafe extern "C" fn log(_: usize, _: u8, _: Utf8) {}
        unsafe extern "C" fn toast(_: usize, _: Utf8, _: u32) {}
        unsafe extern "C" fn reg_action(ctx: usize, desc: *const ActionDesc) -> ActionId {
            let h = &*(ctx as *const TestHostHooks);
            let id = h.next_action.fetch_add(1, Ordering::Relaxed) + 1;
            if let Some(d) = desc.as_ref() {
                if let (Some(name), Some(cb)) = (d.id.text(128), d.callback) {
                    h.actions
                        .lock()
                        .insert(name.to_owned(), (id, d.default_key, d.consume, cb, d.user));
                    if name == "leonidasub.panel" {
                        *h.panel_action.lock() = Some((id, cb, d.user));
                    }
                }
            }
            id
        }
        unsafe extern "C" fn reg_bool(
            ctx: usize,
            key: Utf8,
            _: Utf8,
            _: Utf8,
            _: bool,
            cb: Option<ConfigBoolFn>,
            user: usize,
        ) -> ConfigId {
            let h = &*(ctx as *const TestHostHooks);
            let id = h.next_config.fetch_add(1, Ordering::Relaxed) + 1;
            if key.text(64) == Some("enabled") {
                if let Some(f) = cb {
                    *h.enabled_cb.lock() = Some((id, f, user));
                }
            }
            id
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
            ctx: usize,
            key: Utf8,
            _: Utf8,
            _: Utf8,
            _: *const Utf8,
            _: usize,
            _: u32,
            cb: Option<ConfigChoiceFn>,
            user: usize,
        ) -> ConfigId {
            let h = &*(ctx as *const TestHostHooks);
            let id = h.next_config.fetch_add(1, Ordering::Relaxed) + 1;
            if key.text(64) == Some("subtitle_language") {
                if let Some(f) = cb {
                    *h.sub_lang_cb.lock() = Some((id, f, user));
                }
            }
            id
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
        extern "C" fn focus(_: usize, active: bool) -> bool {
            CAPTURED.store(active, Ordering::Relaxed);
            true
        }
        extern "C" fn block_title(_: usize, mask: u32) {
            BLOCKED.store(mask, Ordering::Relaxed);
        }
        extern "C" fn is_key_down(_: u8) -> bool {
            false
        }
        unsafe extern "C" fn pad_state(_: u32, _: *mut Pad) -> bool {
            false
        }
        extern "C" fn pad_vendor(_: u32) -> u8 {
            0
        }
        unsafe extern "C" fn pointer_pos(x: *mut f32, y: *mut f32) -> bool {
            let mouse = POINTER.lock();
            *x = mouse.0;
            *y = mouse.1;
            true
        }
        unsafe extern "C" fn mouse_buttons(_: usize) -> u32 {
            POINTER.lock().2
        }
        extern "C" fn set_cursor_visible(_: usize, visible: bool) {
            CURSOR.store(visible, Ordering::Relaxed);
        }
        extern "C" fn window_focused() -> bool {
            FOCUSED.load(Ordering::Relaxed)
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

        let root = std::env::temp_dir().join(format!(
            "leonidasub_pengvin_contract_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let mods_dir = root.join("mods");
        let plugin_dir = mods_dir.join("leonidasub");
        let data_dir = root.join("data");
        let db_dir = mods_dir.join("LeonidaSub").join("db");
        std::fs::create_dir_all(&plugin_dir).unwrap();
        std::fs::create_dir_all(&data_dir).unwrap();
        std::fs::create_dir_all(db_dir.join("languages/ru")).unwrap();
        std::fs::write(
            db_dir.join("languages/ru/radio.sqlite"),
            minimal_cue_sqlite_bytes(),
        )
        .unwrap();
        std::fs::write(
            data_dir.join("LeonidaSub.toml"),
            "[general]\nauto_update = \"off\" # keep\n",
        )
        .unwrap();

        let mod_str = plugin_dir.to_string_lossy().into_owned();
        let data_str = data_dir.to_string_lossy().into_owned();
        let hooks = TestHostHooks::default();
        let ctx = &hooks as *const TestHostHooks as usize;

        let host_api = HostApi {
            abi_version: ABI_VERSION,
            size: std::mem::size_of::<HostApi>() as u32,
            title_base: 0,
            title_image_size: 0,
            title_timestamp: 1794606036,
            mod_id: Utf8::new("leonidasub"),
            data_dir: Utf8::new(&data_str),
            ctx,
            log,
            toast,
            actions: ActionsApi {
                ctx,
                register: reg_action,
            },
            config: ConfigApi {
                ctx,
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
            mod_dir: Utf8::new(&mod_str),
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
            input_more: InputMoreApi {
                mouse_buttons: Some(mouse_buttons),
                ..Default::default()
            },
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
        assert!(unsafe { pengvin_mod_entry(&host_api, &mut cbs) });
        assert_ne!(cbs.user, 0);

        let state = unsafe { &*(cbs.user as *const PluginState) };
        assert_eq!(state.db_root, db_dir);
        assert_eq!(state.installed_languages, vec!["en", "ru"]);

        let deadline = Instant::now() + Duration::from_secs(3);
        while state.db.lock().is_none() && Instant::now() < deadline {
            unsafe { (cbs.tick.unwrap())(cbs.user, 1, 0.016, false) };
            thread::sleep(Duration::from_millis(10));
        }
        assert!(state.db.lock().is_some(), "DB loader did not finish");

        let (enabled_id, enabled_fn, enabled_user) = hooks.enabled_cb.lock().unwrap();
        let (lang_id, lang_fn, lang_user) = hooks.sub_lang_cb.lock().unwrap();
        let (panel_id, panel_fn, panel_user) = hooks.panel_action.lock().unwrap();
        unsafe {
            enabled_fn(enabled_user, enabled_id, false);
            enabled_fn(enabled_user, enabled_id, true);
            lang_fn(lang_user, lang_id, 1);
            panel_fn(panel_user, panel_id);
            (cbs.tick.unwrap())(cbs.user, 2, 0.016, false);
        }
        assert!(state.runtime.lock().config.general.enabled);
        assert_eq!(state.runtime.lock().config.general.language, "ru");

        // Verify default action bindings & consume flags match LeonidaConfig + panel nav isolation.
        let actions = hooks.actions.lock().clone();
        assert_eq!(actions["leonidasub.panel"].1, KeyChord::key(VK_OEM_5));
        assert!(actions["leonidasub.panel"].2);
        assert_eq!(actions["leonidasub.language"].1, KeyChord::key(VK_OEM_1));
        assert!(!actions["leonidasub.language"].2);
        assert_eq!(actions["leonidasub.toggle"].1, KeyChord::key(VK_PRIOR));
        assert!(!actions["leonidasub.toggle"].2);
        assert_eq!(actions["leonidasub.bilingual"].1, KeyChord::key(VK_NEXT));
        assert!(!actions["leonidasub.bilingual"].2);
        assert_eq!(actions["leonidasub.preview"].1, KeyChord::key(VK_END));
        assert!(!actions["leonidasub.preview"].2);

        // Panel is open: non-panel global actions must be suppressed and not toggle subtitles/preview.
        let (toggle_id, _, _, toggle_fn, toggle_user) = actions["leonidasub.toggle"];
        let (preview_id, _, _, preview_fn, preview_user) = actions["leonidasub.preview"];
        unsafe {
            toggle_fn(toggle_user, toggle_id);
            preview_fn(preview_user, preview_id);
            (cbs.tick.unwrap())(cbs.user, 3, 0.016, false);
        }
        assert!(state.runtime.lock().config.general.enabled);
        assert!(!state.runtime.lock().preview_active);

        // Gamepad LB and RB wrap between the first and last tabs.
        let mut lb_pad = Pad {
            buttons: PAD_LEFT_SHOULDER,
            ..Default::default()
        };
        let mut rb_pad = Pad {
            buttons: PAD_RIGHT_SHOULDER,
            ..Default::default()
        };
        unsafe {
            (cbs.on_gamepad.unwrap())(cbs.user, 0, true, &mut lb_pad);
            (cbs.tick.unwrap())(cbs.user, 4, 0.016, false);
        }
        assert_eq!(state.render_state.lock().panel.as_ref().unwrap().page, 5);
        unsafe {
            (cbs.on_gamepad.unwrap())(cbs.user, 0, true, &mut rb_pad);
            (cbs.tick.unwrap())(cbs.user, 5, 0.016, false);
        }
        assert_eq!(state.render_state.lock().panel.as_ref().unwrap().page, 0);

        let ov_state = MockOverlayState::default();
        let overlay = make_mock_overlay(&ov_state);
        unsafe {
            (cbs.overlay.unwrap())(cbs.user, &overlay);
            // Close panel via toggle_panel and verify preview works when panel is closed.
            panel_fn(panel_user, panel_id);
            (cbs.tick.unwrap())(cbs.user, 6, 0.016, false);
        }
        assert!(!state.runtime.lock().settings.open);
        unsafe {
            preview_fn(preview_user, preview_id);
            (cbs.tick.unwrap())(cbs.user, 7, 0.016, false);
        }
        assert!(state.runtime.lock().preview_active);
        assert!(CURSOR.load(Ordering::Relaxed));
        assert_eq!(BLOCKED.load(Ordering::Relaxed), BLOCK_MOUSE);
        let config_path = data_dir.join("LeonidaSub.toml");
        let initial = std::fs::read(&config_path).unwrap();
        let mouse = |x, y, buttons| {
            *POINTER.lock() = (x, y, buttons);
            ov_state.panels.lock().clear();
            unsafe {
                (cbs.tick.unwrap())(cbs.user, 8, 0.016, false);
                (cbs.overlay.unwrap())(cbs.user, &overlay);
            }
        };
        mouse(960., 800., MOUSE_LEFT);
        mouse(768., 584., MOUSE_LEFT);
        assert_eq!(std::fs::read(&config_path).unwrap(), initial);
        assert!((state.render_state.lock().config.radio.offset_x + 0.1).abs() < 1e-5);
        mouse(768., 584., 0);
        let saved = LeonidaConfig::load_or_default(&config_path).unwrap();
        assert!((saved.radio.offset_y + 0.2).abs() < 1e-5);
        assert!(std::fs::read_to_string(&config_path)
            .unwrap()
            .contains("# keep"));
        mouse(1710., 480., MOUSE_LEFT);
        let lyrics_left = |x: f32, y: f32| {
            ov_state
                .panels
                .lock()
                .iter()
                .find(|p| (p.x..=p.x + p.w).contains(&x) && (p.y..=p.y + p.h).contains(&y))
                .unwrap()
                .x
        };
        let initial_x = lyrics_left(1710., 480.);
        mouse(1230., 372., MOUSE_LEFT);
        assert!((lyrics_left(1230., 372.) - initial_x + 480.).abs() < 1.);
        FOCUSED.store(false, Ordering::Relaxed);
        mouse(1230., 372., 0);
        assert!(!CURSOR.load(Ordering::Relaxed));
        assert!(!CAPTURED.load(Ordering::Relaxed));
        assert_eq!(state.render_state.lock().config.music.offset_x, 0.);
        FOCUSED.store(true, Ordering::Relaxed);
        mouse(768., 584., 0);
        mouse(768., 584., MOUSE_RIGHT);
        assert_eq!(
            LeonidaConfig::load_or_default(&config_path)
                .unwrap()
                .radio
                .offset_y,
            0.
        );
        mouse(960., 1040., 0);
        mouse(960., 1040., MOUSE_LEFT);
        mouse(768., 932., 0);
        assert!(
            (LeonidaConfig::load_or_default(&config_path)
                .unwrap()
                .police
                .caption_offset_x
                + 0.1)
                .abs()
                < 1e-5
        );

        unsafe {
            panel_fn(panel_user, panel_id);
            mouse(960., 800., 0);
            assert!(!CURSOR.load(Ordering::Relaxed));
            assert!(CAPTURED.load(Ordering::Relaxed));
            (cbs.on_gamepad.unwrap())(cbs.user, 0, true, &mut lb_pad);
            (cbs.on_key.unwrap())(cbs.user, 0xbb, true, 0, 0);
        }
        mouse(960., 800., 0);
        assert!(state.render_state.lock().panel.is_none());
        assert!(CURSOR.load(Ordering::Relaxed));
        let before_cancel = std::fs::read(&config_path).unwrap();
        let key = |vk, down| unsafe { (cbs.on_key.unwrap())(cbs.user, vk, down, 0, 0) };
        assert!(key(0xbb, false));
        mouse(960., 800., MOUSE_LEFT);
        mouse(768., 584., MOUSE_LEFT);
        assert!(key(0x1b, true));
        assert!(key(0x1b, false));
        assert!(!key(0x1b, true));
        mouse(768., 584., 0);
        assert!(!CURSOR.load(Ordering::Relaxed));
        assert_eq!(state.render_state.lock().config.radio.offset_x, 0.);
        assert_eq!(std::fs::read(&config_path).unwrap(), before_cancel);
        unsafe { preview_fn(preview_user, preview_id) };
        mouse(960., 800., 0);
        mouse(960., 800., MOUSE_LEFT);
        let external = "[general]\nauto_update = \"off\"\nenabled = false\n";
        std::fs::write(&config_path, external).unwrap();
        mouse(768., 584., 0);
        assert_eq!(state.render_state.lock().config.radio.offset_x, 0.);
        assert_eq!(std::fs::read_to_string(&config_path).unwrap(), external);
        unsafe { preview_fn(preview_user, preview_id) };
        mouse(960., 800., 0);
        assert!(!state.runtime.lock().preview_active);
        assert!(!CAPTURED.load(Ordering::Relaxed));
        assert!(!CURSOR.load(Ordering::Relaxed));
        unsafe { preview_fn(preview_user, preview_id) };
        mouse(960., 800., 0);
        assert!(CURSOR.load(Ordering::Relaxed));
        unsafe {
            (cbs.shutdown.unwrap())(cbs.user);
        }
        assert!(!CURSOR.load(Ordering::Relaxed));
        assert!(!CAPTURED.load(Ordering::Relaxed));
        assert_eq!(std::fs::read_to_string(&config_path).unwrap(), external);
        assert!(
            ov_state.draw_calls.load(Ordering::Relaxed) > 0,
            "Expected non-zero canvas_draw calls for settings panel"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn on_gamepad_chord_toggles_settings_panel_on_rising_edge() {
        unsafe extern "C" fn log(_: usize, _: u8, _: Utf8) {}
        unsafe extern "C" fn toast(_: usize, _: Utf8, _: u32) {}
        unsafe extern "C" fn reg_action(_: usize, _: *const ActionDesc) -> ActionId {
            1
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
            1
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
            1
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
        extern "C" fn focus(ctx: usize, active: bool) -> bool {
            let flag = unsafe { &*(ctx as *const AtomicBool) };
            flag.store(active, Ordering::SeqCst);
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

        let root = std::env::temp_dir().join(format!(
            "leonidasub_pengvin_pad_chord_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("LeonidaSub.toml"),
            "[general]\nauto_update = \"off\"\n",
        )
        .unwrap();
        let root_str = root.to_string_lossy().into_owned();
        let focus_active = AtomicBool::new(false);

        let host_api = HostApi {
            abi_version: ABI_VERSION,
            size: std::mem::size_of::<HostApi>() as u32,
            title_base: 0,
            title_image_size: 0,
            title_timestamp: 0,
            mod_id: Utf8::new("leonidasub"),
            data_dir: Utf8::new(&root_str),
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
                ctx: &focus_active as *const AtomicBool as usize,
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
            mod_dir: Utf8::new(&root_str),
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
            input_more: InputMoreApi::default(),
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

        let handle = unsafe { HostHandle::from_raw(&host_api) }.unwrap();
        let state = PluginState::new(handle);
        let chord = Pad {
            buttons: PAD_LEFT_SHOULDER | PAD_RIGHT_SHOULDER | PAD_DPAD_DOWN,
            ..Default::default()
        };
        let released = Pad::default();

        assert!(!state.runtime.lock().settings.open);

        assert_eq!(state.on_gamepad(&chord), PAD_NAV_MASK);
        assert!(state.runtime.lock().settings.open);
        assert!(focus_active.load(Ordering::SeqCst));

        assert_eq!(state.on_gamepad(&chord), PAD_NAV_MASK);
        assert!(state.runtime.lock().settings.open);
        assert!(focus_active.load(Ordering::SeqCst));

        assert_eq!(state.on_gamepad(&released), PAD_NAV_MASK);
        assert!(state.runtime.lock().settings.open);

        assert_eq!(state.on_gamepad(&chord), PAD_NAV_MASK);
        assert!(!state.runtime.lock().settings.open);
        assert!(!focus_active.load(Ordering::SeqCst));

        let overlay_state = hud::test_overlay::MockOverlayState::default();
        state.on_overlay(&hud::test_overlay::make_mock_overlay(&overlay_state));
        state.runtime.lock().config.general.enabled = false;
        state.runtime.lock().config.render.opacity = 0.;
        state.pending.toggle_preview.store(true, Ordering::Release);
        state.on_tick(1, 0.016, false);
        assert!(state.render_state.lock().config.general.enabled);
        assert!(!state.runtime.lock().config.general.enabled);
        assert_eq!(state.render_state.lock().config.render.opacity, 1.);
        assert_eq!(state.runtime.lock().config.render.opacity, 0.);
        assert!(state.render_state.lock().snapshot.layout_cursor.is_none());
        assert!(!focus_active.load(Ordering::SeqCst));
        let back = Pad {
            buttons: PAD_B,
            ..Default::default()
        };
        assert_ne!(state.on_gamepad(&back) & PAD_B, 0);
        assert!(!state.runtime.lock().preview_active);
        assert_eq!(state.on_gamepad(&back), PAD_B);
        assert_eq!(state.on_gamepad(&released), PAD_B);
        assert_eq!(state.on_gamepad(&back), 0);

        state.shutdown();
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn stale_db_loader_generation_is_discarded() {
        let root =
            std::env::temp_dir().join(format!("leonidasub_pengvin_gen_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        let generation = Arc::new(AtomicU64::new(2));
        let slot = Arc::new(Mutex::new(None));
        let notices = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));

        // Spawn with stale generation 1 while current generation is already 2.
        let handle = spawn_db_loader(
            root.clone(),
            "en".to_owned(),
            1,
            Arc::clone(&generation),
            Arc::clone(&slot),
            Arc::clone(&notices),
            Arc::clone(&stop),
        );
        handle.join().unwrap();

        assert!(slot.lock().is_none());
        assert!(notices.lock().is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn map_pengvin_mods_translates_all_modifier_bits() {
        assert_eq!(map_pengvin_mods(0), 0);
        assert_eq!(map_pengvin_mods(MOD_CTRL), CTRL);
        assert_eq!(map_pengvin_mods(MOD_SHIFT), SHIFT);
        assert_eq!(map_pengvin_mods(MOD_ALT), ALT);
        assert_eq!(
            map_pengvin_mods(MOD_CTRL | MOD_SHIFT | MOD_ALT),
            CTRL | SHIFT | ALT
        );
    }

    #[test]
    fn resolve_config_and_db_root_handles_case_sensitive_linux_layout() {
        let root =
            std::env::temp_dir().join(format!("leonidasub_pengvin_paths_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mods_dir = root.join("mods");
        let plugin_dir = mods_dir.join("leonidasub");
        let base_dir = root.join("data");
        let mixed_db = mods_dir.join("LeonidaSub").join("db");
        std::fs::create_dir_all(&plugin_dir).unwrap();
        std::fs::create_dir_all(&base_dir).unwrap();
        std::fs::create_dir_all(&mixed_db).unwrap();
        let mods_cfg = mods_dir.join("LeonidaSub.toml");
        std::fs::write(&mods_cfg, "").unwrap();

        let cfg = LeonidaConfig::default();
        assert_eq!(
            resolve_config_path(&base_dir, &plugin_dir, &mods_dir),
            mods_cfg
        );
        assert_eq!(
            resolve_db_root(&cfg, &base_dir, &plugin_dir, &mods_dir),
            mixed_db
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn discover_installed_languages_scans_legacy_and_spec_v1_layouts() {
        let root =
            std::env::temp_dir().join(format!("leonidasub_pengvin_langs_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("music")).unwrap();
        std::fs::create_dir_all(root.join("police")).unwrap();
        std::fs::create_dir_all(root.join("languages/ru")).unwrap();
        std::fs::create_dir_all(root.join("languages/ko")).unwrap();
        std::fs::create_dir_all(root.join("languages/empty")).unwrap();
        let sqlite_fixture = minimal_cue_sqlite_bytes();
        std::fs::write(root.join("music/subtitles.zh-Hans.sqlite"), &sqlite_fixture).unwrap();
        std::fs::write(
            root.join("police/unified.subtitles.zh-Hant.sqlite"),
            &sqlite_fixture,
        )
        .unwrap();
        std::fs::write(root.join("languages/ru/radio.sqlite"), &sqlite_fixture).unwrap();
        std::fs::write(root.join("languages/ko/npc.sqlite"), &sqlite_fixture).unwrap();

        let langs = discover_installed_languages(&root);
        assert_eq!(langs, vec!["en", "ko", "ru", "zh-Hans", "zh-Hant"]);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn pending_config_queue_updates_config_and_flags_language_reload() {
        let ids = ConfigIds {
            enabled: 1,
            ui_language: 2,
            subtitle_language: 3,
            music_mode: 4,
            radio_mode: 5,
            npc_mode: 6,
            police_mode: 7,
            auto_update: 8,
        };
        let installed = vec!["en".to_owned(), "ru".to_owned(), "zh-Hans".to_owned()];
        let mut cfg = LeonidaConfig::default();
        cfg.general.language = "zh-Hans".to_owned();

        let (changed, lang_changed) = apply_pending_config_items(
            vec![
                PendingConfig::Bool(1, false),
                PendingConfig::Choice(3, 1),
                PendingConfig::Choice(8, 2),
            ],
            &ids,
            &installed,
            &mut cfg,
        );
        assert!(changed);
        assert!(lang_changed);
        assert!(!cfg.general.enabled);
        assert_eq!(cfg.general.language, "ru");
        assert_eq!(cfg.general.auto_update, AutoUpdateMode::Off);
    }
}
