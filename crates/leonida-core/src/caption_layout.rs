//! Shared caption geometry in output pixels.

use crate::config::MusicLyricsConfig;

pub const SAFE_TOP: f32 = 0.04;
pub const RETICLE_TOP: f32 = 0.45;
pub const LYRICS_BOTTOM: f32 = 0.69;

pub fn dialogue_top(height: f32) -> f32 {
    (height * 0.78).floor()
}

pub struct RadioBand {
    pub top: f32,
    pub baseline_bottom: f32,
    pub clip_bottom: f32,
}

impl RadioBand {
    pub fn new(height: f32, margin: f32) -> Self {
        let clip_bottom = dialogue_top(height);
        // Preserve the old margin range while leaving space for two regular lines.
        let extra = (margin.clamp(142.0, 238.0) - 142.0) * 0.25;
        Self {
            top: (height * 0.70).ceil(),
            baseline_bottom: clip_bottom - (4.0 + extra) * (height / 1080.0),
            clip_bottom,
        }
    }

    pub fn bounds(&self, screen_width: f32, width: f32) -> ScreenRect {
        ScreenRect {
            x: (screen_width - width) * 0.5,
            y: self.top,
            w: width,
            h: self.clip_bottom - self.top,
        }
    }
}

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
    solve_overhead_around(inputs, screen_w, screen_h, gap_px, &[])
}

pub fn solve_overhead_around(
    inputs: &[OverheadBoxInput],
    screen_w: f32,
    screen_h: f32,
    gap_px: f32,
    reserved: &[Option<ScreenRect>],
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
    let safe_bottom = dialogue_top(screen_h) - gap_px.min(6.0);

    // Center reticle exclusion zone
    let reticle = ScreenRect {
        x: screen_w * 0.44,
        y: screen_h * RETICLE_TOP,
        w: screen_w * 0.12,
        h: screen_h * 0.10,
    };

    let mut placed: Vec<PlacedOverheadBox> = Vec::with_capacity(inputs.len());
    let mut blocked = Vec::with_capacity(inputs.len() + reserved.len() + 1);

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
        let obstacles = || {
            std::iter::once(&reticle)
                .chain(reserved.iter().flatten())
                .chain(placed.iter().map(|b| &b.rect))
        };
        let mut fit_y = |x: f32| {
            blocked.clear();
            for r in obstacles() {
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
            (y <= bottom).then_some(y)
        };
        let (x, y) = if let Some(y) = fit_y(x) {
            (x, y)
        } else if reserved.iter().any(Option::is_some) {
            // When the lyrics and another speaker fill a column, try the nearest free edge.
            let alternative = obstacles()
                .flat_map(|r| {
                    [
                        (r.x - gap_px - item.width).floor(),
                        (r.x + r.w + gap_px).ceil(),
                    ]
                })
                .filter(|&left| {
                    left >= safe_margin_x && left + item.width <= screen_w - safe_margin_x
                })
                .filter_map(|left| fit_y(left).map(|top| (left, top)))
                .min_by(|&(ax, ay), &(bx, by)| {
                    (ax - x)
                        .hypot(ay - preferred)
                        .total_cmp(&(bx - x).hypot(by - preferred))
                });
            let Some(pos) = alternative else { continue };
            pos
        } else {
            continue;
        };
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

pub const MAX_LYRICS_LINE_SURFACE_W: u32 = 1536;

pub struct LyricsViewport {
    pub hud_scale: f32,
    pub pad_x: f32,
    pub pad_y: f32,
    pub panel_x: f32,
    pub panel_w: f32,
    pub lyrics_y: f32,
    pub lyrics_h: f32,
    pub veil_left: f32,
    pub veil_top: f32,
    pub veil_bottom: f32,
}

impl LyricsViewport {
    pub fn new(
        w: f32,
        h: f32,
        ui_scale: f32,
        music: &MusicLyricsConfig,
        header: bool,
        has_lines: bool,
    ) -> Self {
        // Match the right-side HUD lane above the radio caption band.
        let top = (h * 0.26).ceil();
        let bottom = (h * LYRICS_BOTTOM).floor();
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
