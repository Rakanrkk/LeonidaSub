pub mod caption_layout;
pub mod config;
pub mod controls;
pub mod diag;
pub mod i18n;
pub mod panel;
pub mod placement;
pub mod snapshot;
pub mod updater_protocol;

pub use config::{
    AutoUpdateMode, ChannelDisplayMode, HdrWhiteLevelMode, LeonidaConfig, OverlayAnchor,
    PoliceCaptionTrigger, PoliceLayoutConfig,
};
pub use snapshot::{
    ClothingSnapshot, DeploymentItem, HudSnapshot, LyricsLine, LyricsPanelState, MajorEventBanner,
    NativeSubtitleSize, OverheadCaption, PoliceHudState, PoliceSuspectCard, PoliceVisualState,
    RadioCaptionState, SubtitleCue,
};

/// RAGE `atPartialStringHash`: lowercase ASCII Jenkins One-At-A-Time WITHOUT the 3-step finalizer.
/// Verified 1:1 against GTA VI `audSpeechAudioEntity + 0x94` and `npc` DB `context_hash`.
#[inline]
pub fn partial_joaat(s: &str) -> u32 {
    let mut hash: u32 = 0;
    for b in s.bytes() {
        let c = if b.is_ascii_uppercase() { b + 32 } else { b };
        hash = hash.wrapping_add(c as u32);
        hash = hash.wrapping_add(hash << 10);
        hash ^= hash >> 6;
    }
    hash
}

/// Apply the 3-step Jenkins One-At-A-Time finalizer to a `partial_joaat` value.
#[inline]
pub fn finalize_joaat(mut hash: u32) -> u32 {
    hash = hash.wrapping_add(hash << 3);
    hash ^= hash >> 11;
    hash = hash.wrapping_add(hash << 15);
    hash
}

/// Standard RAGE Jenkins One-At-A-Time (case-insensitive ASCII lowercase) hash.
#[inline]
pub fn joaat(s: &str) -> u32 {
    finalize_joaat(partial_joaat(s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joaat_matches_known_rage_hashes() {
        assert_eq!(joaat(""), 0);
        assert_eq!(joaat("a"), 0xca2e9442);
        assert_eq!(joaat("A"), joaat("a"));
        // Verified against GTA VI npc DB `context_hash`
        assert_eq!(partial_joaat("crime_scene_hamlet_riff_low"), 0xedf87aed);
        assert_eq!(joaat("crime_scene_hamlet_riff_low"), 0x50a765df);
    }
}
