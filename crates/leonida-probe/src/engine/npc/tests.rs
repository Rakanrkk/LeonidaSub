use super::*;
use crate::anchors::ResolvedAnchors;
use crate::host::mock::LocalTestHost;
use std::path::PathBuf;

#[test]
fn npc_active_slot_after_four_waiting_slots_can_supply_voice() {
    let engine = LiveProbeEngine::new(ResolvedAnchors::default(), PathBuf::new());
    let mut active = vec![0u8; 0x2b0];
    let mut player = vec![0u8; 0xa48];
    player[0xa30..0xa34].copy_from_slice(&0x12345678u32.to_le_bytes());
    player[0xa38..0xa3c].copy_from_slice(&0xe1234567u32.to_le_bytes());
    active[0x1c8..0x1d0].copy_from_slice(&(player.as_ptr() as usize).to_le_bytes());
    active[0x214..0x218].copy_from_slice(&5u32.to_le_bytes());
    active[0x2ac] = 2;
    let entries = Box::new([0, 0, 0, 0, active.as_ptr() as usize]);
    let mut speech = [0u8; 0x60];
    speech[0x10..0x18].copy_from_slice(&(entries.as_ptr() as usize).to_le_bytes());
    speech[0x18..0x1c].copy_from_slice(&[5, 0, 5, 0]);
    speech[0x58] = 2;
    let info = engine.read_active_speech_info(&LocalTestHost::default(), speech.as_ptr() as usize);
    assert!(info.is_some());
}

fn index() -> SubtitleDatabase {
    let mut idx = NpcIndex::default();
    for (name, voice) in [("first", 0x1111_1111), ("second", 0x2222_2222)] {
        let i = idx.tracks.len();
        idx.tracks.push(leonida_db::NpcTrack {
            n: i as i64,
            audio_id: name.into(),
            title: name.into(),
            original_name: name.into(),
            duration_sec: 4.0,
            cue_start: idx.cues_pool.len() as u32,
            cue_len: 2,
        });
        for (a, b, suffix) in [(0.6, 1.0, "A"), (2.0, 3.5, "B")] {
            idx.cues_pool.push(SubtitleCue {
                start_sec: a,
                end_sec: b,
                source: format!("{name}-{suffix}"),
                translated: String::new(),
                speaker: None,
            });
        }
        idx.by_voice_stream.insert((voice, 0x1234567), i);
        idx.by_container_stream.insert((voice, 0x1234567), i);
        idx.by_voice_ctx_var.insert((voice, 0x3456789a, 1), i);
    }
    SubtitleDatabase {
        npc: idx,
        ..Default::default()
    }
}

#[test]
fn nearby_ped_result_reads_game_array_and_excludes_player() {
    let player = Ped { a: 1, b: 2 };
    let nearby = Ped { a: 3, b: 4 };
    let mut array = Box::new([0_u8; 0x28 + 3 * std::mem::size_of::<Ped>()]);
    array[0x10..0x18].copy_from_slice(&3_u64.to_le_bytes());
    for (i, ped) in [player, nearby, Ped::NONE].into_iter().enumerate() {
        let start = 0x28 + i * std::mem::size_of::<Ped>();
        let bytes = unsafe {
            std::slice::from_raw_parts(
                std::ptr::addr_of!(ped).cast::<u8>(),
                std::mem::size_of::<Ped>(),
            )
        };
        array[start..start + bytes.len()].copy_from_slice(bytes);
    }
    assert_eq!(
        decode_nearby_peds(&LocalTestHost::default(), array.as_ptr() as usize, player),
        vec![nearby]
    );

    assert!(decode_nearby_peds(&LocalTestHost::default(), 1, player).is_empty());
    assert!(
        decode_nearby_peds(&LocalTestHost::default(), 0xFFFF_8000_0000_0000, player).is_empty()
    );
    assert!(decode_nearby_peds(
        &LocalTestHost::default(),
        (array.as_ptr() as usize) + 1,
        player
    )
    .is_empty());

    array[0x10..0x18].copy_from_slice(&(u64::MAX).to_le_bytes());
    assert!(
        decode_nearby_peds(&LocalTestHost::default(), array.as_ptr() as usize, player).is_empty()
    );
}

#[test]
fn viewport_clipping_and_entity_id_folding() {
    assert!(in_viewport(0.5, 0.5));
    assert!(in_viewport(-0.05, 1.05));
    assert!(!in_viewport(-0.06, 0.5));
    assert!(!in_viewport(0.5, 1.06));
    assert!(!in_viewport(f32::NAN, 0.5));

    assert_ne!(fold_entity_id(0x0000_0001_0000_0001), 0);
    assert_ne!(
        fold_entity_id(0x0000_0100_1234_5678),
        fold_entity_id(0x0000_0200_1234_5678)
    );
}

fn speaker() -> Speaker {
    Speaker {
        source: Source {
            audio_id: 123,
            speech: 0,
            ped: None,
        },
        playback: None,
        seen: true,
    }
}

fn speech() -> Speech {
    Speech {
        id: Instance {
            active: 1,
            player: 2,
            handle: 3,
            sound: None,
        },
        keys: Keys {
            voice0: 0x1111_1111,
            wave: 0xc1234567,
            context: 0x3456_789a,
            take: 1,
            ..Default::default()
        },
        elapsed_ms: None,
    }
}

fn line<'a>(speaker: &'a Speaker, index: &'a SubtitleDatabase, now: Instant) -> Option<&'a str> {
    speaker.cue(&index.npc, now).map(|cue| cue.source.as_str())
}

#[test]
fn leading_silence_gaps_and_boundaries_follow_the_clock() {
    let idx = index();
    let mut cache = LookupCache::default();
    let mut sp = speaker();
    let mut say = speech();
    let now = Instant::now();
    sp.update(say, &idx, &mut cache, now, |hit| {
        assert!(matches!(hit, Some(Track::Npc("voice+stream", 0))))
    });
    for (millis, expected) in [
        (0, None),
        (300, None),
        (599, None),
        (600, Some("first-A")),
        (1000, None),
        (1999, None),
        (2000, Some("first-B")),
        (3500, None),
    ] {
        assert_eq!(
            line(&sp, &idx, now + Duration::from_millis(millis)),
            expected
        );
    }
    say.id.sound = Some(11);
    for (ms, expected) in [
        (0, None),
        (670, Some("first-A")),
        (1700, None),
        (2400, Some("first-B")),
        (0, None),
    ] {
        say.elapsed_ms = Some(ms);
        sp.update(say, &idx, &mut cache, now, |_| panic!("same lookup"));
        assert_eq!(line(&sp, &idx, now), expected);
    }
}

#[test]
fn changing_keys_retry_negative_results_and_reused_slots_restart_the_clock() {
    let idx = index();
    let mut cache = LookupCache::default();
    let mut sp = speaker();
    let mut say = speech();
    say.keys.voice0 = 0;
    let t = Instant::now();
    sp.update(say, &idx, &mut cache, t, |hit| assert!(hit.is_none()));
    let later = t + Duration::from_millis(750);
    sp.update(say, &idx, &mut cache, later, |_| panic!("cached miss"));
    say.keys.voice1 = 0x1111_1111;
    sp.update(say, &idx, &mut cache, later, |hit| {
        assert!(matches!(hit, Some(Track::Npc("voice+stream", 0))))
    });
    assert_eq!(line(&sp, &idx, later), Some("first-A"));
    say.keys.voice1 = 0;
    sp.update(say, &idx, &mut cache, later, |hit| assert!(hit.is_none()));
    say.keys.container = 0x2222_2222;
    say.elapsed_ms = Some(2220);
    sp.update(say, &idx, &mut cache, later, |hit| {
        assert!(matches!(hit, Some(Track::Npc("container+stream", 1))))
    });
    assert_eq!(line(&sp, &idx, later), Some("second-B"));
    say.elapsed_ms = None;
    say.id.handle += 1;
    sp.update(say, &idx, &mut cache, later, |hit| assert!(hit.is_some()));
    assert_eq!(line(&sp, &idx, later), None);
    assert_eq!(
        line(&sp, &idx, later + Duration::from_millis(640)),
        Some("second-A")
    );
    say.id.sound = Some(123);
    sp.update(say, &idx, &mut cache, later, |_| panic!("same handle"));
    say.id.sound = Some(124);
    let next = later + Duration::from_millis(700);
    sp.update(say, &idx, &mut cache, next, |hit| assert!(hit.is_some()));
    assert_eq!(line(&sp, &idx, next), None);
}

#[test]
fn officer_fallback_needs_live_audio_and_never_replaces_an_exact_npc() {
    let mut db = index();
    let mut sp = speaker();
    let mut cache = LookupCache::default();
    let now = Instant::now();
    let mut say = speech();
    let stream = say.keys.wave & 0x1fff_ffff;
    db.police.loaded = true;
    db.police.by_stream_id.insert(stream, 0);
    db.police.tracks.push(PoliceTrack {
        n: 1,
        title: String::new(),
        id: format!("audio_1000_{stream:08x}"),
        duration_sec: 2.2,
        cues: vec![SubtitleCue {
            source: "Officer".into(),
            translated: String::new(),
            speaker: None,
            start_sec: 0.0,
            end_sec: 2.2,
        }],
        ui_annotation: Some(
            r#"{"category":"police_radio","ui_annotation":{"speaker_role":"officer"}}"#.into(),
        ),
    });
    say.keys.duration_ms = Some(2200);
    say.elapsed_ms = Some(710);
    sp.update(say, &db, &mut cache, now, |hit| {
        assert!(matches!(hit, Some(Track::Npc(_, 0))))
    });
    assert_eq!(line(&sp, &db, now), Some("first-A"));
    say.keys.voice0 = 0;
    for duration in [None, Some(1600)] {
        say.keys.duration_ms = duration;
        sp.update(say, &db, &mut cache, now, |hit| assert!(hit.is_none()));
        assert_eq!(line(&sp, &db, now), None);
    }
    say.keys.duration_ms = Some(2200);
    for (elapsed, expected) in [
        (None, None),
        (Some(0), None),
        (Some(1), Some("Officer")),
        (Some(2199), Some("Officer")),
        (Some(2200), None),
    ] {
        say.elapsed_ms = elapsed;
        sp.update(say, &db, &mut cache, now, |hit| {
            assert!(matches!(hit, Some(Track::Officer(_))))
        });
        assert_eq!(line(&sp, &db, now), expected);
    }
    say.keys.duration_ms = Some(1600);
    say.elapsed_ms = Some(10);
    sp.update(say, &db, &mut cache, now, |hit| assert!(hit.is_none()));
    assert_eq!(line(&sp, &db, now), None);
}

#[test]
fn scanner_claims_registered_speech_even_when_captions_are_filtered() {
    let mut scanner = vec![0u8; 0x5428];
    let mut active = vec![0u8; 0x2b0];
    let mut player = vec![0u8; 0xa48];
    let mut entries = [[active.as_ptr() as usize, 0, 0]];
    put(&mut scanner, 0x53a0, 1u32.to_le_bytes());
    put(&mut scanner, 0x53a4, 1u32.to_le_bytes());
    put(
        &mut scanner,
        0x53a8,
        (entries.as_ptr() as usize).to_le_bytes(),
    );
    put(&mut player, 0x1c8, 88u64.to_le_bytes());
    put(&mut player, 0xa30, 0x11111111u32.to_le_bytes());
    put(&mut player, 0xa38, 0xc1234567u32.to_le_bytes());
    put(&mut active, 0x1c8, (player.as_ptr() as usize).to_le_bytes());
    put(&mut active, 0x214, 5u32.to_le_bytes());
    active[0x2ac] = 2;
    let p = active.as_ptr() as usize;
    let db = index();
    use leonida_core::PoliceCaptionTrigger::*;
    for (mode, trigger) in [
        (ChannelDisplayMode::Off, Always),
        (ChannelDisplayMode::TargetOnly, WantedOnly),
        (ChannelDisplayMode::TargetOnly, Always),
        (ChannelDisplayMode::TargetOnly, Auto),
    ] {
        let mut engine = LiveProbeEngine::new(
            ResolvedAnchors {
                g_police_scanner: Some(scanner.as_ptr() as usize),
                ..Default::default()
            },
            PathBuf::new(),
        );
        let mut cfg = LeonidaConfig::default();
        cfg.police.display = mode;
        cfg.police.caption_trigger = trigger;
        cfg.npc.display = ChannelDisplayMode::TargetOnly;
        assert!(engine.read_speech(&LocalTestHost::default(), p).is_some());
        engine.poll_police_scanner(
            &LocalTestHost::default(),
            Ped::NONE,
            Some(&db),
            &cfg,
            &mut HudSnapshot::default(),
            0.08,
            false,
        );
        assert!(engine.read_speech(&LocalTestHost::default(), p).is_none());
        put(&mut player, 0x1c8, 89u64.to_le_bytes());
        assert!(engine.read_speech(&LocalTestHost::default(), p).is_some());
        put(&mut player, 0x1c8, 88u64.to_le_bytes());
    }
    std::hint::black_box(&mut entries);
}

#[test]
fn no_active_channel_or_no_database_drops_all_speakers() {
    let mut engine = LiveProbeEngine::new(Default::default(), PathBuf::new());
    let db = index();
    let mut cfg = LeonidaConfig::default();
    let mut snapshot = HudSnapshot::default();
    for (mode, max_speakers, db) in [
        (ChannelDisplayMode::Off, 1, Some(&db)),
        (ChannelDisplayMode::TargetOnly, 0, Some(&db)),
        (ChannelDisplayMode::TargetOnly, 1, None),
    ] {
        engine.npc.remember(77, speaker().source);
        engine.npc.last_player_pos = Some(ScrVector3::new(1.0, 1.0, 1.0));
        cfg.npc.display = mode;
        cfg.npc.max_simultaneous = max_speakers;
        engine.poll_ped_speech(
            &LocalTestHost::default(),
            Ped::NONE,
            db,
            &cfg,
            &mut snapshot,
            true,
            false,
        );
        assert!(engine.npc.speakers.is_empty() && engine.npc.last_player_pos.is_none());
        assert!(snapshot.overhead_captions.is_empty());
    }
}

#[test]
fn database_switch_keeps_runtime_identity_but_forgets_all_tracks() {
    let anchors = ResolvedAnchors {
        game_base: 42,
        ..Default::default()
    };
    let mut engine = LiveProbeEngine::new(anchors, PathBuf::new());
    let start = engine.logger.start;
    engine.npc.remember(123, speaker().source);
    engine.active_music = Some((100, "music".into()));
    engine.active_radio = Some((200, "radio".into()));
    engine.last_wanted_level = 4;
    engine.last_slow_poll = Some(Instant::now());
    engine.db_was_ready = true;
    engine.reset_for_database();
    assert_eq!(engine.anchors.game_base, 42);
    assert_eq!(engine.logger.start, start);
    assert!(engine.npc.speakers.is_empty());
    assert!(engine.active_music.is_none() && engine.active_radio.is_none());
    assert_eq!(engine.last_wanted_level, 0);
    assert!(engine.last_slow_poll.is_none() && !engine.db_was_ready);
}

fn put<const N: usize>(buf: &mut [u8], offset: usize, value: [u8; N]) {
    buf[offset..offset + N].copy_from_slice(&value);
}

#[test]
fn only_matching_live_sound_slots_supply_the_clock() {
    let mut player = vec![0u8; 0xa48];
    let mut active = vec![0u8; 0x2b0];
    let mut bucket = vec![0u8; 0x8ad0];
    let mut sound = vec![0u8; 0x260];
    let mut request = [0x01234567u32, 0, 0x00001436];
    let table = [0x130u32, 12, 1];
    let root = bucket.as_ptr() as usize;
    let anchors = ResolvedAnchors {
        g_sound_slot_stride: Some(table.as_ptr() as usize),
        g_sound_pool_buckets_slot: Some((&root as *const usize) as usize),
        vt_speech_sound: Some(0x12345678),
        ..Default::default()
    };
    let engine = LiveProbeEngine::new(anchors, PathBuf::new());
    put(&mut bucket, 0x8aa8, 1u16.to_le_bytes());
    put(&mut bucket, 0x8aae, 1u16.to_le_bytes());
    put(&mut bucket, 0x8ab8, (sound.as_ptr() as usize).to_le_bytes());
    put(
        &mut bucket,
        0x8ac0,
        (request.as_ptr() as usize).to_le_bytes(),
    );
    put(&mut bucket, 0x6208, 88u32.to_le_bytes());
    put(&mut sound, 0, 0x12345678usize.to_le_bytes());
    put(&mut sound, 0x114, 710u32.to_le_bytes());
    put(&mut sound, 0x118, 3600u32.to_le_bytes());
    sound[0xfe] = 2;
    put(&mut player, 0x1c8, 88u64.to_le_bytes());
    put(&mut player, 0xa30, 0x11111111u32.to_le_bytes());
    put(&mut player, 0xa38, 0xc1234567u32.to_le_bytes());
    put(&mut active, 0x1c8, (player.as_ptr() as usize).to_le_bytes());
    put(&mut active, 0x214, 5u32.to_le_bytes());
    active[0x2ac] = 2;
    let p = active.as_ptr() as usize;
    let clip = engine.read_speech(&LocalTestHost::default(), p).unwrap();
    assert_eq!(clip.keys.container, 0x1436);
    assert_eq!(clip.elapsed_ms, Some(710));
    let idx = index();
    let mut cache = LookupCache::default();
    let mut sp = speaker();
    let now = Instant::now();
    sp.update(clip, &idx, &mut cache, now, |hit| {
        assert!(matches!(hit, Some(Track::Npc("voice+stream", 0))))
    });
    assert_eq!(line(&sp, &idx, now), Some("first-A"));
    request[0] = 0x8765_4321;
    assert!(engine.read_speech(&LocalTestHost::default(), p).is_none());
    request[0] = 0xe1234567;
    put(&mut bucket, 0x6208, 89u32.to_le_bytes());
    assert_eq!(
        engine
            .read_speech(&LocalTestHost::default(), p)
            .unwrap()
            .elapsed_ms,
        None
    );
    put(&mut player, 0x1c8, 89u64.to_le_bytes());
    put(&mut sound, 0x114, 0u32.to_le_bytes());
    let replay = engine.read_speech(&LocalTestHost::default(), p).unwrap();
    assert_ne!(replay.id, clip.id);
    sp.update(replay, &idx, &mut cache, now, |hit| assert!(hit.is_some()));
    assert_eq!(line(&sp, &idx, now), None);
    put(&mut bucket, 0x8aa8, 2u16.to_le_bytes());
    put(&mut bucket, 0x620c, 90u32.to_le_bytes());
    let secondary = (1u64 << 32) | 90;
    put(&mut player, 8, secondary.to_le_bytes());
    sound.copy_within(0..0x130, 0x130);
    put(&mut sound, 0x130 + 0x114, 850u32.to_le_bytes());
    for stalled in [0u32, 3600, u32::MAX] {
        put(&mut sound, 0x114, stalled.to_le_bytes());
        let current = engine.read_speech(&LocalTestHost::default(), p).unwrap();
        assert_eq!(current.id.handle, secondary);
        assert_eq!(current.elapsed_ms, Some(850));
        assert_eq!(current.keys.duration_ms, Some(3600));
    }
    active[0x214] = 6;
    assert!(engine.read_speech(&LocalTestHost::default(), p).is_none());
    std::hint::black_box(request);
}

#[test]
fn lookup_cache_stores_positive_and_negative_results_with_bounded_capacity() {
    let idx = index();
    let mut cache = LookupCache::default();
    let hit_key = speech().keys;
    let miss_key = Keys {
        wave: 0xDEAD_BEEF,
        ..Default::default()
    };

    assert!(matches!(
        cache.resolve(hit_key, &idx),
        Some(Track::Npc("voice+stream", 0))
    ));
    assert!(cache.resolve(miss_key, &idx).is_none());
    assert_eq!(cache.entries.len(), 2);

    let empty = SubtitleDatabase::default();
    assert!(matches!(
        cache.resolve(hit_key, &empty),
        Some(Track::Npc("voice+stream", 0))
    ));
    assert!(cache.resolve(miss_key, &empty).is_none());

    for i in 0..MAX_LOOKUP_CACHE_ENTRIES {
        let k = Keys {
            wave: (i as u32) + 1,
            ..Default::default()
        };
        cache.resolve(k, &empty);
    }
    assert!(cache.entries.len() <= MAX_LOOKUP_CACHE_ENTRIES);
}

#[test]
fn los_cache_respects_ttl_and_clear() {
    let mut state = NpcState::default();
    let t0 = Instant::now();
    state.record_los(0x1000, true, t0);
    state.record_los(0x2000, false, t0);

    assert_eq!(state.cached_los(0x1000, t0), Some(true));
    assert_eq!(state.cached_los(0x2000, t0), Some(false));
    assert_eq!(state.cached_los(0x1000, t0 + LOS_CACHE_TTL), None);

    state.clear();
    assert_eq!(state.cached_los(0x1000, t0), None);
}
