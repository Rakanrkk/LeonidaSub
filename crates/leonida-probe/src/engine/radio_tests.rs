use super::*;
use crate::host::mock::LocalTestHost;
use leonida_core::snapshot::SubtitleCue;
use leonida_db::{MusicTrack, RadioTrack};

const MUSIC: u32 = 0x3012_3456;
const TALK: u32 = 0x0777_5555;
const MANAGER: usize = 0x100;
const ENTITY: usize = 0x1100;
const STATION: usize = 0x1500;
const SLOT: usize = 0x1900;
const ENTRY: usize = 0x1d00;
const STREAM: usize = 0x1e00;
const PLAYER: usize = 0x1f00;
const WAVE: usize = 0x2000;
const CLOCK: usize = 0x2100;
const NOW: usize = CLOCK + 0x1660 + 0x3030;

#[repr(align(8))]
struct Memory([u8; 0x7000]);

impl Memory {
    fn put<const N: usize>(&mut self, offset: usize, value: [u8; N]) {
        self.0[offset..offset + N].copy_from_slice(&value);
    }
}

struct Radio {
    memory: Box<Memory>,
    engine: LiveProbeEngine,
    cfg: LeonidaConfig,
    db: SubtitleDatabase,
}

impl Radio {
    fn new() -> Self {
        let mut memory = Box::new(Memory([0; 0x7000]));
        let base = memory.0.as_ptr() as usize;
        for (offset, target) in [
            (0, MANAGER),
            (8, CLOCK),
            (MANAGER + 0x0f90, ENTITY),
            (MANAGER + 0x40, STATION),
            (ENTITY + 0x1c0, STATION),
            (STATION + 0x20, SLOT),
            (SLOT + 0x78, CLOCK),
            (SLOT + 0x2f8, ENTRY),
            (SLOT + 0x318, STREAM),
            (STREAM + 0x48, PLAYER),
            (PLAYER + 0xc0, WAVE),
        ] {
            memory.put(offset, (base + target).to_le_bytes());
        }
        memory.put(MANAGER + 0x840, 1u32.to_le_bytes());
        memory.put(ENTITY + 0x38c, 1u32.to_le_bytes());
        memory.0[ENTITY + 0x3d7] = 1;
        memory.put(STATION + 0x398, 10f64.to_le_bytes());
        memory.put(SLOT + 0x80, 10f64.to_le_bytes());
        memory.put(SLOT + 0x94, 2u32.to_le_bytes());
        memory.put(SLOT + 0x350, 60f64.to_le_bytes());
        memory.0[CLOCK + 0x1660 + 0x3490] = 1;
        memory.put(NOW, 11f64.to_le_bytes());
        let anchors = ResolvedAnchors {
            g_radio_manager_slot: Some(base),
            g_radio_clock_mgr_slot: Some(base + 8),
            ..Default::default()
        };
        let mut db = SubtitleDatabase::default();
        let cue = SubtitleCue {
            start_sec: 0.0,
            end_sec: 60.0,
            source: "Coast".into(),
            translated: "海岸".into(),
            speaker: None,
        };
        db.music.by_game_recording_hash.insert(MUSIC, 0);
        db.music.tracks.push(MusicTrack {
            n: 1,
            id: "music".into(),
            title: "Song".into(),
            artists: String::new(),
            duration_sec: 60.0,
            cues: vec![cue.clone()],
        });
        db.radio.by_stream_id.insert(TALK, 0);
        db.radio.tracks.push(RadioTrack {
            n: 2,
            id: "radio".into(),
            title: "News".into(),
            program_name: "News".into(),
            station_name: String::new(),
            is_station_specific: false,
            duration_sec: 60.0,
            cues: vec![cue],
        });
        Self {
            memory,
            engine: LiveProbeEngine::new(anchors, PathBuf::new()),
            cfg: LeonidaConfig::default(),
            db,
        }
    }

    fn poll(&mut self, dump: bool) -> HudSnapshot {
        let mut snap = HudSnapshot::default();
        self.engine.poll_radio(
            &LocalTestHost::default(),
            Some(&self.db),
            &self.cfg,
            &mut snap,
            dump,
        );
        snap
    }
}

#[test]
fn reused_slot_picks_up_late_entry_hash_and_same_duration_transitions() {
    let mut r = Radio::new();
    assert!(!r.poll(false).lyrics.visible);
    r.memory.put(ENTRY + 8, MUSIC.to_le_bytes());
    assert_eq!(r.poll(false).lyrics.track_title, "Song");
    r.memory.put(ENTRY + 8, TALK.to_le_bytes());
    let talk = r.poll(false);
    assert!(!talk.lyrics.visible && talk.radio_caption.visible);
    r.memory.put(ENTRY + 8, u32::MAX.to_le_bytes());
    let unknown = r.poll(false);
    assert!(!unknown.lyrics.visible && !unknown.radio_caption.visible);
}

#[test]
fn late_stream_id_supersedes_duration_match_without_changing_player() {
    let mut r = Radio::new();
    r.db.music.by_unique_duration_ms.insert(60_000, Some(0));
    assert!(r.poll(false).lyrics.visible);
    r.memory.put(WAVE + 4, (0xe000_0000 | TALK).to_le_bytes());
    let talk = r.poll(false);
    assert!(!talk.lyrics.visible && talk.radio_caption.visible);
    r.memory.put(WAVE + 4, MUSIC.to_le_bytes());
    let song = r.poll(false);
    assert!(song.lyrics.visible && !song.radio_caption.visible);
}

#[test]
fn pause_and_probe_mode_never_select_unrelated_words_in_a_radio_entry() {
    for probe in [false, true] {
        let mut r = Radio::new();
        r.cfg.general.probe_mode = probe;
        r.memory.put(ENTRY + 8, TALK.to_le_bytes());
        r.memory.put(ENTRY + 0x18, MUSIC.to_le_bytes());
        for dump in [false, true, false] {
            let snap = r.poll(dump);
            assert!(!snap.lyrics.visible && snap.radio_caption.visible);
            assert!(r.engine.active_music.is_none());
        }
        r.memory.put(SLOT + 0x350, 120f64.to_le_bytes());
        r.memory.put(ENTRY + 8, MUSIC.to_le_bytes());
        let unmatched = r.poll(true);
        assert!(!unmatched.lyrics.visible && !unmatched.radio_caption.visible);
    }
}

#[test]
fn clock_and_pause_preserve_cached_match_until_retune() {
    let mut r = Radio::new();
    r.memory.put(ENTRY + 8, MUSIC.to_le_bytes());
    assert_eq!(r.poll(false).lyrics.position_sec, 1.0);
    r.db.music.by_game_recording_hash.clear();
    for pos in [5.0, 25.0, 55.0] {
        r.memory.put(NOW, (10.0f64 + pos).to_le_bytes());
        assert_eq!(r.poll(pos == 25.0).lyrics.position_sec, pos as f32);
    }
    r.memory.put(ENTITY + 0x38c, 3u32.to_le_bytes());
    assert!(!r.poll(false).lyrics.visible);
    r.memory.put(ENTITY + 0x38c, 1u32.to_le_bytes());
    assert!(!r.poll(false).lyrics.visible);
}

#[test]
fn radio_handles_database_and_station_metadata_arriving_after_playback() {
    let mut r = Radio::new();
    r.memory.put(WAVE + 4, TALK.to_le_bytes());
    let mut snap = HudSnapshot::default();
    r.engine
        .poll_radio(&LocalTestHost::default(), None, &r.cfg, &mut snap, false);
    assert!(!snap.radio_caption.visible);
    let first = r.poll(false);
    assert!(first.radio_caption.visible && first.radio_caption.station_name.is_empty());
    let base = r.memory.0.as_ptr() as usize;
    r.memory.put(STATION + 0x360, (base + 0x2050).to_le_bytes());
    r.memory.put(0x2058, 0x5869_fb39u32.to_le_bytes());
    assert_eq!(r.poll(false).radio_caption.station_name, "V-Rock");
    r.engine.reset_for_database();
    r.db.radio.by_stream_id.clear();
    assert!(!r.poll(false).radio_caption.visible);
}

#[test]
fn incomplete_or_invalid_stream_clears_previous_identity_until_ready() {
    let mut r = Radio::new();
    r.db.radio.by_stream_id.insert(0x1fff_ffff, 0);
    r.memory.put(WAVE + 4, TALK.to_le_bytes());
    assert!(r.poll(false).radio_caption.visible);
    r.memory.put(WAVE + 4, u32::MAX.to_le_bytes());
    assert!(!r.poll(false).radio_caption.visible);
    r.memory.put(WAVE + 4, TALK.to_le_bytes());
    r.memory.put(PLAYER + 0xc0, 0usize.to_le_bytes());
    assert!(!r.poll(false).radio_caption.visible);
    let base = r.memory.0.as_ptr() as usize;
    r.memory.put(PLAYER + 0xc0, (base + WAVE).to_le_bytes());
    assert!(r.poll(false).radio_caption.visible);
    r.memory.put(SLOT + 0x2f8, usize::MAX.to_le_bytes());
    r.memory.put(SLOT + 0x318, usize::MAX.to_le_bytes());
    assert!(!r.poll(true).radio_caption.visible);
}

#[test]
fn tuning_offset_is_not_a_duration_or_a_limit_on_the_playback_clock() {
    let mut r = Radio::new();
    r.memory.put(WAVE + 4, TALK.to_le_bytes());
    r.memory.put(SLOT + 0x88, 1200f64.to_le_bytes());
    let track = &mut r.db.radio.tracks[0];
    track.duration_sec = 7300.0;
    track.cues[0].start_sec = 7210.0;
    track.cues[0].end_sec = 7212.0;
    for duration in [7300.0, 0.0, f64::NAN] {
        r.memory.put(SLOT + 0x350, duration.to_le_bytes());
        for (position, visible) in [(7209.99, false), (7210.0, true), (7212.01, false)] {
            r.memory
                .put(NOW, (10.0f64 + position - 1200.0).to_le_bytes());
            assert_eq!(r.poll(false).radio_caption.visible, visible);
        }
    }
}

#[test]
fn losing_the_clock_does_not_restart_a_broadcast_at_its_first_cue() {
    let mut r = Radio::new();
    r.memory.put(ENTRY + 8, TALK.to_le_bytes());
    assert!(r.poll(false).radio_caption.visible);
    r.memory.0[CLOCK + 0x1660 + 0x3490] = 0;
    assert!(!r.poll(false).radio_caption.visible);
    r.memory.0[CLOCK + 0x1660 + 0x3490] = 1;
    assert!(r.poll(false).radio_caption.visible);
}

#[test]
fn equal_length_bulletins_follow_the_entry_even_when_the_stream_is_reused() {
    let mut r = Radio::new();
    for (idx, label) in ["North", "Central", "South"].into_iter().enumerate() {
        let mut track = r.db.radio.tracks[0].clone();
        track.cues[0].translated = label.into();
        r.db.radio.tracks.push(track);
        r.db.radio
            .by_recording
            .insert(101 + idx as u32, (idx + 1, 60_000));
    }
    r.db.radio.by_unique_dur_bucket.insert(1200, None);
    for (key, label) in [(101u32, "North"), (102, "Central"), (103, "South")] {
        r.memory.put(ENTRY + 8, key.to_le_bytes());
        assert_eq!(r.poll(false).radio_caption.translated, label);
    }
    r.memory.put(ENTRY + 8, 104u32.to_le_bytes());
    assert!(!r.poll(false).radio_caption.visible);
    // A wave ID with the same numeric value is not a recording ID.
    r.memory.put(WAVE + 4, 101u32.to_le_bytes());
    assert!(!r.poll(false).radio_caption.visible);
}

#[test]
fn known_program_waits_for_matching_duration_and_never_borrows_the_previous_stream() {
    let mut r = Radio::new();
    r.db.radio.by_recording.insert(101, (0, 60_000));
    r.memory.put(ENTRY + 8, 101u32.to_le_bytes());
    r.memory.put(WAVE + 4, MUSIC.to_le_bytes());
    r.memory.put(SLOT + 0x350, 61f64.to_le_bytes());
    let pending = r.poll(false);
    assert!(!pending.radio_caption.visible && !pending.lyrics.visible);
    for duration in [60.0f64, 0.0] {
        r.memory.put(SLOT + 0x350, duration.to_le_bytes());
        let snap = r.poll(false);
        assert!(snap.radio_caption.visible && !snap.lyrics.visible);
        r.memory.put(NOW, 70.01f64.to_le_bytes());
        assert!(!r.poll(false).radio_caption.visible);
        r.memory.put(NOW, 11f64.to_le_bytes());
    }
    r.memory.put(ENTITY + 0x38c, 3u32.to_le_bytes());
    assert!(!r.poll(false).radio_caption.visible);
    r.memory.put(ENTITY + 0x38c, 1u32.to_le_bytes());
    r.db.radio.tracks[0].cues.clear();
    let missing = r.poll(false);
    assert!(!missing.radio_caption.visible && !missing.lyrics.visible);
    r.db.radio.by_recording.insert(MUSIC, (0, 60_000));
    r.memory.put(ENTRY + 8, MUSIC.to_le_bytes());
    assert!(r.poll(false).lyrics.visible);
}

#[test]
#[ignore = "set LEONIDASUB_TEST_DB_DIR after running index-radio"]
fn replay_indexed_radio_cues_on_a_reused_slot() {
    let root = PathBuf::from(std::env::var_os("LEONIDASUB_TEST_DB_DIR").unwrap());
    for lang in ["zh-Hans", "zh-Hant"] {
        let mut r = Radio::new();
        r.db.radio = leonida_db::RadioIndex::load(&root.join("radio"), lang).unwrap();
        r.db.music = leonida_db::MusicIndex::load(&root.join("music"), lang).unwrap();
        assert!(!r.db.radio.by_recording.is_empty());
        let mut checked = 0;
        for (entry, (idx, ms)) in r.db.radio.by_recording.clone() {
            assert!(!r.db.radio.tracks[idx].cues.is_empty());
            r.memory.put(ENTRY + 8, entry.to_le_bytes());
            r.memory
                .put(SLOT + 0x350, (f64::from(ms) / 1000.0).to_le_bytes());
            for cue in r.db.radio.tracks[idx].cues.clone() {
                let pos = (cue.start_sec + cue.end_sec.min(ms as f32 / 1000.0)) / 2.0;
                r.memory.put(NOW, (10.0 + f64::from(pos)).to_le_bytes());
                let snap = r.poll(false);
                assert_eq!(r.engine.active_radio.as_ref().map(|m| m.0), Some(idx));
                assert!(snap.radio_caption.visible && !snap.lyrics.visible);
                assert!(snap.radio_caption.translated == cue.translated);
                checked += 1;
            }
        }
        assert!(checked > 0);
        eprintln!(
            "{lang}: {checked} cues on {} programs",
            r.db.radio.by_recording.len()
        );
    }
}
