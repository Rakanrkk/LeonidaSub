use crate::hdr::DisplayColorInfo;
use crate::text::solid_brush;
use anyhow::Result;
use windows::Win32::Graphics::Direct2D::Common::{D2D_POINT_2F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{
    ID2D1DeviceContext, ID2D1SolidColorBrush, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE,
    D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::IDWriteTextLayout;

use super::{Element, Icon, Panel, SUBTLE};

pub(super) struct Painter<'a> {
    ctx: &'a ID2D1DeviceContext,
    display: &'a DisplayColorInfo,
    brush: ID2D1SolidColorBrush,
    alpha: f32,
}

fn point(x: f32, y: f32) -> D2D_POINT_2F {
    D2D_POINT_2F { x, y }
}

fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: D2D_RECT_F {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        },
        radiusX: r,
        radiusY: r,
    }
}

impl<'a> Painter<'a> {
    pub(super) fn new(ctx: &'a ID2D1DeviceContext, display: &'a DisplayColorInfo) -> Result<Self> {
        Ok(Self {
            ctx,
            display,
            brush: solid_brush(ctx, display.hex(0, 1.0))?,
            alpha: 1.0,
        })
    }

    fn color(&self, rgb: u32, opacity: f32) -> &ID2D1SolidColorBrush {
        unsafe {
            self.brush
                .SetColor(&self.display.hex(rgb, opacity * self.alpha))
        };
        &self.brush
    }

    pub(super) fn paint(&mut self, panel: &Panel, left: f32, top: f32) -> Result<()> {
        self.alpha = panel.alpha;
        let rect = rounded(left, top, panel.width, panel.height, 4.0);
        unsafe {
            self.ctx
                .FillRoundedRectangle(&rect, self.color(panel.background, 0.78));
        }
        for item in &panel.items {
            let x = left + item.x;
            let y = top + item.y;
            match &item.element {
                Element::Text(layout, color) => self.text(layout, x, y, *color),
                Element::Icon(icon, color) => self.icon(*icon, x, y, *color),
                Element::Divider(width) => unsafe {
                    self.ctx.FillRectangle(
                        &rounded(x, y, *width, 1.0, 0.0).rect,
                        self.color(SUBTLE, 0.16),
                    );
                },
                Element::Tag(w, h) => unsafe {
                    self.ctx.FillRoundedRectangle(
                        &rounded(x, y, *w, *h, 2.5),
                        self.color(0xf44b4f, 0.28),
                    );
                },
                Element::Swatch(rgb) => unsafe {
                    let tile = rounded(x, y, 11.0, 11.0, 3.0);
                    self.ctx.FillRoundedRectangle(&tile, self.color(*rgb, 1.0));
                    self.ctx
                        .DrawRoundedRectangle(&tile, self.color(0xffffff, 0.45), 0.9, None);
                },
            }
        }
        Ok(())
    }

    fn text(&self, layout: &IDWriteTextLayout, x: f32, y: f32, rgb: u32) {
        unsafe {
            self.ctx.DrawTextLayout(
                point(x, y),
                layout,
                self.color(rgb, 1.0),
                D2D1_DRAW_TEXT_OPTIONS_NONE,
            );
        }
    }

    fn icon(&self, kind: Icon, x: f32, y: f32, rgb: u32) {
        let b = self.color(rgb, 1.0);
        let line = |x1, y1, x2, y2| unsafe {
            self.ctx
                .DrawLine(point(x + x1, y + y1), point(x + x2, y + y2), b, 1.65, None)
        };
        let circle = |dx, dy, r, filled| unsafe {
            let e = D2D1_ELLIPSE {
                point: point(x + dx, y + dy),
                radiusX: r,
                radiusY: r,
            };
            if filled {
                self.ctx.FillEllipse(&e, b)
            } else {
                self.ctx.DrawEllipse(&e, b, 1.65, None)
            }
        };
        let path = |points: &[(f32, f32)]| {
            for pair in points.windows(2) {
                line(pair[0].0, pair[0].1, pair[1].0, pair[1].1);
            }
        };
        match kind {
            Icon::Signal(a) => unsafe {
                let halo = D2D1_ELLIPSE {
                    point: point(x, y),
                    radiusX: 7.5,
                    radiusY: 7.5,
                };
                self.ctx.FillEllipse(&halo, self.color(rgb, 0.16 * a));
                self.color(rgb, a);
                circle(0.0, 0.0, 3.65, true);
            },
            Icon::Pin => {
                path(&[
                    (0.0, 7.8),
                    (-4.5, 2.0),
                    (-5.65, -0.15),
                    (-5.95, -2.2),
                    (-5.05, -5.1),
                    (-2.95, -7.15),
                    (0.0, -7.95),
                    (2.95, -7.15),
                    (5.05, -5.1),
                    (5.95, -2.2),
                    (5.65, -0.15),
                    (4.5, 2.0),
                    (0.0, 7.8),
                ]);
                circle(0.0, -2.0, 2.0, true);
            }
            Icon::Motion => {
                path(&[
                    (-6.6, 0.2),
                    (7.0, -7.0),
                    (0.0, 7.0),
                    (-1.0, 1.2),
                    (-6.6, 0.2),
                ]);
            }
            Icon::Clock => {
                circle(0.0, 0.0, 6.9, false);
                path(&[(0.0, -4.2), (0.0, 0.0), (3.2, 1.8)]);
            }
            Icon::Track => {
                circle(0.0, 0.0, 5.8, false);
                circle(0.0, 0.0, 1.7, true);
                for d in [-1.0_f32, 1.0] {
                    line(0.0, d * 4.5, 0.0, d * 8.5);
                    line(d * 4.5, 0.0, d * 8.5, 0.0);
                }
            }
            Icon::Person => {
                circle(0.0, -4.0, 3.15, false);
                path(&[
                    (-6.25, 7.0),
                    (-6.25, 5.4),
                    (-5.6, 3.55),
                    (-3.7, 2.2),
                    (3.7, 2.2),
                    (5.6, 3.55),
                    (6.25, 5.4),
                    (6.25, 7.0),
                ]);
            }
            Icon::Unit => {
                path(&[
                    (-6.0, 5.0),
                    (-5.1, -1.3),
                    (-3.5, -3.3),
                    (0.0, -4.2),
                    (3.5, -3.3),
                    (5.1, -1.3),
                    (6.0, 5.0),
                ]);
                line(-8.0, 5.6, 8.0, 5.6);
                line(0.0, -9.0, 0.0, -6.5);
                line(-8.0, -6.2, -6.0, -4.4);
                line(8.0, -6.2, 6.0, -4.4);
            }
            Icon::Warning => {
                self.color(0xe6444a, 1.0);
                circle(0.0, 0.0, 9.2, true);
                self.color(0xffffff, 1.0);
                line(0.0, -5.4, 0.0, 1.6);
                circle(0.0, 4.4, 1.12, true);
            }
        }
    }
}
