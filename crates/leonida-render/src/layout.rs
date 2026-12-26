//! Layout editing controls shared by the swapchain and compact texture renderers.

use crate::hdr::DisplayColorInfo;
use crate::lyrics::{header_visible, panel_visible, LyricsWindow};
use crate::text::solid_brush;
use anyhow::Result;
use leonida_core::placement::{Bounds, LyricsViewport, RadioViewport};
use leonida_core::{HudSnapshot, LeonidaConfig};
use windows::Win32::Graphics::Direct2D::Common::{D2D_POINT_2F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{ID2D1DeviceContext, D2D1_ELLIPSE, D2D1_ROUNDED_RECT};

pub(crate) fn regions(
    snap: &HudSnapshot,
    cfg: &LeonidaConfig,
    w: f32,
    h: f32,
    dispatch_visible: bool,
) -> [Option<Bounds>; 3] {
    let ui_scale = cfg.render.ui_scale.clamp(0.5, 2.5);
    let opacity = cfg.render.opacity;
    let radio = crate::radio::caption_visible(&snap.radio_caption, &cfg.radio, opacity)
        .then(|| RadioViewport::new(w, h, ui_scale, &cfg.radio));
    let lyrics = panel_visible(&snap.lyrics, &cfg.music, opacity).then(|| {
        let window = LyricsWindow::new(&snap.lyrics, cfg.music.max_visible_lines);
        LyricsViewport::new(
            w,
            h,
            ui_scale,
            &cfg.music,
            header_visible(&snap.lyrics, &cfg.music),
            !window.lines.is_empty(),
        )
        .bounds()
    });
    let dispatch = dispatch_visible.then(|| Bounds::dispatch(w, h, ui_scale, cfg));
    [radio, lyrics, dispatch]
}

pub(crate) fn scale(width: f32, height: f32) -> f32 {
    (width / 1920.0).min(height / 1080.0).max(0.75)
}

pub(crate) fn frame(
    ctx: &ID2D1DeviceContext,
    display: &DisplayColorInfo,
    rect: Bounds,
    scale: f32,
) -> Result<()> {
    let dark = solid_brush(ctx, display.hex(0x101922, 0.82))?;
    let mint = solid_brush(ctx, display.hex(0x70E6CE, 0.92))?;
    let edge = D2D1_ROUNDED_RECT {
        rect: D2D_RECT_F {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        },
        radiusX: 7.0 * scale,
        radiusY: 7.0 * scale,
    };
    let center = (rect.left + rect.right) * 0.5;
    let half = ((rect.right - rect.left) * 0.2).min(22.0 * scale);
    unsafe {
        ctx.DrawRoundedRectangle(&edge, &dark, 3.5 * scale, None);
        ctx.DrawRoundedRectangle(&edge, &mint, 1.5 * scale, None);
        for dy in [6.0, 10.0] {
            let y = rect.top + dy * scale;
            let a = D2D_POINT_2F {
                x: center - half,
                y,
            };
            let b = D2D_POINT_2F {
                x: center + half,
                y,
            };
            ctx.DrawLine(a, b, &dark, 4.0 * scale, None);
            ctx.DrawLine(a, b, &mint, 2.0 * scale, None);
        }
    }
    Ok(())
}

pub(crate) fn cursor(
    ctx: &ID2D1DeviceContext,
    display: &DisplayColorInfo,
    x: f32,
    y: f32,
    scale: f32,
) -> Result<()> {
    let dark = solid_brush(ctx, display.hex(0x101922, 0.96))?;
    let bright = solid_brush(ctx, display.hex(0xFFFFFF, 1.0))?;
    let circle = |r: f32| D2D1_ELLIPSE {
        point: D2D_POINT_2F { x, y },
        radiusX: r * scale,
        radiusY: r * scale,
    };
    unsafe {
        ctx.DrawEllipse(&circle(8.0), &dark, 4.5 * scale, None);
        ctx.DrawEllipse(&circle(8.0), &bright, 2.0 * scale, None);
        ctx.FillEllipse(&circle(3.5), &dark);
        ctx.FillEllipse(&circle(2.0), &bright);
    }
    Ok(())
}

#[cfg(test)]
pub(crate) fn draggable_captions() -> HudSnapshot {
    use leonida_core::snapshot::LyricsLine;
    let mut snap = HudSnapshot {
        visible: true,
        ..Default::default()
    };
    snap.radio_caption.visible = true;
    snap.radio_caption.alpha = 1.0;
    snap.radio_caption.source = "Station".into();
    snap.police.visible = true;
    snap.police.caption_visible = true;
    snap.police.caption_alpha = 1.0;
    snap.police.caption_source = "Dispatch".into();
    snap.lyrics.visible = true;
    snap.lyrics.alpha = 1.0;
    snap.lyrics.track_title = "Album".into();
    snap.lyrics.active_index = Some(0);
    snap.lyrics.lines.push(LyricsLine {
        index: 0,
        source: "Lyrics".into(),
        translated: String::new(),
        start_sec: 0.0,
        end_sec: 3.0,
        is_active: true,
        progress: 0.0,
    });
    snap
}
