//! Layout editing controls shared by the swapchain and compact texture renderers.

use crate::hdr::DisplayColorInfo;
use crate::text::solid_brush;
use anyhow::Result;
use leonida_core::placement::Bounds;
use windows::Win32::Graphics::Direct2D::Common::{D2D_POINT_2F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{ID2D1DeviceContext, D2D1_ELLIPSE, D2D1_ROUNDED_RECT};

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
