use leonida_core::i18n::Locale;
use leonida_core::{PoliceLayoutConfig, SubtitleCue};
use leonida_db::{discover_languages, PoliceDispatchFsm, PoliceTrack, SubtitleDatabase};
use rusqlite::Connection;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "leonida_db_l10n_{tag}_{}_{}",
            std::process::id(),
            id
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn contains_cjk(s: &str) -> bool {
    s.chars().any(|c| {
        matches!(
            c as u32,
            0x3000..=0x303F
                | 0x3400..=0x4DBF
                | 0x4E00..=0x9FFF
                | 0xF900..=0xFAFF
                | 0xFF00..=0xFFEF
        )
    })
}

fn create_tracks_db(path: &Path, rows: &[(&str, &str, f64, &str)]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let conn = Connection::open(path).unwrap();
    conn.execute(
        "CREATE TABLE tracks (n INTEGER PRIMARY KEY, id TEXT, title TEXT, duration REAL, info TEXT)",
        [],
    )
    .unwrap();
    for (i, (id, title, dur, info)) in rows.iter().enumerate() {
        conn.execute(
            "INSERT INTO tracks (n, id, title, duration, info) VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![i as i64 + 1, id, title, dur, info],
        )
        .unwrap();
    }
}

type CueRow<'a> = (&'a str, f64, f64, &'a str, &'a str, Option<&'a str>);

fn create_cue_db(
    path: &Path,
    col_name: &str,
    meta_resource_id: Option<&str>,
    cues: &[CueRow<'_>],
    sources: Option<&[&str]>,
) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let conn = Connection::open(path).unwrap();
    conn.execute(
        &format!(
            "CREATE TABLE subtitle_cue (audio_id TEXT, a REAL, b REAL, src TEXT, {col_name} TEXT, speaker TEXT)"
        ),
        [],
    )
    .unwrap();
    for &(aid, a, b, src, tr, spk) in cues {
        conn.execute(
            &format!(
                "INSERT INTO subtitle_cue (audio_id, a, b, src, {col_name}, speaker) VALUES (?1, ?2, ?3, ?4, ?5, ?6)"
            ),
            rusqlite::params![aid, a, b, src, tr, spk],
        )
        .unwrap();
    }
    if let Some(res_id) = meta_resource_id {
        conn.execute("CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT)", [])
            .unwrap();
        conn.execute(
            "INSERT INTO meta (key, value) VALUES ('resource_id', ?1)",
            [res_id],
        )
        .unwrap();
    }
    if let Some(srcs) = sources {
        conn.execute(
            "CREATE TABLE subtitle_sources (canonical_source_id TEXT PRIMARY KEY)",
            [],
        )
        .unwrap();
        for s in srcs {
            conn.execute(
                "INSERT INTO subtitle_sources (canonical_source_id) VALUES (?1)",
                [s],
            )
            .unwrap();
        }
    }
}

fn seed_baseline_db(root: &Path) {
    create_tracks_db(
        &root.join("music/tracks.sqlite"),
        &[("m1", "Neon Nights", 180.0, r#"{"artist":"Vice"}"#)],
    );
    create_cue_db(
        &root.join("music/subtitles.zh-Hans.sqlite"),
        "zh",
        None,
        &[(
            "m1",
            1.0,
            5.0,
            "Driving through the neon lights",
            "穿行在霓虹灯下",
            None,
        )],
        None,
    );

    create_tracks_db(
        &root.join("radio/tracks.sqlite"),
        &[
            ("r1", "Morning Show", 30.0, "{}"),
            ("r2", "Traffic Update", 25.0, "{}"),
        ],
    );
    create_cue_db(
        &root.join("radio/subtitles.zh-Hans.sqlite"),
        "zh",
        None,
        &[
            (
                "r1",
                0.0,
                4.0,
                "Good morning Vice City!",
                "早安罪恶都市！",
                Some("DJ"),
            ),
            (
                "r2",
                0.0,
                4.0,
                "Bridge is backed up.",
                "大桥正在堵车。",
                Some("Host"),
            ),
        ],
        None,
    );

    create_tracks_db(
        &root.join("npc/tracks.sqlite"),
        &[("n1", "Ped Greet", 3.0, "{}")],
    );
    create_cue_db(
        &root.join("npc/subtitles.zh-Hans.sqlite"),
        "zh",
        None,
        &[(
            "n1",
            0.0,
            2.0,
            "Watch where you're going!",
            "走路看点路！",
            None,
        )],
        None,
    );

    create_cue_db(
        &root.join("police/unified.subtitles.zh-Hans.sqlite"),
        "zh",
        None,
        &[
            (
                "audio_1_00000010",
                0.0,
                3.0,
                "Suspect heading north.",
                "嫌疑人向北逃窜。",
                Some("Central/heli dispatch"),
            ),
            (
                "audio_1_00000020",
                0.0,
                3.0,
                "Units respond code three.",
                "各单位三级响应。",
                Some("Central/heli dispatch"),
            ),
        ],
        Some(&["audio_1_00000010", "audio_1_00000020"]),
    );
}

#[test]
fn english_sdh_mode_is_always_discovered_and_clears_translations() {
    let dir = TempDir::new("l10n");
    seed_baseline_db(dir.path());

    let langs = discover_languages(dir.path());
    assert!(langs.contains(&"en".to_owned()), "langs: {langs:?}");
    assert!(langs.contains(&"zh-Hans".to_owned()));

    let db = SubtitleDatabase::open(dir.path(), "en").unwrap();
    assert_eq!(db.stats.active_language, "en");
    for ch in ["music", "radio", "npc", "police"] {
        assert_eq!(
            db.stats.channel_source_only.get(ch).copied(),
            Some(true),
            "channel {ch} should be source_only"
        );
    }

    let m = db.music.get_by_track_id("m1").unwrap().1;
    assert_eq!(m.cues[0].source, "Driving through the neon lights");
    assert!(m.cues[0].translated.is_empty());

    let r = db.radio.get_by_audio_id("r1").unwrap().1;
    assert_eq!(r.cues[0].source, "Good morning Vice City!");
    assert!(r.cues[0].translated.is_empty());

    let n = db.npc.get_by_audio_id("n1").unwrap().1;
    let nc = db.npc.track_cues(n);
    assert_eq!(nc[0].source, "Watch where you're going!");
    assert!(nc[0].translated.is_empty());

    let p = db.police.resolve_dispatch(0x0000_0010, None).unwrap();
    assert_eq!(p.cues[0].source, "Suspect heading north.");
    assert!(p.cues[0].translated.is_empty());
}

#[test]
fn korean_missing_lyrics_falls_back_to_english_without_chinese_leak() {
    let dir = TempDir::new("l10n");
    seed_baseline_db(dir.path());

    create_cue_db(
        &dir.path().join("languages/ko/radio.sqlite"),
        "zh",
        Some("radio"),
        &[(
            "r1",
            0.0,
            4.0,
            "Good morning Vice City!",
            "좋은 아침 바이스 시티!",
            Some("DJ"),
        )],
        None,
    );

    let db = SubtitleDatabase::open(dir.path(), "ko").unwrap();
    assert_eq!(db.stats.active_language, "ko");
    assert_eq!(
        db.stats.channel_languages.get("radio").map(String::as_str),
        Some("ko")
    );
    assert_eq!(db.stats.channel_source_only.get("radio"), None);
    assert_eq!(db.stats.channel_source_only.get("music"), Some(&true));

    let m = db.music.get_by_track_id("m1").unwrap().1;
    assert_eq!(m.cues[0].source, "Driving through the neon lights");
    assert!(m.cues[0].translated.is_empty());
    assert!(!contains_cjk(&m.cues[0].translated));

    let r1 = db.radio.get_by_audio_id("r1").unwrap().1;
    assert_eq!(r1.cues[0].translated, "좋은 아침 바이스 시티!");
}

#[test]
fn partial_russian_pack_backfills_missing_rows_and_police_sources_from_baseline() {
    let dir = TempDir::new("l10n");
    seed_baseline_db(dir.path());

    create_cue_db(
        &dir.path().join("languages/ru/radio.sqlite"),
        "zh",
        Some("radio"),
        &[(
            "r1",
            0.0,
            4.0,
            "Good morning Vice City!",
            "Доброе утро, Вайс-Сити!",
            Some("DJ"),
        )],
        None,
    );
    create_cue_db(
        &dir.path().join("languages/ru/police_unified.sqlite"),
        "zh",
        Some("police_unified"),
        &[(
            "audio_1_00000010",
            0.0,
            3.0,
            "Suspect heading north.",
            "Подозреваемый движется на север.",
            Some("Диспетчер"),
        )],
        Some(&["audio_1_00000010"]),
    );

    let db = SubtitleDatabase::open(dir.path(), "ru").unwrap();
    let r1 = db.radio.get_by_audio_id("r1").unwrap().1;
    assert_eq!(r1.cues[0].translated, "Доброе утро, Вайс-Сити!");
    let r2 = db.radio.get_by_audio_id("r2").unwrap().1;
    assert_eq!(r2.cues[0].source, "Bridge is backed up.");
    assert!(r2.cues[0].translated.is_empty());

    let p1 = db.police.resolve_dispatch(0x0000_0010, None).unwrap();
    assert_eq!(p1.cues[0].translated, "Подозреваемый движется на север.");
    assert!(p1.is_dispatch());

    let p2 = db.police.resolve_dispatch(0x0000_0020, None).unwrap();
    assert_eq!(p2.cues[0].source, "Units respond code three.");
    assert!(p2.cues[0].translated.is_empty());
}

#[test]
fn corrupt_and_mismatched_packs_warn_and_fallback_without_blocking() {
    let dir = TempDir::new("l10n");
    seed_baseline_db(dir.path());

    let bad_radio = dir.path().join("languages/de/radio.sqlite");
    std::fs::create_dir_all(bad_radio.parent().unwrap()).unwrap();
    std::fs::write(&bad_radio, b"not a valid sqlite file").unwrap();

    create_cue_db(
        &dir.path().join("languages/de/npc.sqlite"),
        "zh",
        Some("music"),
        &[(
            "n1",
            0.0,
            2.0,
            "Watch where you're going!",
            "Pass auf!",
            None,
        )],
        None,
    );

    let db = SubtitleDatabase::open(dir.path(), "de").unwrap();
    assert!(
        db.stats.warnings.len() >= 2,
        "expected warnings for corrupt/mismatched packs: {:?}",
        db.stats.warnings
    );
    assert_eq!(db.stats.channel_source_only.get("radio"), Some(&true));
    assert_eq!(db.stats.channel_source_only.get("npc"), Some(&true));
    let n = db.npc.get_by_audio_id("n1").unwrap().1;
    assert!(db.npc.track_cues(n)[0].translated.is_empty());
}

#[test]
fn target_column_alias_and_parent_locale_fallback_work() {
    let dir = TempDir::new("l10n");
    seed_baseline_db(dir.path());

    create_cue_db(
        &dir.path().join("languages/es/music.sqlite"),
        "target",
        Some("music"),
        &[(
            "m1",
            1.0,
            5.0,
            "Driving through the neon lights",
            "Conduciendo bajo neón",
            None,
        )],
        None,
    );

    let db = SubtitleDatabase::open(dir.path(), "es-419").unwrap();
    assert_eq!(
        db.stats.channel_languages.get("music").map(String::as_str),
        Some("es")
    );
    let m = db.music.get_by_track_id("m1").unwrap().1;
    assert_eq!(m.cues[0].translated, "Conduciendo bajo neón");
}

#[test]
fn police_fsm_has_zero_cjk_characters_in_non_chinese_locales() {
    let payload = json!({
        "effects": [
            {"target": "visual", "values": {"state": "confirmed"}},
            {"target": "location", "values": {"role": "last_seen", "place": "北桥", "placeEn": "North Bridge", "direction": "west"}},
            {"target": "mobility", "values": {"mode": "car", "colorKey": "red", "vehicleClass": "肌肉车", "vehicleClassKey": "muscle_car", "model": "猛牛", "modelEn": "Buffalo"}},
            {"target": "threat", "values": {"label": "武装嫌犯", "weaponClass": "步枪", "weaponClassKey": "assault_rifle"}},
            {"target": "suspects", "values": {"label": "多名嫌犯", "state": "multiple"}},
            {"target": "clothing", "values": {"subjectId": "suspect_a", "parts": {"top": {"description": "红夹克", "colorKey": "red", "typeKey": "jacket"}}}},
            {"target": "deployment", "values": {"unit": "特警", "stage": "dispatched"}},
            {"target": "majorEvent", "values": {"kind": "officer_down", "label": "警员倒地"}, "qualifiers": {"certainty": "possible", "evidence_source": "witness"}}
        ]
    })
    .to_string();

    for locale in [Locale::En, Locale::Ru, Locale::Ko, Locale::De, Locale::Th] {
        let mut fsm = PoliceDispatchFsm::with_locale(PoliceLayoutConfig::default(), locale);
        fsm.set_wanted_level(3);
        fsm.apply_annotation(&payload, Some("Dispatch"), None, 3.0);
        let state = fsm.snapshot();
        assert!(state.visible, "{locale:?} should be visible");
        assert!(
            !contains_cjk(&state.visual_headline),
            "{locale:?}: {}",
            state.visual_headline
        );
        if let Some(ref mob) = state.mobility_text {
            assert!(!contains_cjk(mob), "{locale:?}: {mob}");
        }
        if let Some(ref loc) = state.location_text {
            assert!(!contains_cjk(loc), "{locale:?}: {loc}");
        }
        for tag in &state.threat_tags {
            assert!(!contains_cjk(tag), "{locale:?}: {tag}");
        }
        if let Some(ref cnt) = state.suspects_count_label {
            assert!(!contains_cjk(cnt), "{locale:?}: {cnt}");
        }
        for suspect in &state.suspects {
            assert!(
                !contains_cjk(&suspect.label),
                "{locale:?}: {}",
                suspect.label
            );
            assert!(
                !contains_cjk(&suspect.appearance),
                "{locale:?}: {}",
                suspect.appearance
            );
            if let Some(ref top) = suspect.clothing.top {
                assert!(!contains_cjk(top), "{locale:?}: {top}");
            }
        }
        for dep in &state.deployments {
            assert!(
                !contains_cjk(&dep.unit_label),
                "{locale:?}: {}",
                dep.unit_label
            );
            assert!(
                !contains_cjk(&dep.stage_label),
                "{locale:?}: {}",
                dep.stage_label
            );
        }
        assert!(
            !contains_cjk(&state.major_event.title),
            "{locale:?}: {}",
            state.major_event.title
        );
        assert!(
            !contains_cjk(&state.major_event.detail),
            "{locale:?}: {}",
            state.major_event.detail
        );
    }
}

#[test]
fn police_track_is_dispatch_recognizes_multilingual_speakers() {
    for speaker in [
        "Central/heli dispatch",
        "Police Dispatch",
        "Диспетчер",
        "경찰 무전",
        "Leitstelle",
        "ศูนย์วิทยุ",
    ] {
        let track = PoliceTrack {
            n: 0,
            id: "audio_1_00000001".into(),
            title: "t".into(),
            duration_sec: 1.0,
            cues: vec![SubtitleCue {
                start_sec: 0.0,
                end_sec: 1.0,
                source: "Copy".into(),
                translated: String::new(),
                speaker: Some(speaker.into()),
            }],
            ui_annotation: None,
        };
        assert!(track.is_dispatch(), "speaker {speaker} should be dispatch");
    }
}
