//! Top-left 3-part Police Dispatch HUD:
//! 1. Tactical status card (visual state, location/mobility, threat tags, suspect clothing swatches, deployments)
//! 2. Transient dark-red major event banner
//! 3. Scrolling police radio caption strip

use crate::hdr::DisplayColorInfo;
use crate::overhead::select_overhead_lines as select_caption_lines;
use crate::text::{outline_color, solid_brush, TextAlign, TextEngine};
use anyhow::Result;
use leonida_core::config::{ChannelDisplayMode, OverlayAnchor, PoliceLayoutConfig};
use leonida_core::snapshot::{ClothingSnapshot, PoliceHudState, PoliceVisualState};
use std::borrow::Cow;
use std::hash::{Hash, Hasher};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::ID2D1DeviceContext;

pub(crate) struct PoliceView<'a> {
    state: &'a PoliceHudState,
    anchor: OverlayAnchor,
    card_alpha: f32,
    event_alpha: f32,
    caption_alpha: f32,
    caption: (&'a str, Option<&'a str>),
}

impl<'a> PoliceView<'a> {
    pub(crate) fn new(state: &'a PoliceHudState, cfg: &PoliceLayoutConfig, opacity: f32) -> Self {
        let enabled = state.visible && cfg.display != ChannelDisplayMode::Off;
        let alpha = |show: bool, a: f32| {
            let value = (a * opacity.clamp(0.0, 1.0)).clamp(0.0, 1.0);
            if enabled && show && value > 0.01 {
                value
            } else {
                0.0
            }
        };
        let caption = select_caption_lines(
            &state.caption_source,
            &state.caption_translated,
            cfg.display,
        );
        Self {
            state,
            anchor: cfg.anchor,
            card_alpha: alpha(cfg.show_status_card, state.card_alpha),
            event_alpha: alpha(
                cfg.show_major_event_banner && state.major_event.visible,
                state.major_event.alpha,
            ),
            caption_alpha: alpha(
                state.caption_visible && !caption.0.is_empty(),
                state.caption_alpha,
            ),
            caption,
        }
    }

    pub(crate) fn visible(&self) -> bool {
        self.card_alpha > 0.0 || self.event_alpha > 0.0 || self.caption_alpha > 0.0
    }

    pub(crate) fn layers(&self) -> (bool, bool, bool) {
        (
            self.card_alpha > 0.0,
            self.event_alpha > 0.0,
            self.caption_alpha > 0.0,
        )
    }

    pub(crate) fn pulsing(&self) -> bool {
        self.card_alpha > 0.0 && self.state.visual_state == PoliceVisualState::VisualLost
    }
}

impl Hash for PoliceView<'_> {
    fn hash<H: Hasher>(&self, h: &mut H) {
        let state = self.state;
        (self.anchor as u8).hash(h);
        self.card_alpha.to_bits().hash(h);
        self.event_alpha.to_bits().hash(h);
        self.caption_alpha.to_bits().hash(h);
        if self.caption_alpha > 0.0 {
            self.caption.hash(h);
        }
        if self.event_alpha > 0.0 {
            state.major_event.title.hash(h);
            state.major_event.detail.hash(h);
        }
        if self.card_alpha > 0.0 {
            state.wanted_level.hash(h);
            (state.visual_state as u8).hash(h);
            state.visual_headline.hash(h);
            visual_age(state).hash(h);
            state.location_text.hash(h);
            state.mobility_text.hash(h);
            state.tracker_text.hash(h);
            state.threat_tags.iter().take(4).for_each(|tag| tag.hash(h));
            state.suspects_count_label.hash(h);
            for suspect in state.suspects.iter().take(2) {
                suspect.label.hash(h);
                suspect.appearance.hash(h);
                for item in clothing_items(&suspect.clothing) {
                    item.hash(h);
                }
            }
            for dep in state.deployments.iter().take(3) {
                dep.unit_label.hash(h);
                dep.stage_label.hash(h);
                dep.direction.hash(h);
                dep.is_urgent.hash(h);
                (dep.remaining_sec.ceil() as u32).hash(h);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_police_hud(
    ctx: &ID2D1DeviceContext,
    text: &TextEngine,
    display: &DisplayColorInfo,
    state: &PoliceHudState,
    cfg: &PoliceLayoutConfig,
    width: f32,
    height: f32,
    ui_scale: f32,
    global_opacity: f32,
    elapsed_sec: f32,
) -> Result<()> {
    let view = PoliceView::new(state, cfg, global_opacity);
    if !view.visible() {
        return Ok(());
    }

    let hud_scale = (width / 1920.0).min(height / 1080.0) * ui_scale;
    let card_w = 368.0 * hud_scale;
    let margin_x = 28.0 * hud_scale;
    let margin_y = 28.0 * hud_scale;

    let (base_x, mut cursor_y) = match cfg.anchor {
        OverlayAnchor::TopRight | OverlayAnchor::BelowWanted => {
            (width - margin_x - card_w, margin_y)
        }
        OverlayAnchor::BottomLeft | OverlayAnchor::AboveMinimap => (margin_x, height * 0.56),
        OverlayAnchor::BottomRight => (width - margin_x - card_w, height * 0.56),
        OverlayAnchor::TopLeft => (margin_x, margin_y),
    };

    let rail_hex = match state.visual_state {
        PoliceVisualState::VisualConfirmed => 0xFFFFFF,
        PoliceVisualState::VisualLost => {
            let pulse = 0.5 + 0.5 * (elapsed_sec * std::f32::consts::PI * 2.0).sin();
            let v = (153.0 + 102.0 * pulse) as u32;
            (v << 16) | (v << 8) | v
        }
        PoliceVisualState::Searching => 0x999999,
        PoliceVisualState::None => {
            if state.wanted_level >= 3 {
                0xED2939
            } else {
                0x999999
            }
        }
    };

    // --- Part 1: Tactical Status Card ---
    if view.card_alpha > 0.0 {
        let card_h = draw_status_card(
            ctx,
            text,
            display,
            state,
            base_x,
            cursor_y,
            card_w,
            hud_scale,
            view.card_alpha,
            rail_hex,
        )?;
        cursor_y += card_h + 8.0 * hud_scale;
    }

    // --- Part 2: Transient Major Event Banner (dark red) ---
    if view.event_alpha > 0.0 {
        let banner_h = draw_major_event_banner(
            ctx,
            text,
            display,
            &state.major_event.title,
            &state.major_event.detail,
            base_x,
            cursor_y,
            card_w,
            hud_scale,
            view.event_alpha,
        )?;
        cursor_y += banner_h + 8.0 * hud_scale;
    }

    // --- Part 3: Police Radio Caption Strip ---
    if view.caption_alpha > 0.0 {
        draw_police_caption_strip(
            ctx,
            text,
            display,
            view.caption.0,
            view.caption.1,
            base_x,
            cursor_y,
            card_w,
            hud_scale,
            view.caption_alpha,
        )?;
    }

    Ok(())
}

fn clothing_items(clothing: &ClothingSnapshot) -> impl Iterator<Item = (&str, Option<u32>)> {
    [
        (clothing.top.as_deref(), clothing.top_color_hex),
        (clothing.bottom.as_deref(), clothing.bottom_color_hex),
        (clothing.full_body.as_deref(), None),
        (clothing.headgear.as_deref(), None),
    ]
    .into_iter()
    .map(|(text, color)| (text.unwrap_or_default().trim(), color))
    .filter(|(text, color)| !text.is_empty() || color.is_some())
}

fn status_headline(state: &PoliceHudState) -> Cow<'_, str> {
    let headline = if state.visual_headline.is_empty() {
        match state.visual_state {
            PoliceVisualState::VisualConfirmed => "目视追捕",
            PoliceVisualState::VisualLost => "失去目视",
            PoliceVisualState::Searching => "搜寻中",
            PoliceVisualState::None => "警用频道",
        }
    } else {
        &state.visual_headline
    };
    match state.suspects_count_label.as_deref().map(str::trim) {
        Some(count) if !count.is_empty() => Cow::Owned(format!("{headline} · {count}")),
        _ => Cow::Borrowed(headline),
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_status_card(
    ctx: &ID2D1DeviceContext,
    text: &TextEngine,
    display: &DisplayColorInfo,
    state: &PoliceHudState,
    x: f32,
    y: f32,
    w: f32,
    s: f32,
    alpha: f32,
    rail_hex: u32,
) -> Result<f32> {
    let pad_x = 14.0 * s;
    let pad_y = 10.0 * s;
    let rail_w = 3.0 * s;
    let inner_x = x + rail_w + pad_x;
    let inner_w = w - rail_w - pad_x * 2.0;

    // Pre-calculate total height for clean plate rendering
    let mut rows_h = 26.0 * s; // Header row
    let location = [
        state.location_text.as_deref(),
        state.mobility_text.as_deref(),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ");
    let details = [Some(location.as_str()), state.tracker_text.as_deref()]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty());
    rows_h += 24.0 * s * details.clone().count() as f32;
    if !state.threat_tags.is_empty() {
        rows_h += 26.0 * s;
    }
    if !state.suspects.is_empty() {
        rows_h += 10.0 * s;
        for suspect in state.suspects.iter().take(2) {
            let rows = clothing_items(&suspect.clothing).count().div_ceil(2);
            rows_h += (20.0 + rows as f32 * 18.0) * s;
        }
    }
    if !state.deployments.is_empty() {
        rows_h += 10.0 * s + (state.deployments.len().min(3) as f32) * 22.0 * s;
    }
    let total_h = rows_h + pad_y * 2.0;

    // Plate background (`rgba(0.063, 0.063, 0.063, 0.60)`) + left rail
    let plate_rect = D2D_RECT_F {
        left: x,
        top: y,
        right: x + w,
        bottom: y + total_h,
    };
    let bg_brush = solid_brush(ctx, display.color(0.063, 0.063, 0.063, 0.62 * alpha))?;
    let rail_brush = solid_brush(ctx, display.hex(rail_hex, 0.85 * alpha))?;
    let border_brush = solid_brush(ctx, display.hex(rail_hex, 0.25 * alpha))?;
    let div_brush = solid_brush(ctx, display.color(1.0, 1.0, 1.0, 0.13 * alpha))?;

    unsafe {
        ctx.FillRectangle(&plate_rect, &bg_brush);
        ctx.DrawRectangle(&plate_rect, &border_brush, (1.0 * s).max(1.0), None);
        ctx.FillRectangle(
            &D2D_RECT_F {
                left: x,
                top: y,
                right: x + rail_w,
                bottom: y + total_h,
            },
            &rail_brush,
        );
    }

    let mut cy = y + pad_y;

    // Row 1: Visual headline + age + wanted stars
    let headline = status_headline(state);
    let title_fmt = text.create_format(
        text.ui_family(),
        16.0 * s,
        TextEngine::weight_semibold(),
        false,
        TextAlign::Left,
        false,
        false,
    )?;
    text.draw_text_rect(
        ctx,
        &headline,
        &title_fmt,
        D2D_RECT_F {
            left: inner_x,
            top: cy,
            right: inner_x + inner_w * 0.68,
            bottom: cy + 22.0 * s,
        },
        display.hex(0xFFFFFF, alpha),
    )?;

    let right_meta = status_meta(state);
    let meta_fmt = text.create_format(
        text.ui_family(),
        13.0 * s,
        TextEngine::weight_normal(),
        false,
        TextAlign::Right,
        false,
        false,
    )?;
    text.draw_text_rect(
        ctx,
        &right_meta,
        &meta_fmt,
        D2D_RECT_F {
            left: inner_x + inner_w * 0.50,
            top: cy + 2.0 * s,
            right: inner_x + inner_w,
            bottom: cy + 22.0 * s,
        },
        display.hex(0xB5B9C0, alpha),
    )?;
    cy += 26.0 * s;

    for line in details {
        let body_fmt = text.create_format(
            text.ui_family(),
            14.0 * s,
            TextEngine::weight_normal(),
            false,
            TextAlign::Left,
            false,
            false,
        )?;
        text.draw_text_rect(
            ctx,
            line,
            &body_fmt,
            D2D_RECT_F {
                left: inner_x,
                top: cy,
                right: inner_x + inner_w,
                bottom: cy + 20.0 * s,
            },
            display.hex(0xE0E0E0, alpha),
        )?;
        cy += 24.0 * s;
    }

    // Row 3: Threat tags
    if !state.threat_tags.is_empty() {
        let tag_fmt = text.create_format(
            text.ui_family(),
            12.0 * s,
            TextEngine::weight_medium(),
            false,
            TextAlign::Center,
            false,
            false,
        )?;
        TextEngine::center_paragraph(&tag_fmt);
        let tag_bg = solid_brush(ctx, display.color(0.93, 0.16, 0.22, 0.22 * alpha))?;
        let tag_border = solid_brush(ctx, display.hex(0xED2939, 0.55 * alpha))?;
        let mut tx = inner_x;
        for tag in state.threat_tags.iter().take(4) {
            let tw = ((tag.chars().count() as f32) * 12.5 + 14.0) * s;
            if tx + tw > inner_x + inner_w {
                break;
            }
            let r = D2D_RECT_F {
                left: tx,
                top: cy,
                right: tx + tw,
                bottom: cy + 20.0 * s,
            };
            unsafe {
                ctx.FillRectangle(&r, &tag_bg);
                ctx.DrawRectangle(&r, &tag_border, (1.0 * s).max(1.0), None);
            }
            text.draw_text_rect(ctx, tag, &tag_fmt, r, display.hex(0xFFD6D8, alpha))?;
            tx += tw + 6.0 * s;
        }
        cy += 26.0 * s;
    }

    // Row 4: Suspects + clothing color swatches
    if !state.suspects.is_empty() {
        unsafe {
            ctx.FillRectangle(
                &D2D_RECT_F {
                    left: inner_x,
                    top: cy + 2.0 * s,
                    right: inner_x + inner_w,
                    bottom: cy + 3.0 * s,
                },
                &div_brush,
            );
        }
        cy += 10.0 * s;

        let sub_fmt = text.create_format(
            text.ui_family(),
            13.0 * s,
            TextEngine::weight_normal(),
            false,
            TextAlign::Left,
            false,
            false,
        )?;

        for suspect in state.suspects.iter().take(2) {
            let header = if suspect.appearance.is_empty() {
                suspect.label.clone()
            } else {
                format!("{} · {}", suspect.label, suspect.appearance)
            };
            text.draw_text_rect(
                ctx,
                &header,
                &sub_fmt,
                D2D_RECT_F {
                    left: inner_x,
                    top: cy,
                    right: inner_x + inner_w,
                    bottom: cy + 18.0 * s,
                },
                display.hex(0xD8D8DC, alpha),
            )?;

            cy += 20.0 * s;
            for (i, (desc, color)) in clothing_items(&suspect.clothing).enumerate() {
                let mut sx = inner_x + (i % 2) as f32 * inner_w * 0.5;
                let right = sx + inner_w * 0.5;
                if i % 2 == 0 {
                    cy += 18.0 * s;
                }
                if let Some(hex) = color {
                    let brush = solid_brush(ctx, display.hex(hex, alpha))?;
                    unsafe {
                        ctx.FillRectangle(
                            &D2D_RECT_F {
                                left: sx,
                                top: cy - 16.0 * s,
                                right: sx + 10.0 * s,
                                bottom: cy - 6.0 * s,
                            },
                            &brush,
                        );
                    }
                    sx += 15.0 * s;
                }
                if !desc.is_empty() {
                    text.draw_text_rect(
                        ctx,
                        desc,
                        &sub_fmt,
                        D2D_RECT_F {
                            left: sx,
                            top: cy - 19.0 * s,
                            right,
                            bottom: cy - 2.0 * s,
                        },
                        display.hex(0xB5B9C0, alpha),
                    )?;
                }
            }
        }
    }

    // Row 5: Active deployments
    if !state.deployments.is_empty() {
        unsafe {
            ctx.FillRectangle(
                &D2D_RECT_F {
                    left: inner_x,
                    top: cy + 2.0 * s,
                    right: inner_x + inner_w,
                    bottom: cy + 3.0 * s,
                },
                &div_brush,
            );
        }
        cy += 10.0 * s;

        let dep_fmt = text.create_format(
            text.ui_family(),
            13.0 * s,
            TextEngine::weight_normal(),
            false,
            TextAlign::Left,
            false,
            false,
        )?;
        let dep_right_fmt = text.create_format(
            text.ui_family(),
            12.0 * s,
            TextEngine::weight_normal(),
            false,
            TextAlign::Right,
            false,
            false,
        )?;

        for dep in state.deployments.iter().take(3) {
            let label = match &dep.direction {
                Some(dir) if !dir.is_empty() => {
                    format!("{} · {} ({})", dep.unit_label, dep.stage_label, dir)
                }
                _ => format!("{} · {}", dep.unit_label, dep.stage_label),
            };
            let col = if dep.is_urgent { 0xD7635F } else { 0xC4C4C4 };
            text.draw_text_rect(
                ctx,
                &label,
                &dep_fmt,
                D2D_RECT_F {
                    left: inner_x,
                    top: cy,
                    right: inner_x + inner_w * 0.80,
                    bottom: cy + 18.0 * s,
                },
                display.hex(col, alpha),
            )?;
            if dep.remaining_sec > 0.0 {
                let eta = format!("{}s", dep.remaining_sec.ceil() as u32);
                text.draw_text_rect(
                    ctx,
                    &eta,
                    &dep_right_fmt,
                    D2D_RECT_F {
                        left: inner_x + inner_w * 0.78,
                        top: cy + 1.0 * s,
                        right: inner_x + inner_w,
                        bottom: cy + 18.0 * s,
                    },
                    display.hex(0x999999, alpha),
                )?;
            }
            cy += 22.0 * s;
        }
    }

    Ok(total_h)
}

#[allow(clippy::too_many_arguments)]
fn draw_major_event_banner(
    ctx: &ID2D1DeviceContext,
    text: &TextEngine,
    display: &DisplayColorInfo,
    title: &str,
    detail: &str,
    x: f32,
    y: f32,
    w: f32,
    s: f32,
    alpha: f32,
) -> Result<f32> {
    let h = if detail.is_empty() {
        34.0 * s
    } else {
        52.0 * s
    };
    let rail_w = 3.0 * s;
    let rect = D2D_RECT_F {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    };

    // Upstream cDangerBg: rgba(0.16, 0.045, 0.045, 0.82)
    let bg_brush = solid_brush(ctx, display.color(0.16, 0.045, 0.045, 0.82 * alpha))?;
    let rail_brush = solid_brush(ctx, display.hex(0xED2939, alpha))?;
    unsafe {
        ctx.FillRectangle(&rect, &bg_brush);
        ctx.FillRectangle(
            &D2D_RECT_F {
                left: x,
                top: y,
                right: x + rail_w,
                bottom: y + h,
            },
            &rail_brush,
        );
    }

    let title_fmt = text.create_format(
        text.ui_family(),
        14.5 * s,
        TextEngine::weight_semibold(),
        false,
        TextAlign::Left,
        false,
        false,
    )?;
    text.draw_text_rect(
        ctx,
        title,
        &title_fmt,
        D2D_RECT_F {
            left: x + rail_w + 12.0 * s,
            top: y + 7.0 * s,
            right: x + w - 10.0 * s,
            bottom: y + 28.0 * s,
        },
        display.hex(0xFFFFFF, alpha),
    )?;

    if !detail.is_empty() {
        let detail_fmt = text.create_format(
            text.ui_family(),
            12.5 * s,
            TextEngine::weight_normal(),
            false,
            TextAlign::Left,
            false,
            false,
        )?;
        text.draw_text_rect(
            ctx,
            detail,
            &detail_fmt,
            D2D_RECT_F {
                left: x + rail_w + 12.0 * s,
                top: y + 27.0 * s,
                right: x + w - 10.0 * s,
                bottom: y + h - 4.0 * s,
            },
            display.hex(0xF0C8C8, alpha),
        )?;
    }

    Ok(h)
}

#[allow(clippy::too_many_arguments)]
fn draw_police_caption_strip(
    ctx: &ID2D1DeviceContext,
    text: &TextEngine,
    display: &DisplayColorInfo,
    primary_str: &str,
    secondary_str: Option<&str>,
    x: f32,
    y: f32,
    w: f32,
    s: f32,
    alpha: f32,
) -> Result<()> {
    let pad_x = 12.0 * s;
    let pad_y = 8.0 * s;
    let rail_w = 2.5 * s;
    let inner_w = w - rail_w - pad_x * 2.0;

    let p_fmt = text.create_format(
        text.ui_family(),
        15.0 * s,
        TextEngine::weight_normal(),
        false,
        TextAlign::Left,
        true,
        false,
    )?;
    let p_layout = text.create_layout(primary_str, &p_fmt, inner_w, 64.0 * s)?;
    let (_, ph) = TextEngine::measure_layout(&p_layout);

    let (s_layout, sh) = if let Some(sec) = secondary_str {
        let s_fmt = text.create_format(
            text.english_family(),
            12.5 * s,
            TextEngine::weight_normal(),
            false,
            TextAlign::Left,
            true,
            false,
        )?;
        let sl = text.create_layout(sec, &s_fmt, inner_w, 48.0 * s)?;
        let (_, h) = TextEngine::measure_layout(&sl);
        (Some(sl), h + 3.0 * s)
    } else {
        (None, 0.0)
    };

    let total_h = ph + sh + pad_y * 2.0;
    let rect = D2D_RECT_F {
        left: x,
        top: y,
        right: x + w,
        bottom: y + total_h,
    };

    // Upstream cCaptionBg: rgba(0.055, 0.055, 0.055, 0.60)
    let bg_brush = solid_brush(ctx, display.color(0.055, 0.055, 0.055, 0.62 * alpha))?;
    let stroke_brush = solid_brush(ctx, display.color(1.0, 1.0, 1.0, 0.22 * alpha))?;
    let rail_brush = solid_brush(ctx, display.hex(0xFFFFFF, 0.85 * alpha))?;

    unsafe {
        ctx.FillRectangle(&rect, &bg_brush);
        ctx.DrawRectangle(&rect, &stroke_brush, (1.0 * s).max(1.0), None);
        ctx.FillRectangle(
            &D2D_RECT_F {
                left: x,
                top: y,
                right: x + rail_w,
                bottom: y + total_h,
            },
            &rail_brush,
        );
    }

    text.draw_outlined_layout(
        ctx,
        &p_layout,
        x + rail_w + pad_x,
        y + pad_y,
        display.hex(0xFFFFFF, alpha),
        outline_color(display, 0.70 * alpha),
        0.9 * s,
        0.0,
    )?;

    if let Some(sl) = s_layout {
        text.draw_outlined_layout(
            ctx,
            &sl,
            x + rail_w + pad_x,
            y + pad_y + ph + 3.0 * s,
            display.hex(0xC4C4C4, alpha),
            outline_color(display, 0.60 * alpha),
            0.7 * s,
            0.0,
        )?;
    }

    Ok(())
}

fn visual_age(state: &PoliceHudState) -> Option<u32> {
    if state.visual_state == PoliceVisualState::None {
        return None;
    }
    let seconds = state.visual_age_sec as u32;
    Some(if seconds < 60 {
        seconds
    } else {
        seconds / 60 * 60
    })
}

fn status_meta(state: &PoliceHudState) -> String {
    let age = match visual_age(state) {
        None => return format!("{}★", state.wanted_level),
        Some(0) => "刚刚".to_owned(),
        Some(seconds) if seconds < 60 => format!("{seconds}秒前"),
        Some(seconds) => format!("{}分钟前", seconds / 60),
    };
    if state.wanted_level > 0 {
        format!("{age} · {}★", state.wanted_level)
    } else {
        age
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wanted_only_shows_stars_without_a_fake_sighting() {
        let cfg = PoliceLayoutConfig::default();
        let mut state = PoliceHudState {
            visible: true,
            wanted_level: 3,
            card_alpha: 1.0,
            ..Default::default()
        };
        assert!(PoliceView::new(&state, &cfg, 1.0).visible());
        assert_eq!(status_headline(&state), "警用频道");
        assert_eq!(status_meta(&state), "3★");
        state.suspects_count_label = Some("2 名嫌疑人".into());
        assert_eq!(status_headline(&state), "警用频道 · 2 名嫌疑人");
        state.visual_state = PoliceVisualState::VisualConfirmed;
        assert_eq!(status_meta(&state), "刚刚 · 3★");
        state.visual_age_sec = 2.5;
        assert_eq!(status_meta(&state), "2秒前 · 3★");
        state.visual_age_sec = 62.0;
        assert_eq!(status_meta(&state), "1分钟前 · 3★");
    }

    #[test]
    fn captions_survive_missing_translations_and_disabled_cards() {
        let mut cfg = PoliceLayoutConfig {
            show_status_card: false,
            ..Default::default()
        };
        let mut state = PoliceHudState {
            visible: true,
            wanted_level: 1,
            card_alpha: 1.0,
            visual_state: PoliceVisualState::VisualLost,
            caption_visible: true,
            caption_alpha: 1.0,
            caption_source: " All units ".into(),
            ..Default::default()
        };
        let view = PoliceView::new(&state, &cfg, 1.0);
        assert!(view.visible());
        assert!(!view.pulsing());
        assert_eq!(view.caption, ("All units", None));
        cfg.display = ChannelDisplayMode::Bilingual;
        state.caption_translated = "各单位注意".into();
        assert_eq!(
            PoliceView::new(&state, &cfg, 1.0).caption,
            ("各单位注意", Some("All units"))
        );
        state.caption_source.clear();
        cfg.display = ChannelDisplayMode::SourceOnly;
        assert_eq!(
            PoliceView::new(&state, &cfg, 1.0).caption,
            ("各单位注意", None)
        );
        cfg.show_status_card = true;
        assert!(PoliceView::new(&state, &cfg, 1.0).pulsing());
        cfg.display = ChannelDisplayMode::Off;
        let hidden = PoliceView::new(&state, &cfg, 1.0);
        assert!(!hidden.visible());
        assert!(!hidden.pulsing());
    }

    #[test]
    fn outfits_and_headgear_do_not_require_separate_top_or_bottom() {
        let clothing = ClothingSnapshot {
            full_body: Some("连体衣".into()),
            headgear: Some("棒球帽".into()),
            ..Default::default()
        };
        assert_eq!(
            clothing_items(&clothing).collect::<Vec<_>>(),
            [("连体衣", None), ("棒球帽", None)]
        );
        let colored = ClothingSnapshot {
            top_color_hex: Some(0x123456),
            ..Default::default()
        };
        assert_eq!(clothing_items(&colored).next(), Some(("", Some(0x123456))));
    }
}
