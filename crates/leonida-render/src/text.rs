//! DirectWrite font discovery (including runtime custom font loading) and outlined text helpers.

use crate::hdr::DisplayColorInfo;
use anyhow::{Context, Result};
use std::path::Path;
use windows::core::{Interface, HSTRING, PCWSTR};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_POINT_2F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{
    ID2D1DeviceContext, ID2D1RenderTarget, ID2D1SolidColorBrush,
    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteFactory5, IDWriteFontCollection,
    IDWriteFontCollection1, IDWriteTextFormat, IDWriteTextLayout, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE, DWRITE_FONT_STYLE_ITALIC,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_MEDIUM,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_WORD_WRAPPING_NO_WRAP,
    DWRITE_WORD_WRAPPING_WRAP,
};
/// Helper to create a solid color brush from an `ID2D1DeviceContext`.
#[inline]
pub fn solid_brush(ctx: &ID2D1DeviceContext, color: D2D1_COLOR_F) -> Result<ID2D1SolidColorBrush> {
    let rt: ID2D1RenderTarget = ctx.cast()?;
    let brush = unsafe { rt.CreateSolidColorBrush(&color, None) }?;
    Ok(brush)
}

const NATIVE_FONT_FALLBACKS: &[&str] = &[
    "Noto Sans CJK SC",
    "Noto Sans SC",
    "Source Han Sans SC",
    "Microsoft YaHei UI",
    "Microsoft JhengHei UI",
    "Yu Gothic UI",
    "Malgun Gothic",
    "Noto Sans Thai",
    "Leelawadee UI",
    "Noto Sans",
    "Segoe UI",
];

const UI_FONT_FALLBACKS: &[&str] = &[
    "Source Han Sans SC",
    "Noto Sans CJK SC",
    "Noto Sans SC",
    "Microsoft YaHei UI",
    "Microsoft JhengHei UI",
    "Yu Gothic UI",
    "Malgun Gothic",
    "Noto Sans Thai",
    "Leelawadee UI",
    "Noto Sans",
    "Segoe UI",
];

pub fn locale_font_candidates(locale: leonida_core::i18n::Locale) -> &'static [&'static str] {
    use leonida_core::i18n::Locale;
    match locale {
        Locale::ZhHant => &[
            "Noto Sans CJK TC",
            "Microsoft JhengHei UI",
            "Source Han Sans TC",
            "Noto Sans CJK SC",
            "Microsoft YaHei UI",
            "Segoe UI",
        ],
        Locale::Ja => &[
            "Noto Sans CJK JP",
            "Yu Gothic UI",
            "Meiryo UI",
            "Noto Sans CJK SC",
            "Segoe UI",
        ],
        Locale::Ko => &[
            "Noto Sans CJK KR",
            "Malgun Gothic",
            "Noto Sans CJK SC",
            "Segoe UI",
        ],
        Locale::Th => &[
            "Noto Sans Thai",
            "Leelawadee UI",
            "Tahoma",
            "Noto Sans",
            "Segoe UI",
        ],
        Locale::ZhHans => NATIVE_FONT_FALLBACKS,
        _ => &[
            "Noto Sans",
            "Segoe UI",
            "Noto Sans CJK SC",
            "Microsoft YaHei UI",
        ],
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

pub struct TextEngine {
    pub(crate) outline: bool,
    pub dwrite: IDWriteFactory,
    custom_collection: Option<IDWriteFontCollection>,
    native_family: String,
    ui_family: String,
    english_family: String,
}

impl TextEngine {
    pub fn new(
        native_font_path: Option<&Path>,
        native_font_family: Option<&str>,
        ui_font_family: Option<&str>,
    ) -> Result<Self> {
        let dwrite: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }
            .context("DWriteCreateFactory failed")?;

        let mut custom_collection: Option<IDWriteFontCollection> = None;
        let mut custom_family_name: Option<String> = None;

        if let Some(path) = native_font_path {
            if path.is_file() {
                if let Ok((coll, family)) = load_custom_font_file(&dwrite, path) {
                    custom_collection = Some(coll);
                    custom_family_name = family;
                }
            }
        }

        let native_family = native_font_family
            .map(|s| s.to_string())
            .or(custom_family_name)
            .unwrap_or_else(|| pick_installed_font(&dwrite, NATIVE_FONT_FALLBACKS));

        let ui_family = ui_font_family
            .map(|s| s.to_string())
            .unwrap_or_else(|| pick_installed_font(&dwrite, UI_FONT_FALLBACKS));

        let english_family = pick_installed_font(
            &dwrite,
            &["Roboto Condensed", "Bahnschrift", "Segoe UI", "Arial"],
        );

        Ok(Self {
            outline: true,
            dwrite,
            custom_collection,
            native_family,
            ui_family,
            english_family,
        })
    }

    pub fn native_family(&self) -> &str {
        &self.native_family
    }

    pub fn ui_family(&self) -> &str {
        &self.ui_family
    }

    pub fn english_family(&self) -> &str {
        &self.english_family
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_format(
        &self,
        family: &str,
        size_px: f32,
        weight: DWRITE_FONT_WEIGHT,
        italic: bool,
        align: TextAlign,
        wrap: bool,
        use_custom_collection: bool,
    ) -> Result<IDWriteTextFormat> {
        self.create_format_for_locale(
            family,
            size_px,
            weight,
            italic,
            align,
            wrap,
            use_custom_collection,
            "en-US",
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_format_for_locale(
        &self,
        family: &str,
        size_px: f32,
        weight: DWRITE_FONT_WEIGHT,
        italic: bool,
        align: TextAlign,
        wrap: bool,
        use_custom_collection: bool,
        locale_bcp47: &str,
    ) -> Result<IDWriteTextFormat> {
        let family_h = HSTRING::from(family);
        let locale_h = HSTRING::from(if locale_bcp47.trim().is_empty() {
            "en-US"
        } else {
            locale_bcp47
        });
        let style: DWRITE_FONT_STYLE = if italic {
            DWRITE_FONT_STYLE_ITALIC
        } else {
            DWRITE_FONT_STYLE_NORMAL
        };
        let collection = if use_custom_collection {
            self.custom_collection.as_ref()
        } else {
            None
        };

        let format = unsafe {
            self.dwrite.CreateTextFormat(
                &family_h,
                collection,
                weight,
                style,
                DWRITE_FONT_STRETCH_NORMAL,
                size_px.max(8.0),
                &locale_h,
            )
        }
        .context("CreateTextFormat failed")?;

        let dwrite_align: DWRITE_TEXT_ALIGNMENT = match align {
            TextAlign::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
            TextAlign::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
            TextAlign::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
        };
        unsafe {
            format.SetTextAlignment(dwrite_align)?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR)?;
            format.SetWordWrapping(if wrap {
                DWRITE_WORD_WRAPPING_WRAP
            } else {
                DWRITE_WORD_WRAPPING_NO_WRAP
            })?;
        }
        Ok(format)
    }

    pub fn family_for_locale(&self, locale: leonida_core::i18n::Locale) -> String {
        pick_installed_font(&self.dwrite, locale_font_candidates(locale))
    }

    pub fn create_layout(
        &self,
        text: &str,
        format: &IDWriteTextFormat,
        max_width: f32,
        max_height: f32,
    ) -> Result<IDWriteTextLayout> {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let layout = unsafe {
            self.dwrite
                .CreateTextLayout(&wide, format, max_width.max(1.0), max_height.max(1.0))
        }
        .context("CreateTextLayout failed")?;
        Ok(layout)
    }

    pub fn measure_layout(layout: &IDWriteTextLayout) -> (f32, f32) {
        let mut metrics = Default::default();
        if unsafe { layout.GetMetrics(&mut metrics) }.is_ok() {
            let mut w = metrics.widthIncludingTrailingWhitespace.max(metrics.width);
            let mut h = metrics.height;
            if let Ok(overhang) = unsafe { layout.GetOverhangMetrics() } {
                let extra_x = overhang.left.max(0.0) + overhang.right.max(0.0);
                let extra_y = overhang.top.max(0.0) + overhang.bottom.max(0.0);
                w += extra_x;
                h += extra_y;
            }
            (w, h)
        } else {
            (0.0, 0.0)
        }
    }

    /// Draw a text layout with a soft dark outline + subtle drop shadow so it remains
    /// crisp over bright daylight skies, neon reflections, and HDR highlights.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_outlined_layout(
        &self,
        ctx: &ID2D1DeviceContext,
        layout: &IDWriteTextLayout,
        x: f32,
        y: f32,
        fg_color: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F,
        outline_color: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F,
        outline_radius: f32,
        shadow_offset_y: f32,
    ) -> Result<()> {
        self.draw_outlined_layout_with_prefix_tint(
            ctx,
            layout,
            x,
            y,
            fg_color,
            fg_color,
            0,
            outline_color,
            outline_radius,
            shadow_offset_y,
        )
    }

    /// Same as `draw_outlined_layout`, but applies `prefix_color` strictly to the top foreground
    /// pass for `[0..prefix_utf16_len)` so the prefix keeps the exact same dark outline & shadow.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_outlined_layout_with_prefix_tint(
        &self,
        ctx: &ID2D1DeviceContext,
        layout: &IDWriteTextLayout,
        x: f32,
        y: f32,
        fg_color: D2D1_COLOR_F,
        prefix_color: D2D1_COLOR_F,
        prefix_utf16_len: u32,
        outline_color: D2D1_COLOR_F,
        outline_radius: f32,
        shadow_offset_y: f32,
    ) -> Result<()> {
        let fg_brush = solid_brush(ctx, fg_color)?;

        if shadow_offset_y > 0.0 {
            let mut shadow_col = outline_color;
            shadow_col.a *= 0.55;
            let shadow_brush = solid_brush(ctx, shadow_col)?;
            unsafe {
                ctx.DrawTextLayout(
                    D2D_POINT_2F {
                        x,
                        y: y + shadow_offset_y,
                    },
                    layout,
                    &shadow_brush,
                    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
                );
            }
        }

        if self.outline && outline_radius > 0.0 {
            let outline_brush = solid_brush(ctx, outline_color)?;
            let r = outline_radius;
            let d = r * std::f32::consts::FRAC_1_SQRT_2;
            let offsets = [
                (-r, 0.0),
                (r, 0.0),
                (0.0, -r),
                (0.0, r),
                (-d, -d),
                (d, -d),
                (-d, d),
                (d, d),
            ];
            for (ox, oy) in offsets {
                unsafe {
                    ctx.DrawTextLayout(
                        D2D_POINT_2F {
                            x: x + ox,
                            y: y + oy,
                        },
                        layout,
                        &outline_brush,
                        D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
                    );
                }
            }
        }

        if prefix_utf16_len > 0 {
            let prefix_brush = solid_brush(ctx, prefix_color)?;
            unsafe {
                let _ = layout.SetDrawingEffect(
                    &prefix_brush,
                    windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_RANGE {
                        startPosition: 0,
                        length: prefix_utf16_len,
                    },
                );
            }
        }

        unsafe {
            ctx.DrawTextLayout(
                D2D_POINT_2F { x, y },
                layout,
                &fg_brush,
                D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
            );
        }
        Ok(())
    }

    /// Convenience helper to draw single/multi-line plain text inside a rect without outline.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_text_rect(
        &self,
        ctx: &ID2D1DeviceContext,
        text: &str,
        format: &IDWriteTextFormat,
        rect: D2D_RECT_F,
        color: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F,
    ) -> Result<()> {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let brush = solid_brush(ctx, color)?;
        unsafe {
            ctx.DrawText(
                &wide,
                format,
                &rect,
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
                windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL,
            );
        }
        Ok(())
    }

    pub fn weight_normal() -> DWRITE_FONT_WEIGHT {
        DWRITE_FONT_WEIGHT_NORMAL
    }

    pub fn weight_medium() -> DWRITE_FONT_WEIGHT {
        DWRITE_FONT_WEIGHT_MEDIUM
    }

    pub fn weight_semibold() -> DWRITE_FONT_WEIGHT {
        DWRITE_FONT_WEIGHT_SEMI_BOLD
    }

    pub fn center_paragraph(format: &IDWriteTextFormat) {
        let _ = unsafe { format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER) };
    }
}

/// Returns true if the text contains CJK ideographs.
pub fn has_cjk(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(
            c as u32,
            0x3400..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x323AF
        )
    })
}

/// Helper to create the standard dark outline color (`#141418`) in the active HDR/SDR space.
#[inline]
pub fn outline_color(
    display: &DisplayColorInfo,
    alpha: f32,
) -> windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F {
    display.hex(0x141418, alpha)
}

fn pick_installed_font(dwrite: &IDWriteFactory, candidates: &[&str]) -> String {
    let mut sys_coll: Option<IDWriteFontCollection> = None;
    if unsafe { dwrite.GetSystemFontCollection(&mut sys_coll, false) }.is_ok() {
        if let Some(coll) = sys_coll {
            for &name in candidates {
                let name_h = HSTRING::from(name);
                let mut index = 0u32;
                let mut exists = windows::Win32::Foundation::BOOL(0);
                if unsafe { coll.FindFamilyName(&name_h, &mut index, &mut exists) }.is_ok()
                    && exists.as_bool()
                {
                    return name.to_string();
                }
            }
        }
    }
    "Microsoft YaHei UI".to_string()
}

/// Dynamically load a `.ttf`/`.otf` font file into a process-private DirectWrite font collection
/// using `IDWriteFactory5::CreateFontSetBuilder`.
fn load_custom_font_file(
    dwrite: &IDWriteFactory,
    path: &Path,
) -> Result<(IDWriteFontCollection, Option<String>)> {
    let factory5: IDWriteFactory5 = dwrite.cast().context("IDWriteFactory5 unavailable")?;
    let path_h = HSTRING::from(path.as_os_str());
    let font_file = unsafe { factory5.CreateFontFileReference(PCWSTR(path_h.as_ptr()), None) }
        .context("CreateFontFileReference failed")?;

    let builder =
        unsafe { factory5.CreateFontSetBuilder() }.context("CreateFontSetBuilder failed")?;
    unsafe { builder.AddFontFile(&font_file) }.context("AddFontFile failed")?;

    let font_set = unsafe { builder.CreateFontSet() }.context("CreateFontSet failed")?;
    let collection1: IDWriteFontCollection1 =
        unsafe { factory5.CreateFontCollectionFromFontSet(&font_set) }
            .context("CreateFontCollectionFromFontSet failed")?;

    let family_name = extract_first_family_name(&collection1);
    let collection: IDWriteFontCollection = collection1.cast()?;
    Ok((collection, family_name))
}

fn extract_first_family_name(coll: &IDWriteFontCollection1) -> Option<String> {
    let count = unsafe { coll.GetFontFamilyCount() };
    if count == 0 {
        return None;
    }
    let family = unsafe { coll.GetFontFamily(0) }.ok()?;
    let names = unsafe { family.GetFamilyNames() }.ok()?;
    let len = unsafe { names.GetStringLength(0) }.ok()?;
    let mut buf = vec![0u16; (len + 1) as usize];
    unsafe { names.GetString(0, &mut buf) }.ok()?;
    Some(String::from_utf16_lossy(&buf[..len as usize]))
}

pub(crate) fn with_scale(
    ctx: &ID2D1DeviceContext,
    scale: f32,
    draw: impl FnOnce() -> Result<()>,
) -> Result<()> {
    use windows::Foundation::Numerics::Matrix3x2;
    let mut old = Matrix3x2::identity();
    unsafe {
        ctx.GetTransform(&mut old);
        let scaled = Matrix3x2 {
            M11: scale * old.M11,
            M12: scale * old.M12,
            M21: scale * old.M21,
            M22: scale * old.M22,
            M31: old.M31,
            M32: old.M32,
        };
        ctx.SetTransform(&scaled);
    }
    let result = draw();
    unsafe { ctx.SetTransform(&old) };
    result
}
