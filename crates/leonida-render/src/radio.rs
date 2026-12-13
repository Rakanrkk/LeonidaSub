//! Bottom radio program caption strip (DJ / talk show / ads / news),
//! styled to match GTA VI native bottom story subtitles (text-only, soft dark outline + shadow).

use crate::hdr::DisplayColorInfo;
use crate::overhead::BASE_NATIVE_SUBTITLE_PX_1080P;
use crate::text::{outline_color, solid_brush, TextAlign, TextEngine};
use anyhow::Result;
use leonida_core::config::{ChannelDisplayMode, RadioCaptionConfig};
use leonida_core::snapshot::{NativeSubtitleSize, RadioCaptionState};
use windows::Win32::Graphics::Direct2D::ID2D1DeviceContext;

/// Returns a clean human-readable speaker label, filtering out empty strings, `"OFF"`,
/// `"ST#..."`, hex/0x identifiers, and internal code tokens like `"DJ_VROCK_01"`.
pub fn sanitize_speaker_label<'a>(speaker: Option<&'a str>, _station_name: &'a str) -> Option<&'a str> {
    let raw = speaker?.trim();
    if raw.is_empty() {
        return None;
    }
    let lower = raw.to_ascii_lowercase();
    if matches!(lower.as_str(), "off" | "unknown" | "none" | "null") {
        return None;
    }
    if raw.starts_with("ST#") || lower.contains("0x") {
        return None;
    }
    // Filter pure hex tokens (e.g. "5869FB39") or internal underscore/code identifiers (e.g. "DJ_VROCK_01")
    let is_pure_hex = raw.len() >= 6 && raw.chars().all(|c| c.is_ascii_hexdigit());
    let is_code_token = raw.contains('_')
        && raw
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
    if is_pure_hex || is_code_token {
        return None;
    }
    Some(raw)
}

#[allow(clippy::too_many_arguments)]
pub fn draw_radio_caption(
    ctx: &ID2D1DeviceContext,
    text: &TextEngine,
    display: &DisplayColorInfo,
    state: &RadioCaptionState,
    native_size: NativeSubtitleSize,
    cfg: &RadioCaptionConfig,
    width: f32,
    height: f32,
    ui_scale: f32,
    global_opacity: f32,
) -> Result<()> {
    if !state.visible || cfg.display == ChannelDisplayMode::Off {
        return Ok(());
    }
    let alpha = (state.alpha * global_opacity).clamp(0.0, 1.0);
    if alpha <= 0.01 {
        return Ok(());
    }

    let (primary_raw, secondary_raw) =
        select_radio_lines(&state.source, &state.translated, cfg.display);
    if primary_raw.is_empty() {
        return Ok(());
    }

    let hud_scale = (width / 1920.0).min(height / 1080.0) * ui_scale;
    let max_w = (cfg.max_width_px * hud_scale).min(width * 0.80);
    let primary_px = (BASE_NATIVE_SUBTITLE_PX_1080P * hud_scale * native_size.scale_factor())
        .max(14.0 * hud_scale.max(0.5));
    let secondary_px = (primary_px * 0.84).max(12.0 * hud_scale.max(0.5));

    let clean_speaker = sanitize_speaker_label(state.speaker.as_deref(), &state.station_name);
    let (prefix_len_utf16, full_primary) = if let Some(spk) = clean_speaker {
        let prefix = format!("{spk}：");
        let len = prefix.encode_utf16().count() as u32;
        (len, format!("{prefix}{primary_raw}"))
    } else {
        (0, primary_raw.to_string())
    };

    let primary_fmt = text.create_format(
        text.native_family(),
        primary_px,
        TextEngine::weight_normal(),
        false,
        TextAlign::Center,
        true,
        true,
    )?;
    let primary_layout = text.create_layout(&full_primary, &primary_fmt, max_w, primary_px * 3.0)?;
    let (_, ph) = TextEngine::measure_layout(&primary_layout);

    let (sec_layout, sh) = if let Some(sec) = secondary_raw {
        let sec_fmt = text.create_format(
            text.native_family(),
            secondary_px,
            TextEngine::weight_normal(),
            false,
            TextAlign::Center,
            true,
            true,
        )?;
        let sl = text.create_layout(sec, &sec_fmt, max_w, secondary_px * 2.2)?;
        let (_, h) = TextEngine::measure_layout(&sl);
        (Some(sl), h)
    } else {
        (None, 0.0)
    };

    let line_gap = if sec_layout.is_some() { 4.0 * hud_scale } else { 0.0 };
    let block_h = ph + line_gap + sh;

    let bottom_y = (height - cfg.bottom_margin_px * hud_scale).min(height * 0.95);
    let top_y = (bottom_y - block_h).max(height * 0.76);
    let block_x = (width - max_w) * 0.5;

    // Soft warm off-white (#EAE4D3) only for clean human-readable speaker names
    if prefix_len_utf16 > 0 {
        let prefix_brush = solid_brush(ctx, display.hex(0xEAE4D3, alpha))?;
        unsafe {
            let _ = primary_layout.SetDrawingEffect(
                &prefix_brush,
                windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_RANGE {
                    startPosition: 0,
                    length: prefix_len_utf16,
                },
            );
        }
    }

    let outline_r = (primary_px * 0.065).clamp(1.2, 2.4);
    let shadow_y = (primary_px * 0.08).clamp(1.2, 2.8);

    // Pure text + soft dark outline & native drop shadow (no box/pill background)
    text.draw_outlined_layout(
        ctx,
        &primary_layout,
        block_x,
        top_y,
        display.hex(0xFAFAFA, alpha),
        outline_color(display, 0.92 * alpha),
        outline_r,
        shadow_y,
    )?;

    if let Some(sl) = sec_layout {
        text.draw_outlined_layout(
            ctx,
            &sl,
            block_x,
            top_y + ph + line_gap,
            display.hex(0xE2E2E6, 0.92 * alpha),
            outline_color(display, 0.86 * alpha),
            (outline_r * 0.85).max(1.0),
            shadow_y * 0.75,
        )?;
    }

    Ok(())
}

fn select_radio_lines<'a>(
    source: &'a str,
    translated: &'a str,
    mode: ChannelDisplayMode,
) -> (&'a str, Option<&'a str>) {
    let src = source.trim();
    let tr = translated.trim();
    match mode {
        ChannelDisplayMode::Off => ("", None),
        ChannelDisplayMode::SourceOnly => (if !src.is_empty() { src } else { tr }, None),
        ChannelDisplayMode::TargetOnly => (if !tr.is_empty() { tr } else { src }, None),
        ChannelDisplayMode::Bilingual => {
            if !tr.is_empty() && !src.is_empty() && tr != src {
                (tr, Some(src))
            } else if !tr.is_empty() {
                (tr, None)
            } else {
                (src, None)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_speaker_label_filters_garbled_tokens() {
        assert_eq!(sanitize_speaker_label(None, "V-Rock"), None);
        assert_eq!(sanitize_speaker_label(Some(""), "V-Rock"), None);
        assert_eq!(sanitize_speaker_label(Some("  OFF  "), "V-Rock"), None);
        assert_eq!(sanitize_speaker_label(Some("ST#5 (0xCBC02B72)"), ""), None);
        assert_eq!(sanitize_speaker_label(Some("0x6C585BEC"), ""), None);
        assert_eq!(sanitize_speaker_label(Some("5869FB39"), ""), None);
        assert_eq!(sanitize_speaker_label(Some("DJ_VROCK_01"), ""), None);
        assert_eq!(sanitize_speaker_label(Some("unknown"), ""), None);
        assert_eq!(sanitize_speaker_label(Some("DJ"), "V-Rock"), Some("DJ"));
        assert_eq!(
            sanitize_speaker_label(Some("主持人"), "V-Rock"),
            Some("主持人")
        );
        assert_eq!(
            sanitize_speaker_label(Some("Lazlow"), "V-Rock"),
            Some("Lazlow")
        );
    }
}
