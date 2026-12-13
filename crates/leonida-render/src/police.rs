//! Top-left 3-part Police Dispatch HUD:
//! 1. Tactical status card (visual state, location/mobility, threat tags, suspect clothing swatches, deployments)
//! 2. Transient dark-red major event banner
//! 3. Scrolling police radio caption strip

use crate::hdr::DisplayColorInfo;
use crate::text::{outline_color, solid_brush, TextAlign, TextEngine};
use anyhow::Result;
use leonida_core::config::{ChannelDisplayMode, OverlayAnchor, PoliceLayoutConfig};
use leonida_core::snapshot::{PoliceHudState, PoliceVisualState};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::ID2D1DeviceContext;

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
    if !state.visible || cfg.display == ChannelDisplayMode::Off {
        return Ok(());
    }

    let hud_scale = (width / 1920.0).min(height / 1080.0) * ui_scale;
    let card_w = 368.0 * hud_scale;
    let margin_x = 28.0 * hud_scale;
    let margin_y = 28.0 * hud_scale;

    let (base_x, mut cursor_y) = match cfg.anchor {
        OverlayAnchor::TopRight | OverlayAnchor::BelowWanted => (width - margin_x - card_w, margin_y),
        OverlayAnchor::BottomLeft | OverlayAnchor::AboveMinimap => (margin_x, height * 0.56),
        OverlayAnchor::BottomRight => (width - margin_x - card_w, height * 0.56),
        OverlayAnchor::TopLeft => (margin_x, margin_y),
    };

    let card_alpha = (state.card_alpha * global_opacity).clamp(0.0, 1.0);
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
    if cfg.show_status_card && card_alpha > 0.01 {
        let card_h = draw_status_card(
            ctx,
            text,
            display,
            state,
            base_x,
            cursor_y,
            card_w,
            hud_scale,
            card_alpha,
            rail_hex,
        )?;
        cursor_y += card_h + 8.0 * hud_scale;
    }

    // --- Part 2: Transient Major Event Banner (dark red) ---
    let event_alpha = (state.major_event.alpha * global_opacity).clamp(0.0, 1.0);
    if cfg.show_major_event_banner && state.major_event.visible && event_alpha > 0.01 {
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
            event_alpha,
        )?;
        cursor_y += banner_h + 8.0 * hud_scale;
    }

    // --- Part 3: Police Radio Caption Strip ---
    let cap_alpha = (state.caption_alpha * global_opacity).clamp(0.0, 1.0);
    if state.caption_visible && cap_alpha > 0.01 {
        draw_police_caption_strip(
            ctx,
            text,
            display,
            &state.caption_source,
            &state.caption_translated,
            cfg.display,
            base_x,
            cursor_y,
            card_w,
            hud_scale,
            cap_alpha,
        )?;
    }

    Ok(())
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
    if state.location_text.is_some() || state.mobility_text.is_some() {
        rows_h += 24.0 * s;
    }
    if !state.threat_tags.is_empty() {
        rows_h += 26.0 * s;
    }
    if !state.suspects.is_empty() {
        rows_h += 10.0 * s + (state.suspects.len().min(2) as f32) * 38.0 * s;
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
        headline,
        &title_fmt,
        D2D_RECT_F {
            left: inner_x,
            top: cy,
            right: inner_x + inner_w * 0.68,
            bottom: cy + 22.0 * s,
        },
        display.hex(0xFFFFFF, alpha),
    )?;

    let age_str = format_age(state.visual_age_sec);
    let right_meta = if state.wanted_level > 0 {
        format!("{} · {}★", age_str, state.wanted_level)
    } else {
        age_str
    };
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

    // Row 2: Location & mobility
    if state.location_text.is_some() || state.mobility_text.is_some() {
        let mut parts: Vec<&str> = Vec::new();
        if let Some(ref loc) = state.location_text {
            parts.push(loc.as_str());
        }
        if let Some(ref mob) = state.mobility_text {
            parts.push(mob.as_str());
        }
        let line = parts.join(" · ");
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
            &line,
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

            // Clothing color swatches + descriptions
            let mut sx = inner_x;
            let swatch_y = cy + 20.0 * s;
            let swatch_sz = 10.0 * s;
            if let Some(hex) = suspect.clothing.top_color_hex {
                let sw_brush = solid_brush(ctx, display.hex(hex, alpha))?;
                unsafe {
                    ctx.FillRectangle(
                        &D2D_RECT_F {
                            left: sx,
                            top: swatch_y + 2.0 * s,
                            right: sx + swatch_sz,
                            bottom: swatch_y + 2.0 * s + swatch_sz,
                        },
                        &sw_brush,
                    );
                }
                sx += swatch_sz + 5.0 * s;
            }
            if let Some(ref top) = suspect.clothing.top {
                let top_right = (sx + 100.0 * s).min(inner_x + inner_w);
                text.draw_text_rect(
                    ctx,
                    top,
                    &sub_fmt,
                    D2D_RECT_F {
                        left: sx,
                        top: swatch_y - 1.0 * s,
                        right: top_right,
                        bottom: swatch_y + 16.0 * s,
                    },
                    display.hex(0xB5B9C0, alpha),
                )?;
                sx = (sx + 88.0 * s).min(inner_x + inner_w - swatch_sz - 12.0 * s);
            }
            if let Some(hex) = suspect.clothing.bottom_color_hex {
                let sw_brush = solid_brush(ctx, display.hex(hex, alpha))?;
                unsafe {
                    ctx.FillRectangle(
                        &D2D_RECT_F {
                            left: sx,
                            top: swatch_y + 2.0 * s,
                            right: sx + swatch_sz,
                            bottom: swatch_y + 2.0 * s + swatch_sz,
                        },
                        &sw_brush,
                    );
                }
                sx += swatch_sz + 5.0 * s;
            }
            if let Some(ref bottom) = suspect.clothing.bottom {
                text.draw_text_rect(
                    ctx,
                    bottom,
                    &sub_fmt,
                    D2D_RECT_F {
                        left: sx,
                        top: swatch_y - 1.0 * s,
                        right: inner_x + inner_w,
                        bottom: swatch_y + 16.0 * s,
                    },
                    display.hex(0xB5B9C0, alpha),
                )?;
            }

            cy += 38.0 * s;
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
                Some(dir) if !dir.is_empty() => format!("{} · {} ({})", dep.unit_label, dep.stage_label, dir),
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
                let eta = format!("{:.0}s", dep.remaining_sec);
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
    let h = if detail.is_empty() { 34.0 * s } else { 52.0 * s };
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
    source: &str,
    translated: &str,
    mode: ChannelDisplayMode,
    x: f32,
    y: f32,
    w: f32,
    s: f32,
    alpha: f32,
) -> Result<()> {
    let (primary_str, secondary_str) = match mode {
        ChannelDisplayMode::Off => return Ok(()),
        ChannelDisplayMode::SourceOnly => {
            let p = if !source.trim().is_empty() { source.trim() } else { translated.trim() };
            (p, None)
        }
        ChannelDisplayMode::TargetOnly => {
            let p = if !translated.trim().is_empty() { translated.trim() } else { source.trim() };
            (p, None)
        }
        ChannelDisplayMode::Bilingual => {
            let t = translated.trim();
            let o = source.trim();
            if !t.is_empty() && !o.is_empty() && t != o {
                (t, Some(o))
            } else if !t.is_empty() {
                (t, None)
            } else {
                (o, None)
            }
        }
    };
    if primary_str.is_empty() {
        return Ok(());
    }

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

fn format_age(age_sec: f32) -> String {
    if age_sec < 1.0 {
        "刚刚".to_string()
    } else if age_sec < 60.0 {
        format!("{}秒前", age_sec as u32)
    } else {
        format!("{}分钟前", (age_sec / 60.0) as u32)
    }
}
