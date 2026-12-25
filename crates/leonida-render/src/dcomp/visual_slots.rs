//! DirectComposition visual slot pools, layout viewports, and animation helpers.

use crate::lyrics::LyricsWindow;
use crate::overhead::OverheadLayout;
use anyhow::{Context, Result};
use leonida_core::config::{LeonidaConfig, MusicLyricsConfig};
use leonida_core::snapshot::LyricsPanelState;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::Instant;
use windows::Win32::Graphics::DirectComposition::{
    IDCompositionAnimation, IDCompositionDevice, IDCompositionEffectGroup,
    IDCompositionScaleTransform, IDCompositionSurface, IDCompositionVisual,
};

pub(super) const MAX_OVERHEAD_SLOTS: usize = 4;
pub(super) const MAX_OVERHEAD_SURFACE_W: u32 = 1280;

pub(super) const MAX_LYRICS_LINE_SLOTS: usize = 9;
pub(super) const MAX_LYRICS_LINE_SURFACE_W: u32 = 1536;
pub(super) const MAX_LYRICS_LINE_SURFACE_H: u32 = 640;

/// Helper to create a Cubic Ease-Out DComp animation: `f(t) = start + Δ * (1 - (1 - t/T)^3)`.
pub(super) unsafe fn create_cubic_ease_out(
    dcomp: &IDCompositionDevice,
    start: f32,
    end: f32,
    dur_sec: f64,
) -> Result<IDCompositionAnimation> {
    let anim = dcomp.CreateAnimation()?;
    let d = end - start;
    let t = dur_sec.max(0.016) as f32;
    let c1 = 3.0 * d / t;
    let c2 = -3.0 * d / (t * t);
    let c3 = d / (t * t * t);
    anim.AddCubic(0.0, start, c1, c2, c3)?;
    anim.End(dur_sec.max(0.016), end)?;
    Ok(anim)
}

#[inline]
pub(super) fn eval_cubic_ease_out(
    start: f32,
    end: f32,
    start_time: Instant,
    dur_sec: f64,
    now: Instant,
) -> f32 {
    if dur_sec <= 1e-6 {
        return end;
    }
    let u =
        (now.saturating_duration_since(start_time).as_secs_f64() / dur_sec).clamp(0.0, 1.0) as f32;
    let inv = 1.0 - u;
    start + (end - start) * (1.0 - inv * inv * inv)
}

pub(super) struct LyricsHashes {
    pub(super) track: u64,
    pub(super) chrome: u64,
    pub(super) state: u64,
}

impl LyricsHashes {
    pub(super) fn new(
        panel: &LyricsPanelState,
        window: &LyricsWindow<'_>,
        cfg: &LeonidaConfig,
        size: (u32, u32),
        white_scale: f32,
        alpha: f32,
    ) -> Self {
        let mut hash = DefaultHasher::new();
        panel.station_name.hash(&mut hash);
        panel.track_title.hash(&mut hash);
        panel.artist.hash(&mut hash);
        panel.duration_sec.to_bits().hash(&mut hash);
        let track = hash.finish();

        size.hash(&mut hash);
        white_scale.to_bits().hash(&mut hash);
        cfg.render.ui_scale.to_bits().hash(&mut hash);
        cfg.render.outline.hash(&mut hash);
        cfg.music.width_px.to_bits().hash(&mut hash);
        cfg.music.right_margin_px.to_bits().hash(&mut hash);
        cfg.music.show_header_card.hash(&mut hash);
        window.lines.is_empty().hash(&mut hash);
        let chrome = hash.finish();

        cfg.music.max_visible_lines.hash(&mut hash);
        (cfg.music.display as u8).hash(&mut hash);
        alpha.to_bits().hash(&mut hash);
        window.anchor.hash(&mut hash);
        window.active.hash(&mut hash);
        for line in window.lines {
            line.index.hash(&mut hash);
            line.source.hash(&mut hash);
            line.translated.hash(&mut hash);
        }
        Self {
            track,
            chrome,
            state: hash.finish(),
        }
    }
}

pub(super) struct LyricsViewport {
    pub(super) hud_scale: f32,
    pub(super) pad_x: f32,
    pub(super) pad_y: f32,
    pub(super) panel_x: f32,
    pub(super) panel_w: f32,
    pub(super) lyrics_y: f32,
    pub(super) lyrics_h: f32,
    pub(super) veil_left: f32,
    pub(super) veil_top: f32,
    pub(super) veil_bottom: f32,
}

impl LyricsViewport {
    pub(super) fn new(
        w: f32,
        h: f32,
        ui_scale: f32,
        music: &MusicLyricsConfig,
        header: bool,
        has_lines: bool,
    ) -> Self {
        // Match the right-side HUD lane above the radio caption band.
        let top = (h * 0.26).ceil();
        let bottom = (h * 0.69).floor();
        let room = (bottom - top).max(1.0);
        let header_pad = if header { 104.0 } else { 24.0 };
        let footer_pad = 24.0;
        let desired = (w / 1920.0).min(h / 1080.0) * ui_scale.clamp(0.5, 2.5);
        let hud_scale = desired.min(room / (header_pad + 260.0 + footer_pad));
        let pad_x = (8.0 * hud_scale).ceil();
        let pad_y = (6.0 * hud_scale).ceil();
        let max_panel_w = (w * 0.33).min(MAX_LYRICS_LINE_SURFACE_W as f32) - 2.0 * pad_x;
        let panel_w = (music.width_px.max(280.0) * hud_scale)
            .min(max_panel_w)
            .max(1.0);
        let margin = (music.right_margin_px * hud_scale)
            .clamp(pad_x, (w * 0.33 - panel_w - pad_x).max(pad_x));
        let panel_x = w - margin - panel_w;
        let header_h = if header {
            // DirectWrite enforces an 8px font minimum, even at the smallest UI scale.
            (header_pad * hud_scale).max(2.0 * 8.0 * 2.4 + 27.0 * hud_scale)
        } else {
            header_pad * hud_scale
        };
        let lyrics_y = (h * 0.32)
            .min(bottom - (260.0 + footer_pad) * hud_scale)
            .max(top + header_h);
        let lyrics_h = if has_lines {
            (h * 0.34)
                .max(260.0 * hud_scale)
                .min(bottom - lyrics_y - footer_pad * hud_scale)
                .max(1.0)
        } else {
            0.0
        };
        let veil_left = (panel_x - 36.0 * hud_scale).max(0.0);
        let veil_top = (lyrics_y - header_h).max(top);
        let veil_bottom = (lyrics_y + lyrics_h + footer_pad * hud_scale).min(bottom);
        Self {
            hud_scale,
            pad_x,
            pad_y,
            panel_x,
            panel_w,
            lyrics_y,
            lyrics_h,
            veil_left,
            veil_top,
            veil_bottom,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct LyricsLineCacheKey {
    pub(super) outline: bool,
    pub(super) track_hash: u64,
    pub(super) line_index: usize,
    pub(super) text_hash: u64,
    pub(super) is_active: bool,
    pub(super) white_scale_bits: u32,
    pub(super) panel_w_bits: u32,
    pub(super) hud_scale_bits: u32,
}

pub(super) struct LyricsLineSlot {
    pub(super) visual: IDCompositionVisual,
    pub(super) effect_group: IDCompositionEffectGroup,
    pub(super) scale_transform: IDCompositionScaleTransform,
    pub(super) surface: Option<IDCompositionSurface>,
    pub(super) surface_w: u32,
    pub(super) surface_h: u32,
    pub(super) bound_key: Option<(u64, usize)>,
    pub(super) cache_key: Option<LyricsLineCacheKey>,
    pub(super) visible: bool,
    pub(super) has_state: bool,
    pub(super) y_start: f32,
    pub(super) y_end: f32,
    pub(super) y_time: Instant,
    pub(super) y_dur: f64,
    pub(super) op_start: f32,
    pub(super) op_end: f32,
    pub(super) op_time: Instant,
    pub(super) op_dur: f64,
    pub(super) sc_start: f32,
    pub(super) sc_end: f32,
    pub(super) sc_time: Instant,
    pub(super) sc_dur: f64,
}

impl LyricsLineSlot {
    pub(super) fn new(dcomp: &IDCompositionDevice) -> Result<Self> {
        let visual = unsafe { dcomp.CreateVisual() }.context("CreateVisual(lyrics_line) failed")?;
        let effect_group = unsafe { dcomp.CreateEffectGroup() }
            .context("CreateEffectGroup(lyrics_line) failed")?;
        let scale_transform = unsafe { dcomp.CreateScaleTransform() }
            .context("CreateScaleTransform(lyrics_line) failed")?;
        unsafe {
            effect_group.SetOpacity2(0.0)?;
            visual.SetEffect(&effect_group)?;
            visual.SetTransform(&scale_transform)?;
        }
        let now = Instant::now();
        Ok(Self {
            visual,
            effect_group,
            scale_transform,
            surface: None,
            surface_w: 0,
            surface_h: 0,
            bound_key: None,
            cache_key: None,
            visible: false,
            has_state: false,
            y_start: 0.0,
            y_end: 0.0,
            y_time: now,
            y_dur: 0.0,
            op_start: 0.0,
            op_end: 0.0,
            op_time: now,
            op_dur: 0.0,
            sc_start: 1.0,
            sc_end: 1.0,
            sc_time: now,
            sc_dur: 0.0,
        })
    }

    pub(super) fn hide(&mut self) -> Result<bool> {
        if !self.visible {
            return Ok(false);
        }
        unsafe {
            self.effect_group.SetOpacity2(0.0)?;
            self.visual.SetContent(None)?;
        }
        self.visible = false;
        self.bound_key = None;
        self.cache_key = None;
        self.has_state = false;
        Ok(true)
    }
}

pub(super) struct LyricsVisualTree {
    pub(super) root_visual: IDCompositionVisual,
    pub(super) root_effect: IDCompositionEffectGroup,
    pub(super) chrome_visual: IDCompositionVisual,
    pub(super) chrome_surface: Option<IDCompositionSurface>,
    pub(super) chrome_w: u32,
    pub(super) chrome_h: u32,
    pub(super) chrome_cache_hash: u64,
    pub(super) viewport_visual: IDCompositionVisual,
    pub(super) line_slots: Vec<LyricsLineSlot>,
    pub(super) visible: bool,
    pub(super) last_state_hash: u64,
    pub(super) last_active_index: Option<usize>,
    pub(super) last_active_change: Instant,
}

impl LyricsVisualTree {
    pub(super) fn new(dcomp: &IDCompositionDevice) -> Result<Self> {
        let root_visual =
            unsafe { dcomp.CreateVisual() }.context("CreateVisual(lyrics_root) failed")?;
        let root_effect = unsafe { dcomp.CreateEffectGroup() }
            .context("CreateEffectGroup(lyrics_root) failed")?;
        let chrome_visual =
            unsafe { dcomp.CreateVisual() }.context("CreateVisual(lyrics_chrome) failed")?;
        let viewport_visual =
            unsafe { dcomp.CreateVisual() }.context("CreateVisual(lyrics_viewport) failed")?;

        let mut line_slots = Vec::with_capacity(MAX_LYRICS_LINE_SLOTS);
        for _ in 0..MAX_LYRICS_LINE_SLOTS {
            line_slots.push(LyricsLineSlot::new(dcomp)?);
        }

        unsafe {
            root_effect.SetOpacity2(0.0)?;
            root_visual.SetEffect(&root_effect)?;
            root_visual.AddVisual(&chrome_visual, false, None)?;
            root_visual.AddVisual(&viewport_visual, true, Some(&chrome_visual))?;
            for slot in &line_slots {
                viewport_visual.AddVisual(&slot.visual, false, None)?;
            }
        }

        Ok(Self {
            root_visual,
            root_effect,
            chrome_visual,
            chrome_surface: None,
            chrome_w: 0,
            chrome_h: 0,
            chrome_cache_hash: 0,
            viewport_visual,
            line_slots,
            visible: false,
            last_state_hash: u64::MAX,
            last_active_index: None,
            last_active_change: Instant::now() - std::time::Duration::from_secs(5),
        })
    }

    pub(super) fn invalidate(&mut self) {
        self.chrome_cache_hash = 0;
        self.last_state_hash = u64::MAX;
        for slot in &mut self.line_slots {
            slot.cache_key = None;
            slot.has_state = false;
        }
    }

    pub(super) fn hide_all(&mut self) -> Result<bool> {
        if !self.visible {
            return Ok(false);
        }
        unsafe {
            self.root_effect.SetOpacity2(0.0)?;
            self.chrome_visual.SetContent(None)?;
        }
        for slot in &mut self.line_slots {
            let _ = slot.hide();
        }
        self.visible = false;
        self.chrome_cache_hash = 0;
        self.last_state_hash = u64::MAX;
        self.last_active_index = None;
        Ok(true)
    }
}

pub(super) fn overhead_surface_size(w: f32, h: f32, pad: f32) -> (u32, u32) {
    let aligned = |size: f32| ((size + pad * 2.0).ceil() as u32 + 63) & !63;
    (aligned(w), aligned(h))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct OverheadCacheKey {
    pub(super) outline: bool,
    pub(super) entity_id: u32,
    pub(super) text_hash: u64,
    pub(super) font_px: u32,
    pub(super) hud_scale_bits: u32,
    pub(super) white_scale_bits: u32,
}

pub(super) struct OverheadVisualSlot {
    pub(super) visual: IDCompositionVisual,
    pub(super) effect_group: IDCompositionEffectGroup,
    pub(super) scale_transform: IDCompositionScaleTransform,
    pub(super) surface: Option<IDCompositionSurface>,
    pub(super) surface_w: u32,
    pub(super) surface_h: u32,
    pub(super) entity_id: Option<u32>,
    pub(super) cached_layout: Option<(OverheadCacheKey, OverheadLayout)>,
    pub(super) visible: bool,
    pub(super) has_pos: bool,
    // C0-continuous GPU scale animation state
    pub(super) has_scale: bool,
    pub(super) scale_start: f32,
    pub(super) scale_end: f32,
    pub(super) scale_start_time: Instant,
    pub(super) scale_dur_sec: f64,
}

impl OverheadVisualSlot {
    pub(super) fn new(dcomp: &IDCompositionDevice) -> Result<Self> {
        let visual = unsafe { dcomp.CreateVisual() }.context("CreateVisual(overhead) failed")?;
        let effect_group =
            unsafe { dcomp.CreateEffectGroup() }.context("CreateEffectGroup(overhead) failed")?;
        let scale_transform = unsafe { dcomp.CreateScaleTransform() }
            .context("CreateScaleTransform(overhead) failed")?;
        unsafe {
            effect_group.SetOpacity2(0.0)?;
            visual.SetEffect(&effect_group)?;
            visual.SetTransform(&scale_transform)?;
        }
        let now = Instant::now();
        Ok(Self {
            visual,
            effect_group,
            scale_transform,
            surface: None,
            surface_w: 0,
            surface_h: 0,
            entity_id: None,
            cached_layout: None,
            visible: false,
            has_pos: false,
            has_scale: false,
            scale_start: 1.0,
            scale_end: 1.0,
            scale_start_time: now,
            scale_dur_sec: 0.0,
        })
    }

    pub(super) fn current_displayed_scale(&self, now: Instant) -> f32 {
        if !self.has_scale || self.scale_dur_sec <= 1e-6 {
            return self.scale_end;
        }
        let elapsed = now
            .saturating_duration_since(self.scale_start_time)
            .as_secs_f64();
        let t = (elapsed / self.scale_dur_sec).clamp(0.0, 1.0) as f32;
        self.scale_start + (self.scale_end - self.scale_start) * t
    }

    pub(super) fn hide(&mut self) -> Result<bool> {
        if !self.visible {
            return Ok(false);
        }
        unsafe {
            self.effect_group.SetOpacity2(0.0)?;
            self.visual.SetContent(None)?;
        }
        self.visible = false;
        self.entity_id = None;
        self.cached_layout = None;
        self.has_pos = false;
        self.has_scale = false;
        Ok(true)
    }
}
