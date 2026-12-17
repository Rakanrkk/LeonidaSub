//! Optional local map built by leonidasub-pack. Resolve audio IDs once at DB load.
use super::{Connection, FxHashMap, Path, RadioIndex};
use rustc_hash::FxHashSet;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::Read;

pub const FILE_NAME: &str = "recordings.v1.json";
pub const MAX_BYTES: u64 = 1024 * 1024;

#[derive(Serialize, Deserialize)]
pub struct Recording {
    pub entry_hash: u32,
    pub duration_ms: u32,
    pub audio_id: String,
}

#[derive(Serialize, Deserialize)]
pub struct RecordingMap {
    pub audio_revision: String,
    pub recordings: Vec<Recording>,
}

pub fn revision(conn: &Connection) -> rusqlite::Result<String> {
    conn.query_row(
        "SELECT value FROM meta WHERE key='audio_revision'",
        [],
        |r| r.get(0),
    )
}

pub(super) fn load(
    dir: &Path,
    conn: &Connection,
    index: &RadioIndex,
) -> Option<FxHashMap<u32, (usize, u32)>> {
    let file = File::open(dir.join(FILE_NAME)).ok()?;
    let mut bytes = Vec::new();
    if file.take(MAX_BYTES + 1).read_to_end(&mut bytes).ok()? as u64 > MAX_BYTES {
        return None;
    }
    let map: RecordingMap = serde_json::from_slice(&bytes).ok()?;
    resolve(map, &revision(conn).ok()?, index)
}

// Reject the entire map when any entry conflicts with the current database.
fn resolve(
    map: RecordingMap,
    revision: &str,
    index: &RadioIndex,
) -> Option<FxHashMap<u32, (usize, u32)>> {
    if revision.trim().is_empty() || map.audio_revision != revision || map.recordings.is_empty() {
        return None;
    }
    let mut entries = FxHashMap::default();
    let mut tracks = FxHashSet::default();
    for row in map.recordings {
        let (i, track) = index.get_by_audio_id(&row.audio_id)?;
        let ms = row.duration_ms;
        if matches!(row.entry_hash, 0 | u32::MAX)
            || !(1_001..10_800_000).contains(&ms)
            || !track.duration_sec.is_finite()
            || (track.duration_sec * 1000.0 - ms as f32).abs() > 100.0
            || !tracks.insert(i)
            || entries.insert(row.entry_hash, (i, ms)).is_some()
        {
            return None;
        }
    }
    Some(entries)
}
