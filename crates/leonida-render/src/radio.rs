//! Car radio and dispatch share the same centered DirectWrite caption renderer.

use crate::hdr::DisplayColorInfo;
use crate::overhead::{
    select_overhead_lines as select_caption_lines, BASE_NATIVE_SUBTITLE_PX_1080P,
};
use crate::police::PoliceView;
use crate::text::{outline_color, TextAlign, TextEngine};
use anyhow::Result;
use leonida_core::config::RadioCaptionConfig;
use leonida_core::placement::RadioViewport;
use leonida_core::snapshot::{NativeSubtitleSize, RadioCaptionState};
use windows::Win32::Graphics::Direct2D::{
    Common::D2D_RECT_F, ID2D1DeviceContext, D2D1_ANTIALIAS_MODE_ALIASED,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteTextFormat, IDWriteTextLayout, DWRITE_LINE_SPACING_METHOD_UNIFORM,
};

/// Returns a clean human-readable speaker label, filtering out empty strings, `"OFF"`,
/// `"ST#..."`, hex/0x identifiers, and internal code tokens like `"DJ_VROCK_01"`.
pub fn sanitize_speaker_label<'a>(
    speaker: Option<&'a str>,
    _station_name: &'a str,
) -> Option<&'a str> {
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

#[derive(Clone, Copy, Debug)]
enum Position {
    Radio,
    Dispatch(f32),
}

struct Rows {
    main: IDWriteTextLayout,
    main_height: f32,
    second: Option<IDWriteTextLayout>,
    height: f32,
}

struct Line<'a> {
    lines: (&'a str, Option<&'a str>),
    speaker: Option<&'a str>,
    opacity: f32,
    position: Position,
}

pub(crate) struct Broadcasts<'a> {
    pub ctx: &'a ID2D1DeviceContext,
    pub text: &'a TextEngine,
    pub display: &'a DisplayColorInfo,
    pub width: f32,
    pub height: f32,
    pub ui_scale: f32,
    pub native_size: NativeSubtitleSize,
    pub cfg: &'a RadioCaptionConfig,
}

pub(crate) fn caption_visible(
    state: &RadioCaptionState,
    cfg: &RadioCaptionConfig,
    opacity: f32,
) -> bool {
    state.visible
        && state.alpha * opacity > 0.01
        && !select_caption_lines(&state.source, &state.translated, cfg.display)
            .0
            .is_empty()
}

pub(crate) fn dispatch_speaker(locale: leonida_core::i18n::Locale) -> &'static str {
    match locale {
        leonida_core::i18n::Locale::ZhHans => "警频",
        leonida_core::i18n::Locale::ZhHant => "警頻",
        other => other.text(leonida_core::i18n::Message::Police),
    }
}

impl Broadcasts<'_> {
    pub fn radio(&self, state: &RadioCaptionState, opacity: f32) -> Result<()> {
        if !state.visible {
            return Ok(());
        }
        self.draw(Line {
            lines: select_caption_lines(&state.source, &state.translated, self.cfg.display),
            speaker: sanitize_speaker_label(state.speaker.as_deref(), &state.station_name),
            opacity: state.alpha * opacity,
            position: Position::Radio,
        })
    }

    pub fn dispatch(&self, view: &PoliceView, margin: f32) -> Result<()> {
        let (lines, opacity) = view.speech();
        let speaker = dispatch_speaker(view.locale());
        self.draw(Line {
            lines,
            speaker: Some(speaker),
            opacity,
            position: Position::Dispatch(margin),
        })
    }

    fn draw(&self, line: Line<'_>) -> Result<()> {
        let (primary, secondary) = line.lines;
        let alpha = line.opacity.clamp(0.0, 1.0);
        if primary.is_empty() || alpha <= 0.01 || self.width < 16.0 || self.height < 16.0 {
            return Ok(());
        }
        let reference = (self.width / 1920.0).min(self.height / 1080.0);
        let mut scale = (reference * self.ui_scale).max(1e-3);
        let px = self.height / 1080.0;
        let (left, max_w, start, end, clip_bottom) = match line.position {
            Position::Radio => {
                let rect = RadioViewport::new(self.width, self.height, self.ui_scale, self.cfg);
                let dy = rect.top - self.height * 0.70;
                (
                    rect.left,
                    rect.right - rect.left,
                    rect.top,
                    rect.bottom,
                    (self.height * 942.0 / 1080.0 + dy).floor().min(self.height),
                )
            }
            Position::Dispatch(margin) => {
                let width = (self.cfg.max_width_px.max(160.0) * scale).min(self.width * 0.58);
                (
                    (self.width - width) * 0.5,
                    width,
                    self.height - 69.0 * px,
                    self.height - margin.clamp(7.0, 32.0) * px,
                    self.height,
                )
            }
        };
        let available = end - start;
        if available <= 1e-3 {
            return Ok(());
        }
        let px = BASE_NATIVE_SUBTITLE_PX_1080P * self.native_size.scale_factor();
        let prefix = match line.speaker {
            Some(name) if crate::text::has_cjk(primary) => format!("{name}："),
            Some(name) => format!("{name}: "),
            None => String::new(),
        };
        let speaker_len = prefix.encode_utf16().count() as u32;
        let main = format!("{prefix}{primary}");
        let format = |size: f32| -> Result<IDWriteTextFormat> {
            let format = self.text.create_format(
                self.text.native_family(),
                size,
                TextEngine::weight_normal(),
                false,
                TextAlign::Center,
                true,
                true,
            )?;
            unsafe {
                format.SetLineSpacing(
                    DWRITE_LINE_SPACING_METHOD_UNIFORM,
                    1.115 * size,
                    0.905 * size,
                )?;
            }
            Ok(format)
        };
        let fmt = format(px)?;
        let sub_fmt = secondary.map(|_| format(px * 0.84)).transpose()?;
        let gap = if secondary.is_some() { 3.0 } else { 0.0 };
        let layout = |w: f32| -> Result<Rows> {
            let main = self.text.create_layout(&main, &fmt, w, f32::MAX)?;
            let main_height = TextEngine::measure_layout(&main).1;
            let second = secondary
                .zip(sub_fmt.as_ref())
                .map(|(s, f)| self.text.create_layout(s, f, w, f32::MAX))
                .transpose()?;
            let height = main_height
                + gap
                + second
                    .as_ref()
                    .map_or(0.0, |l| TextEngine::measure_layout(l).1);
            Ok(Rows {
                main,
                main_height,
                second,
                height,
            })
        };
        let mut rows = layout(max_w / scale)?;
        if rows.height * scale > available {
            scale = (scale * (available / (rows.height * scale).max(1e-3)).sqrt()).max(1e-3);
            rows = layout(max_w / scale)?;
        }
        scale = scale.min(available / rows.height.max(1e-3)).max(1e-3);
        let left = left / scale;
        let top = end / scale - rows.height;
        let r = (px * 0.065).clamp(1.2, 2.4);
        let shadow = (px * 0.08).clamp(1.2, 2.8);
        let guard = D2D_RECT_F {
            left: 0.0,
            right: self.width,
            top: start.ceil(),
            bottom: clip_bottom,
        };
        unsafe {
            self.ctx
                .PushAxisAlignedClip(&guard, D2D1_ANTIALIAS_MODE_ALIASED);
        }
        let draw = crate::text::with_scale(self.ctx, scale, || {
            self.text.draw_outlined_layout_with_prefix_tint(
                self.ctx,
                &rows.main,
                left,
                top,
                self.display.hex(0xfafafa, alpha),
                self.display.hex(0xeae4d3, alpha),
                speaker_len,
                outline_color(self.display, 0.92 * alpha),
                r,
                shadow,
            )?;
            if let Some(sl) = rows.second {
                self.text.draw_outlined_layout(
                    self.ctx,
                    &sl,
                    left,
                    top + rows.main_height + gap,
                    self.display.hex(0xe2e2e6, 0.92 * alpha),
                    outline_color(self.display, 0.86 * alpha),
                    (r * 0.85).max(1.0),
                    shadow * 0.75,
                )?;
            }
            Ok(())
        });
        unsafe {
            self.ctx.PopAxisAlignedClip();
        }
        draw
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

    #[test]
    fn dispatch_speaker_uses_locale_not_cjk_heuristic() {
        use leonida_core::i18n::{Locale, Message};
        assert_eq!(dispatch_speaker(Locale::ZhHans), "警频");
        assert_eq!(dispatch_speaker(Locale::ZhHant), "警頻");
        assert_eq!(
            dispatch_speaker(Locale::De),
            Locale::De.text(Message::Police)
        );
        assert_eq!(
            dispatch_speaker(Locale::Ja),
            Locale::Ja.text(Message::Police)
        );
        assert_ne!(dispatch_speaker(Locale::Ja), "警频");
        assert_ne!(dispatch_speaker(Locale::De), "警频");
        assert_ne!(dispatch_speaker(Locale::ZhHant), "警频");
    }
}
