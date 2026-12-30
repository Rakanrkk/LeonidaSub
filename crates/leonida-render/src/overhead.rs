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
use leonida_core::caption_layout::{solve_overhead_around_dialogue_ordered, RETICLE_TOP, SAFE_TOP};
pub use leonida_core::caption_layout::{
    solve_overhead_layout, OverheadBoxInput, PlacedOverheadBox, ScreenRect,
};
use leonida_core::config::{ChannelDisplayMode, NpcOverheadConfig};
use leonida_core::i18n::Locale;
use leonida_core::snapshot::{NativeSubtitleSize, OverheadCaption};
use leonida_core::{HudSnapshot, LeonidaConfig};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Direct2D::ID2D1DeviceContext;
use windows::Win32::Graphics::DirectWrite::IDWriteTextLayout;

/// Reference base font size (at 1080p) aligned with GTA VI native subtitle medium preset.
pub const BASE_NATIVE_SUBTITLE_PX_1080P: f32 = 26.0;

/// Deadzone in normalized screen coordinates (~0.75 px at 1080p, ~1.5 px at 4K) to suppress bone micro-jitter.
const MICRO_JITTER_DEADZONE_SQ: f32 = (0.75 / 1920.0) * (0.75 / 1920.0);
const TELEPORT_THRESHOLD_SQ: f32 = 0.18 * 0.18;
const DEFAULT_TICK_DT_SEC: f32 = 1.0 / 30.0;
const MIN_TICK_DT_SEC: f32 = 0.008;
const MAX_TICK_DT_SEC: f32 = 0.080;
const MIN_RENDER_DELAY_SEC: f32 = 0.006;
const MAX_RENDER_DELAY_SEC: f32 = 0.045;
const MAX_EXTRAPOLATION_SEC: f32 = 0.016;
const EXTRAP_DECAY_RATE: f32 = 50.0;
const MAX_SCREEN_VELOCITY: f32 = 2.5;
const STABLE_ORDER_HYSTERESIS_M: f32 = 0.24;
const DISTANCE_SCALE_DEADZONE: f32 = 0.015;
const DISTANCE_SCALE_TAU_SEC: f32 = 0.12;

#[derive(Debug, Clone)]
pub struct ResolvedOverhead {
    pub caption: OverheadCaption,
}

#[inline]
fn monotone_tangent(d0: f32, d1: f32) -> f32 {
    if d0 * d1 <= 0.0 {
        0.0
    } else {
        (2.0 * d0 * d1 / (d0 + d1)).clamp(-MAX_SCREEN_VELOCITY, MAX_SCREEN_VELOCITY)
    }
}

#[inline]
fn eval_hermite(p0: f32, p1: f32, m0: f32, m1: f32, dt: f32, t: f32) -> f32 {
    let t2 = t * t;
    let t3 = t2 * t;
    let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10 = t3 - 2.0 * t2 + t;
    let h01 = -2.0 * t3 + 3.0 * t2;
    let h11 = t3 - t2;
    h00 * p0 + h10 * dt * m0 + h01 * p1 + h11 * dt * m1
}

#[derive(Debug, Clone)]
struct TrackedOverhead {
    caption: OverheadCaption,
    fade: f32,
    smooth_distance_scale: f32,
    samples: [(Instant, f32, f32); 3],
    sample_count: usize,
    avg_tick_dt: f32,
    last_sample_stationary: bool,
    pred_x: f32,
    pred_y: f32,
    present_this_frame: bool,
}

impl TrackedOverhead {
    fn new(caption: OverheadCaption, fade: f32, now: Instant) -> Self {
        let x = caption.screen_x;
        let y = caption.screen_y;
        let smooth_distance_scale = caption.distance_scale;
        Self {
            caption,
            fade,
            smooth_distance_scale,
            samples: [(now, x, y); 3],
            sample_count: 1,
            avg_tick_dt: DEFAULT_TICK_DT_SEC,
            last_sample_stationary: false,
            pred_x: x,
            pred_y: y,
            present_this_frame: true,
        }
    }

    #[inline]
    fn latest(&self) -> (Instant, f32, f32) {
        self.samples[self.sample_count - 1]
    }

    fn reset_samples(&mut self, t: Instant, x: f32, y: f32) {
        self.samples = [(t, x, y); 3];
        self.sample_count = 1;
        self.last_sample_stationary = false;
        self.pred_x = x;
        self.pred_y = y;
    }

    fn push_sample(&mut self, t: Instant, x: f32, y: f32, stationary: bool) {
        if self.sample_count < 3 {
            self.samples[self.sample_count] = (t, x, y);
            self.sample_count += 1;
        } else {
            self.samples[0] = self.samples[1];
            self.samples[1] = self.samples[2];
            self.samples[2] = (t, x, y);
        }
        self.last_sample_stationary = stationary;
    }

    fn evaluate(&self, now: Instant) -> (f32, f32) {
        if self.sample_count <= 1 {
            let (_, x, y) = self.samples[0];
            return (x, y);
        }
        let delay_sec = (self.avg_tick_dt * 0.85).clamp(MIN_RENDER_DELAY_SEC, MAX_RENDER_DELAY_SEC);
        let render_time = now
            .checked_sub(Duration::from_secs_f32(delay_sec))
            .unwrap_or(self.samples[0].0);

        let oldest = self.samples[0];
        if render_time <= oldest.0 {
            return (oldest.1, oldest.2);
        }

        let newest = self.samples[self.sample_count - 1];
        if render_time > newest.0 {
            let prev = self.samples[self.sample_count - 2];
            let dx = newest.1 - prev.1;
            let dy = newest.2 - prev.2;
            let seg_dt = newest.0.saturating_duration_since(prev.0).as_secs_f32();
            if seg_dt <= 1e-4 || dx * dx + dy * dy < MICRO_JITTER_DEADZONE_SQ {
                return (newest.1, newest.2);
            }
            let vx = (dx / seg_dt).clamp(-MAX_SCREEN_VELOCITY, MAX_SCREEN_VELOCITY);
            let vy = (dy / seg_dt).clamp(-MAX_SCREEN_VELOCITY, MAX_SCREEN_VELOCITY);
            let extrap = render_time
                .saturating_duration_since(newest.0)
                .as_secs_f32()
                .min(MAX_EXTRAPOLATION_SEC);
            let eff_dt = (1.0 - (-EXTRAP_DECAY_RATE * extrap).exp()) / EXTRAP_DECAY_RATE;
            return (newest.1 + vx * eff_dt, newest.2 + vy * eff_dt);
        }

        if self.sample_count == 2 {
            let s0 = self.samples[0];
            let s1 = self.samples[1];
            let seg_dt = s1.0.saturating_duration_since(s0.0).as_secs_f32();
            if seg_dt <= 1e-5 {
                return (s1.1, s1.2);
            }
            let t = (render_time.saturating_duration_since(s0.0).as_secs_f32() / seg_dt)
                .clamp(0.0, 1.0);
            let vx = ((s1.1 - s0.1) / seg_dt).clamp(-MAX_SCREEN_VELOCITY, MAX_SCREEN_VELOCITY);
            let vy = ((s1.2 - s0.2) / seg_dt).clamp(-MAX_SCREEN_VELOCITY, MAX_SCREEN_VELOCITY);
            return (
                eval_hermite(s0.1, s1.1, vx, vx, seg_dt, t),
                eval_hermite(s0.2, s1.2, vy, vy, seg_dt, t),
            );
        }

        let s0 = self.samples[0];
        let s1 = self.samples[1];
        let s2 = self.samples[2];
        let dt01 = s1.0.saturating_duration_since(s0.0).as_secs_f32();
        let dt12 = s2.0.saturating_duration_since(s1.0).as_secs_f32();
        let d01_x = if dt01 > 1e-5 {
            ((s1.1 - s0.1) / dt01).clamp(-MAX_SCREEN_VELOCITY, MAX_SCREEN_VELOCITY)
        } else {
            0.0
        };
        let d01_y = if dt01 > 1e-5 {
            ((s1.2 - s0.2) / dt01).clamp(-MAX_SCREEN_VELOCITY, MAX_SCREEN_VELOCITY)
        } else {
            0.0
        };
        let d12_x = if dt12 > 1e-5 {
            ((s2.1 - s1.1) / dt12).clamp(-MAX_SCREEN_VELOCITY, MAX_SCREEN_VELOCITY)
        } else {
            0.0
        };
        let d12_y = if dt12 > 1e-5 {
            ((s2.2 - s1.2) / dt12).clamp(-MAX_SCREEN_VELOCITY, MAX_SCREEN_VELOCITY)
        } else {
            0.0
        };
        let mid_mx = monotone_tangent(d01_x, d12_x);
        let mid_my = monotone_tangent(d01_y, d12_y);

        if render_time <= s1.0 {
            if dt01 <= 1e-5 {
                return (s1.1, s1.2);
            }
            let t =
                (render_time.saturating_duration_since(s0.0).as_secs_f32() / dt01).clamp(0.0, 1.0);
            (
                eval_hermite(s0.1, s1.1, d01_x, mid_mx, dt01, t),
                eval_hermite(s0.2, s1.2, d01_y, mid_my, dt01, t),
            )
        } else {
            if dt12 <= 1e-5 {
                return (s2.1, s2.2);
            }
            let t =
                (render_time.saturating_duration_since(s1.0).as_secs_f32() / dt12).clamp(0.0, 1.0);
            (
                eval_hermite(s1.1, s2.1, mid_mx, d12_x, dt12, t),
                eval_hermite(s1.2, s2.2, mid_my, d12_y, dt12, t),
            )
        }
    }
}

fn apply_stable_order_hysteresis(group: &mut [&TrackedOverhead], prev_order: &[u32]) {
    if group.len() < 2 || prev_order.is_empty() {
        return;
    }
    let rank = |id: u32| prev_order.iter().position(|&prev| prev == id);
    for _ in 0..group.len() {
        let mut swapped = false;
        for i in 0..group.len() - 1 {
            let a = group[i];
            let b = group[i + 1];
            if (a.caption.distance_m - b.caption.distance_m).abs() <= STABLE_ORDER_HYSTERESIS_M {
                if let (Some(ra), Some(rb)) = (rank(a.caption.entity_id), rank(b.caption.entity_id))
                {
                    if rb < ra {
                        group.swap(i, i + 1);
                        swapped = true;
                    }
                }
            }
        }
        if !swapped {
            break;
        }
    }
}

/// Per-entity fade-in / fade-out and delayed Cubic Hermite tracker for 144 Hz overhead captions.
#[derive(Debug, Default)]
pub struct OverheadAnimator {
    entries: HashMap<u32, TrackedOverhead>,
    prev_order: Vec<u32>,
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

        for entry in self.entries.values_mut() {
            entry.present_this_frame = false;
        }

        for cap in incoming {
            if let Some(entry) = self.entries.get_mut(&cap.entity_id) {
                entry.present_this_frame = true;
                let (last_time, last_x, last_y) = entry.latest();
                let dx = cap.screen_x - last_x;
                let dy = cap.screen_y - last_y;
                let dist_sq = dx * dx + dy * dy;

                if dist_sq >= TELEPORT_THRESHOLD_SQ {
                    entry.reset_samples(now, cap.screen_x, cap.screen_y);
                } else if dist_sq >= MICRO_JITTER_DEADZONE_SQ {
                    if now > last_time {
                        let sample_dt = now.duration_since(last_time).as_secs_f32();
                        if !entry.last_sample_stationary && (0.004..=0.12).contains(&sample_dt) {
                            entry.avg_tick_dt = (entry.avg_tick_dt * 0.75 + sample_dt * 0.25)
                                .clamp(MIN_TICK_DT_SEC, MAX_TICK_DT_SEC);
                        }
                        entry.push_sample(now, cap.screen_x, cap.screen_y, false);
                    }
                    let (px, py) = entry.evaluate(now);
                    entry.pred_x = px;
                    entry.pred_y = py;
                } else {
                    let idle_sec = now.saturating_duration_since(last_time).as_secs_f32();
                    if idle_sec >= entry.avg_tick_dt * 0.9 {
                        entry.push_sample(now, last_x, last_y, true);
                    }
                    let (px, py) = entry.evaluate(now);
                    entry.pred_x = px;
                    entry.pred_y = py;
                }

                if (cap.distance_scale - entry.smooth_distance_scale).abs()
                    > DISTANCE_SCALE_DEADZONE
                {
                    let alpha = 1.0 - (-dt / DISTANCE_SCALE_TAU_SEC).exp();
                    entry.smooth_distance_scale +=
                        (cap.distance_scale - entry.smooth_distance_scale) * alpha;
                }

                entry.caption = cap.clone();
                entry.fade = (entry.fade + dt / fade_in_sec).min(1.0);
            } else {
                self.entries.insert(
                    cap.entity_id,
                    TrackedOverhead::new(cap.clone(), (dt / fade_in_sec).min(1.0), now),
                );
            }
        }

        self.entries.retain(|_, entry| {
            if !entry.present_this_frame {
                entry.fade = (entry.fade - dt / fade_out_sec).max(0.0);
            }
            entry.fade > 0.001
        });

        self.prev_order = self
            .ordered_entries()
            .into_iter()
            .map(|e| e.caption.entity_id)
            .collect();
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

    fn ordered_entries(&self) -> Vec<&TrackedOverhead> {
        let mut entries: Vec<_> = self.entries.values().collect();
        entries.sort_by(|a, b| {
            b.present_this_frame
                .cmp(&a.present_this_frame)
                .then_with(|| a.caption.distance_m.total_cmp(&b.caption.distance_m))
                .then_with(|| a.caption.entity_id.cmp(&b.caption.entity_id))
        });
        let live_len = entries.partition_point(|e| e.present_this_frame);
        let (live, fading) = entries.split_at_mut(live_len);
        apply_stable_order_hysteresis(live, &self.prev_order);
        apply_stable_order_hysteresis(fading, &self.prev_order);
        entries
    }

    /// Live speakers get slots before fading captions, nearest first within each group
    /// with 24 cm band hysteresis against the previous frame's order.
    pub fn resolved_captions(&self) -> Vec<OverheadCaption> {
        self.ordered_entries()
            .into_iter()
            .map(|e| {
                let mut c = e.caption.clone();
                c.screen_x = e.pred_x;
                c.screen_y = e.pred_y;
                c.distance_scale = e.smooth_distance_scale;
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
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        text: &TextEngine,
        lines: (&str, Option<&str>),
        mut font_px: f32,
        max_width: f32,
        screen_height: f32,
        hud_scale: f32,
        max_scale: f32,
        locale: Locale,
    ) -> Result<Self> {
        let available = ((RETICLE_TOP - SAFE_TOP) * screen_height - 10.0 * hud_scale) / max_scale;
        let family = text.native_family_for_locale(locale);
        let bcp47 = locale.bcp47();
        let layout = |s: &str, px| -> Result<_> {
            let format = text.create_format_for_locale(
                &family,
                px,
                TextEngine::weight_normal(),
                false,
                TextAlign::Center,
                true,
                true,
                bcp47,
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

pub(crate) fn place_hud_overhead(
    inputs: &[OverheadBoxInput],
    w: f32,
    h: f32,
    gap: f32,
    snap: &HudSnapshot,
    cfg: &LeonidaConfig,
) -> Vec<PlacedOverheadBox> {
    if inputs.is_empty() {
        return Vec::new();
    }
    let reserved = crate::layout::overhead_reserved(snap, cfg, w, h)
        .map(|bounds| bounds.map(ScreenRect::from));
    solve_overhead_around_dialogue_ordered(
        inputs,
        w,
        h,
        gap.max(5.0),
        &reserved,
        snap.native_subtitle_size,
        snap.effective_dialogue_lines(),
    )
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
            Locale::ZhHans,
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

    let placed = solve_overhead_around_dialogue_ordered(
        &box_inputs,
        width,
        height,
        10.0 * hud_scale,
        &[],
        native_size,
        0,
    );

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
        let mut t = Instant::now();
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
        anim.step_at(std::slice::from_ref(&cap), &cfg, 0.05, t);
        assert!(anim.is_animating());
        let resolved = anim.resolved_captions();
        assert_eq!(resolved.len(), 1);
        assert!((resolved[0].alpha - 0.5).abs() < 1e-4);

        // Complete fade-in
        t += Duration::from_millis(60);
        anim.step_at(std::slice::from_ref(&cap), &cfg, 0.06, t);
        let resolved = anim.resolved_captions();
        assert!((resolved[0].alpha - 1.0).abs() < 1e-4);
        assert!(!anim.is_animating());

        // Tiny < 1.5px jitter stays locked inside deadzone
        let mut jitter = cap.clone();
        jitter.screen_x = 0.4002;
        t += Duration::from_millis(16);
        anim.step_at(&[jitter], &cfg, 0.016, t);
        let resolved = anim.resolved_captions();
        assert!((resolved[0].screen_x - 0.40).abs() < 1e-5);

        let px_1080 =
            compute_overhead_font_px(1920.0, 1080.0, 1.0, NativeSubtitleSize::Medium, &cfg, 1.0);
        let px_4k =
            compute_overhead_font_px(3840.0, 2160.0, 1.0, NativeSubtitleSize::Medium, &cfg, 1.0);
        assert!((px_4k - px_1080 * 2.0).abs() < 0.5);

        // Real movement smoothly interpolates toward target without snapping
        let mut moved = cap.clone();
        moved.screen_x = 0.42;
        t += Duration::from_millis(33);
        anim.step_at(std::slice::from_ref(&moved), &cfg, 0.033, t);
        t += Duration::from_millis(16);
        anim.step_at(&[moved], &cfg, 0.016, t);
        let resolved = anim.resolved_captions();
        assert!(resolved[0].screen_x > 0.405 && resolved[0].screen_x <= 0.42);

        // Large camera cut (>0.18) teleports immediately
        let mut cut = cap.clone();
        cut.screen_x = 0.75;
        t += Duration::from_millis(16);
        anim.step_at(&[cut], &cfg, 0.016, t);
        let resolved = anim.resolved_captions();
        assert!((resolved[0].screen_x - 0.75).abs() < 1e-5);

        // Speaker stops talking -> fades out smoothly then disappears
        t += Duration::from_millis(100);
        anim.step_at(&[], &cfg, 0.10, t);
        assert!(anim.is_animating());
        let resolved = anim.resolved_captions();
        assert_eq!(resolved.len(), 1);
        assert!((resolved[0].alpha - 0.5).abs() < 1e-4);

        t += Duration::from_millis(120);
        anim.step_at(&[], &cfg, 0.12, t);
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

        let t1 = t0 + Duration::from_millis(33);
        cap.screen_x = 0.333;
        anim.step_at(std::slice::from_ref(&cap), &cfg, 0.007, t1);

        let mut prev = anim.resolved_captions()[0].screen_x;
        for step in 1..=4 {
            let t = t1 + Duration::from_millis(7 * step);
            anim.step_at(std::slice::from_ref(&cap), &cfg, 0.007, t);
            let cur = anim.resolved_captions()[0].screen_x;
            assert!(
                cur > prev,
                "expected monotonic advance: prev={prev}, cur={cur}"
            );
            prev = cur;
        }
        assert!(prev > 0.32 && prev <= 0.334, "unexpected mid={prev}");
    }

    #[test]
    fn overhead_animator_damps_sudden_stop_without_large_overshoot() {
        let cfg = NpcOverheadConfig::default();
        let mut anim = OverheadAnimator::default();
        let mut t = Instant::now();
        let mut cap = OverheadCaption {
            entity_id: 77,
            screen_x: 0.20,
            screen_y: 0.40,
            distance_m: 4.0,
            distance_scale: 1.0,
            alpha: 1.0,
            source: "Stop".into(),
            translated: "停".into(),
        };
        anim.step_at(std::slice::from_ref(&cap), &cfg, 0.007, t);

        // Steady 30 Hz motion across 3 samples.
        for i in 1..=3 {
            t += Duration::from_millis(33);
            cap.screen_x = 0.20 + 0.03 * i as f32;
            anim.step_at(std::slice::from_ref(&cap), &cfg, 0.007, t);
        }
        let stop_x = cap.screen_x;
        let mut max_overshoot = 0.0f32;
        for _ in 0..30 {
            t += Duration::from_millis(7);
            anim.step_at(std::slice::from_ref(&cap), &cfg, 0.007, t);
            let x = anim.resolved_captions()[0].screen_x;
            max_overshoot = max_overshoot.max(x - stop_x);
        }
        assert!(
            max_overshoot < 0.003,
            "sudden-stop overshoot too large: {max_overshoot}"
        );
        let settled = anim.resolved_captions()[0].screen_x;
        assert!(
            (settled - stop_x).abs() < 1e-5,
            "settled={settled}, stop_x={stop_x}"
        );
    }

    #[test]
    fn overhead_animator_reverses_pan_direction_smoothly_without_snap() {
        let cfg = NpcOverheadConfig::default();
        let mut anim = OverheadAnimator::default();
        let mut t = Instant::now();
        let mut cap = OverheadCaption {
            entity_id: 88,
            screen_x: 0.30,
            screen_y: 0.45,
            distance_m: 5.0,
            distance_scale: 1.0,
            alpha: 1.0,
            source: "Pan".into(),
            translated: "转头".into(),
        };
        anim.step_at(std::slice::from_ref(&cap), &cfg, 0.007, t);

        // Move right at 30 Hz (33 ms): 0.30 -> 0.34 -> 0.38, then reverse left: 0.34 -> 0.30.
        let targets = [0.34, 0.38, 0.34, 0.30];
        let mut prev_x = cap.screen_x;
        let mut max_step = 0.0f32;
        let mut max_x = 0.0f32;
        for target in targets {
            for _ in 0..4 {
                t += Duration::from_millis(7);
                anim.step_at(std::slice::from_ref(&cap), &cfg, 0.007, t);
                let x = anim.resolved_captions()[0].screen_x;
                max_step = max_step.max((x - prev_x).abs());
                max_x = max_x.max(x);
                prev_x = x;
            }
            t += Duration::from_millis(5);
            cap.screen_x = target;
            anim.step_at(std::slice::from_ref(&cap), &cfg, 0.005, t);
            let x = anim.resolved_captions()[0].screen_x;
            max_step = max_step.max((x - prev_x).abs());
            max_x = max_x.max(x);
            prev_x = x;
        }
        for _ in 0..5 {
            t += Duration::from_millis(7);
            anim.step_at(std::slice::from_ref(&cap), &cfg, 0.007, t);
            let x = anim.resolved_captions()[0].screen_x;
            max_step = max_step.max((x - prev_x).abs());
            max_x = max_x.max(x);
            prev_x = x;
        }
        assert!(
            max_x <= 0.38 + 0.003,
            "reversal overshot peak 0.38: max_x={max_x}"
        );
        assert!(
            max_step < 0.02,
            "direction reversal caused snap: max_step={max_step}"
        );
    }

    #[test]
    fn place_hud_overhead_avoids_police_board_and_multiline_dialogue() {
        let mut snap = HudSnapshot {
            visible: true,
            native_subtitle_size: NativeSubtitleSize::Large,
            native_dialogue_active: true,
            native_dialogue_lines: 3,
            ..Default::default()
        };
        snap.police.visible = true;
        snap.police.card_alpha = 1.0;
        snap.police.location_text = Some("Ocean Beach".into());
        let mut cfg = LeonidaConfig::default();
        cfg.police.anchor = leonida_core::config::OverlayAnchor::TopLeft;

        let board = crate::police::board_bounds(
            &crate::police::PoliceView::from_hud(&snap, &cfg),
            1920.0,
            1080.0,
            1.0,
        )
        .expect("police board should be active");
        let board_rect = ScreenRect::from(board);

        let inputs = vec![
            OverheadBoxInput {
                entity_id: 1,
                anchor_x: (board.left + board.right) * 0.5,
                anchor_y: (board.top + board.bottom) * 0.5,
                width: 220.0,
                height: 40.0,
                distance_m: 4.0,
            },
            OverheadBoxInput {
                entity_id: 2,
                anchor_x: 960.0,
                anchor_y: 820.0,
                width: 220.0,
                height: 40.0,
                distance_m: 5.0,
            },
        ];
        let placed = place_hud_overhead(&inputs, 1920.0, 1080.0, 10.0, &snap, &cfg);
        assert_eq!(placed.len(), 2);
        let p1 = placed.iter().find(|p| p.entity_id == 1).unwrap();
        assert!(!p1.rect.intersects(&board_rect, 0.0));
        let p2 = placed.iter().find(|p| p.entity_id == 2).unwrap();
        let limit = leonida_core::caption_layout::dialogue_top_for_lines(
            1080.0,
            NativeSubtitleSize::Large,
            3,
        );
        assert!(p2.rect.y + p2.rect.h <= limit);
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

    #[test]
    fn stable_ordering_preserves_order_within_24cm_and_swaps_beyond() {
        let cfg = NpcOverheadConfig::default();
        let mut anim = OverheadAnimator::default();
        let mut t = Instant::now();
        let make = |entity_id, distance_m| OverheadCaption {
            entity_id,
            screen_x: 0.45,
            screen_y: 0.40,
            distance_m,
            distance_scale: 1.0,
            alpha: 1.0,
            source: format!("Line {entity_id}"),
            translated: format!("台词 {entity_id}"),
        };

        // Initial order: 1 (5.00 m) before 2 (5.05 m).
        anim.step_at(&[make(1, 5.00), make(2, 5.05)], &cfg, 0.016, t);
        let ids: Vec<u32> = anim
            .resolved_captions()
            .iter()
            .map(|c| c.entity_id)
            .collect();
        assert_eq!(ids, vec![1, 2]);

        // Oscillate by ±5 cm around equal distance -> order stays [1, 2].
        for &(d1, d2) in &[(5.05, 5.00), (4.98, 5.03), (5.08, 4.97), (5.12, 4.90)] {
            t += Duration::from_millis(16);
            anim.step_at(&[make(1, d1), make(2, d2)], &cfg, 0.016, t);
            let ids: Vec<u32> = anim
                .resolved_captions()
                .iter()
                .map(|c| c.entity_id)
                .collect();
            assert_eq!(ids, vec![1, 2], "flipped prematurely at ({d1}, {d2})");
        }

        // Crossing > 24 cm cleanly swaps order to [2, 1].
        t += Duration::from_millis(16);
        anim.step_at(&[make(1, 5.00), make(2, 4.70)], &cfg, 0.016, t);
        let ids: Vec<u32> = anim
            .resolved_captions()
            .iter()
            .map(|c| c.entity_id)
            .collect();
        assert_eq!(ids, vec![2, 1]);

        // Once swapped, small oscillation back stays [2, 1].
        t += Duration::from_millis(16);
        anim.step_at(&[make(1, 4.75), make(2, 4.82)], &cfg, 0.016, t);
        let ids: Vec<u32> = anim
            .resolved_captions()
            .iter()
            .map(|c| c.entity_id)
            .collect();
        assert_eq!(ids, vec![2, 1]);
    }

    #[test]
    fn distance_scale_smoothing_suppresses_tiny_jitter_and_converges() {
        let cfg = NpcOverheadConfig::default();
        let mut anim = OverheadAnimator::default();
        let mut t = Instant::now();
        let mut cap = OverheadCaption {
            entity_id: 5,
            screen_x: 0.50,
            screen_y: 0.40,
            distance_m: 6.0,
            distance_scale: 0.85,
            alpha: 1.0,
            source: "Hey".into(),
            translated: "嘿".into(),
        };

        anim.step_at(std::slice::from_ref(&cap), &cfg, 0.016, t);
        assert!((anim.resolved_captions()[0].distance_scale - 0.85).abs() < 1e-5);

        // Oscillations within ±0.015 deadzone do not move smooth_distance_scale.
        for scale in [0.858, 0.842, 0.860, 0.840] {
            t += Duration::from_millis(16);
            cap.distance_scale = scale;
            anim.step_at(std::slice::from_ref(&cap), &cfg, 0.016, t);
            assert!(
                (anim.resolved_captions()[0].distance_scale - 0.85).abs() < 1e-5,
                "jitter {scale} leaked past deadzone"
            );
        }

        // Real distance change smoothly converges toward 0.65 without snapping in 1 frame.
        cap.distance_scale = 0.65;
        t += Duration::from_millis(16);
        anim.step_at(std::slice::from_ref(&cap), &cfg, 0.016, t);
        let first_step = anim.resolved_captions()[0].distance_scale;
        assert!(
            first_step < 0.85 && first_step > 0.70,
            "expected smooth partial step, got {first_step}"
        );

        let mut prev = first_step;
        for _ in 0..30 {
            t += Duration::from_millis(16);
            anim.step_at(std::slice::from_ref(&cap), &cfg, 0.016, t);
            let cur = anim.resolved_captions()[0].distance_scale;
            assert!(cur <= prev + 1e-6);
            prev = cur;
        }
        assert!(
            (prev - 0.65).abs() <= DISTANCE_SCALE_DEADZONE + 0.005,
            "did not converge toward 0.65: {prev}"
        );
    }
}
