use leonida_db::{discover_languages, SubtitleDatabase};
use rusqlite::Connection;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

fn temp_db_root(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let p = std::env::temp_dir().join(format!("leonida_db_test_{tag}_{nanos}"));
    fs::create_dir_all(&p).unwrap();
    p
}

#[test]
fn radio_recordings_are_optional_and_must_match_the_whole_database_revision() {
    use leonida_db::radio::{recordings::FILE_NAME, RadioIndex};
    let dir = temp_db_root("broadcasts");
    Connection::open(dir.join("tracks.sqlite"))
        .unwrap()
        .execute_batch(
            "CREATE TABLE meta (key TEXT, value TEXT);
             INSERT INTO meta VALUES ('audio_revision', 'fixture');
             CREATE TABLE tracks (n INTEGER, id TEXT, title TEXT, duration REAL, info TEXT);
             INSERT INTO tracks VALUES (1, 'first', '', 60.04, NULL), (2, 'second', '', 60.04, NULL);",
        )
        .unwrap();
    let load = || RadioIndex::load(&dir, "zh-Hans").unwrap();
    let path = dir.join(FILE_NAME);
    let valid = r#"{"audio_revision":"fixture","recordings":[
        {"entry_hash":101,"duration_ms":60000,"audio_id":"first"},
        {"entry_hash":102,"duration_ms":60000,"audio_id":"second"}]}"#;
    assert!(load().by_recording.is_empty());
    fs::write(&path, valid).unwrap();
    let index = load();
    assert!(index.get_by_unique_duration_sec(60.0).is_none());
    assert_eq!(index.recording(101).unwrap().2.id, "first");
    assert_eq!(index.recording(102).unwrap().2.id, "second");
    assert!(index.lookup_any_u32(101).is_none());
    for bad in [
        valid.replace("fixture", "old"),
        valid.replace("second", "unknown"),
        valid.replace("second", "first"),
        valid.replace("102", "101"),
        valid.replace("102", "0"),
        valid.replace("60000", "62000"),
        valid[..valid.len() - 1].into(),
        format!("{valid}{}", " ".repeat(1024 * 1024)),
    ] {
        fs::write(&path, bad).unwrap();
        let db = load();
        assert!(db.by_recording.is_empty());
        assert!(db.get_by_audio_id("second").is_some());
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn synthetic_multilang_and_all_key_lookups() {
    let root = temp_db_root("synth");
    for m in ["music", "radio", "npc"] {
        fs::create_dir_all(root.join(m)).unwrap();
    }

    // Music
    {
        let c = Connection::open(root.join("music/tracks.sqlite")).unwrap();
        c.execute_batch(
            "CREATE TABLE tracks (n INTEGER, id TEXT, title TEXT, duration REAL, info TEXT);
             INSERT INTO tracks VALUES (
                1, '019de834', 'Talk Talk', 180.0,
                '{\"title\":\"Talk Talk\",\"artist\":\"TALK TALK\",\"game_recording\":{\"hash\":\"019de834\",\"sound_hash\":\"4ecc4f4e\",\"streams\":[[\"304ac3000\",\"004229c6\"]],\"waves\":[{\"container_hash\":\"11223344\",\"wave_hash\":\"55667788\"}]}}'
             );",
        )
        .unwrap();

        let s = Connection::open(root.join("music/subtitles.zh-Hans.sqlite")).unwrap();
        s.execute_batch(
            "CREATE TABLE subtitle_cue (audio_id TEXT, a REAL, b REAL, src TEXT, zh TEXT, speaker TEXT);
             INSERT INTO subtitle_cue VALUES ('019de834', 1.0, 4.0, 'Line 1', '第一句', NULL);
             INSERT INTO subtitle_cue VALUES ('019de834', 5.0, 9.0, 'Line 2', '第二句', NULL);
             INSERT INTO subtitle_cue VALUES ('019de834', 10.0, 14.0, 'Line 3', '第三句', NULL);",
        )
        .unwrap();
        drop(s);
        fs::copy(
            root.join("music/subtitles.zh-Hans.sqlite"),
            root.join("music/subtitles.zh-Hant.sqlite"),
        )
        .unwrap();
    }

    // Radio
    {
        let c = Connection::open(root.join("radio/tracks.sqlite")).unwrap();
        c.execute_batch(
            "CREATE TABLE tracks (n INTEGER, id TEXT, title TEXT, duration REAL, info TEXT);
             INSERT INTO tracks VALUES (
                1, 'audio_radio_1', 'Drunk Kings', 600.0,
                '{\"bank\":\"1d154d000\",\"stream_id\":\"18c39e4a\",\"trackid\":10001,\"refs\":[{\"program\":\"Drunk Kings\"}],\"wave_references\":[{\"wave_hash\":\"aabbccdd\",\"resolved_wave_name\":\"RADIO_DK_01\"}]}'
             );",
        )
        .unwrap();

        let s = Connection::open(root.join("radio/subtitles.zh-Hans.sqlite")).unwrap();
        s.execute_batch(
            "CREATE TABLE subtitle_cue (audio_id TEXT, a REAL, b REAL, src TEXT, zh TEXT, speaker TEXT);
             INSERT INTO subtitle_cue VALUES ('audio_radio_1', 2.0, 5.5, 'Welcome back!', '欢迎回来！', 'Host');",
        )
        .unwrap();
    }

    // NPC (stripped tracks.sqlite)
    {
        let c = Connection::open(root.join("npc/tracks.sqlite")).unwrap();
        c.execute_batch(
            "CREATE TABLE tracks (n INTEGER, id TEXT, title TEXT, duration REAL, info TEXT);
             INSERT INTO tracks VALUES (
                1, 'audio_npc_1', 'NPC Line', 4.5,
                '{\"bank\":\"306966000\",\"stream_id\":\"008ad557\",\"container_hash\":\"12345678\",\"context_hash\":\"edf87aed\",\"voice_hashes\":[\"deadc0de\"],\"original_name\":\"crime_scene_hamlet_riff_low_02\"}'
             );",
        )
        .unwrap();

        let s = Connection::open(root.join("npc/subtitles.zh-Hans.sqlite")).unwrap();
        s.execute_batch(
            "CREATE TABLE subtitle_cue (audio_id TEXT, a REAL, b REAL, src TEXT, zh TEXT, speaker TEXT);
             INSERT INTO subtitle_cue VALUES ('audio_npc_1', 0.2, 3.0, 'Watch out!', '小心！', 'Ped');",
        )
        .unwrap();
    }

    let langs = discover_languages(&root);
    assert_eq!(
        langs,
        vec![
            "en".to_string(),
            "zh-Hans".to_string(),
            "zh-Hant".to_string()
        ]
    );

    let db = SubtitleDatabase::open(&root, "zh-Hans").unwrap();
    assert_eq!(db.stats.active_language, "zh-Hans");
    assert!(!db.police.loaded);

    // Music lookups + lyrics panel
    let (m_idx, _) = db.music.get_by_game_recording_hash(0x019de834).unwrap();
    assert_eq!(db.music.get_by_sound_hash(0x4ecc4f4e).unwrap().0, m_idx);
    assert_eq!(
        db.music
            .get_by_bank_stream("304ac3000", 0x004229c6)
            .unwrap()
            .0,
        m_idx
    );
    assert_eq!(
        db.music
            .get_by_container_wave(0x11223344, 0x55667788)
            .unwrap()
            .0,
        m_idx
    );
    assert_eq!(db.music.get_by_track_id("019de834").unwrap().0, m_idx);

    let panel = db.music.build_lyrics_panel(m_idx, "Vice FM", 7.0, 2);
    assert_eq!(panel.active_index, Some(1));
    assert_eq!(panel.lines.len(), 2);
    let active_line = panel.lines.iter().find(|l| l.is_active).unwrap();
    assert_eq!(active_line.translated, "第二句");
    assert!((active_line.progress - 0.5).abs() < 0.01);

    // Radio lookups
    let (r_idx, _) = db
        .radio
        .get_by_bank_stream("1d154d000", 0x18c39e4a)
        .unwrap();
    assert_eq!(db.radio.get_by_audio_id("audio_radio_1").unwrap().0, r_idx);
    assert_eq!(db.radio.get_by_wave_hash(0xaabbccdd).unwrap().0, r_idx);
    assert_eq!(db.radio.get_by_wave_name("RADIO_DK_01").unwrap().0, r_idx);
    assert_eq!(db.radio.get_by_trackid(10001).unwrap().0, r_idx);
    assert_eq!(
        db.radio.lookup_cue_at(r_idx, 3.0).unwrap().translated,
        "欢迎回来！"
    );
    assert!(db.radio.lookup_cue_at(r_idx, 6.0).is_none());

    // NPC lookups
    let (n_idx, n_track) = db.npc.get_by_bank_stream("306966000", 0x008ad557).unwrap();
    assert_eq!(db.npc.get_by_container_hash(0x12345678).unwrap().0, n_idx);
    assert_eq!(db.npc.get_by_context_hash(0xedf87aed).unwrap().0, n_idx);
    assert_eq!(
        db.npc
            .get_by_voice_context(0xdeadc0de, 0xedf87aed)
            .unwrap()
            .0,
        n_idx
    );
    assert_eq!(
        db.npc
            .get_by_original_name("crime_scene_hamlet_riff_low_02")
            .unwrap()
            .0,
        n_idx
    );
    assert_eq!(db.npc.get_by_audio_id("audio_npc_1").unwrap().0, n_idx);
    assert_eq!(db.npc.track_cues(n_track)[0].translated, "小心！");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn radio_station_resolve_npc_cue_at_and_police_metadata() {
    let root = temp_db_root("extra");
    for m in ["radio", "npc", "police"] {
        fs::create_dir_all(root.join(m)).unwrap();
    }

    // Radio with station name in refs and bank_hash in wave_references
    {
        let c = Connection::open(root.join("radio/tracks.sqlite")).unwrap();
        c.execute_batch(
            "CREATE TABLE tracks (n INTEGER, id TEXT, title TEXT, duration REAL, info TEXT);
             INSERT INTO tracks VALUES (
                1, 'r1', 'Afrobank Show', 120.0,
                '{\"bank\":\"06600681\",\"stream_id\":\"11223344\",\"refs\":[{\"station\":\"Afrobank FM\",\"program\":\"Morning\"}],\"wave_references\":[{\"bank_hash\":\"e78e777c\",\"wave_hash\":\"deadbeef\"}]}'
             );",
        )
        .unwrap();
    }

    // NPC with multi-cue timeline
    {
        let c = Connection::open(root.join("npc/tracks.sqlite")).unwrap();
        c.execute_batch(
            "CREATE TABLE tracks (n INTEGER, id TEXT, title TEXT, duration REAL, info TEXT);
             INSERT INTO tracks VALUES (1, 'npc_multi', 'Multi Cue', 8.0, '{}');",
        )
        .unwrap();
        let s = Connection::open(root.join("npc/subtitles.zh-Hans.sqlite")).unwrap();
        s.execute_batch(
            "CREATE TABLE subtitle_cue (audio_id TEXT, a REAL, b REAL, src TEXT, zh TEXT, speaker TEXT);
             INSERT INTO subtitle_cue VALUES ('npc_multi', 0.5, 2.0, 'First', '第一句', NULL);
             INSERT INTO subtitle_cue VALUES ('npc_multi', 3.0, 5.5, 'Second', '第二句', NULL);",
        )
        .unwrap();
    }

    // Police with unified.tracks.sqlite + police-metadata.sqlite
    {
        let c = Connection::open(root.join("police/unified.tracks.sqlite")).unwrap();
        c.execute_batch(
            "CREATE TABLE tracks (n INTEGER, id TEXT, title TEXT, duration REAL, info TEXT);
             INSERT INTO tracks VALUES (1, 'pol_1', 'Dispatch', 4.0, '{\"bank\":\"12345678\",\"stream_id\":\"abcdef01\",\"wave_hash\":\"0badf00d\"}');",
        )
        .unwrap();
        let m = Connection::open(root.join("police/police-metadata.sqlite")).unwrap();
        m.execute_batch(
            "CREATE TABLE police_metadata (audio_id TEXT, ui_annotation TEXT);
             INSERT INTO police_metadata VALUES ('pol_1', '{\"location\":\"Downtown\"}');",
        )
        .unwrap();
    }

    let db = SubtitleDatabase::open(&root, "zh-Hans").unwrap();
    assert_eq!(
        db.radio.resolve_station_name_by_bank_hash(0x06600681),
        Some("Afrobank FM")
    );
    assert_eq!(
        db.radio.resolve_station_name_by_bank_hash(0xE78E777C),
        Some("Afrobank FM")
    );
    assert_eq!(
        db.radio.resolve_station_name_by_wave_hash(0xDEADBEEF),
        Some("Afrobank FM")
    );

    let (_, npc_track) = db.npc.get_by_audio_id("npc_multi").unwrap();
    assert_eq!(db.npc.cue_at(npc_track, 1.0).unwrap().translated, "第一句");
    assert!(db.npc.cue_at(npc_track, 2.5).is_none());
    assert_eq!(db.npc.cue_at(npc_track, 4.0).unwrap().translated, "第二句");

    assert!(db.police.loaded);
    let (kind, pol_track) = db.police.lookup_any_u32(0x0BADF00D).unwrap();
    assert_eq!(kind, "wave_hash");
    assert_eq!(
        pol_track.ui_annotation.as_deref(),
        Some("{\"location\":\"Downtown\"}")
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn partial_translations_ignore_unusable_files_and_fall_back_per_channel() {
    let root = temp_db_root("fallback");
    for channel in ["music", "police", "npc", "radio"] {
        fs::create_dir(root.join(channel)).unwrap();
    }
    let music = root.join("music");
    let police = root.join("police");
    fs::write(root.join("npc/subtitles.zh.sqlite"), []).unwrap();
    fs::write(root.join("radio/subtitles.en.sqlite"), b"not a database").unwrap();
    Connection::open(music.join("subtitles.it.sqlite")).unwrap().execute_batch(
        "CREATE TABLE subtitle_cue (audio_id TEXT, a REAL, b REAL, src TEXT, zh TEXT, speaker TEXT);"
    ).unwrap();
    Connection::open(music.join("subtitles.fr.sqlite")).unwrap().execute_batch(
        "CREATE TABLE subtitle_cue (audio_id TEXT); INSERT INTO subtitle_cue VALUES ('partial');"
    ).unwrap();
    Connection::open(police.join("unified.subtitles.zh-Hant.sqlite"))
        .unwrap()
        .execute_batch(
            "CREATE TABLE subtitle_cue (audio_id TEXT,a REAL,b REAL,src TEXT,zh TEXT,speaker TEXT);
         INSERT INTO subtitle_cue VALUES ('missing-source-index',0,1,'partial','',NULL);",
        )
        .unwrap();
    Connection::open(music.join("tracks.sqlite"))
        .unwrap()
        .execute_batch(
            "CREATE TABLE tracks (n INTEGER,id TEXT,title TEXT,duration REAL,info TEXT);
         INSERT INTO tracks VALUES (1,'t1','sample',10,'{}');",
        )
        .unwrap();
    for (lang, line) in [("de", "Andere"), ("zh-Hans", "测试"), ("zh-Hant", "測試")] {
        let db = Connection::open(music.join(format!("subtitles.{lang}.sqlite"))).unwrap();
        db.execute_batch("CREATE TABLE subtitle_cue (audio_id TEXT, a REAL, b REAL, src TEXT, zh TEXT, speaker TEXT);").unwrap();
        db.execute(
            "INSERT INTO subtitle_cue VALUES ('t1',0,5,'test',?1,NULL)",
            [line],
        )
        .unwrap();
    }
    Connection::open(police.join("unified.subtitles.zh-Hans.sqlite"))
        .unwrap()
        .execute_batch(
            "CREATE TABLE subtitle_sources(canonical_source_id TEXT PRIMARY KEY);
         INSERT INTO subtitle_sources VALUES ('audio_22222222_00000333');
         CREATE TABLE subtitle_cue (audio_id TEXT, a REAL, b REAL, src TEXT, zh TEXT, speaker TEXT);
         INSERT INTO subtitle_cue VALUES ('audio_22222222_00000333',0,2,'test','警频',NULL);",
        )
        .unwrap();
    assert_eq!(
        discover_languages(&root),
        ["de", "en", "zh-Hans", "zh-Hant"]
    );
    {
        let db = SubtitleDatabase::open(&root, "zh-Hant").unwrap();
        assert_eq!(db.stats.active_language, "zh-Hant");
        assert_eq!(db.stats.channel_languages["music"], "zh-Hant");
        assert_eq!(db.stats.channel_languages["police"], "zh-Hans");
        assert_eq!(
            db.music.build_lyrics_panel(0, "radio", 1.0, 3).lines[0].translated,
            "測試"
        );
        assert_eq!(
            db.police.resolve_dispatch(0x333, None).unwrap().cues[0].translated,
            "警频"
        );
        assert_eq!(
            SubtitleDatabase::open(&root, "missing")
                .unwrap()
                .stats
                .active_language,
            "en"
        );
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn modern_tracks_without_valid_translations_never_use_the_legacy_scan() {
    let dir = temp_db_root("incomplete");
    Connection::open(dir.join("unified.tracks.sqlite"))
        .unwrap()
        .execute_batch(
            "CREATE TABLE reference_sources(n INTEGER PRIMARY KEY, canonical_source_id TEXT);
         CREATE TABLE tracks (n INTEGER,id TEXT,title TEXT,duration REAL,info TEXT);
         INSERT INTO tracks VALUES (1,'legacy','never read',1,'{}');",
        )
        .unwrap();
    for data in [&b""[..], b"invalid"] {
        fs::write(dir.join("unified.subtitles.zh-Hans.sqlite"), data).unwrap();
        let index = leonida_db::PoliceIndex::load(&dir, "zh-Hans").unwrap();
        assert!(!index.loaded);
        assert!(index.tracks.is_empty());
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn dispatch_streams_require_unique_matches_and_ignore_non_dispatch_speech() {
    let root = temp_db_root("dispatch");
    let sources = Connection::open(root.join("unified.subtitles.zh-Hans.sqlite")).unwrap();
    sources
        .execute_batch(
            "
        CREATE TABLE subtitle_sources(canonical_source_id TEXT PRIMARY KEY);
        CREATE TABLE subtitle_cue(audio_id TEXT, a REAL, b REAL, src TEXT, zh TEXT, speaker TEXT);
        INSERT INTO subtitle_cue VALUES
            ('audio_11111111_00000010',0,3,'one','','Central/heli dispatch'),
            ('audio_22222222_00000010',0,4.38,'two','',''),
            ('audio_33333333_00000020_s00772',0,3.4,'three','',''),
            ('audio_33333333_00000020_s00773',0,5.16,'four','',''),
            ('audio_44444444_00000030',0,2,'five','',''),
            ('audio_55555555_00000030',0,2,'six','',''),
            ('audio_66666666_00000040',0,1,'hello','','Civilian'),
            ('audio_77777777_00000050_s00011',0,1,'seven','',null);
        INSERT INTO subtitle_sources SELECT audio_id FROM subtitle_cue;
        INSERT INTO subtitle_sources VALUES ('audio_88888888_00000060');
    ",
        )
        .unwrap();
    drop(sources);
    let meta = Connection::open(root.join("police-metadata.sqlite")).unwrap();
    meta.execute_batch(
        r#"
        CREATE TABLE audio_metadata(asset_id TEXT PRIMARY KEY, metadata_json TEXT);
        INSERT INTO audio_metadata VALUES
            ('audio_22222222_00000010','{ "category": "dispatch_central" }'),
            ('audio_66666666_00000040','{"notes":"DispatchEvent"}');
    "#,
    )
    .unwrap();
    drop(meta);
    let police = leonida_db::PoliceIndex::load(&root, "zh-Hans").unwrap();
    assert_eq!(police.track_count(), 9);
    assert!(police.resolve_u32(0x10).is_none());
    for (wave, ms) in [
        (0x11111111, None),
        (0x10, None),
        (0x10, Some(3500)),
        (0x20, None),
        (0x30, Some(2000)),
        (0x60, None),
    ] {
        assert!(police.resolve_dispatch(wave, ms).is_none());
    }
    let first = police.resolve_dispatch(0x10, Some(3000)).unwrap();
    assert!(first.is_dispatch() && first.ui_annotation.is_none());
    let second = police.resolve_dispatch(0xe0000010, Some(4380)).unwrap();
    assert!(second.is_dispatch());
    assert_eq!(second.id, "audio_22222222_00000010");
    assert_eq!(second.duration_sec, 4.38);
    let suffixed = police.resolve_dispatch(0xa0000020, Some(5160)).unwrap();
    assert_eq!(suffixed.id, "audio_33333333_00000020_s00773");
    assert!(!police.resolve_dispatch(0x40, None).unwrap().is_dispatch());
    assert!(!police.resolve_dispatch(0x50, None).unwrap().is_dispatch());
    drop(police);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn officer_fallback_requires_consistent_identity_duration_and_metadata() {
    let dir = temp_db_root("officer");
    Connection::open(dir.join("tracks.sqlite"))
        .unwrap()
        .execute_batch(r#"
            CREATE TABLE tracks(n INTEGER, id TEXT, title TEXT, duration REAL, info TEXT);
            INSERT INTO tracks VALUES
              (1,'npc1','',1,'{"bank":"306966000","stream_id":"00000011","container_hash":"aa","voice_hashes":["bb","dd"]}'),
              (2,'npc2','',1,'{"bank":"222","stream_id":"00000012","container_hash":"cc","voice_hashes":["ee","dd"]}');
        "#).unwrap();
    Connection::open(dir.join("unified.subtitles.zh-Hans.sqlite"))
        .unwrap()
        .execute_batch("
            CREATE TABLE subtitle_sources(canonical_source_id TEXT PRIMARY KEY);
            CREATE TABLE subtitle_cue(audio_id TEXT, a REAL, b REAL, src TEXT, zh TEXT, speaker TEXT);
            INSERT INTO subtitle_cue VALUES
              ('audio_306966000_00000010',0,1.154,'first','',''),
              ('audio_222_00000010',0,1.159,'second','',''),
              ('audio_333_00000010',0,2,'third','',''),
              ('audio_333_00000011',0,1,'shared with npc','',''),
              ('audio_306966000_00000013',0,1,'only','',''),
              ('audio_306966000_00000014_s001',0,1,'close','',''),
              ('audio_306966000_00000014_s002',0,1.01,'also close','',''),
              ('audio_306966000_00000015',0,1,'central','','Central/heli dispatch'),
              ('audio_306966000_00000016',0,1,'other','',''),
              ('audio_306966000_00000017',0,1,'missing metadata','','');
            INSERT INTO subtitle_sources SELECT audio_id FROM subtitle_cue;
        ").unwrap();
    Connection::open(dir.join("police-metadata.sqlite"))
        .unwrap()
        .execute_batch(r#"
            CREATE TABLE audio_metadata(asset_id TEXT PRIMARY KEY, metadata_json TEXT);
            INSERT INTO audio_metadata VALUES
              ('audio_306966000_00000010','{"category":"police_radio","ui_annotation":{"speaker_role":"officer"}}'),
              ('audio_222_00000010','{"category":"police_radio","event_system":"SpeechContext"}'),
              ('audio_333_00000010','{"category":"police_radio"}'),
              ('audio_333_00000011','{"category":"police_radio"}'),
              ('audio_306966000_00000013','{"category":"police_radio"}'),
              ('audio_306966000_00000014_s001','{"category":"police_radio"}'),
              ('audio_306966000_00000014_s002','{"category":"police_radio"}'),
              ('audio_306966000_00000015','{"category":"police_radio"}'),
              ('audio_306966000_00000016','{"category":"dispatch_central"}');
        "#).unwrap();
    let npc = leonida_db::NpcIndex::load(&dir, "zh-Hans").unwrap();
    let police = leonida_db::PoliceIndex::load(&dir, "zh-Hans").unwrap();
    let one_shot = |container, wave, ms| {
        police
            .resolve_one_shot(&npc, container, [0, 0], wave, ms)
            .map(|t| t.cues[0].source.clone())
    };
    assert_eq!(one_shot(0, 0x11, None).as_deref(), Some("shared with npc"));
    assert_eq!(one_shot(0, 0x17, None).as_deref(), Some("missing metadata"));
    assert_eq!(one_shot(0, 0x10, None), None);
    assert_eq!(one_shot(0, 0x10, Some(1154)), None);
    assert_eq!(one_shot(0xaa, 0x10, Some(1154)).as_deref(), Some("first"));
    assert_eq!(one_shot(0xcc, 0x13, None), None);
    assert_eq!(one_shot(0, 0x13, Some(2000)), None);
    let lookup = |container, voices, wave, ms| {
        police
            .resolve_officer(&npc, container, voices, wave, ms)
            .map(|t| t.cues[0].source.clone())
    };
    assert_eq!(
        lookup(0xaa, [0xbb, 0], 0xe0000010, Some(1159)).as_deref(),
        Some("first")
    );
    assert_eq!(
        lookup(0, [0, 0xee], 0x10, Some(1154)).as_deref(),
        Some("second")
    );
    assert_eq!(
        lookup(0, [0, 0], 0x10, Some(1999)).as_deref(),
        Some("third")
    );
    assert_eq!(
        lookup(0xaa, [0, 0], 0x13, Some(1150)).as_deref(),
        Some("only")
    );
    for (container, voices, wave, ms) in [
        (0, [0, 0], 0x10, Some(1154)),
        (0, [0, 0], 0x10, Some(1998)),
        (0xaa, [0xee, 0], 0x10, Some(1154)),
        (0, [0xbb, 0xee], 0x10, Some(1154)),
        (0, [0xdd, 0], 0x10, Some(2000)),
        (0, [0, 0], 0x11, Some(1000)),
        (0xcc, [0, 0], 0x13, Some(1000)),
        (0xaa, [0, 0], 0x13, Some(1151)),
        (0xaa, [0, 0], 0x13, None),
        (0xaa, [0, 0], 0x13, Some(0)),
        (0xaa, [0, 0], 0x13, Some(u32::MAX)),
        (0xaa, [0, 0], 0x14, Some(1000)),
        (0xaa, [0, 0], 0x15, Some(1000)),
        (0xaa, [0, 0], 0x16, Some(1000)),
        (0xaa, [0, 0], 0x17, Some(1000)),
    ] {
        assert_eq!(
            lookup(container, voices, wave, ms),
            None,
            "{container:x} {voices:x?} {wave:x} {ms:?}"
        );
    }
    drop(police);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn one_shot_does_not_reuse_the_first_legacy_stream_on_collision() {
    let dir = temp_db_root("legacy_collision");
    Connection::open(dir.join("unified.tracks.sqlite"))
        .unwrap()
        .execute_batch(
            r#"
            CREATE TABLE tracks(n INTEGER, id TEXT, title TEXT, duration REAL, info TEXT);
            INSERT INTO tracks VALUES
              (1,'first','',1,'{"stream_id":"10"}'),
              (2,'second','',1,'{"stream_id":"10"}'),
              (3,'third','',1,'{"stream_id":"11","wave_hash":"e0000011"}');
        "#,
        )
        .unwrap();
    let police = leonida_db::PoliceIndex::load(&dir, "zh-Hans").unwrap();
    let npc = leonida_db::NpcIndex::default();
    assert!(police
        .resolve_one_shot(&npc, 0, [0, 0], 0xe0000010, Some(1000))
        .is_none());
    assert_eq!(
        police
            .resolve_one_shot(&npc, 0, [0, 0], 0xe0000011, None)
            .unwrap()
            .id,
        "third"
    );
    drop(police);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn real_dispatch_facts_follow_verified_rules_across_recordings() {
    let Some(dir) = std::env::var_os("LEONIDASUB_TEST_DB_DIR") else {
        return;
    };
    let path = Path::new(&dir).join("police/police-metadata.sqlite");
    if !path.is_file() {
        return;
    }
    let db = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let mut stmt = db
        .prepare("SELECT metadata_json FROM audio_metadata")
        .unwrap();
    let mut rows = stmt.query([]).unwrap();
    let (mut incident, mut multiple, mut specific, mut ordered) = (false, false, false, false);
    while let Some(row) = rows.next().unwrap() {
        let raw = row.get_ref(0).unwrap().as_str().unwrap();
        let data: serde_json::Value = serde_json::from_str(raw).unwrap();
        let ui = &data["ui_annotation"];
        if data["metadata_status"] != "verified_event"
            || ui["ui_relevance"] != "update"
            || ui["native_association_verified"] != true
            || ui["review_status"] != "accepted"
        {
            continue;
        }
        let mut fsm = leonida_db::PoliceDispatchFsm::default();
        fsm.set_wanted_level(2);
        fsm.apply_annotation(raw, None, None, 0.0);
        let state = fsm.snapshot();
        let rule = &data["confirmed"]["events"][0]["native_rule_name"];
        let effects = if ui["application_scope"] == "composed_only" {
            &ui["contextual_effects"]
        } else {
            &ui["effects"]
        };
        for effect in effects.as_array().into_iter().flatten() {
            let values = &effect["values"];
            if !ordered
                && effect["target"] == "deployment"
                && values["stage"] == "ordered"
                && values["label"].is_null()
            {
                assert!(state
                    .deployments
                    .iter()
                    .any(|unit| unit.stage_label == "已下令响应"));
                ordered = true;
            }
            if !multiple
                && rule == "dispatch: multiple officers down"
                && values["kind"] == "officer_down"
            {
                assert!(state.major_event.visible);
                assert_eq!(state.major_event.title, "多名警员倒地");
                multiple = true;
            }
            if !specific && effect["target"] == "threat" && values["label"] == "武装嫌犯" {
                if let Some(class) = values["weaponClass"].as_str() {
                    assert!(state.threat_tags.iter().any(|tag| tag == class));
                    assert!(!state.threat_tags.iter().any(|tag| tag == "武装嫌犯"));
                    specific = true;
                }
            }
            if !incident
                && rule == "dispatch: receiving new reports - could be our suspect"
                && values["state"] == "suspected"
            {
                if let Some(crime) = data["confirmed"]["parameters"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|param| {
                        param["slot_name"] == "a crime"
                            && param["value_basis"] == "verified_original_grammar_expansion"
                    })
                    .and_then(|param| param["value_zh"].as_str())
                {
                    assert_eq!(state.visual_headline, format!("疑似关联 · {crime}"));
                    incident = true;
                }
            }
        }
        if incident && multiple && specific && ordered {
            return;
        }
    }
    panic!("Missing dispatch fixtures: incident={incident}, multiple={multiple}, specific={specific}, ordered={ordered}");
}

#[test]
fn real_gamesub_db_benchmark_and_coverage() {
    let Ok(real_env) = std::env::var("LEONIDASUB_TEST_DB_DIR") else {
        eprintln!(
            "Skipping real_gamesub_db_benchmark_and_coverage: set LEONIDASUB_TEST_DB_DIR to run"
        );
        return;
    };
    let real_path = Path::new(&real_env);
    if !real_path.is_dir() {
        eprintln!("Skipping real_gamesub_db_benchmark_and_coverage: path not found");
        return;
    }

    let db = SubtitleDatabase::open(real_path, "zh-Hans").unwrap();
    println!(
        "REAL DB STATS: lang={} avail={:?} load_ms={} | music={}/{} | radio={}/{} | npc={}/{} | police_loaded={}",
        db.stats.active_language,
        db.stats.available_languages,
        db.stats.load_ms,
        db.stats.music_tracks,
        db.stats.music_cues,
        db.stats.radio_tracks,
        db.stats.radio_cues,
        db.stats.npc_tracks,
        db.stats.npc_cues,
        db.stats.police_loaded,
    );

    assert!(db.stats.music_tracks > 700);
    assert!(db.stats.radio_tracks > 5000);
    assert!(db.stats.npc_tracks > 35000);

    if db.stats.police_loaded {
        assert!(db.stats.police_tracks > 1_000_000);
        let distinct = db
            .police
            .resolve_officer(&db.npc, 0, [0, 0], 0xe00178be, Some(1950))
            .unwrap();
        assert_eq!(distinct.id, "audio_30a924000_000178be");
        assert!(db
            .police
            .resolve_officer(&db.npc, 0, [0, 0], 0x008ad557, Some(4633))
            .is_none());
        for (wave, ms, id) in [
            (0xe00178be, 1154, "audio_306966000_000178be"),
            (0x00006d02, 2067, "audio_306966000_00006d02"),
        ] {
            let container = 0xd373d29a;
            let voice = 0x1464f868;
            assert!(db
                .npc
                .resolve_speech_exact(container, voice, 0, wave, 0, 0)
                .is_none());
            let track = db
                .police
                .resolve_officer(&db.npc, container, [voice, 0], wave, Some(ms))
                .unwrap();
            assert_eq!(track.id, id);
            assert!(!track.cues.is_empty());
            assert!(db
                .police
                .resolve_officer(&db.npc, 0, [0, 0], wave, Some(ms))
                .is_none());
        }
        for (wave, ms, id) in [
            (0xa978ff02, 2940, "audio_68c21000_0978ff02"),
            (0x193af0ca, 5200, "audio_110ea000_193af0ca"),
            (0x193af0ca, 4380, "audio_1368a000_193af0ca"),
            (0x0d94db51, 3400, "audio_b57ce000_0d94db51_s00772"),
            (0x0d94db51, 5160, "audio_b57ce000_0d94db51_s00773"),
        ] {
            let track = db.police.resolve_dispatch(wave, Some(ms)).unwrap();
            assert_eq!(track.id, id);
            assert!(track.is_dispatch());
        }
        let (kind, tr) = db
            .police
            .resolve_u32(0x0001_94E5)
            .expect("real police wave lookup");
        assert_eq!(kind, "wave_hash");
        assert_eq!(tr.id, "audio_f2ee000_000194e5");
        assert!(!tr.cues.is_empty());
        assert!(tr.ui_annotation.is_some());

        let mut fsm = leonida_db::PoliceDispatchFsm::default();
        fsm.set_wanted_level(2);
        fsm.apply_annotation(
            tr.ui_annotation.as_deref().unwrap(),
            Some(&tr.cues[0].source),
            Some(&tr.cues[0].translated),
            tr.duration_sec,
        );
        let snap = fsm.snapshot();
        assert!(snap.visible);
        assert_eq!(snap.location_text, None);
        assert_eq!(snap.deployments.len(), 1);
        assert_eq!(snap.deployments[0].unit_label, "6-2-9");
        assert_eq!(snap.deployments[0].direction.as_deref(), Some("大鹅礁岛"));

        let (_, tr2) = db
            .police
            .resolve_u32(0x0003_EC4E)
            .expect("real police clothing lookup");
        fsm.apply_annotation(
            tr2.ui_annotation.as_deref().unwrap(),
            Some(&tr2.cues[0].source),
            Some(&tr2.cues[0].translated),
            tr2.duration_sec,
        );
        let snap2 = fsm.snapshot();
        assert_eq!(
            snap2.suspects[0].clothing.top.as_deref(),
            Some("棕色 · 开衫")
        );
        assert_eq!(snap2.suspects[0].clothing.top_color_hex, Some(0x7A4B2A));
    }

    // Measure 10,000 O(1) NPC lookups
    let t0 = Instant::now();
    let mut hits = 0usize;
    for track in db.npc.tracks.iter().take(10_000) {
        if db.npc.get_by_audio_id(&track.audio_id).is_some() {
            hits += 1;
        }
    }
    let lookup_us = t0.elapsed().as_micros();
    println!(
        "NPC 10k lookups: {} hits in {} us ({:.3} us/op)",
        hits,
        lookup_us,
        lookup_us as f64 / 10_000.0
    );
    assert_eq!(hits, 10_000);
}

#[test]
fn real_zh_hant_uses_the_available_pack_for_each_channel() {
    let Some(dir) = std::env::var_os("LEONIDASUB_TEST_DB_DIR") else {
        return;
    };
    let dir = Path::new(&dir);
    if !dir.join("music/subtitles.zh-Hant.sqlite").is_file()
        || !dir
            .join("police/unified.subtitles.zh-Hans.sqlite")
            .is_file()
    {
        return;
    }
    let db = SubtitleDatabase::open(dir, "zh-Hant").unwrap();
    eprintln!(
        "Channel languages {:?} ({} ms)",
        db.stats.channel_languages, db.stats.load_ms
    );
    assert_eq!(db.stats.channel_languages["music"], "zh-Hant");
    if !dir
        .join("police/unified.subtitles.zh-Hant.sqlite")
        .is_file()
    {
        assert_eq!(db.stats.channel_languages["police"], "zh-Hans");
    }
    assert!(db.stats.police_loaded);
    assert!(db.police.tracks.is_empty());
    assert!(!db
        .police
        .resolve_dispatch(0xa978ff02, Some(2940))
        .unwrap()
        .cues
        .is_empty());
}
