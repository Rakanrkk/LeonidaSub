//! Shared caption geometry in output pixels.

pub use crate::placement::{LyricsViewport, MAX_LYRICS_LINE_SURFACE_W};
use crate::snapshot::NativeSubtitleSize;

pub const SAFE_TOP: f32 = 0.04;
pub const RETICLE_TOP: f32 = 0.45;
pub const LYRICS_BOTTOM: f32 = 0.69;

pub fn dialogue_top(height: f32) -> f32 {
    (height * 0.78).floor()
}

pub fn dialogue_top_for_lines(height: f32, native_size: NativeSubtitleSize, lines: u8) -> f32 {
    let base = dialogue_top(height);
    if lines <= 1 {
        return base;
    }
    let extra_lines = (lines - 1) as f32;
    let lift = height * 0.038 * native_size.scale_factor() * extra_lines;
    let min_top = (height * 0.58).ceil().min(base);
    (base - lift).floor().clamp(min_top, base)
}

pub struct RadioBand {
    pub top: f32,
    pub baseline_bottom: f32,
    pub clip_bottom: f32,
}

impl RadioBand {
    pub fn new(height: f32, margin: f32) -> Self {
        Self::new_for_dialogue(height, margin, NativeSubtitleSize::Medium, 0)
    }

    pub fn new_for_dialogue(
        height: f32,
        margin: f32,
        native_size: NativeSubtitleSize,
        native_lines: u8,
    ) -> Self {
        let base_bottom = dialogue_top(height);
        let base_top = (height * 0.70).ceil();
        let clip_bottom = dialogue_top_for_lines(height, native_size, native_lines);
        let extra = (margin.clamp(142.0, 238.0) - 142.0) * 0.25;
        let scale_boost = native_size.scale_factor().max(1.0);
        let base_band_h = (base_bottom - base_top).max(1.0);
        let band_h = if scale_boost > 1.0 {
            (base_band_h * scale_boost).ceil()
        } else {
            base_band_h
        };
        let safe_top = (height * SAFE_TOP).ceil();
        let top = if clip_bottom == base_bottom && scale_boost <= 1.0 {
            base_top
        } else {
            (clip_bottom - band_h).max(safe_top)
        };
        Self {
            top,
            baseline_bottom: (clip_bottom - (4.0 + extra) * (height / 1080.0)).max(top + 1.0),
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
    solve_overhead_around_dialogue(
        inputs,
        screen_w,
        screen_h,
        gap_px,
        reserved,
        NativeSubtitleSize::Medium,
        0,
    )
}

pub fn solve_overhead_around_dialogue(
    inputs: &[OverheadBoxInput],
    screen_w: f32,
    screen_h: f32,
    gap_px: f32,
    reserved: &[Option<ScreenRect>],
    native_size: NativeSubtitleSize,
    native_lines: u8,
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

    solve_overhead_with_order(
        inputs,
        order,
        screen_w,
        screen_h,
        gap_px,
        reserved,
        native_size,
        native_lines,
    )
}

pub fn solve_overhead_around_dialogue_ordered(
    inputs: &[OverheadBoxInput],
    screen_w: f32,
    screen_h: f32,
    gap_px: f32,
    reserved: &[Option<ScreenRect>],
    native_size: NativeSubtitleSize,
    native_lines: u8,
) -> Vec<PlacedOverheadBox> {
    if inputs.is_empty() || screen_w <= 0.0 || screen_h <= 0.0 {
        return Vec::new();
    }

    solve_overhead_with_order(
        inputs,
        0..inputs.len(),
        screen_w,
        screen_h,
        gap_px,
        reserved,
        native_size,
        native_lines,
    )
}

#[allow(clippy::too_many_arguments)]
fn solve_overhead_with_order(
    inputs: &[OverheadBoxInput],
    order: impl IntoIterator<Item = usize>,
    screen_w: f32,
    screen_h: f32,
    gap_px: f32,
    reserved: &[Option<ScreenRect>],
    native_size: NativeSubtitleSize,
    native_lines: u8,
) -> Vec<PlacedOverheadBox> {
    let safe_margin_x = screen_w * 0.03;
    let safe_top = screen_h * SAFE_TOP;
    let safe_bottom = dialogue_top_for_lines(screen_h, native_size, native_lines) - gap_px.min(6.0);

    let reticle_w = (screen_w * 0.12).min(screen_h * 0.22);
    let reticle = ScreenRect {
        x: (screen_w - reticle_w) * 0.5,
        y: screen_h * RETICLE_TOP,
        w: reticle_w,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialogue_top_for_lines_lifts_above_multiline_subtitles_and_clamps() {
        let h = 1080.0;
        let base = dialogue_top(h);
        assert_eq!(
            dialogue_top_for_lines(h, NativeSubtitleSize::Medium, 0),
            base
        );
        assert_eq!(
            dialogue_top_for_lines(h, NativeSubtitleSize::Large, 1),
            base
        );

        let two_med = dialogue_top_for_lines(h, NativeSubtitleSize::Medium, 2);
        let two_large = dialogue_top_for_lines(h, NativeSubtitleSize::Large, 2);
        let three_large = dialogue_top_for_lines(h, NativeSubtitleSize::Large, 3);
        assert!(two_med < base);
        assert!(two_large < two_med);
        assert!(three_large < two_large);

        let clamped = dialogue_top_for_lines(h, NativeSubtitleSize::Large, 12);
        assert!(clamped >= h * 0.58 && clamped <= base);
    }

    #[test]
    fn radio_band_for_dialogue_preserves_default_and_expands_for_large_or_multiline() {
        let default_band = RadioBand::new(1080.0, 142.0);
        let compat = RadioBand::new_for_dialogue(1080.0, 142.0, NativeSubtitleSize::Medium, 0);
        assert_eq!(default_band.top, compat.top);
        assert_eq!(default_band.baseline_bottom, compat.baseline_bottom);
        assert_eq!(default_band.clip_bottom, compat.clip_bottom);

        let large_720 = RadioBand::new_for_dialogue(720.0, 142.0, NativeSubtitleSize::Large, 0);
        let med_720 = RadioBand::new(720.0, 142.0);
        assert!(large_720.clip_bottom - large_720.top > med_720.clip_bottom - med_720.top);

        let lifted = RadioBand::new_for_dialogue(1080.0, 142.0, NativeSubtitleSize::Large, 3);
        assert!(lifted.clip_bottom < default_band.clip_bottom);
        assert!(lifted.top < default_band.top);
    }

    #[test]
    fn ultrawide_reticle_is_clamped_and_overhead_avoids_multiline_dialogue() {
        let w = 5120.0;
        let h = 1440.0;
        // Center is 2560; clamped reticle half-width is 1440 * 0.22 / 2 = 158.4 (x in 2401.6..2718.4).
        // Unclamped 0.12 * 5120 / 2 = 307.2 would have covered x = 2300.
        let input = OverheadBoxInput {
            entity_id: 1,
            anchor_x: 2300.0,
            anchor_y: h * 0.52,
            width: 120.0,
            height: 40.0,
            distance_m: 5.0,
        };
        let placed = solve_overhead_around(&[input], w, h, 8.0, &[]);
        assert_eq!(placed.len(), 1);
        assert!((placed[0].rect.y - (h * 0.52 - 40.0)).abs() < 1e-3);

        let low_speaker = OverheadBoxInput {
            entity_id: 2,
            anchor_x: 600.0,
            anchor_y: dialogue_top(h) - 10.0,
            width: 160.0,
            height: 44.0,
            distance_m: 4.0,
        };
        let placed_multi = solve_overhead_around_dialogue(
            &[low_speaker],
            w,
            h,
            8.0,
            &[],
            NativeSubtitleSize::Large,
            3,
        );
        assert_eq!(placed_multi.len(), 1);
        let limit = dialogue_top_for_lines(h, NativeSubtitleSize::Large, 3);
        assert!(placed_multi[0].rect.y + placed_multi[0].rect.h <= limit);
    }

    #[test]
    fn solve_overhead_around_dialogue_ordered_honors_caller_order() {
        let inputs = [
            OverheadBoxInput {
                entity_id: 10,
                anchor_x: 500.0,
                anchor_y: 400.0,
                width: 200.0,
                height: 40.0,
                distance_m: 5.10,
            },
            OverheadBoxInput {
                entity_id: 20,
                anchor_x: 500.0,
                anchor_y: 400.0,
                width: 200.0,
                height: 40.0,
                distance_m: 5.00,
            },
        ];

        let ordered = solve_overhead_around_dialogue_ordered(
            &inputs,
            1920.0,
            1080.0,
            10.0,
            &[],
            NativeSubtitleSize::Medium,
            0,
        );
        assert_eq!(ordered.len(), 2);
        assert_eq!(ordered[0].entity_id, 10);
        assert!((ordered[0].rect.y - 360.0).abs() < 1e-3);
        assert_eq!(ordered[1].entity_id, 20);
        assert!(!ordered[0].rect.intersects(&ordered[1].rect, 9.99));

        let by_distance = solve_overhead_around_dialogue(
            &inputs,
            1920.0,
            1080.0,
            10.0,
            &[],
            NativeSubtitleSize::Medium,
            0,
        );
        assert_eq!(by_distance[0].entity_id, 20);
        assert!((by_distance[0].rect.y - 360.0).abs() < 1e-3);
    }
}
