//! Right-side scrolling radio music lyrics panel.

use crate::hdr::DisplayColorInfo;
use crate::text::{has_cjk, outline_color, solid_brush, TextAlign, TextEngine};
use anyhow::Result;
use leonida_core::config::{ChannelDisplayMode, MusicLyricsConfig};
use leonida_core::snapshot::LyricsPanelState;
use windows::core::Interface;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_GRADIENT_STOP, D2D_POINT_2F, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1DeviceContext, ID2D1RenderTarget, D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
};

/// Smooth animation state for scrolling lyrics and equalizer bars.
#[derive(Debug, Default)]
pub struct LyricsAnimator {
    scroll_index: f32,
    initialized: bool,
    eq_phase: f32,
}

impl LyricsAnimator {
    fn target_scroll_index(state: &LyricsPanelState) -> f32 {
        if let Some(i) = state.active_index {
            i as f32
        } else if !state.lines.is_empty() {
            state.lines[state.lines.len() / 2].index as f32
        } else {
            0.0
        }
    }

    pub fn step(&mut self, state: &LyricsPanelState, dt_sec: f32) {
        self.eq_phase = (self.eq_phase + dt_sec * 6.5) % 12.0;
        let target = Self::target_scroll_index(state);
        if !self.initialized || (target - self.scroll_index).abs() > 8.0 {
            self.scroll_index = target;
            self.initialized = true;
        } else {
            let alpha = 1.0 - (-dt_sec * 10.5).exp();
            self.scroll_index += (target - self.scroll_index) * alpha;
            if (target - self.scroll_index).abs() < 0.002 {
                self.scroll_index = target;
            }
        }
    }

    pub fn is_animating(&self, state: &LyricsPanelState, cfg: &MusicLyricsConfig) -> bool {
        if !state.visible || cfg.display == ChannelDisplayMode::Off || state.alpha <= 0.01 {
            return false;
        }
        let target = Self::target_scroll_index(state);
        let scrolling = !self.initialized || (target - self.scroll_index).abs() >= 0.002;
        let has_eq = cfg.show_header_card && !state.track_title.is_empty();
        scrolling || has_eq
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_lyrics_panel(
    ctx: &ID2D1DeviceContext,
    text: &TextEngine,
    display: &DisplayColorInfo,
    state: &LyricsPanelState,
    cfg: &MusicLyricsConfig,
    animator: &LyricsAnimator,
    width: f32,
    height: f32,
    ui_scale: f32,
    global_opacity: f32,
) -> Result<()> {
    if !state.visible || cfg.display == ChannelDisplayMode::Off {
        return Ok(());
    }
    let panel_alpha = (state.alpha * global_opacity).clamp(0.0, 1.0);
    if panel_alpha <= 0.01 {
        return Ok(());
    }

    let hud_scale = (width / 1920.0).min(height / 1080.0) * ui_scale;
    let panel_w = cfg.width_px.max(280.0) * hud_scale;
    let right_margin = cfg.right_margin_px * hud_scale;
    let panel_x = (width - right_margin - panel_w).max(16.0 * hud_scale);
    let lyrics_y = height * 0.34;
    let lyrics_h = (height * 0.28).max(180.0 * hud_scale);

    // 1. Soft right-anchored contrast veil (no hard rectangular box)
    let veil_top = (lyrics_y - 96.0 * hud_scale).max(0.0);
    let veil_bottom = (lyrics_y + lyrics_h + 24.0 * hud_scale).min(height);
    let veil_rect = D2D_RECT_F {
        left: (panel_x - 36.0 * hud_scale).max(0.0),
        top: veil_top,
        right: width,
        bottom: veil_bottom,
    };
    draw_contrast_veil(ctx, display, veil_rect, panel_alpha)?;

    let main_font_px = 30.0 * hud_scale;
    let english_font_px = 25.0 * hud_scale;
    let secondary_font_px = 20.0 * hud_scale;

    // 2. Song metadata header (right-aligned: 4-bar equalizer + title + artist + subtle divider)
    if cfg.show_header_card && (!state.track_title.is_empty() || !state.artist.is_empty()) {
        let mut meta_y = lyrics_y - 12.0 * hud_scale;

        // Divider at bottom of metadata block
        let div_w = 96.0 * hud_scale;
        let div_h = (1.0 * hud_scale).max(1.0);
        meta_y -= 10.0 * hud_scale;
        let div_brush = solid_brush(ctx, display.hex(0xFFFFFF, 0.18 * panel_alpha))?;
        unsafe {
            ctx.FillRectangle(
                &D2D_RECT_F {
                    left: panel_x + panel_w - div_w,
                    top: meta_y,
                    right: panel_x + panel_w,
                    bottom: meta_y + div_h,
                },
                &div_brush,
            );
        }

        // Artist
        if !state.artist.is_empty() {
            let artist_px = main_font_px * 0.5625;
            let fam = if has_cjk(&state.artist) {
                text.ui_family()
            } else {
                text.english_family()
            };
            let fmt = text.create_format(
                fam,
                artist_px,
                TextEngine::weight_normal(),
                false,
                TextAlign::Right,
                true,
                false,
            )?;
            let layout = text.create_layout(&state.artist, &fmt, panel_w, artist_px * 2.5)?;
            let (_, h) = TextEngine::measure_layout(&layout);
            meta_y -= h + 4.0 * hud_scale;
            text.draw_outlined_layout(
                ctx,
                &layout,
                panel_x,
                meta_y,
                display.hex(0xC4C4C8, 0.68 * panel_alpha),
                outline_color(display, 0.72 * panel_alpha),
                1.0 * hud_scale,
                0.0,
            )?;
        }

        // Track title + equalizer
        if !state.track_title.is_empty() {
            let title_px = main_font_px * 0.75;
            let fam = if has_cjk(&state.track_title) {
                text.ui_family()
            } else {
                text.english_family()
            };
            let eq_w = 22.0 * hud_scale;
            let eq_gap = 10.0 * hud_scale;
            let max_title_w = (panel_w - eq_w - eq_gap).max(80.0 * hud_scale);
            let fmt = text.create_format(
                fam,
                title_px,
                TextEngine::weight_medium(),
                false,
                TextAlign::Right,
                true,
                false,
            )?;
            let layout = text.create_layout(&state.track_title, &fmt, max_title_w, title_px * 2.5)?;
            let (tw, th) = TextEngine::measure_layout(&layout);
            meta_y -= th + 3.0 * hud_scale;

            let title_x = panel_x + panel_w - max_title_w;
            text.draw_outlined_layout(
                ctx,
                &layout,
                title_x,
                meta_y,
                display.hex(0xE5E5E5, 0.85 * panel_alpha),
                outline_color(display, 0.80 * panel_alpha),
                1.1 * hud_scale,
                0.0,
            )?;

            // 4-bar equalizer immediately to the left of the rendered title text
            let eq_x = (panel_x + panel_w - tw.min(max_title_w) - eq_gap - eq_w).max(panel_x);
            let eq_h = main_font_px * 0.50;
            let eq_bottom = meta_y + th * 0.85;
            draw_equalizer(ctx, display, eq_x, eq_bottom, eq_h, hud_scale, animator.eq_phase, panel_alpha)?;
        }
    }

    // 3. Scrolling lyrics viewport
    if state.lines.is_empty() {
        return Ok(());
    }

    let center_y = lyrics_y + lyrics_h * 0.48;
    let row_step = 56.0 * hud_scale;
    let max_half = (cfg.max_visible_lines / 2).max(1) as f32;

    let clip_rect = D2D_RECT_F {
        left: panel_x - 8.0 * hud_scale,
        top: lyrics_y,
        right: panel_x + panel_w + 8.0 * hud_scale,
        bottom: lyrics_y + lyrics_h,
    };
    unsafe {
        ctx.PushAxisAlignedClip(
            &clip_rect,
            windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
        );
    }

    for line in &state.lines {
        let delta = line.index as f32 - animator.scroll_index;
        if delta.abs() > max_half + 1.15 {
            continue;
        }

        let (primary_str, secondary_str) = select_lyric_lines(
            &line.source,
            &line.translated,
            cfg.display,
            delta.abs() < 0.45,
        );
        if primary_str.is_empty() {
            continue;
        }

        let is_current = delta.abs() < 0.45;
        let line_scale = if is_current {
            1.0
        } else if delta < 0.0 {
            0.62
        } else {
            0.68
        };

        let dist_fade = (1.0 - (delta.abs() / (max_half + 0.9))).clamp(0.0, 1.0);
        let line_alpha = if is_current {
            panel_alpha
        } else {
            panel_alpha * (0.28 + 0.36 * dist_fade)
        };
        if line_alpha <= 0.02 {
            continue;
        }

        let base_px = if has_cjk(primary_str) {
            main_font_px
        } else {
            english_font_px
        };
        let px = (base_px * line_scale).max(12.0);
        let fam = if has_cjk(primary_str) {
            text.ui_family()
        } else {
            text.english_family()
        };

        let fmt = text.create_format(
            fam,
            px,
            if is_current {
                TextEngine::weight_medium()
            } else {
                TextEngine::weight_normal()
            },
            false,
            TextAlign::Right,
            is_current,
            false,
        )?;
        let layout = text.create_layout(primary_str, &fmt, panel_w, px * 2.6)?;
        let (_, ph) = TextEngine::measure_layout(&layout);

        let mut total_h = ph;
        let sec_layout = if let Some(sec) = secondary_str {
            let sec_px = (secondary_font_px * line_scale).max(11.0);
            let sec_fam = if has_cjk(sec) {
                text.ui_family()
            } else {
                text.english_family()
            };
            let sec_fmt = text.create_format(
                sec_fam,
                sec_px,
                TextEngine::weight_normal(),
                !has_cjk(sec),
                TextAlign::Right,
                true,
                false,
            )?;
            let sl = text.create_layout(sec, &sec_fmt, panel_w, sec_px * 2.4)?;
            let (_, sh) = TextEngine::measure_layout(&sl);
            total_h += 4.0 * hud_scale + sh;
            Some(sl)
        } else {
            None
        };

        // Extra vertical breathing room around the active bilingual line
        let extra_gap = if delta > 0.35 {
            16.0 * hud_scale
        } else if delta < -0.35 {
            -10.0 * hud_scale
        } else {
            0.0
        };
        let y = center_y + delta * row_step + extra_gap - total_h * 0.5;

        let fg_hex = if is_current { 0xFAFAFA } else { 0xE5E5E5 };
        text.draw_outlined_layout(
            ctx,
            &layout,
            panel_x,
            y,
            display.hex(fg_hex, line_alpha),
            outline_color(display, 0.85 * line_alpha),
            if is_current { 1.4 * hud_scale } else { 1.0 * hud_scale },
            if is_current { 1.2 * hud_scale } else { 0.0 },
        )?;

        if let Some(sl) = sec_layout {
            text.draw_outlined_layout(
                ctx,
                &sl,
                panel_x,
                y + ph + 4.0 * hud_scale,
                display.hex(0xE5E5E5, 0.88 * line_alpha),
                outline_color(display, 0.80 * line_alpha),
                1.1 * hud_scale,
                0.0,
            )?;
        }
    }

    unsafe {
        ctx.PopAxisAlignedClip();
    }
    Ok(())
}

fn select_lyric_lines<'a>(
    source: &'a str,
    translated: &'a str,
    mode: ChannelDisplayMode,
    allow_secondary: bool,
) -> (&'a str, Option<&'a str>) {
    let src = source.trim();
    let tr = translated.trim();
    match mode {
        ChannelDisplayMode::Off => ("", None),
        ChannelDisplayMode::SourceOnly => (if !src.is_empty() { src } else { tr }, None),
        ChannelDisplayMode::TargetOnly => (if !tr.is_empty() { tr } else { src }, None),
        ChannelDisplayMode::Bilingual => {
            if !tr.is_empty() && !src.is_empty() && tr != src {
                (tr, if allow_secondary { Some(src) } else { None })
            } else if !tr.is_empty() {
                (tr, None)
            } else {
                (src, None)
            }
        }
    }
}

fn draw_contrast_veil(
    ctx: &ID2D1DeviceContext,
    display: &DisplayColorInfo,
    rect: D2D_RECT_F,
    alpha: f32,
) -> Result<()> {
    let stops = [
        D2D1_GRADIENT_STOP {
            position: 0.0,
            color: display.color(0.0, 0.0, 0.0, 0.0),
        },
        D2D1_GRADIENT_STOP {
            position: 0.35,
            color: display.color(0.0, 0.0, 0.0, 0.05 * alpha),
        },
        D2D1_GRADIENT_STOP {
            position: 0.65,
            color: display.color(0.0, 0.0, 0.0, 0.13 * alpha),
        },
        D2D1_GRADIENT_STOP {
            position: 1.0,
            color: display.color(0.0, 0.0, 0.0, 0.24 * alpha),
        },
    ];
    let rt: ID2D1RenderTarget = ctx.cast()?;
    let collection = unsafe {
        rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
    }?;
    let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
        startPoint: D2D_POINT_2F {
            x: rect.left,
            y: rect.top,
        },
        endPoint: D2D_POINT_2F {
            x: rect.right,
            y: rect.top,
        },
    };
    let brush = unsafe { rt.CreateLinearGradientBrush(&props, None, &collection) }?;
    unsafe {
        ctx.FillRectangle(&rect, &brush);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn draw_equalizer(
    ctx: &ID2D1DeviceContext,
    display: &DisplayColorInfo,
    x: f32,
    bottom_y: f32,
    max_h: f32,
    hud_scale: f32,
    phase: f32,
    alpha: f32,
) -> Result<()> {
    const LEVELS: [f32; 12] = [0.25, 0.60, 1.0, 0.70, 0.35, 0.80, 0.45, 0.95, 0.55, 0.30, 0.75, 0.50];
    let bar_w = 3.0 * hud_scale;
    let bar_step = 6.0 * hud_scale;
    let fill_brush = solid_brush(ctx, display.hex(0xC4C4C8, 0.72 * alpha))?;
    let border_brush = solid_brush(ctx, display.hex(0x141418, 0.60 * alpha))?;

    for i in 0..4usize {
        let idx = ((phase as usize) + i * 3) % LEVELS.len();
        let next_idx = (idx + 1) % LEVELS.len();
        let frac = phase.fract();
        let level = LEVELS[idx] + (LEVELS[next_idx] - LEVELS[idx]) * frac;
        let h = (max_h * level).max(2.0 * hud_scale);
        let bx = x + (i as f32) * bar_step;
        let rect = D2D_RECT_F {
            left: bx,
            top: bottom_y - h,
            right: bx + bar_w,
            bottom: bottom_y,
        };
        unsafe {
            ctx.FillRectangle(&rect, &fill_brush);
            ctx.DrawRectangle(&rect, &border_brush, (0.75 * hud_scale).max(0.75), None);
        }
    }
    Ok(())
}
