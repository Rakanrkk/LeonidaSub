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
    idx.by_container_stream.insert((0xAABB_CCDD, 0x1122_3344), 0);
    idx.by_voice_ctx_var.insert((0x5555_6666, 0x7777_8888, 1), 0);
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
