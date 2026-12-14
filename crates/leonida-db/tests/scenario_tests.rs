use leonida_core::{PoliceLayoutConfig, PoliceVisualState, SubtitleCue};
use leonida_db::{NpcIndex, NpcTrack, PoliceDispatchFsm};

fn build_test_npc_index() -> NpcIndex {
    let mut idx = NpcIndex::default();
    let cues = vec![
        SubtitleCue {
            start_sec: 1.0,
            end_sec: 3.0,
            source: "Watch where you're going!".to_string(),
            translated: "看着点路！".to_string(),
            speaker: Some("Pedestrian".to_string()),
        },
        SubtitleCue {
            start_sec: 4.5,
            end_sec: 7.0,
            source: "Crazy driver!".to_string(),
            translated: "疯子司机！".to_string(),
            speaker: Some("Pedestrian".to_string()),
        },
    ];
    idx.cues_pool.extend(cues);

    let track = NpcTrack {
        n: 1,
        audio_id: "npc_ped_001".to_string(),
        title: "Pedestrian Angry".to_string(),
        original_name: "PED_ANGRY_01".to_string(),
        duration_sec: 8.0,
        cue_start: 0,
        cue_len: 2,
    };
    idx.tracks.push(track);
    idx.by_container_hash.insert(0xAABB_CCDD, 0);
    idx.by_stream_id.insert(0x1122_3344, 0);
    idx.by_container_stream
        .insert((0xAABB_CCDD, 0x1122_3344), 0);
    idx.by_voice_ctx_var
        .insert((0x5555_6666, 0x7777_8888, 1), 0);
    idx
}

#[test]
fn npc_multi_cue_progression_and_noisy_small_int_isolation() {
    let idx = build_test_npc_index();
    let track = &idx.tracks[0];

    // Lead-in before cue 0
    assert!(idx.cue_at(track, 0.5).is_none());
    // Cue 0 active
    let c0 = idx.cue_at(track, 1.5).expect("cue 0 should be active");
    assert_eq!(c0.source, "Watch where you're going!");
    // Inter-cue gap
    assert!(idx.cue_at(track, 3.8).is_none());
    // Cue 1 active
    let c1 = idx.cue_at(track, 5.2).expect("cue 1 should be active");
    assert_eq!(c1.source, "Crazy driver!");
    // Post-duration expiry
    assert!(idx.cue_at(track, 7.5).is_none());

    // Noisy small integers (1, 2, 3) in memory words must NOT falsely override exact (container_hash, stream_id)
    let words = [1u32, 2, 3, 0xAABB_CCDD, 0x1122_3344];
    let resolved = idx
        .resolve_exact_from_words(&words, 0, 0)
        .expect("exact container+stream should resolve");
    assert_eq!(resolved.0, "container+stream");
    assert_eq!(resolved.1, 0);

    // Noisy small integers alone without matching voice/ctx must NOT resolve anything
    let noise_only = [1u32, 2, 3, 0, 0xFFFF_FFFF];
    assert!(idx.resolve_exact_from_words(&noise_only, 0, 0).is_none());
}

#[test]
fn npc_resolve_speech_exact_distinguishes_sequential_takes_without_wrong_fallback() {
    let mut idx = NpcIndex::default();
    let voice = 0x1555_1234;
    let ctx = 0x2666_5678;
    let ch = 0x3777_3456;
    for (i, (sid, name)) in [
        (0x0512_88F6u32, "ambient_01"),
        (0x168D_EBEDu32, "ambient_02"),
        (0x03DF_C691u32, "ambient_03"),
    ]
    .into_iter()
    .enumerate()
    {
        idx.tracks.push(NpcTrack {
            n: i as i64 + 1,
            audio_id: format!("sample_{sid:08x}"),
            title: name.to_string(),
            original_name: name.to_string(),
            duration_sec: 4.0,
            cue_start: 0,
            cue_len: 0,
        });
        idx.by_container_stream.insert((ch, sid), i);
        idx.by_voice_stream.insert((voice, sid), i);
        idx.by_voice_ctx_var.insert((voice, ctx, (i + 1) as u16), i);
        idx.by_voice_context.entry((voice, ctx)).or_insert(2); // intentionally points at _03
    }

    // 1. Exact (container_hash, 32-bit wave_hash masked to 29-bit) -> take _01
    let r1 = idx
        .resolve_speech_exact(ch, voice, 0, 0xC512_88F6, ctx, 1)
        .expect("take 01 must match");
    assert_eq!(r1.0, "container+stream");
    assert_eq!(r1.1, 0);

    // 2. Exact (voice_hash, wave_hash) without container_hash -> take _02
    let r2 = idx
        .resolve_speech_exact(0, voice, 0, 0xD68D_EBED, ctx, 2)
        .expect("take 02 must match");
    assert_eq!(r2.0, "voice+stream");
    assert_eq!(r2.1, 1);

    // 3. Exact (voice_hash, ctx_hash, variation) -> take _03
    let r3 = idx
        .resolve_speech_exact(0, voice, 0, 0, ctx, 3)
        .expect("take 03 must match");
    assert_eq!(r3.0, "voice+ctx+var");
    assert_eq!(r3.1, 2);

    // 4. Unindexed variation _09 must return None (NEVER fall back to wrong take _03!)
    assert!(idx.resolve_speech_exact(0, voice, 0, 0, ctx, 9).is_none());
    idx.by_voice_hash.insert(voice, 0);
    assert!(idx
        .resolve_exact_from_words_with_var(&[voice], ctx, 0, Some(9))
        .is_none());
}

#[test]
fn npc_wave_disagreement_cannot_replay_an_older_take() {
    let mut idx = build_test_npc_index();
    let voice = 0x5555_6666;
    let ctx = 0x7777_8888;
    assert!(idx
        .resolve_speech_exact(0x1436, voice, 0, 0xabcd_0001, ctx, 1)
        .is_none());
    idx.by_voice_ctx_var.insert((voice, ctx, 301), 0);
    assert!(idx.resolve_speech_exact(0, voice, 0, 0, ctx, 301).is_some());
    assert!(idx
        .resolve_speech_exact(0, voice, 0, 0, ctx, 65537)
        .is_none());
}

#[test]
fn npc_database_rejects_colliding_tracks_and_reads_explicit_take() {
    let root = std::env::temp_dir().join(format!("leonida_npc_collision_{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let db = rusqlite::Connection::open(root.join("tracks.sqlite")).unwrap();
    db.execute_batch(
        r#"CREATE TABLE tracks (n INTEGER, id TEXT, title TEXT, duration REAL, info TEXT);
        INSERT INTO tracks VALUES
            (1,'first','',1,'{"original_name":"first_01","bank":"111","stream_id":"01234567","voice_hashes":["11111111"],"container_hash":"22222222","context_hash":"33333333"}'),
            (2,'second','',1,'{"original_name":"second_01","bank":"222","stream_id":"01234567","voice_hashes":["11111111"],"container_hash":"22222222","context_hash":"33333333"}'),
            (3,'third','',1,'{"original_name":"variant","stream_id":"12345678","voice_hashes":["11111111"],"context_hash":"33333333","take":4}');"#,
    ).unwrap();
    drop(db);
    let idx = NpcIndex::load(&root, "zh-Hans").unwrap();
    std::fs::remove_file(root.join("tracks.sqlite")).unwrap();
    std::fs::remove_dir(root).unwrap();
    let voice = 0x1111_1111;
    let ctx = 0x3333_3333;
    assert!(idx
        .resolve_speech_exact(0x2222_2222, voice, 0, 0x8123_4567, ctx, 1)
        .is_none());
    assert!(idx.resolve_speech_exact(0, voice, 0, 0, ctx, 1).is_none());
    assert!(idx.resolve_exact_from_words(&[voice], ctx, 0).is_none());
    assert_eq!(
        idx.resolve_speech_exact(0, voice, 0, 0, ctx, 4)
            .unwrap()
            .2
            .audio_id,
        "third"
    );
    assert_eq!(
        idx.resolve_speech_exact(0, voice, 0, 0x9234_5678, 0, 0)
            .unwrap()
            .2
            .audio_id,
        "third"
    );
}

#[test]
fn npc_real_lookup_distinguishes_streams_from_unindexed_speech() {
    let Some(root) = std::env::var_os("LEONIDASUB_TEST_DB_DIR") else {
        return;
    };
    let idx = NpcIndex::load(&std::path::Path::new(&root).join("npc"), "zh-Hans").unwrap();
    let started = std::time::Instant::now();
    for (&(voice, stream), &i) in &idx.by_voice_stream {
        assert_eq!(
            idx.resolve_speech_exact(0, voice, 0, stream | 0xe000_0000, 0, 0)
                .map(|t| t.1),
            Some(i)
        );
    }
    for (&(container, stream), &i) in &idx.by_container_stream {
        assert_eq!(
            idx.resolve_speech_exact(container, 0, 0, stream | 0x8000_0000, 0, 0)
                .map(|t| t.1),
            Some(i)
        );
    }
    eprintln!(
        "{} NPC voice and container lookups in {:?}",
        idx.by_voice_stream.len() + idx.by_container_stream.len(),
        started.elapsed()
    );
    for track in &idx.tracks {
        for cue in idx.track_cues(track) {
            assert!(std::ptr::eq(idx.cue_at(track, cue.start_sec).unwrap(), cue));
            assert!(!idx
                .cue_at(track, cue.end_sec)
                .is_some_and(|c| std::ptr::eq(c, cue)));
        }
    }
    for (voice, wave, expected) in [
        (0x2c62_e49b, 0xa44d_2338, "audio_3bfeac000_044d2338"),
        (0x64ae_229c, 0x6d4e_135b, "audio_41afc0000_0d4e135b"),
    ] {
        let (_, _, track) = idx.resolve_speech_exact(0, voice, 0, wave, 0, 0).unwrap();
        assert_eq!(track.audio_id, expected);
    }
    let (_, _, track) = idx
        .resolve_speech_exact(0, 0x5a6c_098e, 0, 0, 0x94bf_efde, 1)
        .unwrap();
    assert_eq!(track.audio_id, "audio_36d45e000_0408719a");
    assert!(idx.cue_at(track, 0.0).is_none());
    assert!(idx.cue_at(track, 0.15).is_some());
    assert!(idx
        .resolve_speech_exact(0x1436, 0x1472_cd9f, 0, 0x3563_6454, 0x5406_0c58, 1)
        .is_none());
}

#[test]
fn npc_diagnostic_can_find_exact_evidence_after_noisy_candidates() {
    let mut idx = build_test_npc_index();
    let mut words = Vec::new();
    for i in 1..=10 {
        let container = 0xaaaa_0000 + i;
        let stream = 0x1555_0000 + i;
        idx.by_container_hash.insert(container, 0);
        idx.by_stream_id.insert(stream, 0);
        words.extend([container, stream]);
    }
    words.extend([0xaabb_ccdd, 0xd122_3344]);
    assert_eq!(
        idx.resolve_exact_from_words(&words, 0, 0).map(|x| x.1),
        Some(0)
    );
}

#[test]
fn npc_does_not_choose_between_conflicting_active_speakers() {
    let mut idx = build_test_npc_index();
    let mut other = idx.tracks[0].clone();
    other.audio_id = "other".into();
    idx.tracks.push(other);
    idx.by_voice_stream.insert((0x5555_6666, 0x1122_3344), 0);
    idx.by_voice_stream.insert((0x9999_aaaa, 0x1122_3344), 1);
    idx.by_voice_ctx_var
        .insert((0x9999_aaaa, 0x7777_8888, 1), 1);
    assert!(idx
        .resolve_speech_exact(0, 0x5555_6666, 0x9999_aaaa, 0x1122_3344, 0, 0)
        .is_none());
    assert!(idx
        .resolve_speech_exact(0, 0x5555_6666, 0x9999_aaaa, 0, 0x7777_8888, 1)
        .is_none());
}

#[test]
fn police_fsm_full_chase_escalation_and_instant_wipe() {
    let mut fsm = PoliceDispatchFsm::new(PoliceLayoutConfig::default());

    // 1. 1-star sight
    fsm.set_wanted_level(1);
    fsm.apply_annotation(
        r#"{"visual":{"state":"confirmed","headline":"Suspect spotted"},"location":"Ocean Drive"}"#,
        Some("Suspect spotted on Ocean Drive!"),
        Some("在海洋大道发现嫌疑人！"),
        4.0,
    );
    let s1 = fsm.snapshot();
    assert_eq!(s1.wanted_level, 1);
    assert_eq!(s1.visual_state, PoliceVisualState::VisualConfirmed);
    assert_eq!(s1.location_text.as_deref(), Some("Ocean Drive"));

    // 2. 2-star multi-report escalation with clothing swatches + deployments (via real effects + legacy format)
    fsm.set_wanted_level(2);
    fsm.apply_annotation(
        r#"{
            "effects": [
                {"target": "clothing", "op": "set", "values": {"parts": {
                    "top": {"description": "红色夹克", "colorKey": "red"},
                    "bottom": {"description": "蓝色牛仔", "colorKey": "blue"}
                }}},
                {"target": "deployment", "op": "set", "values": {"unit": "SWAT 12", "stage": "en_route", "direction": "北"}}
            ]
        }"#,
        None,
        None,
        0.0,
    );
    let s2 = fsm.snapshot();
    assert_eq!(s2.wanted_level, 2);
    assert_eq!(s2.suspects.len(), 1);
    assert_eq!(s2.suspects[0].clothing.top.as_deref(), Some("红色夹克"));
    assert_eq!(s2.suspects[0].clothing.top_color_hex, Some(0xC83A3A));
    assert_eq!(s2.suspects[0].clothing.bottom.as_deref(), Some("蓝色牛仔"));
    assert_eq!(s2.suspects[0].clothing.bottom_color_hex, Some(0x3B6EA5));
    assert_eq!(s2.deployments.len(), 1);

    // 3. Visual lost
    fsm.apply_annotation(
        r#"{"visual":{"state":"lost","headline":"Visual lost"}}"#,
        None,
        None,
        0.0,
    );
    let s3 = fsm.snapshot();
    assert_eq!(s3.visual_state, PoliceVisualState::VisualLost);

    // 4. Major event
    fsm.apply_annotation(
        r#"{"major_event":{"title":"ROADBLOCK AHEAD","detail":"Units setting up perimeter"}}"#,
        None,
        None,
        0.0,
    );
    let s4 = fsm.snapshot();
    assert!(s4.major_event.visible);
    assert_eq!(s4.major_event.title, "ROADBLOCK AHEAD");

    // 5. Instant wanted=0 complete wipe!
    fsm.set_wanted_level(0);
    let s5 = fsm.snapshot();
    assert_eq!(s5.wanted_level, 0);
    assert_eq!(s5.visual_state, PoliceVisualState::None);
    assert!(s5.location_text.is_none());
    assert!(s5.suspects.is_empty());
    assert!(s5.deployments.is_empty());
    assert!(!s5.major_event.visible);
}
