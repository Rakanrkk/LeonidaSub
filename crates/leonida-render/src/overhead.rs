//! Minimalist GTA VI native-subtitle styled 3D overhead pedestrian captions.
//!
//! Design rules:
//! - Text-only with soft dark outline + subtle drop shadow (NO borders, bubbles, boxes, or badges).
//! - Base font size scales automatically with `NativeSubtitleSize::scale_factor() * scale_multiplier * distance_scale`.
//! - 2D screen-space overlap solver keeps multiple speakers readable while avoiding the bottom
//!   native dialogue band and the center reticle zone.

use crate::hdr::DisplayColorInfo;
use crate::text::{outline_color, TextAlign, TextEngine};
use anyhow::Result;
use leonida_core::config::{ChannelDisplayMode, NpcOverheadConfig};
use leonida_core::snapshot::{NativeSubtitleSize, OverheadCaption};
use std::collections::HashMap;
use std::time::Instant;
use windows::Win32::Graphics::Direct2D::ID2D1DeviceContext;
use windows::Win32::Graphics::DirectWrite::IDWriteTextLayout;

/// Reference base font size (at 1080p) aligned with GTA VI native subtitle medium preset.
pub const BASE_NATIVE_SUBTITLE_PX_1080P: f32 = 26.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl ScreenRect {
    #[inline]
    pub fn intersects(&self, other: &Self, pad: f32) -> bool {
        self.x - pad < other.x + other.w
            && self.x + self.w + pad > other.x
            && self.y - pad < other.y + other.h
            && self.y + self.h + pad > other.y
    }
}

#[derive(Debug, Clone)]
pub struct OverheadBoxInput {
    pub entity_id: u32,
    pub anchor_x: f32,
    pub anchor_y: f32,
    pub width: f32,
    pub height: f32,
    pub distance_m: f32,
}

#[derive(Debug, Clone)]
pub struct PlacedOverheadBox {
    pub entity_id: u32,
    pub rect: ScreenRect,
}

/// Deadzone in normalized screen coordinates (~0.75 px at 1080p, ~1.5 px at 4K) to suppress bone micro-jitter.
const MICRO_JITTER_DEADZONE_SQ: f32 = (0.75 / 1920.0) * (0.75 / 1920.0);
const TELEPORT_THRESHOLD_SQ: f32 = 0.18 * 0.18;
const MAX_EXTRAPOLATION_SEC: f32 = 0.038;
const MAX_SCREEN_VELOCITY: f32 = 2.5;

#[derive(Debug, Clone)]
pub struct ResolvedOverhead {
    pub caption: OverheadCaption,
}

#[derive(Debug, Clone)]
struct TrackedOverhead {
    caption: OverheadCaption,
    fade: f32,
    last_sample_x: f32,
    last_sample_y: f32,
    last_sample_time: Instant,
    vel_x: f32,
    vel_y: f32,
    pred_x: f32,
    pred_y: f32,
    present_this_frame: bool,
}

/// Per-entity fade-in / fade-out and velocity dead-reckoning tracker for 144 Hz overhead captions.
#[derive(Debug, Default)]
pub struct OverheadAnimator {
    entries: HashMap<u32, TrackedOverhead>,
}

impl OverheadAnimator {
    pub fn step(&mut self, incoming: &[OverheadCaption], cfg: &NpcOverheadConfig, dt_sec: f32) {
        self.step_at(incoming, cfg, dt_sec, Instant::now());
    }

    pub fn step_at(
        &mut self,
        incoming: &[OverheadCaption],
        cfg: &NpcOverheadConfig,
        dt_sec: f32,
        now: Instant,
    ) {
        let dt = dt_sec.clamp(0.001, 0.25);
        let fade_in_sec = (cfg.fade_in_ms.max(1) as f32) / 1000.0;
        let fade_out_sec = (cfg.fade_out_ms.max(1) as f32) / 1000.0;
        let follow_alpha = 1.0 - (-dt * 45.0).exp();

        for entry in self.entries.values_mut() {
            entry.present_this_frame = false;
        }

        for cap in incoming {
            if let Some(entry) = self.entries.get_mut(&cap.entity_id) {
                entry.present_this_frame = true;
                let dx = cap.screen_x - entry.last_sample_x;
                let dy = cap.screen_y - entry.last_sample_y;
                let dist_sq = dx * dx + dy * dy;

                if dist_sq >= TELEPORT_THRESHOLD_SQ {
                    entry.last_sample_x = cap.screen_x;
                    entry.last_sample_y = cap.screen_y;
                    entry.last_sample_time = now;
                    entry.vel_x = 0.0;
                    entry.vel_y = 0.0;
                    entry.pred_x = cap.screen_x;
                    entry.pred_y = cap.screen_y;
                } else if dist_sq >= MICRO_JITTER_DEADZONE_SQ {
                    let sample_dt = now
                        .saturating_duration_since(entry.last_sample_time)
                        .as_secs_f32()
                        .clamp(0.008, 0.12);
                    let raw_vx = (dx / sample_dt).clamp(-MAX_SCREEN_VELOCITY, MAX_SCREEN_VELOCITY);
                    let raw_vy = (dy / sample_dt).clamp(-MAX_SCREEN_VELOCITY, MAX_SCREEN_VELOCITY);
                    entry.vel_x = entry.vel_x * 0.35 + raw_vx * 0.65;
                    entry.vel_y = entry.vel_y * 0.35 + raw_vy * 0.65;
                    entry.last_sample_x = cap.screen_x;
                    entry.last_sample_y = cap.screen_y;
                    entry.last_sample_time = now;
                } else if now
                    .saturating_duration_since(entry.last_sample_time)
                    .as_secs_f32()
                    > 0.05
                {
                    entry.vel_x *= 0.5;
                    entry.vel_y *= 0.5;
                }

                let extrap_dt = now
                    .saturating_duration_since(entry.last_sample_time)
                    .as_secs_f32()
                    .min(MAX_EXTRAPOLATION_SEC);
                let target_x = entry.last_sample_x + entry.vel_x * extrap_dt;
                let target_y = entry.last_sample_y + entry.vel_y * extrap_dt;
                entry.pred_x += (target_x - entry.pred_x) * follow_alpha;
                entry.pred_y += (target_y - entry.pred_y) * follow_alpha;

                entry.caption = cap.clone();
                entry.fade = (entry.fade + dt / fade_in_sec).min(1.0);
            } else {
                self.entries.insert(
                    cap.entity_id,
                    TrackedOverhead {
                        caption: cap.clone(),
                        fade: (dt / fade_in_sec).min(1.0),
                        last_sample_x: cap.screen_x,
                        last_sample_y: cap.screen_y,
                        last_sample_time: now,
                        vel_x: 0.0,
                        vel_y: 0.0,
                        pred_x: cap.screen_x,
                        pred_y: cap.screen_y,
                        present_this_frame: true,
                    },
                );
            }
        }

        self.entries.retain(|_, entry| {
            if !entry.present_this_frame {
                entry.fade = (entry.fade - dt / fade_out_sec).max(0.0);
            }
            entry.fade > 0.001
        });
    }

    /// Returns true while any speaker is actively fading in or fading out.
    pub fn is_animating(&self) -> bool {
        self.entries
            .values()
            .any(|e| !e.present_this_frame || e.fade < 0.999)
    }

    /// Returns true if any speaker is currently tracked (active or fading out).
    pub fn has_any(&self) -> bool {
        !self.entries.is_empty()
    }

    /// Live speakers get slots before fading captions, nearest first within each group.
    pub fn resolved_captions(&self) -> Vec<OverheadCaption> {
        let mut entries: Vec<_> = self.entries.values().collect();
        entries.sort_by(|a, b| {
            b.present_this_frame
                .cmp(&a.present_this_frame)
                .then_with(|| a.caption.distance_m.total_cmp(&b.caption.distance_m))
                .then_with(|| a.caption.entity_id.cmp(&b.caption.entity_id))
        });
        entries
            .into_iter()
            .map(|e| {
                let mut c = e.caption.clone();
                c.screen_x = e.pred_x;
                c.screen_y = e.pred_y;
                c.alpha = (c.alpha * e.fade).clamp(0.0, 1.0);
                c
            })
            .collect()
    }
}

/// Compute effective pixel font size for an overhead caption.
#[inline]
pub fn compute_overhead_font_px(
    screen_width: f32,
    screen_height: f32,
    ui_scale: f32,
    native_size: NativeSubtitleSize,
    cfg: &NpcOverheadConfig,
    distance_scale: f32,
) -> f32 {
    let hud_scale = (screen_width / 1920.0).min(screen_height / 1080.0) * ui_scale;
    let native_factor = if cfg.follow_native_subtitle_size {
        native_size.scale_factor()
    } else {
        1.0
    };
    let raw = BASE_NATIVE_SUBTITLE_PX_1080P
        * hud_scale
        * native_factor
        * cfg.scale_multiplier.clamp(0.5, 2.5)
        * distance_scale.clamp(0.55, 1.25);
    raw.max(12.0 * hud_scale.max(0.5))
}

const SAFE_TOP: f32 = 0.04;
const RETICLE_TOP: f32 = 0.45;
pub(crate) const MAX_DISTANCE_SCALE: f32 = 1.05;

#[derive(Clone)]
pub(crate) struct OverheadLayout {
    pub primary: IDWriteTextLayout,
    pub secondary: Option<IDWriteTextLayout>,
    pub secondary_y: f32,
    pub font_px: f32,
    pub width: f32,
    pub height: f32,
}

impl OverheadLayout {
    pub fn new(
        text: &TextEngine,
        lines: (&str, Option<&str>),
        mut font_px: f32,
        max_width: f32,
        screen_height: f32,
        hud_scale: f32,
        max_scale: f32,
    ) -> Result<Self> {
        let available = ((RETICLE_TOP - SAFE_TOP) * screen_height - 10.0 * hud_scale) / max_scale;
        let layout = |s: &str, px| -> Result<_> {
            let format = text.create_format(
                text.native_family(),
                px,
                TextEngine::weight_normal(),
                false,
                TextAlign::Center,
                true,
                true,
            )?;
            let line = text.create_layout(s, &format, max_width, available)?;
            let (w, h) = TextEngine::measure_layout(&line);
            Ok((line, w, h))
        };

        loop {
            let (primary, pw, ph) = layout(lines.0, font_px)?;
            let (secondary, sw, sh) = match lines.1 {
                Some(s) => {
                    let (line, w, h) = layout(s, (font_px * 0.78).max(11.0))?;
                    (Some(line), w, h)
                }
                None => (None, 0.0, 0.0),
            };
            let secondary_y = ph
                + if secondary.is_some() {
                    3.0 * hud_scale
                } else {
                    0.0
                };
            let height = secondary_y + sh;
            if height <= available || font_px <= 12.0 {
                return Ok(Self {
                    primary,
                    secondary,
                    secondary_y,
                    font_px,
                    width: pw.max(sw).min(max_width),
                    height,
                });
            }
            // Shrinking wrapped lines reduces both their line height and their count.
            font_px = (font_px * (available.max(0.0) / height).sqrt())
                .floor()
                .min(font_px - 1.0)
                .max(12.0);
        }
    }
}

/// Lightweight 2D vertical-avoidance layout solver for simultaneous overhead speakers.
///
/// - Sorts nearer speakers first so closer NPCs keep their exact head anchor.
/// - Clamps inside screen safe margins and above the bottom native subtitle zone (`y <= 0.78 * H`).
/// - Tries above the anchor, then below. Leaves out captions without a safe vertical opening.
pub fn solve_overhead_layout(
    inputs: &[OverheadBoxInput],
    screen_w: f32,
    screen_h: f32,
    gap_px: f32,
) -> Vec<PlacedOverheadBox> {
    if inputs.is_empty() || screen_w <= 0.0 || screen_h <= 0.0 {
        return Vec::new();
    }

    let mut order: Vec<usize> = (0..inputs.len()).collect();
    order.sort_by(|&a, &b| {
        inputs[a]
            .distance_m
            .partial_cmp(&inputs[b].distance_m)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| inputs[a].entity_id.cmp(&inputs[b].entity_id))
    });

    let safe_margin_x = screen_w * 0.03;
    let safe_top = screen_h * SAFE_TOP;
    let safe_bottom = screen_h * 0.78; // Reserve bottom 22% for GTA VI native story subtitles

    // Center reticle exclusion zone
    let reticle = ScreenRect {
        x: screen_w * 0.44,
        y: screen_h * RETICLE_TOP,
        w: screen_w * 0.12,
        h: screen_h * 0.10,
    };

    let mut placed: Vec<PlacedOverheadBox> = Vec::with_capacity(inputs.len());
    let mut blocked = Vec::with_capacity(inputs.len() + 1);

    for idx in order {
        let item = &inputs[idx];
        let x = (item.anchor_x - item.width * 0.5).clamp(
            safe_margin_x,
            (screen_w - safe_margin_x - item.width).max(safe_margin_x),
        );
        let bottom = safe_bottom - item.height;
        if bottom < safe_top {
            continue;
        }
        let preferred = (item.anchor_y - item.height).clamp(safe_top, bottom);

        // Each horizontally overlapping obstacle rules out an open interval of top edges.
        blocked.clear();
        for r in std::iter::once(&reticle).chain(placed.iter().map(|b| &b.rect)) {
            if x - gap_px < r.x + r.w && x + item.width + gap_px > r.x {
                blocked.push((r.y - item.height - gap_px, r.y + r.h + gap_px));
            }
        }
        blocked.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let mut y = preferred;
        for &(lo, hi) in blocked.iter().rev() {
            if lo < y && y < hi {
                y = lo;
            }
        }
        if y < safe_top {
            y = preferred;
            for &(lo, hi) in &blocked {
                if lo < y && y < hi {
                    y = hi;
                }
            }
        }
        if y > bottom {
            continue;
        }
        placed.push(PlacedOverheadBox {
            entity_id: item.entity_id,
            rect: ScreenRect {
                x,
                y,
                w: item.width,
                h: item.height,
            },
        });
    }

    placed
}

#[allow(clippy::too_many_arguments)]
pub fn draw_overhead_captions(
    ctx: &ID2D1DeviceContext,
    text: &TextEngine,
    display: &DisplayColorInfo,
    captions: &[OverheadCaption],
    native_size: NativeSubtitleSize,
    cfg: &NpcOverheadConfig,
    width: f32,
    height: f32,
    ui_scale: f32,
    global_opacity: f32,
) -> Result<()> {
    if cfg.display == ChannelDisplayMode::Off || captions.is_empty() {
        return Ok(());
    }

    let hud_scale = (width / 1920.0).min(height / 1080.0) * ui_scale;
    let max_box_w = (460.0 * hud_scale).min(width * 0.36);

    struct Prepared<'a> {
        caption: &'a OverheadCaption,
        alpha: f32,
        layout: OverheadLayout,
    }

    let mut prepared: Vec<Prepared<'_>> = Vec::new();
    let mut box_inputs: Vec<OverheadBoxInput> = Vec::new();

    for cap in captions {
        if prepared.len() >= cfg.max_simultaneous.max(1) {
            break;
        }
        let alpha = (cap.alpha * global_opacity).clamp(0.0, 1.0);
        if alpha <= 0.01 {
            continue;
        }
        let (primary_str, secondary_str) =
            select_overhead_lines(&cap.source, &cap.translated, cfg.display);
        if primary_str.is_empty() {
            continue;
        }

        let font_px = compute_overhead_font_px(
            width,
            height,
            ui_scale,
            native_size,
            cfg,
            cap.distance_scale,
        );

        let layout = OverheadLayout::new(
            text,
            (primary_str, secondary_str),
            font_px,
            max_box_w,
            height,
            hud_scale,
            1.0,
        )?;

        box_inputs.push(OverheadBoxInput {
            entity_id: cap.entity_id,
            anchor_x: cap.screen_x * width,
            anchor_y: cap.screen_y * height,
            width: layout.width,
            height: layout.height,
            distance_m: cap.distance_m,
        });

        prepared.push(Prepared {
            caption: cap,
            alpha,
            layout,
        });
    }

    let placed = solve_overhead_layout(&box_inputs, width, height, 10.0 * hud_scale);

    // Draw pure text + soft dark outline/shadow ONLY (zero boxes, borders, or badges)
    for p_box in placed {
        let Some(item) = prepared
            .iter()
            .find(|p| p.caption.entity_id == p_box.entity_id)
        else {
            continue;
        };

        // Center the layout (which has max_box_w) over the solved rect
        let draw_x = p_box.rect.x + (p_box.rect.w - max_box_w) * 0.5;
        let draw_y = p_box.rect.y;
        let outline_r = (item.layout.font_px * 0.065).clamp(1.2, 2.4);
        let shadow_y = (item.layout.font_px * 0.08).clamp(1.2, 2.8);

        text.draw_outlined_layout(
            ctx,
            &item.layout.primary,
            draw_x,
            draw_y,
            display.hex(0xFAFAFA, item.alpha),
            outline_color(display, 0.92 * item.alpha),
            outline_r,
            shadow_y,
        )?;

        if let Some(ref sl) = item.layout.secondary {
            text.draw_outlined_layout(
                ctx,
                sl,
                draw_x,
                draw_y + item.layout.secondary_y,
                display.hex(0xE2E2E6, 0.90 * item.alpha),
                outline_color(display, 0.86 * item.alpha),
                (outline_r * 0.85).max(1.0),
                shadow_y * 0.75,
            )?;
        }
    }

    Ok(())
}

pub fn select_overhead_lines<'a>(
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
    fn native_subtitle_size_scales_overhead_font() {
        let cfg = NpcOverheadConfig::default();
        let s = compute_overhead_font_px(1920.0, 1080.0, 1.0, NativeSubtitleSize::Small, &cfg, 1.0);
        let m =
            compute_overhead_font_px(1920.0, 1080.0, 1.0, NativeSubtitleSize::Medium, &cfg, 1.0);
        let l = compute_overhead_font_px(1920.0, 1080.0, 1.0, NativeSubtitleSize::Large, &cfg, 1.0);
        assert!(s < m && m < l);
        assert!((m - BASE_NATIVE_SUBTITLE_PX_1080P).abs() < 1e-4);
        assert!((l / m - 1.22).abs() < 1e-4);

        // 4K scales proportionally (2x)
        let m_4k =
            compute_overhead_font_px(3840.0, 2160.0, 1.0, NativeSubtitleSize::Medium, &cfg, 1.0);
        assert!((m_4k - m * 2.0).abs() < 1e-3);
    }

    #[test]
    fn overlap_solver_separates_colliding_speakers_and_avoids_reticle() {
        let inputs = vec![
            OverheadBoxInput {
                entity_id: 1,
                anchor_x: 960.0,
                anchor_y: 540.0, // Right on center reticle
                width: 220.0,
                height: 36.0,
                distance_m: 6.0,
            },
            OverheadBoxInput {
                entity_id: 2,
                anchor_x: 965.0,
                anchor_y: 535.0, // Collides with speaker 1
                width: 220.0,
                height: 36.0,
                distance_m: 9.0,
            },
        ];

        let placed = solve_overhead_layout(&inputs, 1920.0, 1080.0, 10.0);
        assert_eq!(placed.len(), 2);

        let r1 = placed[0].rect;
        let r2 = placed[1].rect;
        // Must not overlap each other
        assert!(!r1.intersects(&r2, 0.0));

        // Must not overlap center reticle
        let reticle = ScreenRect {
            x: 1920.0 * 0.44,
            y: 1080.0 * 0.45,
            w: 1920.0 * 0.12,
            h: 1080.0 * 0.10,
        };
        assert!(!r1.intersects(&reticle, 0.0));
        assert!(!r2.intersects(&reticle, 0.0));
    }

    #[test]
    fn clustered_speakers_use_free_space_below_the_top_edge_and_reticle() {
        for anchor_y in [60.0, 540.0, 840.0] {
            let inputs: Vec<_> = (1..=4)
                .map(|entity_id| OverheadBoxInput {
                    entity_id,
                    anchor_x: 960.0,
                    anchor_y,
                    width: 310.0,
                    height: 102.5,
                    distance_m: entity_id as f32,
                })
                .collect();
            let placed = solve_overhead_layout(&inputs, 1920.0, 1080.0, 10.0);
            assert_eq!(placed.len(), 4);
            let reticle = ScreenRect {
                x: 844.8,
                y: 486.0,
                w: 230.4,
                h: 108.0,
            };
            for (i, b) in placed.iter().enumerate() {
                assert!(b.rect.y >= 43.19 && b.rect.y + b.rect.h <= 842.41);
                assert!(!b.rect.intersects(&reticle, 0.0), "{placed:?}");
                for prev in &placed[..i] {
                    assert!(!b.rect.intersects(&prev.rect, 9.99), "{placed:?}");
                }
            }
        }
    }

    #[test]
    fn crowded_column_keeps_the_nearest_caption_clear() {
        let inputs = [2, 1].map(|entity_id| OverheadBoxInput {
            entity_id,
            anchor_x: 500.0,
            anchor_y: 540.0,
            width: 310.0,
            height: 405.0,
            distance_m: entity_id as f32,
        });
        let placed = solve_overhead_layout(&inputs, 1920.0, 1080.0, 10.0);
        assert_eq!(placed.len(), 1);
        assert_eq!(placed[0].entity_id, 1);
        assert_eq!(placed[0].rect.y, 135.0);
    }

    #[test]
    fn live_speaker_gets_the_last_slot_before_a_nearer_departing_speaker() {
        let mut animator = OverheadAnimator::default();
        let cfg = NpcOverheadConfig {
            max_simultaneous: 1,
            ..Default::default()
        };
        let mut cap = OverheadCaption {
            entity_id: 1,
            screen_x: 0.4,
            screen_y: 0.35,
            distance_m: 2.0,
            distance_scale: 1.0,
            alpha: 1.0,
            source: "Hello!".into(),
            translated: "你好！".into(),
        };
        animator.step(std::slice::from_ref(&cap), &cfg, 0.2);
        cap.entity_id = 2;
        cap.distance_m = 6.0;
        animator.step(&[cap], &cfg, 0.016);
        let resolved = animator.resolved_captions();
        assert_eq!(resolved[0].entity_id, 2);
        assert_eq!(resolved[1].entity_id, 1);
        assert!(resolved[1].alpha > 0.0 && resolved[1].alpha < 1.0);
    }

    #[test]
    fn overlap_solver_respects_bottom_native_subtitle_band() {
        let inputs = vec![OverheadBoxInput {
            entity_id: 42,
            anchor_x: 960.0,
            anchor_y: 1020.0, // Inside bottom native subtitle area
            width: 240.0,
            height: 40.0,
            distance_m: 5.0,
        }];
        let placed = solve_overhead_layout(&inputs, 1920.0, 1080.0, 10.0);
        assert_eq!(placed.len(), 1);
        assert!(placed[0].rect.y + placed[0].rect.h <= 1080.0 * 0.78 + 0.5);
    }

    #[test]
    fn overhead_animator_fades_in_out_and_smooths_position() {
        let cfg = NpcOverheadConfig {
            fade_in_ms: 100,
            fade_out_ms: 200,
            ..Default::default()
        };
        let mut anim = OverheadAnimator::default();
        let cap = OverheadCaption {
            entity_id: 7,
            screen_x: 0.40,
            screen_y: 0.35,
            distance_m: 6.0,
            distance_scale: 1.0,
            alpha: 1.0,
            source: "Hey!".to_string(),
            translated: "喂！".to_string(),
        };

        // Halfway through fade-in (50ms / 100ms = 0.5)
        anim.step(std::slice::from_ref(&cap), &cfg, 0.05);
        assert!(anim.is_animating());
        let resolved = anim.resolved_captions();
        assert_eq!(resolved.len(), 1);
        assert!((resolved[0].alpha - 0.5).abs() < 1e-4);

        // Complete fade-in
        anim.step(std::slice::from_ref(&cap), &cfg, 0.06);
        let resolved = anim.resolved_captions();
        assert!((resolved[0].alpha - 1.0).abs() < 1e-4);
        assert!(!anim.is_animating());

        // Tiny < 1.5px jitter stays locked inside deadzone
        let mut jitter = cap.clone();
        jitter.screen_x = 0.4002;
        anim.step(&[jitter], &cfg, 0.016);
        let resolved = anim.resolved_captions();
        assert!((resolved[0].screen_x - 0.40).abs() < 1e-5);

        let px_1080 =
            compute_overhead_font_px(1920.0, 1080.0, 1.0, NativeSubtitleSize::Medium, &cfg, 1.0);
        let px_4k =
            compute_overhead_font_px(3840.0, 2160.0, 1.0, NativeSubtitleSize::Medium, &cfg, 1.0);
        assert!((px_4k - px_1080 * 2.0).abs() < 0.5);

        // Real movement smoothly converges toward target without snapping
        let mut moved = cap.clone();
        moved.screen_x = 0.42;
        anim.step(&[moved], &cfg, 0.016);
        let resolved = anim.resolved_captions();
        assert!(resolved[0].screen_x > 0.405 && resolved[0].screen_x <= 0.425);

        // Large camera cut (>0.18) teleports immediately and resets velocity
        let mut cut = cap.clone();
        cut.screen_x = 0.75;
        anim.step(&[cut], &cfg, 0.016);
        let resolved = anim.resolved_captions();
        assert!((resolved[0].screen_x - 0.75).abs() < 1e-5);

        // Speaker stops talking -> fades out smoothly then disappears
        anim.step(&[], &cfg, 0.10);
        assert!(anim.is_animating());
        let resolved = anim.resolved_captions();
        assert_eq!(resolved.len(), 1);
        assert!((resolved[0].alpha - 0.5).abs() < 1e-4);

        anim.step(&[], &cfg, 0.12);
        assert!(anim.resolved_captions().is_empty());
        assert!(!anim.is_animating());
    }

    #[test]
    fn overhead_animator_extrapolates_velocity_between_30hz_samples() {
        let cfg = NpcOverheadConfig::default();
        let mut anim = OverheadAnimator::default();
        let t0 = Instant::now();
        let mut cap = OverheadCaption {
            entity_id: 99,
            screen_x: 0.30,
            screen_y: 0.50,
            distance_m: 5.0,
            distance_scale: 1.0,
            alpha: 1.0,
            source: "Move".into(),
            translated: "移动".into(),
        };
        anim.step_at(std::slice::from_ref(&cap), &cfg, 0.007, t0);

        let t1 = t0 + std::time::Duration::from_millis(33);
        cap.screen_x = 0.333;
        anim.step_at(std::slice::from_ref(&cap), &cfg, 0.007, t1);

        for step in 1..=4 {
            let t = t1 + std::time::Duration::from_millis(7 * step);
            anim.step_at(std::slice::from_ref(&cap), &cfg, 0.007, t);
        }
        let mid = anim.resolved_captions()[0].screen_x;
        assert!(mid > 0.333 && mid < 0.36);
    }

    #[test]
    fn bilingual_empty_translation_deduplicates_to_single_source_line() {
        assert_eq!(
            select_overhead_lines("Hands up!", "", ChannelDisplayMode::Bilingual),
            ("Hands up!", None)
        );
        assert_eq!(
            select_overhead_lines("Hands up!", "   ", ChannelDisplayMode::Bilingual),
            ("Hands up!", None)
        );
        assert_eq!(
            select_overhead_lines("Hands up!", "Hands up!", ChannelDisplayMode::Bilingual),
            ("Hands up!", None)
        );
        assert_eq!(
            crate::lyrics::select_lyric_lines(
                "Vice City nights",
                "",
                ChannelDisplayMode::Bilingual,
                true
            ),
            ("Vice City nights", None)
        );
    }
}
