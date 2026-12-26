use super::*;

fn press(panel: &mut Settings, cfg: &mut LeonidaConfig, vk: u32) -> Event {
    panel.input(
        Chord { vk, mods: 0 },
        cfg,
        &["zh-Hans".into(), "zh-Hant".into()],
    )
}

#[test]
fn channels_language_and_mode_remain_independent() {
    let mut panel = Settings::default();
    let mut cfg = LeonidaConfig::default();
    cfg.npc.display = Mode::Off;
    cfg.radio.display = Mode::SourceOnly;
    assert_eq!(press(&mut panel, &mut cfg, 0x22), Event::Changed);
    assert_eq!(cfg.npc.display, Mode::Off);
    assert_eq!(cfg.radio.display, Mode::SourceOnly);
    assert_eq!(cfg.police.display, Mode::Bilingual);
    assert_eq!(press(&mut panel, &mut cfg, 0xba), Event::Changed);
    assert_eq!(cfg.general.language, "zh-Hant");
    press(&mut panel, &mut cfg, 0xdc);
    press(&mut panel, &mut cfg, 0x22);
    press(&mut panel, &mut cfg, 0xbb);
    assert_eq!(cfg.general.ui_language, "en");
    let channels = BTreeMap::from([("music", "zh-Hant".into()), ("police", "zh-Hans".into())]);
    let view = panel.view(&cfg, "zh-CN", &channels);
    assert_eq!(view.rows[3].language, "zh-Hant");
    assert_eq!(view.rows[6].language, "zh-Hans");
    assert_eq!(view.rows[6].value, "Bilingual");
    press(&mut panel, &mut cfg, 0x21);
    press(&mut panel, &mut cfg, 0x21);
    press(&mut panel, &mut cfg, 0xbb);
    press(&mut panel, &mut cfg, 0xbb);
    assert_eq!(cfg.police.display, Mode::Off);
    assert_eq!(press(&mut panel, &mut cfg, 0x23), Event::None);
    assert_eq!(panel.page, 1);
    press(&mut panel, &mut cfg, 0xdc);
    assert!(!panel.open);
    assert_eq!(press(&mut panel, &mut cfg, 0x23), Event::Preview);
}

#[test]
fn every_row_saves_and_reloads_and_reset_preserves_file_only_options() -> anyhow::Result<()> {
    use crate::config::ConfigWatcher;
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("LeonidaSub.toml");
    let manual = "[general]\ndb_dir = 'custom' # keep\n[render]\nui_font_family = 'My font'\nmax_fps = 57\n[police]\ndeployment_duration_sec = 9.0\n[npc]\nfade_in_ms = 71\n";
    std::fs::write(&file, manual)?;
    let mut watcher = ConfigWatcher::new(file.clone());
    let mut cfg = watcher.reload()?;
    let initial = toml::Table::try_from(&cfg)?;
    let mut panel = Settings::default();
    press(&mut panel, &mut cfg, 0xdc);
    for (index, page) in PAGES.iter().enumerate() {
        let view = panel.view(&cfg, "en", &BTreeMap::new());
        assert_eq!(view.page, index);
        assert!(view.rows.len() <= 12);
        assert_eq!(
            view.hints[2].0 == "=",
            matches!(TABS[index], M::Keys | M::Layout)
        );
        for (i, item) in page.iter().enumerate() {
            assert_eq!(panel.item(), *item);
            let before = cfg.clone();
            let event = match item {
                Binding(_) => {
                    press(&mut panel, &mut cfg, 0xbb);
                    panel.input(
                        Chord {
                            vk: 0x7c + i as u32,
                            mods: crate::controls::ALT,
                        },
                        &mut cfg,
                        &[],
                    )
                }
                ExportDiag => {
                    assert_eq!(press(&mut panel, &mut cfg, 0xbb), Event::ExportDiag);
                    press(&mut panel, &mut cfg, 0x22);
                    continue;
                }
                CheckUpdate => {
                    assert_eq!(press(&mut panel, &mut cfg, 0xbb), Event::CheckUpdate);
                    press(&mut panel, &mut cfg, 0x22);
                    continue;
                }
                EditLayout => {
                    assert_eq!(press(&mut panel, &mut cfg, 0xbd), Event::None);
                    press(&mut panel, &mut cfg, 0x22);
                    continue;
                }
                Restore(Layout::All) => {
                    assert_eq!(press(&mut panel, &mut cfg, 0xbb), Event::Changed);
                    assert_eq!(
                        toml::Table::try_from(&cfg)?,
                        toml::Table::try_from(&before)?
                    );
                    press(&mut panel, &mut cfg, 0x22);
                    continue;
                }
                Reset | Restore(_) => press(&mut panel, &mut cfg, 0xbb),
                _ => press(&mut panel, &mut cfg, 0xbd),
            };
            assert_eq!(event, Event::Changed, "{item:?}");
            let after = toml::Table::try_from(&cfg)?;
            assert_ne!(toml::Table::try_from(&before)?, after, "{item:?}");
            watcher.persist(&before, &cfg)?;
            assert!(watcher.try_poll_reload()?.is_none());
            cfg = LeonidaConfig::load_or_default(&file)?;
            assert_eq!(toml::Table::try_from(&cfg)?, after, "{item:?}");
            press(&mut panel, &mut cfg, 0x22);
        }
        press(&mut panel, &mut cfg, 0x23);
    }
    assert_eq!(panel.page, 0);
    assert_eq!(toml::Table::try_from(cfg)?, initial);
    let disk = std::fs::read_to_string(file)?;
    for line in manual.lines() {
        assert!(disk.contains(line), "{line}");
    }
    Ok(())
}

#[test]
fn layout_editor_opens_from_keyboard_and_gamepad_without_changing_settings() {
    let mut cfg = LeonidaConfig::default();
    let mut panel = Settings::default();
    for activate in [0xbb, VK_GAMEPAD_A] {
        press(&mut panel, &mut cfg, 0xdc);
        if activate == VK_GAMEPAD_A {
            press(&mut panel, &mut cfg, VK_GAMEPAD_LEFT_SHOULDER);
        } else {
            for _ in 0..TABS.len() - 1 {
                press(&mut panel, &mut cfg, 0x23);
            }
        }
        for locale in Locale::ALL {
            let view = panel.view(&cfg, locale.bcp47(), &BTreeMap::new());
            assert_eq!(view.tabs[view.page], locale.text(M::Layout));
            assert_eq!(view.rows[view.selected].label, locale.text(M::Preview));
        }
        assert_eq!(press(&mut panel, &mut cfg, activate), Event::EditLayout);
        assert!(!panel.open);
    }
    assert_eq!(
        toml::Table::try_from(cfg).unwrap(),
        toml::Table::try_from(LeonidaConfig::default()).unwrap()
    );
}

#[test]
fn layout_adjustments_and_resets_are_scoped_to_the_selected_channel() {
    let mut cfg = LeonidaConfig::default();
    cfg.music.display = Mode::SourceOnly;
    cfg.police.anchor = OverlayAnchor::TopRight;
    cfg.music.show_header_card = true;
    let original = toml::Table::try_from(&cfg).unwrap();
    let mut panel = Settings::default();
    press(&mut panel, &mut cfg, 0xdc);
    press(&mut panel, &mut cfg, VK_GAMEPAD_LEFT_SHOULDER);
    press(&mut panel, &mut cfg, VK_GAMEPAD_DPAD_DOWN);
    assert_eq!(
        press(&mut panel, &mut cfg, VK_GAMEPAD_DPAD_RIGHT),
        Event::Changed
    );
    assert_eq!(cfg.radio.offset_x, 0.01);
    RadioY.adjust(&mut cfg, &[], false);
    RadioWidth.adjust(&mut cfg, &[], true);
    CaptionWidth.adjust(&mut cfg, &[], false);
    assert_eq!(
        cfg.police.caption_max_width_px,
        cfg.radio.max_width_px - 20.
    );
    CaptionX.adjust(&mut cfg, &[], true);
    MusicX.adjust(&mut cfg, &[], false);
    MusicFont.adjust(&mut cfg, &[], true);
    MusicBackground.adjust(&mut cfg, &[], false);
    assert_eq!(cfg.music.font_scale, 1.05);
    assert_eq!(cfg.music.background_opacity, 0.95);
    for _ in 0..3 {
        press(&mut panel, &mut cfg, VK_GAMEPAD_DPAD_DOWN);
    }
    assert_eq!(press(&mut panel, &mut cfg, VK_GAMEPAD_A), Event::Changed);
    assert_eq!((cfg.radio.offset_x, cfg.radio.offset_y), (0., 0.));
    assert_eq!(cfg.music.offset_x, -0.01);
    assert_eq!(cfg.police.caption_offset_x, 0.01);
    for _ in 0..5 {
        press(&mut panel, &mut cfg, 0x21);
    }
    assert_eq!(press(&mut panel, &mut cfg, 0xbb), Event::Changed);
    assert_eq!(toml::Table::try_from(cfg).unwrap(), original);
}

#[test]
fn police_and_backend_choices_cycle_in_both_directions() {
    let mut cfg = LeonidaConfig::default();
    for expected in [
        PoliceCaptionTrigger::WantedOnly,
        PoliceCaptionTrigger::Always,
        PoliceCaptionTrigger::Auto,
    ] {
        Trigger.adjust(&mut cfg, &[], true);
        assert_eq!(cfg.police.caption_trigger, expected);
    }
    for expected in [
        RenderBackend::Dcomp,
        RenderBackend::SingleSwapchain,
        RenderBackend::Layered,
        RenderBackend::Vicehook,
        RenderBackend::Auto,
    ] {
        Backend.adjust(&mut cfg, &[], true);
        assert_eq!(cfg.render.backend, expected);
    }
    for expected in [
        OverlayAnchor::BelowWanted,
        OverlayAnchor::AboveMinimap,
        OverlayAnchor::BottomRight,
        OverlayAnchor::BottomLeft,
        OverlayAnchor::TopRight,
        OverlayAnchor::TopLeft,
    ] {
        Anchor.adjust(&mut cfg, &[], false);
        assert_eq!(cfg.police.anchor, expected);
    }
    EventTime.adjust(&mut cfg, &[], true);
    IntelTime.adjust(&mut cfg, &[], false);
    assert_eq!(cfg.police.major_event_duration_sec, 7.0);
    assert_eq!(cfg.police.fact_expire_sec, 44.0);
}

#[test]
fn distance_bounds_and_alt_conflicts_keep_the_panel_usable() {
    let mut cfg = LeonidaConfig::default();
    cfg.npc.max_distance_m = 1.;
    cfg.npc.fade_start_distance_m = 1.;
    Distance.adjust(&mut cfg, &[], false);
    assert_eq!(cfg.npc.fade_start_distance_m, 0.);
    FadeDistance.adjust(&mut cfg, &[], true);
    assert_eq!(cfg.npc.fade_start_distance_m, 0.);
    cfg.hotkeys.reload_config_vk = cfg.hotkeys.panel_vk;
    cfg.hotkeys.reload_config_mods = crate::controls::ALT;
    let mut panel = Settings::default();
    for vk in [0xdc, 0x23, 0x23, 0x23] {
        press(&mut panel, &mut cfg, vk);
    }
    for _ in 0..10 {
        if panel.item() == RequireAlt {
            break;
        }
        press(&mut panel, &mut cfg, 0x21);
    }
    assert_eq!(panel.item(), RequireAlt);
    assert_eq!(press(&mut panel, &mut cfg, 0xbb), Event::None);
    assert!(!cfg.hotkeys.require_alt);
    assert_eq!(panel.notice, Some(M::Conflict));
}

#[test]
fn layout_hints_follow_the_active_input_and_match_the_action() {
    let mut cfg = LeonidaConfig::default();
    let mut panel = Settings::default();
    let languages = BTreeMap::new();
    panel.toggle_by_pad();
    assert_eq!(panel.view(&cfg, "en", &languages).close_key, "B");
    press(&mut panel, &mut cfg, VK_GAMEPAD_LEFT_SHOULDER);
    let view = panel.view(&cfg, "en", &languages);
    assert_eq!(view.hints[2].0, "A");
    press(&mut panel, &mut cfg, VK_GAMEPAD_DPAD_DOWN);
    assert_eq!(panel.view(&cfg, "en", &languages).hints[2].0, "← / →");
    let x = cfg.radio.offset_x;
    press(&mut panel, &mut cfg, VK_GAMEPAD_DPAD_RIGHT);
    assert!(cfg.radio.offset_x > x);
    press(&mut panel, &mut cfg, 0xbd);
    assert_eq!(cfg.radio.offset_x, x);
    assert_eq!(panel.view(&cfg, "en", &languages).hints[2].0, "− / =");
    press(&mut panel, &mut cfg, VK_GAMEPAD_DPAD_UP);
    assert_eq!(press(&mut panel, &mut cfg, VK_GAMEPAD_A), Event::EditLayout);
    assert!(!panel.open);
}

#[test]
fn gamepad_navigation_only_works_when_panel_is_open() {
    let mut cfg = LeonidaConfig::default();
    let mut panel = Settings::default();
    for vk in [
        VK_GAMEPAD_A,
        VK_GAMEPAD_B,
        VK_GAMEPAD_LEFT_SHOULDER,
        VK_GAMEPAD_RIGHT_SHOULDER,
        VK_GAMEPAD_DPAD_UP,
        VK_GAMEPAD_DPAD_DOWN,
        VK_GAMEPAD_DPAD_LEFT,
        VK_GAMEPAD_DPAD_RIGHT,
    ] {
        assert_eq!(press(&mut panel, &mut cfg, vk), Event::None);
        assert!(!panel.open);
    }
    press(&mut panel, &mut cfg, 0xdc);
    assert!(panel.open);
    press(&mut panel, &mut cfg, VK_GAMEPAD_RIGHT_SHOULDER);
    assert_eq!(panel.page, 1);
    press(&mut panel, &mut cfg, VK_GAMEPAD_LEFT_SHOULDER);
    assert_eq!(panel.page, 0);
    press(&mut panel, &mut cfg, VK_GAMEPAD_DPAD_DOWN);
    assert_eq!(panel.row, 1);
    press(&mut panel, &mut cfg, VK_GAMEPAD_DPAD_UP);
    assert_eq!(panel.row, 0);
    assert_eq!(press(&mut panel, &mut cfg, VK_GAMEPAD_A), Event::Changed);
    assert!(!cfg.general.enabled);
    assert_eq!(
        press(&mut panel, &mut cfg, VK_GAMEPAD_DPAD_LEFT),
        Event::Changed
    );
    assert!(cfg.general.enabled);
    press(&mut panel, &mut cfg, VK_GAMEPAD_B);
    assert!(!panel.open);
}

#[test]
fn adjustments_capture_and_reset_preserve_unrelated_settings() {
    let mut cfg = LeonidaConfig::default();
    cfg.general.db_dir = Some("my-pack".into());
    cfg.police.keep_intel_until_clear = false;
    let mut panel = Settings::default();
    press(&mut panel, &mut cfg, 0xdc);
    press(&mut panel, &mut cfg, 0x23);
    for _ in 0..8 {
        assert_eq!(press(&mut panel, &mut cfg, 0xbd), Event::Changed);
        press(&mut panel, &mut cfg, 0x22);
    }
    assert_eq!(cfg.npc.native_subtitle_size, Size::Small);
    assert_eq!(cfg.render.ui_scale, 0.9);
    assert!(!cfg.render.outline);
    assert_eq!(cfg.render.opacity, 0.9);
    assert!(!cfg.npc.follow_native_subtitle_size);
    assert_eq!(cfg.npc.scale_multiplier, 0.9);
    assert_eq!(cfg.music.max_visible_lines, 4);
    assert!(cfg.music.show_header_card);
    press(&mut panel, &mut cfg, 0x23);
    press(&mut panel, &mut cfg, 0x23);
    for _ in 0..8 {
        assert_eq!(press(&mut panel, &mut cfg, 0xbd), Event::Changed);
        press(&mut panel, &mut cfg, 0x22);
    }
    assert_eq!(cfg.npc.max_distance_m, 21.0);
    assert_eq!(cfg.npc.fade_start_distance_m, 14.0);
    assert_eq!(cfg.npc.max_simultaneous, 3);
    assert!(cfg.hotkeys.require_alt);
    press(&mut panel, &mut cfg, 0x23);
    press(&mut panel, &mut cfg, 0xbb);
    assert!(panel.capturing);
    press(&mut panel, &mut cfg, 0x22);
    assert_eq!(panel.notice, Some(M::Conflict));
    assert_eq!(cfg.hotkeys.panel_vk, 0xdc);
    panel.input(
        Chord {
            vk: 0xbe,
            mods: crate::controls::ALT,
        },
        &mut cfg,
        &[],
    );
    assert_eq!(cfg.hotkeys.panel_vk, 0xbe);
    press(&mut panel, &mut cfg, 0x21);
    press(&mut panel, &mut cfg, 0xbb);
    assert_eq!(cfg.hotkeys.panel_vk, 0xdc);
    assert_eq!(cfg.render.ui_scale, 1.0);
    assert!(cfg.render.outline);
    assert_eq!(cfg.general.db_dir, Some("my-pack".into()));
    assert!(cfg.police.keep_intel_until_clear);
    assert!(!cfg.hotkeys.require_alt);
}

#[test]
fn auto_update_cycles_and_check_update_emits_event() {
    let mut cfg = LeonidaConfig::default();
    assert_eq!(cfg.general.auto_update, AutoUpdateMode::Auto);
    for expected in [
        AutoUpdateMode::NotifyOnly,
        AutoUpdateMode::Off,
        AutoUpdateMode::Auto,
    ] {
        AutoUpdate.adjust(&mut cfg, &[], true);
        assert_eq!(cfg.general.auto_update, expected);
    }
    AutoUpdate.adjust(&mut cfg, &[], false);
    assert_eq!(cfg.general.auto_update, AutoUpdateMode::Off);

    let mut panel = Settings::default();
    for vk in [0xdc, 0x23, 0x23, 0x23] {
        press(&mut panel, &mut cfg, vk);
    }
    while panel.item() != AutoUpdate {
        press(&mut panel, &mut cfg, 0x22);
    }
    assert_eq!(press(&mut panel, &mut cfg, 0xbb), Event::Changed);
    assert_eq!(cfg.general.auto_update, AutoUpdateMode::Auto);
    press(&mut panel, &mut cfg, 0x22);
    assert_eq!(panel.item(), CheckUpdate);
    assert_eq!(press(&mut panel, &mut cfg, 0xbb), Event::CheckUpdate);
    assert_eq!(panel.notice, Some(M::UpdateChecking));
    assert_eq!(press(&mut panel, &mut cfg, 0xbd), Event::None);
}
