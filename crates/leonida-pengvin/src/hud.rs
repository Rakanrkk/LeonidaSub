//! GPU-composited PengVIn overlay renderer with content-hashed streaming RGBA8 canvas caching.

use crate::abi::Overlay;
use crate::raster::{OutlineStyle, StyledLine, TextAlign, TextRasterizer};
use leonida_core::caption_layout::{solve_overhead_around, OverheadBoxInput, ScreenRect};
use leonida_core::config::{ChannelDisplayMode, LeonidaConfig, OverlayAnchor};
use leonida_core::i18n::{Locale, Message};
use leonida_core::panel::PanelView;
use leonida_core::placement::{Bounds, LyricsViewport, RadioViewport};
use leonida_core::snapshot::{
    HudSnapshot, LyricsPanelState, PoliceHudState, PoliceVisualState, RadioCaptionState,
};
use rustc_hash::{FxHashMap, FxHasher};
use std::hash::{Hash, Hasher};

const SLOT_RADIO: u64 = 1;
const SLOT_POLICE_CAPTION: u64 = 2;
const SLOT_POLICE_CARD: u64 = 3;
const SLOT_POLICE_BANNER: u64 = 4;
const SLOT_LYRICS: u64 = 5;
const SLOT_PANEL_HEADER: u64 = 6;
const SLOT_PANEL_BODY: u64 = 7;
const SLOT_PANEL_FOOTER: u64 = 8;
const SLOT_LAYOUT_GUIDE: u64 = 9;
const SLOT_OVERHEAD_BASE: u64 = 0x1000_0000;

#[derive(Clone, Copy)]
struct CanvasSlot {
    canvas_id: u32,
    content_hash: u64,
    width: u32,
    height: u32,
    used_this_frame: bool,
}

impl CanvasSlot {
    fn fit(&self, width: f32, height: f32) -> (f32, f32) {
        let scale = (width / self.width as f32)
            .min(height / self.height as f32)
            .min(1.0);
        (self.width as f32 * scale, self.height as f32 * scale)
    }

    fn draw(&self, overlay: &Overlay, rect: ScreenRect, alpha: f32) {
        overlay.canvas_draw(
            self.canvas_id,
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            [1.0, 1.0, 1.0, alpha.clamp(0.0, 1.0)],
        );
    }
}

#[derive(Default)]
pub struct CanvasCache {
    slots: FxHashMap<u64, CanvasSlot>,
}

impl CanvasCache {
    pub fn begin_frame(&mut self) {
        for slot in self.slots.values_mut() {
            slot.used_this_frame = false;
        }
    }

    pub fn sweep_unused(&mut self, overlay: &Overlay) {
        self.slots.retain(|_, slot| {
            if !slot.used_this_frame {
                overlay.canvas_destroy(slot.canvas_id);
                false
            } else {
                true
            }
        });
    }

    pub fn destroy_all(&mut self, overlay: &Overlay) {
        for (_, slot) in self.slots.drain() {
            overlay.canvas_destroy(slot.canvas_id);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_text_block(
        &mut self,
        overlay: &Overlay,
        raster: &mut TextRasterizer,
        slot_key: u64,
        content_hash: u64,
        lines: &[StyledLine],
        max_width: f32,
        outline: OutlineStyle,
        x: f32,
        y: f32,
        center_x: bool,
        alpha: f32,
    ) -> Option<(u32, u32)> {
        if alpha <= 0.001 {
            return None;
        }
        let slot = self.prepare(
            overlay,
            raster,
            slot_key,
            content_hash,
            lines,
            max_width,
            outline,
            None,
        )?;
        let w = slot.width as f32;
        let h = slot.height as f32;
        slot.draw(
            overlay,
            ScreenRect {
                x: if center_x { x - w * 0.5 } else { x },
                y,
                w,
                h,
            },
            alpha,
        );
        Some((slot.width, slot.height))
    }

    #[allow(clippy::too_many_arguments)]
    fn prepare(
        &mut self,
        overlay: &Overlay,
        raster: &mut TextRasterizer,
        slot_key: u64,
        content_hash: u64,
        lines: &[StyledLine],
        max_width: f32,
        outline: OutlineStyle,
        reflow_height: Option<f32>,
    ) -> Option<CanvasSlot> {
        let needs_upload = match self.slots.get(&slot_key) {
            Some(existing) => existing.content_hash != content_hash,
            None => true,
        };

        if needs_upload {
            let mut bmp = raster.rasterize_lines(lines, max_width, outline)?;
            if let Some(available) = reflow_height {
                if bmp.height as f32 > available {
                    // Reflow overlong captions before uniform scaling, keeping more of the line width.
                    let wider = max_width * (bmp.height as f32 / available).sqrt();
                    if let Some(reflow) = raster.rasterize_lines(lines, wider, outline) {
                        bmp = reflow;
                    }
                }
            }
            let stride = bmp.width * 4;
            let reuse_id = self.slots.get(&slot_key).and_then(|s| {
                if s.width == bmp.width && s.height == bmp.height {
                    Some(s.canvas_id)
                } else {
                    None
                }
            });

            let canvas_id = if let Some(id) = reuse_id {
                if !overlay.canvas_update(id, &bmp.rgba, stride) {
                    return None;
                }
                id
            } else {
                if let Some(old) = self.slots.remove(&slot_key) {
                    overlay.canvas_destroy(old.canvas_id);
                }
                let id = overlay.canvas_create(bmp.width, bmp.height)?;
                if !overlay.canvas_update(id, &bmp.rgba, stride) {
                    overlay.canvas_destroy(id);
                    return None;
                }
                id
            };

            self.slots.insert(
                slot_key,
                CanvasSlot {
                    canvas_id,
                    content_hash,
                    width: bmp.width,
                    height: bmp.height,
                    used_this_frame: true,
                },
            );
        }

        let slot = self.slots.get_mut(&slot_key)?;
        slot.used_this_frame = true;
        Some(*slot)
    }
}

pub struct PengvinHud {
    raster: TextRasterizer,
    cache: CanvasCache,
}

impl Default for PengvinHud {
    fn default() -> Self {
        Self::new()
    }
}

impl PengvinHud {
    pub fn new() -> Self {
        Self {
            raster: TextRasterizer::new(),
            cache: CanvasCache::default(),
        }
    }

    pub fn render(
        &mut self,
        overlay: &Overlay,
        cfg: &LeonidaConfig,
        snapshot: &HudSnapshot,
        panel: Option<&PanelView>,
    ) {
        if overlay.width < 16.0 || overlay.height < 16.0 {
            return;
        }
        self.cache.begin_frame();

        if cfg.general.enabled {
            let scale = (overlay.height / 1080.0).clamp(0.6, 2.5) * cfg.render.ui_scale;
            let radio = self.draw_radio(overlay, cfg, &snapshot.radio_caption, scale);
            let dispatch =
                if snapshot.police.visible && cfg.police.display != ChannelDisplayMode::Off {
                    self.draw_police(overlay, cfg, &snapshot.police, scale)
                } else {
                    None
                };
            let lyrics = self.draw_lyrics(overlay, cfg, &snapshot.lyrics);
            self.draw_overhead(overlay, cfg, snapshot, scale, &[radio, lyrics, dispatch]);
            if snapshot.layout_cursor.is_some() && panel.is_none() {
                crate::layout::draw(overlay, cfg);
                let locale = Locale::resolve(&cfg.general.ui_language, "en");
                self.draw_label(
                    overlay,
                    SLOT_LAYOUT_GUIDE,
                    StyledLine {
                        text: locale.text(Message::LayoutGuide).into(),
                        font_size: 18.0 * scale,
                        line_height: 24.0 * scale,
                        color: [192, 255, 235, 255],
                        bold: true,
                        align: TextAlign::Center,
                    },
                    ScreenRect {
                        x: overlay.width * 0.28,
                        y: overlay.height * 0.17,
                        w: overlay.width * 0.44,
                        h: overlay.height * 0.05,
                    },
                );
            }
        }

        if let Some(view) = panel {
            self.draw_settings_panel(overlay, view);
        }

        self.cache.sweep_unused(overlay);
    }

    pub fn destroy_all(&mut self, overlay: &Overlay) {
        self.cache.destroy_all(overlay);
    }

    fn prepare(
        &mut self,
        overlay: &Overlay,
        key: u64,
        lines: &[StyledLine],
        max_w: f32,
        reflow_height: Option<f32>,
    ) -> Option<CanvasSlot> {
        self.cache.prepare(
            overlay,
            &mut self.raster,
            key,
            hash_lines(lines, max_w as u32)
                ^ u64::from(reflow_height.unwrap_or_default().to_bits()),
            lines,
            max_w,
            OutlineStyle::default(),
            reflow_height,
        )
    }

    fn draw_overhead(
        &mut self,
        overlay: &Overlay,
        cfg: &LeonidaConfig,
        snapshot: &HudSnapshot,
        scale: f32,
        reserved: &[Option<ScreenRect>],
    ) {
        if snapshot.overhead_captions.is_empty() || cfg.npc.display == ChannelDisplayMode::Off {
            return;
        }
        let mut inputs = Vec::new();
        let mut captions = Vec::new();
        let max_w = (overlay.width * 0.34).clamp(220.0, 720.0);
        for cap in &snapshot.overhead_captions {
            let alpha = cap.alpha * cfg.render.opacity;
            if alpha <= 0.01 {
                continue;
            }
            let font_size =
                (22.0 * scale * cfg.npc.scale_multiplier * cap.distance_scale).clamp(13.0, 48.0);
            let lines = build_bilingual_lines(
                &cap.translated,
                &cap.source,
                cfg.npc.display,
                font_size,
                TextAlign::Center,
            );
            let key = SLOT_OVERHEAD_BASE ^ u64::from(cap.entity_id);
            let Some(slot) = self.prepare(overlay, key, &lines, max_w, None) else {
                continue;
            };
            let (width, height) = slot.fit(overlay.width * 0.94, overlay.height * 0.39);
            inputs.push(OverheadBoxInput {
                entity_id: cap.entity_id,
                anchor_x: cap.screen_x * overlay.width,
                anchor_y: cap.screen_y * overlay.height,
                width,
                height,
                distance_m: cap.distance_m,
            });
            captions.push((cap.entity_id, slot, alpha));
        }
        for placed in solve_overhead_around(
            &inputs,
            overlay.width,
            overlay.height,
            (10.0 * scale).max(4.0),
            reserved,
        ) {
            if let Some((_, slot, alpha)) =
                captions.iter().find(|(id, _, _)| *id == placed.entity_id)
            {
                slot.draw(overlay, placed.rect, *alpha);
            }
        }
    }

    fn draw_radio(
        &mut self,
        overlay: &Overlay,
        cfg: &LeonidaConfig,
        radio: &RadioCaptionState,
        scale: f32,
    ) -> Option<ScreenRect> {
        let alpha = radio.alpha * cfg.render.opacity;
        if !radio.visible || alpha <= 0.01 || cfg.radio.display == ChannelDisplayMode::Off {
            return None;
        }
        let font_size = (26.0 * scale).clamp(16.0, 56.0);
        let lines = build_bilingual_lines(
            &radio.translated,
            &radio.source,
            cfg.radio.display,
            font_size,
            TextAlign::Center,
        );
        let band = RadioViewport::new(
            overlay.width,
            overlay.height,
            cfg.render.ui_scale,
            &cfg.radio,
        );
        self.draw_caption(overlay, SLOT_RADIO, &lines, band, alpha)
    }

    fn draw_caption(
        &mut self,
        overlay: &Overlay,
        key: u64,
        lines: &[StyledLine],
        band: Bounds,
        alpha: f32,
    ) -> Option<ScreenRect> {
        let max_w = (band.right - band.left).max(1.0);
        let room = (band.bottom - band.top).max(1.0);
        let slot = self.prepare(overlay, key, lines, max_w, Some(room))?;
        let (w, h) = slot.fit(max_w, room);
        let rect = ScreenRect {
            x: (band.left + band.right - w) * 0.5,
            y: band.bottom - h,
            w,
            h,
        };
        slot.draw(overlay, rect, alpha);
        Some(rect)
    }

    fn draw_police(
        &mut self,
        overlay: &Overlay,
        cfg: &LeonidaConfig,
        police: &PoliceHudState,
        scale: f32,
    ) -> Option<ScreenRect> {
        let mut caption = None;
        if police.caption_visible && cfg.police.show_caption && police.caption_alpha > 0.01 {
            let font_size = (24.0 * scale).clamp(15.0, 52.0);
            let lines = build_bilingual_lines(
                &police.caption_translated,
                &police.caption_source,
                cfg.police.display,
                font_size,
                TextAlign::Center,
            );
            if !lines.is_empty() {
                let band =
                    Bounds::dispatch(overlay.width, overlay.height, cfg.render.ui_scale, cfg);
                caption = self.draw_caption(
                    overlay,
                    SLOT_POLICE_CAPTION,
                    &lines,
                    band,
                    police.caption_alpha * cfg.render.opacity,
                );
            }
        }

        if cfg.police.show_status_card && police.card_alpha > 0.01 && police.has_dispatch_facts() {
            let card_w = (340.0 * scale).clamp(240.0, 520.0);
            let card_h = (160.0 * scale).clamp(110.0, 260.0);
            let margin = 24.0 * scale;
            let (cx, cy) = match cfg.police.anchor {
                OverlayAnchor::TopRight => (overlay.width - card_w - margin, margin),
                OverlayAnchor::BelowWanted => {
                    (overlay.width - card_w - margin, margin + 72.0 * scale)
                }
                OverlayAnchor::TopLeft => (margin, margin),
                OverlayAnchor::BottomLeft => (margin, overlay.height - card_h - margin),
                OverlayAnchor::AboveMinimap => {
                    (margin, overlay.height - card_h - margin - 210.0 * scale)
                }
                OverlayAnchor::BottomRight => (
                    overlay.width - card_w - margin,
                    overlay.height - card_h - margin,
                ),
            };
            let alpha = police.card_alpha * cfg.render.opacity;
            overlay.rect(
                cx,
                cy,
                card_w,
                card_h,
                [0.06, 0.08, 0.12, 0.78 * alpha],
                10.0,
            );
            overlay.outline(
                cx,
                cy,
                card_w,
                card_h,
                [0.25, 0.55, 0.95, 0.55 * alpha],
                10.0,
                1.5,
            );
            let status_color = match police.visual_state {
                PoliceVisualState::VisualConfirmed => [0.95, 0.25, 0.25, alpha],
                PoliceVisualState::VisualLost => [0.95, 0.72, 0.20, alpha],
                PoliceVisualState::Searching => [0.30, 0.70, 1.0, alpha],
                PoliceVisualState::None => [0.60, 0.65, 0.72, alpha],
            };
            overlay.circle(
                cx + 18.0 * scale,
                cy + 20.0 * scale,
                5.5 * scale,
                status_color,
                0.0,
            );
            overlay.line(
                cx + 12.0 * scale,
                cy + 36.0 * scale,
                cx + card_w - 12.0 * scale,
                cy + 36.0 * scale,
                [1.0, 1.0, 1.0, 0.14 * alpha],
                1.0,
            );

            let mut lines = Vec::new();
            if !police.visual_headline.is_empty() {
                lines.push(StyledLine {
                    text: police.visual_headline.clone(),
                    font_size: 16.0 * scale,
                    line_height: 22.0 * scale,
                    color: [240, 245, 255, 255],
                    bold: true,
                    align: TextAlign::Left,
                });
            }
            if let Some(loc) = &police.location_text {
                lines.push(StyledLine {
                    text: loc.clone(),
                    font_size: 14.0 * scale,
                    line_height: 20.0 * scale,
                    color: [200, 220, 245, 255],
                    bold: false,
                    align: TextAlign::Left,
                });
            }
            if let Some(mob) = &police.mobility_text {
                lines.push(StyledLine {
                    text: mob.clone(),
                    font_size: 14.0 * scale,
                    line_height: 20.0 * scale,
                    color: [220, 225, 235, 255],
                    bold: false,
                    align: TextAlign::Left,
                });
            }
            if !lines.is_empty() {
                let text_w = card_w - 32.0 * scale;
                let hash = hash_lines(&lines, text_w as u32);
                self.cache.draw_text_block(
                    overlay,
                    &mut self.raster,
                    SLOT_POLICE_CARD,
                    hash,
                    &lines,
                    text_w,
                    OutlineStyle::default(),
                    cx + 28.0 * scale,
                    cy + 10.0 * scale,
                    false,
                    alpha,
                );
            }
        }

        if cfg.police.show_major_event_banner
            && police.major_event.visible
            && police.major_event.alpha > 0.01
        {
            let bw = (420.0 * scale).clamp(280.0, 680.0);
            let bh = (54.0 * scale).clamp(40.0, 88.0);
            let bx = (overlay.width - bw) * 0.5;
            let by = 28.0 * scale;
            let alpha = police.major_event.alpha * cfg.render.opacity;
            overlay.rect(bx, by, bw, bh, [0.45, 0.08, 0.08, 0.85 * alpha], 8.0);
            overlay.outline(bx, by, bw, bh, [1.0, 0.35, 0.30, 0.80 * alpha], 8.0, 1.5);
            overlay.triangle(
                bx + 22.0 * scale,
                by + 14.0 * scale,
                bx + 12.0 * scale,
                by + 36.0 * scale,
                bx + 32.0 * scale,
                by + 36.0 * scale,
                [1.0, 0.82, 0.20, alpha],
            );
            let lines = vec![StyledLine {
                text: format!(
                    "{} · {}",
                    police.major_event.title, police.major_event.detail
                ),
                font_size: 16.0 * scale,
                line_height: 22.0 * scale,
                color: [255, 245, 240, 255],
                bold: true,
                align: TextAlign::Left,
            }];
            let hash = hash_lines(&lines, (bw - 48.0 * scale) as u32);
            self.cache.draw_text_block(
                overlay,
                &mut self.raster,
                SLOT_POLICE_BANNER,
                hash,
                &lines,
                bw - 48.0 * scale,
                OutlineStyle::default(),
                bx + 40.0 * scale,
                by + 14.0 * scale,
                false,
                alpha,
            );
        }
        caption
    }

    fn draw_lyrics(
        &mut self,
        overlay: &Overlay,
        cfg: &LeonidaConfig,
        lyrics: &LyricsPanelState,
    ) -> Option<ScreenRect> {
        let alpha = lyrics.alpha * cfg.render.opacity;
        let header = cfg.music.show_header_card && !lyrics.track_title.is_empty();
        if !lyrics.visible
            || alpha <= 0.01
            || (lyrics.lines.is_empty() && !header)
            || cfg.music.display == ChannelDisplayMode::Off
        {
            return None;
        }
        let view = LyricsViewport::new(
            overlay.width,
            overlay.height,
            cfg.render.ui_scale,
            &cfg.music,
            header,
            !lyrics.lines.is_empty(),
        );
        let scale = view.hud_scale;
        let text_scale = scale * cfg.music.font_scale;
        let mut lines = Vec::new();
        if header {
            lines.push(StyledLine {
                text: if lyrics.artist.is_empty() {
                    lyrics.track_title.clone()
                } else {
                    format!("{} — {}", lyrics.track_title, lyrics.artist)
                },
                font_size: 14.0 * scale,
                line_height: 20.0 * scale,
                color: [220, 200, 240, 255],
                bold: true,
                align: TextAlign::Left,
            });
        }
        let count = cfg.music.max_visible_lines.max(1).min(lyrics.lines.len());
        let active = lyrics
            .lines
            .iter()
            .position(|l| l.is_active)
            .unwrap_or_else(|| {
                lyrics
                    .lines
                    .partition_point(|line| line.start_sec <= lyrics.position_sec)
            });
        let start = active
            .saturating_sub(count / 2)
            .min(lyrics.lines.len() - count);
        for line in &lyrics.lines[start..start + count] {
            let color = if line.is_active {
                [255, 255, 255, 255]
            } else {
                [185, 190, 200, 210]
            };
            let text = pick_single_or_bilingual(&line.translated, &line.source, cfg.music.display);
            if !text.is_empty() {
                lines.push(StyledLine {
                    text,
                    font_size: (if line.is_active { 17.0 } else { 14.0 }) * text_scale,
                    line_height: 22.0 * text_scale,
                    color,
                    bold: line.is_active,
                    align: TextAlign::Left,
                });
            }
        }
        let text_width = view.panel_w;
        let ScreenRect { x, y, w, h } = view.bounds().into();
        let text_height = (h - 36.0 * scale).max(1.0);
        let slot = self.prepare(overlay, SLOT_LYRICS, &lines, text_width, Some(text_height))?;
        let background = cfg.music.background_opacity * alpha;
        overlay.rect(x, y, w, h, [0.05, 0.06, 0.10, 0.72 * background], 10.0);
        overlay.outline(x, y, w, h, [1.0, 1.0, 1.0, 0.18 * background], 10.0, 1.0);
        // Equalizer bars motif.
        for i in 0..4 {
            let bh = (8.0 + ((i * 5 + 3) % 12) as f32) * scale;
            overlay.rect(
                x + (14.0 + i as f32 * 5.0) * scale,
                y + 24.0 * scale - bh,
                3.0 * scale,
                bh,
                [0.98, 0.45, 0.72, background],
                1.0,
            );
        }

        let (tw, th) = slot.fit(text_width, text_height);
        slot.draw(
            overlay,
            ScreenRect {
                x: view.panel_x,
                y: y + (h - th) * 0.5 + 10.0 * scale,
                w: tw,
                h: th,
            },
            alpha,
        );
        Some(ScreenRect { x, y, w, h })
    }

    fn draw_label(&mut self, overlay: &Overlay, key: u64, line: StyledLine, area: ScreenRect) {
        let centered = line.align == TextAlign::Center;
        let Some(slot) = self.prepare(overlay, key, &[line], area.w * 2.0, None) else {
            return;
        };
        let (w, h) = slot.fit(area.w, area.h);
        slot.draw(
            overlay,
            ScreenRect {
                x: if centered {
                    area.x + (area.w - w) * 0.5
                } else {
                    area.x
                },
                y: area.y + (area.h - h) * 0.5,
                w,
                h,
            },
            1.0,
        );
    }

    fn draw_settings_panel(&mut self, overlay: &Overlay, view: &PanelView) {
        if overlay.width < 16.0 || overlay.height < 16.0 || view.tabs.is_empty() {
            return;
        }
        let panel_width = 32.0 + 114.0 * view.tabs.len() as f32;
        let panel_height = (112.0 + 34.0 * view.rows.len() as f32).max(480.0);
        let scale = (overlay.height / 1080.0)
            .clamp(0.7, 2.0)
            .min(overlay.width * 0.86 / panel_width)
            .min(overlay.height * 0.84 / panel_height);
        let pw = panel_width * scale;
        let ph = panel_height * scale;
        let px = (overlay.width - pw) * 0.5;
        let py = (overlay.height - ph) * 0.5;

        overlay.rect(px, py, pw, ph, [0.07, 0.08, 0.12, 0.90], 14.0);
        overlay.outline(px, py, pw, ph, [1.0, 1.0, 1.0, 0.22], 14.0, 1.5);

        // Tabs bar highlight.
        let tab_w = (pw - 32.0 * scale) / view.tabs.len() as f32;
        let tab_x = px + 16.0 * scale + view.page as f32 * tab_w;
        overlay.rect(
            tab_x,
            py + 14.0 * scale,
            tab_w - 4.0 * scale,
            30.0 * scale,
            [0.25, 0.52, 0.96, 0.38],
            6.0,
        );
        overlay.line(
            px + 16.0 * scale,
            py + 50.0 * scale,
            px + pw - 16.0 * scale,
            py + 50.0 * scale,
            [1.0, 1.0, 1.0, 0.15],
            1.0,
        );

        for (idx, tab) in view.tabs.iter().enumerate() {
            let header = StyledLine {
                text: (*tab).into(),
                font_size: 15.0 * scale,
                line_height: 19.0 * scale,
                color: [240, 245, 255, 255],
                bold: true,
                align: TextAlign::Center,
            };
            self.draw_label(
                overlay,
                SLOT_PANEL_HEADER | ((idx as u64) << 32),
                header,
                ScreenRect {
                    x: px + 19.0 * scale + idx as f32 * tab_w,
                    y: py + 13.0 * scale,
                    w: tab_w - 10.0 * scale,
                    h: 32.0 * scale,
                },
            );
        }

        // Selected row highlight + toggle pills.
        let row_h = 34.0 * scale;
        let rows_top = py + 62.0 * scale;
        for (idx, row) in view.rows.iter().enumerate() {
            let ry = rows_top + idx as f32 * row_h;
            if ry + row_h > py + ph - 44.0 * scale {
                break;
            }
            if idx == view.selected {
                overlay.rect(
                    px + 14.0 * scale,
                    ry,
                    pw - 28.0 * scale,
                    row_h - 4.0 * scale,
                    [0.25, 0.52, 0.96, 0.28],
                    6.0,
                );
            }
            if let Some(on) = row.switch {
                let sx = px + pw - 56.0 * scale;
                let sy = ry + 6.0 * scale;
                overlay.rect(
                    sx,
                    sy,
                    34.0 * scale,
                    18.0 * scale,
                    if on {
                        [0.22, 0.72, 0.45, 0.95]
                    } else {
                        [0.35, 0.38, 0.44, 0.85]
                    },
                    9.0 * scale,
                );
                let knob_x = if on {
                    sx + 25.0 * scale
                } else {
                    sx + 9.0 * scale
                };
                overlay.circle(
                    knob_x,
                    sy + 9.0 * scale,
                    6.5 * scale,
                    [1.0, 1.0, 1.0, 1.0],
                    0.0,
                );
            }
            let label = StyledLine {
                text: if row.value.is_empty() {
                    row.label.into()
                } else {
                    format!("{}:  {}", row.label, row.value)
                },
                font_size: 16.0 * scale,
                line_height: 20.0 * scale,
                color: if idx == view.selected {
                    [255, 255, 255, 255]
                } else {
                    [215, 222, 232, 240]
                },
                bold: idx == view.selected,
                align: TextAlign::Left,
            };
            self.draw_label(
                overlay,
                SLOT_PANEL_BODY | ((idx as u64) << 32),
                label,
                ScreenRect {
                    x: px + 22.0 * scale,
                    y: ry - 2.0 * scale,
                    w: pw - 84.0 * scale,
                    h: row_h,
                },
            );
        }

        // Footer hints.
        let hints_text = match view.notice {
            Some((message, _)) => message.to_owned(),
            None => view
                .hints
                .iter()
                .map(|(k, v)| format!("[{k}] {v}"))
                .collect::<Vec<_>>()
                .join("   "),
        };
        if !hints_text.is_empty() {
            let footer = StyledLine {
                text: hints_text,
                font_size: 13.0 * scale,
                line_height: 20.0 * scale,
                color: match view.notice {
                    Some((_, true)) => [255, 180, 137, 255],
                    Some((_, false)) => [112, 230, 206, 255],
                    None => [180, 190, 205, 230],
                },
                bold: false,
                align: TextAlign::Left,
            };
            self.draw_label(
                overlay,
                SLOT_PANEL_FOOTER,
                footer,
                ScreenRect {
                    x: px + 18.0 * scale,
                    y: py + ph - 38.0 * scale,
                    w: pw - 36.0 * scale,
                    h: 32.0 * scale,
                },
            );
        }
    }
}

fn build_bilingual_lines(
    translated: &str,
    source: &str,
    mode: ChannelDisplayMode,
    font_size: f32,
    align: TextAlign,
) -> Vec<StyledLine> {
    let mut lines = Vec::new();
    let tr = translated.trim();
    let src = source.trim();
    match mode {
        ChannelDisplayMode::Off => {}
        ChannelDisplayMode::SourceOnly => {
            if !src.is_empty() {
                lines.push(StyledLine {
                    text: src.to_owned(),
                    font_size,
                    line_height: font_size * 1.3,
                    color: [255, 255, 255, 255],
                    bold: false,
                    align,
                });
            }
        }
        ChannelDisplayMode::TargetOnly => {
            let primary = if !tr.is_empty() { tr } else { src };
            if !primary.is_empty() {
                lines.push(StyledLine {
                    text: primary.to_owned(),
                    font_size,
                    line_height: font_size * 1.3,
                    color: [255, 255, 255, 255],
                    bold: false,
                    align,
                });
            }
        }
        ChannelDisplayMode::Bilingual => {
            if !tr.is_empty() {
                lines.push(StyledLine {
                    text: tr.to_owned(),
                    font_size,
                    line_height: font_size * 1.3,
                    color: [255, 255, 255, 255],
                    bold: false,
                    align,
                });
                if !src.is_empty() && src != tr {
                    lines.push(StyledLine {
                        text: src.to_owned(),
                        font_size: (font_size * 0.82).max(12.0),
                        line_height: (font_size * 0.82 * 1.25).max(16.0),
                        color: [215, 225, 240, 235],
                        bold: false,
                        align,
                    });
                }
            } else if !src.is_empty() {
                lines.push(StyledLine {
                    text: src.to_owned(),
                    font_size,
                    line_height: font_size * 1.3,
                    color: [255, 255, 255, 255],
                    bold: false,
                    align,
                });
            }
        }
    }
    lines
}

fn pick_single_or_bilingual(translated: &str, source: &str, mode: ChannelDisplayMode) -> String {
    let tr = translated.trim();
    let src = source.trim();
    match mode {
        ChannelDisplayMode::Off => String::new(),
        ChannelDisplayMode::SourceOnly => src.to_owned(),
        ChannelDisplayMode::TargetOnly => {
            if !tr.is_empty() {
                tr.to_owned()
            } else {
                src.to_owned()
            }
        }
        ChannelDisplayMode::Bilingual => {
            if !tr.is_empty() && !src.is_empty() && tr != src {
                format!("{tr}  ·  {src}")
            } else if !tr.is_empty() {
                tr.to_owned()
            } else {
                src.to_owned()
            }
        }
    }
}

fn hash_lines(lines: &[StyledLine], max_width_px: u32) -> u64 {
    let mut h = FxHasher::default();
    max_width_px.hash(&mut h);
    for line in lines {
        line.text.hash(&mut h);
        line.font_size.to_bits().hash(&mut h);
        line.line_height.to_bits().hash(&mut h);
        line.color.hash(&mut h);
        line.bold.hash(&mut h);
        (line.align as u8).hash(&mut h);
    }
    h.finish()
}

#[cfg(test)]
pub(crate) mod test_overlay {
    use super::*;
    use crate::abi::{MeshVertex, Utf8};
    use leonida_core::OverheadCaption;
    use std::sync::atomic::{AtomicU32, Ordering};

    #[derive(Default)]
    pub struct MockOverlayState {
        pub next_id: AtomicU32,
        pub create_calls: AtomicU32,
        pub update_calls: AtomicU32,
        pub draw_calls: AtomicU32,
        pub destroy_calls: AtomicU32,
        pub rect_calls: AtomicU32,
        pub canvases: parking_lot::Mutex<Vec<(u32, ScreenRect)>>,
        pub panels: parking_lot::Mutex<Vec<ScreenRect>>,
    }

    pub fn make_mock_overlay(state: &MockOverlayState) -> Overlay {
        unsafe extern "C" fn rect(
            ctx: usize,
            x: f32,
            y: f32,
            w: f32,
            h: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
        ) {
            (*(ctx as *const MockOverlayState))
                .panels
                .lock()
                .push(ScreenRect { x, y, w, h });
            (*(ctx as *const MockOverlayState))
                .rect_calls
                .fetch_add(1, Ordering::Relaxed);
        }
        unsafe extern "C" fn outline(
            _: usize,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
        ) {
        }
        unsafe extern "C" fn line(
            _: usize,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
        ) {
        }
        unsafe extern "C" fn text(
            _: usize,
            _: f32,
            _: f32,
            _: Utf8,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: i32,
        ) {
        }
        unsafe extern "C" fn measure(_: usize, _: Utf8, _: f32, _: *mut f32, _: *mut f32) {}
        unsafe extern "C" fn image(
            _: usize,
            _: Utf8,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
        ) -> i32 {
            1
        }
        unsafe extern "C" fn push_clip(_: usize, _: f32, _: f32, _: f32, _: f32) {}
        unsafe extern "C" fn pop_clip(_: usize) {}
        unsafe extern "C" fn canvas_create(ctx: usize, _: u32, _: u32) -> u32 {
            let st = &*(ctx as *const MockOverlayState);
            st.create_calls.fetch_add(1, Ordering::Relaxed);
            st.next_id.fetch_add(1, Ordering::Relaxed) + 1
        }
        unsafe extern "C" fn canvas_update(
            ctx: usize,
            _: u32,
            _: *const u8,
            _: usize,
            _: u32,
        ) -> i32 {
            (*(ctx as *const MockOverlayState))
                .update_calls
                .fetch_add(1, Ordering::Relaxed);
            1
        }
        unsafe extern "C" fn canvas_draw(
            ctx: usize,
            id: u32,
            x: f32,
            y: f32,
            w: f32,
            h: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
        ) -> i32 {
            (*(ctx as *const MockOverlayState))
                .canvases
                .lock()
                .push((id, ScreenRect { x, y, w, h }));
            (*(ctx as *const MockOverlayState))
                .draw_calls
                .fetch_add(1, Ordering::Relaxed);
            1
        }
        unsafe extern "C" fn canvas_destroy(ctx: usize, _: u32) {
            (*(ctx as *const MockOverlayState))
                .destroy_calls
                .fetch_add(1, Ordering::Relaxed);
        }
        unsafe extern "C" fn image_release(_: usize, _: Utf8) -> i32 {
            1
        }
        unsafe extern "C" fn image_load_memory(
            _: usize,
            _: u64,
            _: *const u8,
            _: usize,
            _: *mut u32,
            _: *mut u32,
        ) -> i32 {
            0
        }
        unsafe extern "C" fn image_draw_memory(
            _: usize,
            _: u64,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: i32,
        ) -> i32 {
            0
        }
        unsafe extern "C" fn image_release_memory(_: usize, _: u64) -> i32 {
            0
        }
        unsafe extern "C" fn canvas_update_rect(
            _: usize,
            _: u32,
            _: u32,
            _: u32,
            _: u32,
            _: u32,
            _: *const u8,
            _: usize,
            _: u32,
        ) -> i32 {
            1
        }
        unsafe extern "C" fn circle(
            _: usize,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
        ) {
        }
        unsafe extern "C" fn triangle(
            _: usize,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
        ) {
        }
        unsafe extern "C" fn rect_gradient(
            _: usize,
            _: f32,
            _: f32,
            _: f32,
            _: f32,
            _: *const [f32; 4],
        ) {
        }
        unsafe extern "C" fn draw_mesh(
            _: usize,
            _: u32,
            _: *const MeshVertex,
            _: usize,
            _: *const u32,
            _: usize,
        ) {
        }

        Overlay {
            size: std::mem::size_of::<Overlay>() as u32,
            ctx: state as *const MockOverlayState as usize,
            width: 1920.0,
            height: 1080.0,
            rect,
            outline,
            line,
            text,
            measure,
            image,
            push_clip,
            pop_clip,
            canvas_create,
            canvas_update,
            canvas_draw,
            canvas_destroy,
            image_add: image,
            image_release,
            image_load_memory,
            image_draw_memory,
            image_release_memory,
            canvas_update_rect,
            canvas_draw_add: canvas_draw,
            circle,
            triangle,
            rect_gradient,
            draw_mesh,
        }
    }

    #[test]
    fn moving_overhead_frames_reuse_canvas_with_zero_updates() {
        let state = MockOverlayState::default();
        let overlay = make_mock_overlay(&state);
        let cfg = LeonidaConfig::default();
        let mut hud = PengvinHud::new();
        let mut snap = HudSnapshot::default();
        snap.overhead_captions.push(OverheadCaption {
            entity_id: 42,
            screen_x: 0.40,
            screen_y: 0.50,
            distance_m: 8.0,
            distance_scale: 1.0,
            alpha: 1.0,
            source: "Hey, watch it!".to_owned(),
            translated: "嘿，小心点！".to_owned(),
        });

        for i in 0..30 {
            snap.overhead_captions[0].screen_x = 0.40 + (i as f32) * 0.005;
            snap.overhead_captions[0].alpha = 1.0 - (i as f32) * 0.01;
            hud.render(&overlay, &cfg, &snap, None);
        }

        assert_eq!(state.create_calls.load(Ordering::Relaxed), 1);
        assert_eq!(state.update_calls.load(Ordering::Relaxed), 1);
        assert_eq!(state.draw_calls.load(Ordering::Relaxed), 30);

        // Hiding the caption destroys the canvas slot cleanly.
        snap.overhead_captions.clear();
        hud.render(&overlay, &cfg, &snap, None);
        assert_eq!(state.destroy_calls.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn long_captions_and_nearby_heads_leave_story_dialogue_clear() {
        let mut hud = PengvinHud::new();
        let mut snap = HudSnapshot::default();
        leonida_probe::engine::fill_smoke_preview_snapshot(&mut snap, Default::default());
        snap.police.card_alpha = 0.0;
        snap.police.major_event.visible = false;
        snap.radio_caption.source = snap.radio_caption.source.repeat(4);
        snap.radio_caption.translated = snap.radio_caption.translated.repeat(4);
        for line in &mut snap.lyrics.lines {
            line.source = line.source.repeat(3);
        }
        snap.overhead_captions[0].screen_x = 0.5;
        snap.overhead_captions[0].screen_y = 0.76;
        let mut second = snap.overhead_captions[0].clone();
        second.entity_id = 42;
        second.screen_x = 0.92;
        second.screen_y = 0.61;
        snap.overhead_captions = vec![snap.overhead_captions[0].clone(), second];
        let mut cfg = LeonidaConfig::default();
        cfg.radio.display = ChannelDisplayMode::Bilingual;
        cfg.police.display = ChannelDisplayMode::Bilingual;
        cfg.music.show_header_card = true;
        let state = MockOverlayState::default();
        let mut overlay = make_mock_overlay(&state);
        for (w, h, scale) in [(1280., 720., 1.), (1920., 1080., 2.5), (2560., 1080., 0.5)] {
            cfg.render.ui_scale = scale;
            overlay.width = w;
            overlay.height = h;
            state.canvases.lock().clear();
            state.panels.lock().clear();
            hud.render(&overlay, &cfg, &snap, None);
            let draws = state.canvases.lock();
            let canvas = |key: u64| {
                draws
                    .iter()
                    .find(|(id, _)| *id == hud.cache.slots[&key].canvas_id)
                    .unwrap_or_else(|| {
                        panic!(
                            "slot={key} {w}x{h} UI {scale}, drawn={draws:?}, panels={:?}",
                            state.panels.lock()
                        )
                    })
                    .1
            };
            let radio = canvas(SLOT_RADIO);
            let dispatch = canvas(SLOT_POLICE_CAPTION);
            let lyrics = canvas(SLOT_LYRICS);
            let panel = state.panels.lock()[0];
            assert!(panel.y + panel.h <= h * 0.69 + 0.01);
            assert!(lyrics.y >= panel.y && lyrics.y + lyrics.h <= panel.y + panel.h);
            assert!(radio.y >= h * 0.70 - 0.01 && radio.y + radio.h <= h * 0.78);
            assert!(dispatch.y >= h * 1010.0 / 1080.0 && dispatch.y + dispatch.h <= h);
            for cap in &snap.overhead_captions {
                let rect = canvas(SLOT_OVERHEAD_BASE ^ u64::from(cap.entity_id));
                assert!(!rect.intersects(&radio, 0.0) && !rect.intersects(&panel, 0.0));
                assert!(rect.y + rect.h <= h * 0.78);
            }
            drop(draws);
            let uploads = state.update_calls.load(Ordering::Relaxed);
            hud.render(&overlay, &cfg, &snap, None);
            assert_eq!(state.update_calls.load(Ordering::Relaxed), uploads);
        }
    }

    #[test]
    fn disabling_all_preview_channels_removes_cards_banners_and_drag_handles() {
        let mut hud = PengvinHud::new();
        let mut snapshot = HudSnapshot::default();
        leonida_probe::engine::fill_smoke_preview_snapshot(&mut snapshot, Default::default());
        snapshot.layout_cursor = Some((0.5, 0.5));
        let state = MockOverlayState::default();
        let overlay = make_mock_overlay(&state);
        let mut cfg = LeonidaConfig::default();
        hud.render(&overlay, &cfg, &snapshot, None);
        assert!(hud.cache.slots.contains_key(&SLOT_POLICE_CARD));
        assert!(hud.cache.slots.contains_key(&SLOT_POLICE_BANNER));
        cfg.police.display = ChannelDisplayMode::Off;
        cfg.radio.display = ChannelDisplayMode::Off;
        cfg.music.display = ChannelDisplayMode::Off;
        cfg.npc.display = ChannelDisplayMode::Off;
        state.panels.lock().clear();
        state.canvases.lock().clear();
        hud.render(&overlay, &cfg, &snapshot, None);
        assert!(state.panels.lock().is_empty());
        assert_eq!(state.canvases.lock().len(), 1);
        assert!(hud.cache.slots.contains_key(&SLOT_LAYOUT_GUIDE));
    }

    #[test]
    fn localized_layout_rows_and_tabs_fit_the_panel() {
        let mut hud = PengvinHud::new();
        let state = MockOverlayState::default();
        let mut overlay = make_mock_overlay(&state);
        overlay.width = 1280.;
        overlay.height = 720.;
        let mut cfg = LeonidaConfig::default();
        let mut settings = leonida_core::panel::Settings::default();
        settings.open = true;
        for vk in [0xc7, 0x21] {
            settings.input(leonida_core::controls::Chord { vk, mods: 0 }, &mut cfg, &[]);
        }
        for locale in Locale::ALL {
            cfg.general.ui_language = locale.bcp47().into();
            let view = settings.view(&cfg, "en", &Default::default());
            state.canvases.lock().clear();
            state.panels.lock().clear();
            hud.render(&overlay, &cfg, &HudSnapshot::default(), Some(&view));
            let panel = state.panels.lock()[0];
            let draws = state.canvases.lock();
            assert_eq!(draws.len(), view.tabs.len() + view.rows.len() + 1);
            for (index, (_, rect)) in draws.iter().enumerate() {
                assert!(rect.x >= panel.x && rect.x + rect.w <= panel.x + panel.w);
                assert!(rect.y >= panel.y && rect.y + rect.h <= panel.y + panel.h);
                assert!(rect.h >= 14.0, "{locale:?} {index} {rect:?}");
                for (_, other) in &draws[..index] {
                    assert!(
                        !rect.intersects(other, 0.0),
                        "{locale:?} {rect:?} {other:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn small_and_zero_viewports_render_hud_and_panel_without_panicking() {
        let state = MockOverlayState::default();
        let mut overlay = make_mock_overlay(&state);
        let cfg = LeonidaConfig::default();
        let mut hud = PengvinHud::new();
        let mut snap = HudSnapshot::default();
        snap.overhead_captions.push(OverheadCaption {
            entity_id: 7,
            screen_x: 0.5,
            screen_y: 0.5,
            distance_m: 5.0,
            distance_scale: 1.0,
            alpha: 1.0,
            source: "Small viewport test".to_owned(),
            translated: "小窗口测试".to_owned(),
        });
        let mut settings = leonida_core::panel::Settings::default();
        settings.open = true;
        let panel = settings.view(&cfg, "en", &std::collections::BTreeMap::new());

        overlay.width = 320.0;
        overlay.height = 200.0;
        hud.render(&overlay, &cfg, &snap, Some(&panel));
        assert!(state.rect_calls.load(Ordering::Relaxed) > 0);

        overlay.width = 0.0;
        overlay.height = 0.0;
        hud.render(&overlay, &cfg, &snap, Some(&panel));
    }
}
