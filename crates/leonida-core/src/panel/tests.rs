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
fn adjustments_capture_and_reset_preserve_unrelated_settings() {
    let mut cfg = LeonidaConfig::default();
    cfg.general.db_dir = Some("my-pack".into());
    cfg.police.keep_intel_until_clear = false;
    let mut panel = Settings::default();
    press(&mut panel, &mut cfg, 0xdc);
    press(&mut panel, &mut cfg, 0x23);
    for _ in 0..7 {
        assert_eq!(press(&mut panel, &mut cfg, 0xbd), Event::Changed);
        press(&mut panel, &mut cfg, 0x22);
    }
    assert_eq!(cfg.npc.native_subtitle_size, Size::Small);
    assert_eq!(cfg.render.ui_scale, 0.9);
    assert!(!cfg.render.outline);
    assert_eq!(cfg.render.opacity, 0.9);
    assert_eq!(cfg.npc.max_distance_m, 21.0);
    assert_eq!(cfg.npc.max_simultaneous, 3);
    assert_eq!(cfg.music.max_visible_lines, 4);
    press(&mut panel, &mut cfg, 0x23);
    press(&mut panel, &mut cfg, 0xbb);
    assert!(panel.capturing);
    press(&mut panel, &mut cfg, 0x22);
    assert_eq!(panel.notice, Some(M::Conflict));
    assert_eq!(cfg.hotkeys.panel_vk, 0xdc);
    press(&mut panel, &mut cfg, 0xbe);
    assert_eq!(cfg.hotkeys.panel_vk, 0xbe);
    press(&mut panel, &mut cfg, 0x21);
    press(&mut panel, &mut cfg, 0xbb);
    assert_eq!(cfg.hotkeys.panel_vk, 0xdc);
    assert_eq!(cfg.render.ui_scale, 1.0);
    assert!(cfg.render.outline);
    assert_eq!(cfg.general.db_dir, Some("my-pack".into()));
    assert!(!cfg.police.keep_intel_until_clear);
}
