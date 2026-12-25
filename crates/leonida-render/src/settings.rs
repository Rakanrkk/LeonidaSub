use crate::text::{solid_brush, TextAlign, TextEngine};
use crate::DisplayColorInfo;
use anyhow::Result;
use leonida_core::panel::PanelView;
use windows::Win32::Graphics::Direct2D::Common::{D2D_POINT_2F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{
    ID2D1DeviceContext, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_RANGE;

const WIDTH: f32 = 620.0;
const ROW: f32 = 56.0;
const MAX_ROWS_BASE_HEIGHT: f32 = 448.0;

pub(crate) fn panel_row_metrics(row_count: usize) -> (f32, f32, f32) {
    let row_h = if row_count > 8 {
        (MAX_ROWS_BASE_HEIGHT / row_count as f32).floor().max(38.0)
    } else {
        ROW
    };
    let first_y = if row_count > 8 { 164.0 } else { 171.0 };
    let height = if row_count > 8 {
        214.0 + row_h * row_count as f32
    } else {
        222.0 + row_h * row_count as f32
    };
    (row_h, first_y, height)
}
const WHITE: u32 = 0xF4F8FB;
const MUTED: u32 = 0xB0BDCB;
const MINT: u32 = 0x70E6CE;
const RULE: u32 = 0x344452;
const ACTIVE: u32 = 0x20443F;
const WARNING: u32 = 0xFFB389;

struct Canvas<'a> {
    ctx: &'a ID2D1DeviceContext,
    text: &'a TextEngine,
    display: &'a DisplayColorInfo,
    scale: f32,
    x: f32,
    y: f32,
}

impl Canvas<'_> {
    fn fill(&self, [x, y, w, h]: [f32; 4], corner: f32, color: u32, opacity: f32) -> Result<()> {
        let s = self.scale;
        let rect = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: self.x + x * s,
                top: self.y + y * s,
                right: self.x + (x + w) * s,
                bottom: self.y + (y + h) * s,
            },
            radiusX: corner * s,
            radiusY: corner * s,
        };
        let brush = solid_brush(self.ctx, self.display.hex(color, opacity))?;
        unsafe {
            self.ctx.FillRoundedRectangle(&rect, &brush);
        }
        Ok(())
    }

    fn line(
        &self,
        value: &str,
        [x, y, w]: [f32; 3],
        size: f32,
        align: TextAlign,
        color: u32,
    ) -> Result<()> {
        let s = self.scale;
        let fmt = self.text.create_format(
            self.text.ui_family(),
            size * s,
            if color == MUTED {
                TextEngine::weight_normal()
            } else {
                TextEngine::weight_semibold()
            },
            false,
            TextAlign::Left,
            false,
            false,
        )?;
        let layout = self
            .text
            .create_layout(value, &fmt, w * s, 2.0 * size * s)?;
        let (mut width, mut height) = TextEngine::measure_layout(&layout);
        if width > w * s && width > 1e-3 {
            let range = DWRITE_TEXT_RANGE {
                startPosition: 0,
                length: value.encode_utf16().count() as u32,
            };
            unsafe {
                layout.SetFontSize((size * s * (w * s / width) * 0.99).max(1.0), range)?;
            }
            (width, height) = TextEngine::measure_layout(&layout);
        }
        let offset = match align {
            TextAlign::Left => 0.0,
            TextAlign::Right => w * s - width,
            TextAlign::Center => (w * s - width) * 0.5,
        };
        let origin = D2D_POINT_2F {
            x: (self.x + x * s + offset).round(),
            y: (self.y + y * s - height * 0.5).round(),
        };
        let brush = solid_brush(self.ctx, self.display.hex(color, 1.0))?;
        unsafe {
            self.ctx
                .DrawTextLayout(origin, &layout, &brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
        }
        Ok(())
    }

    fn paint(&self, view: &PanelView, row_h: f32, first_y: f32, height: f32) -> Result<()> {
        use TextAlign::*;
        self.fill([0., 0., WIDTH, height], 16., 0x101922, 0.97)?;
        self.fill([30., 26., 42., 30.], 6., MINT, 1.)?;
        for [x, y, w] in [[36., 36., 30.], [36., 43., 9.], [48., 43., 18.]] {
            self.fill([x, y, w, 3.], 1., 0x122627, 1.)?;
        }
        self.line("LeonidaSub", [86., 40., 264.], 29., Left, WHITE)?;
        if let Some((notice, error)) = view.notice {
            self.line(
                notice,
                [300., 41., 290.],
                18.,
                Right,
                if error { WARNING } else { MINT },
            )?;
        } else if !view.capturing {
            let key = &view.close_key;
            let width = (key.chars().count() as f32 * 11. + 26.).clamp(36., 245.);
            self.fill([590. - width, 24., width, 34.], 6., RULE, 0.86)?;
            self.line(key, [597. - width, 41., width - 14.], 17., Center, WHITE)?;
        }

        let content_width = WIDTH - 56.;
        let tab_width = content_width / view.tabs.len() as f32;
        self.fill([28., 130., content_width, 1.5], 0., RULE, 1.)?;
        for (i, label) in view.tabs.iter().enumerate() {
            let x = 28. + tab_width * i as f32;
            let selected = i == view.page;
            self.line(
                label,
                [x + 5., 102., tab_width - 10.],
                18.,
                Center,
                if selected { MINT } else { MUTED },
            )?;
            if selected {
                self.fill([x, 128., tab_width, 3.5], 1.5, MINT, 1.)?;
            }
        }
        let row_font = if row_h < 50.0 { 19.0 } else { 21.0 };
        let bar_h = (row_h - 4.0).max(34.0);
        let accent_h = (bar_h * 0.62).round();
        for (i, row) in view.rows.iter().enumerate() {
            let y = first_y + row_h * i as f32;
            let selected = i == view.selected;
            if selected {
                self.fill([16., y - bar_h * 0.5, 588., bar_h], 7., ACTIVE, 1.)?;
                self.fill([16., y - accent_h * 0.5, 4., accent_h], 2., MINT, 1.)?;
            }
            let text_color = if selected { WHITE } else { 0xDAE4EA };
            let value_color = if selected || row.switch == Some(true) {
                MINT
            } else {
                WHITE
            };
            self.line(row.label, [34., y, 267.], row_font, Left, text_color)?;
            let channel = !row.language.is_empty();
            if channel {
                self.line(&row.language, [298., y, 114.], 16., Center, MUTED)?;
            }
            if let Some(on) = row.switch {
                self.fill(
                    [538., y - 13., 50., 26.],
                    13.,
                    if on { MINT } else { 0x607080 },
                    1.,
                )?;
                self.fill(
                    [if on { 565. } else { 541. }, y - 10., 20., 20.],
                    10.,
                    if on { 0x123632 } else { WHITE },
                    1.,
                )?;
                self.line(
                    &row.value,
                    [344., y, 180.],
                    row_font - 1.0,
                    Right,
                    value_color,
                )?;
            } else {
                let x = if channel { 418. } else { 312. };
                self.line(&row.value, [x, y, 586. - x], row_font, Right, value_color)?;
            }
        }

        let y = height - 35.;
        self.fill([28., y - 33., content_width, 1.5], 0., RULE, 1.)?;
        let hints = &view.hints;
        for (i, &(key, label)) in hints.iter().enumerate() {
            let x = if hints.len() == 3 {
                [32., 177., 440.][i]
            } else {
                32. + i as f32 * 175.
            };
            let w = if key.chars().count() > 8 { 126. } else { 62. };
            self.fill([x, y - 16., w, 32.], 5., RULE, 0.87)?;
            self.line(key, [x + 4., y, w - 8.], 16., Center, WHITE)?;
            self.line(label, [x + w + 10., y, 80.], 17., Left, MUTED)?;
        }
        Ok(())
    }
}

pub(crate) fn draw(
    ctx: &ID2D1DeviceContext,
    text: &TextEngine,
    display: &DisplayColorInfo,
    view: &PanelView,
    w: f32,
    h: f32,
) -> Result<()> {
    if w < 16.0 || h < 16.0 || view.tabs.is_empty() {
        return Ok(());
    }
    let (row_h, first_y, height) = panel_row_metrics(view.rows.len());
    let scale = (h / 1080.)
        .max(0.80)
        .min(w / (WIDTH + 48.))
        .min(h / (height + 64.))
        .max(1e-3);
    let canvas = Canvas {
        ctx,
        text,
        display,
        scale,
        x: ((w - WIDTH * scale) * 0.5).round(),
        y: ((h - height * scale) * 0.5).round(),
    };
    canvas.paint(view, row_h, first_y, height)
}
