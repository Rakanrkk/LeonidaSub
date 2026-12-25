//! Pure-Rust multilingual text shaping and straight-RGBA8 outline/shadow rasterizer.

use std::fs;
use std::path::{Path, PathBuf};

use cosmic_text::{
    Align, Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache, Weight, Wrap,
};

const MAX_FALLBACK_FONT_BYTES: u64 = 45 * 1024 * 1024;
const WINDOWS_CORE_FONTS: &[(&str, &str)] = &[
    ("msyh.ttc", "Microsoft YaHei"),
    ("msjh.ttc", "Microsoft JhengHei"),
    ("YuGothM.ttc", "Yu Gothic"),
    ("malgun.ttf", "Malgun Gothic"),
    ("leelawui.ttf", "Leelawadee UI"),
    ("segoeui.ttf", "Segoe UI"),
    ("tahoma.ttf", "Tahoma"),
];

#[derive(Debug, Clone)]
pub struct StyledLine {
    pub text: String,
    pub font_size: f32,
    pub line_height: f32,
    pub color: [u8; 4],
    pub bold: bool,
    pub align: TextAlign,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

impl From<TextAlign> for Align {
    fn from(value: TextAlign) -> Self {
        match value {
            TextAlign::Left => Align::Left,
            TextAlign::Center => Align::Center,
            TextAlign::Right => Align::Right,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct OutlineStyle {
    pub radius_px: i32,
    pub color: [u8; 4],
    pub shadow_dx: i32,
    pub shadow_dy: i32,
    pub shadow_color: [u8; 4],
}

impl Default for OutlineStyle {
    fn default() -> Self {
        Self {
            radius_px: 2,
            color: [0, 0, 0, 220],
            shadow_dx: 1,
            shadow_dy: 2,
            shadow_color: [0, 0, 0, 140],
        }
    }
}

#[derive(Debug, Clone)]
pub struct RasterBitmap {
    pub width: u32,
    pub height: u32,
    /// Tight bounding-box straight (non-premultiplied) RGBA8 pixels, row-major.
    pub rgba: Vec<u8>,
}

pub struct TextRasterizer {
    font_system: FontSystem,
    swash_cache: SwashCache,
}

impl Default for TextRasterizer {
    fn default() -> Self {
        Self::new()
    }
}

impl TextRasterizer {
    pub fn new() -> Self {
        let mut font_system = FontSystem::new();
        load_fallback_fonts(&mut font_system);
        Self {
            font_system,
            swash_cache: SwashCache::new(),
        }
    }

    pub fn rasterize_lines(
        &mut self,
        lines: &[StyledLine],
        max_width: f32,
        outline: OutlineStyle,
    ) -> Option<RasterBitmap> {
        if lines.is_empty() || lines.iter().all(|l| l.text.trim().is_empty()) {
            return None;
        }

        let max_w = max_width.max(32.0);
        let pad_x = outline.radius_px.max(0) + outline.shadow_dx.abs() + 2;
        let pad_y = outline.radius_px.max(0) + outline.shadow_dy.abs() + 2;

        // First pass: shape each styled line and measure tight bounds.
        let mut buffers = Vec::with_capacity(lines.len());
        let mut total_h: f32 = 0.0;
        let mut max_line_w: f32 = 0.0;

        for line in lines {
            if line.text.is_empty() {
                continue;
            }
            let font_size = line.font_size.clamp(10.0, 96.0);
            let line_height = line.line_height.max(font_size * 1.25);
            let mut buffer =
                Buffer::new(&mut self.font_system, Metrics::new(font_size, line_height));
            buffer.set_wrap(&mut self.font_system, Wrap::WordOrGlyph);
            buffer.set_size(&mut self.font_system, Some(max_w), None);

            let attrs = Attrs::new()
                .family(Family::SansSerif)
                .weight(if line.bold {
                    Weight::SEMIBOLD
                } else {
                    Weight::NORMAL
                })
                .color(Color::rgba(
                    line.color[0],
                    line.color[1],
                    line.color[2],
                    line.color[3],
                ));
            buffer.set_text(&mut self.font_system, &line.text, attrs, Shaping::Advanced);
            for line_buf in buffer.lines.iter_mut() {
                line_buf.set_align(Some(line.align.into()));
            }
            buffer.shape_until_scroll(&mut self.font_system, false);

            let mut run_count = 0usize;
            for run in buffer.layout_runs() {
                run_count += 1;
                max_line_w = max_line_w.max(run.line_w);
            }
            let block_h = (run_count.max(1) as f32) * line_height;
            buffers.push((buffer, line.color, total_h, line.align));
            total_h += block_h;
        }

        if buffers.is_empty() {
            return None;
        }

        let content_w = max_line_w.ceil().clamp(1.0, max_w) as i32;
        let content_h = total_h.ceil().max(1.0) as i32;
        let width = (content_w + pad_x * 2).clamp(1, 4096) as usize;
        let height = (content_h + pad_y * 2).clamp(1, 4096) as usize;

        // Re-set buffer width to tight content_w when centered/right aligned so alignment fits tightly.
        let mut fg = vec![0u8; width * height * 4];
        for (mut buffer, color, y_offset, align) in buffers {
            if align != TextAlign::Left {
                buffer.set_size(&mut self.font_system, Some(content_w as f32), None);
                buffer.shape_until_scroll(&mut self.font_system, false);
            }
            let base_y = pad_y + y_offset.round() as i32;
            let default_color = Color::rgba(color[0], color[1], color[2], color[3]);
            buffer.draw(
                &mut self.font_system,
                &mut self.swash_cache,
                default_color,
                |x, y, w, h, c| {
                    let a = c.a();
                    if a == 0 {
                        return;
                    }
                    let px_start = pad_x + x;
                    let py_start = base_y + y;
                    for dy in 0..h as i32 {
                        let py = py_start + dy;
                        if py < 0 || py >= height as i32 {
                            continue;
                        }
                        for dx in 0..w as i32 {
                            let px = px_start + dx;
                            if px < 0 || px >= width as i32 {
                                continue;
                            }
                            let idx = (py as usize * width + px as usize) * 4;
                            blend_straight_over(&mut fg[idx..idx + 4], [c.r(), c.g(), c.b(), a]);
                        }
                    }
                },
            );
        }

        let mut out = vec![0u8; width * height * 4];

        // 1. Soft drop shadow.
        if outline.shadow_color[3] > 0 && (outline.shadow_dx != 0 || outline.shadow_dy != 0) {
            for y in 0..height as i32 {
                let sy = y - outline.shadow_dy;
                if sy < 0 || sy >= height as i32 {
                    continue;
                }
                for x in 0..width as i32 {
                    let sx = x - outline.shadow_dx;
                    if sx < 0 || sx >= width as i32 {
                        continue;
                    }
                    let src_a = fg[(sy as usize * width + sx as usize) * 4 + 3];
                    if src_a == 0 {
                        continue;
                    }
                    let a = ((src_a as u32 * outline.shadow_color[3] as u32) / 255) as u8;
                    let idx = (y as usize * width + x as usize) * 4;
                    blend_straight_over(
                        &mut out[idx..idx + 4],
                        [
                            outline.shadow_color[0],
                            outline.shadow_color[1],
                            outline.shadow_color[2],
                            a,
                        ],
                    );
                }
            }
        }

        // 2. 8-direction soft dark outline.
        let r = outline.radius_px.clamp(0, 4);
        if r > 0 && outline.color[3] > 0 {
            const DIRS: [(i32, i32); 8] = [
                (-1, 0),
                (1, 0),
                (0, -1),
                (0, 1),
                (-1, -1),
                (1, -1),
                (-1, 1),
                (1, 1),
            ];
            for y in 0..height as i32 {
                for x in 0..width as i32 {
                    let mut max_a = 0u8;
                    for step in 1..=r {
                        for &(dx, dy) in &DIRS {
                            let sx = x + dx * step;
                            let sy = y + dy * step;
                            if sx >= 0 && sx < width as i32 && sy >= 0 && sy < height as i32 {
                                let a = fg[(sy as usize * width + sx as usize) * 4 + 3];
                                if a > max_a {
                                    max_a = a;
                                }
                            }
                        }
                    }
                    if max_a == 0 {
                        continue;
                    }
                    let a = ((max_a as u32 * outline.color[3] as u32) / 255) as u8;
                    let idx = (y as usize * width + x as usize) * 4;
                    blend_straight_over(
                        &mut out[idx..idx + 4],
                        [outline.color[0], outline.color[1], outline.color[2], a],
                    );
                }
            }
        }

        // 3. Composite foreground glyphs over outline & shadow.
        for i in (0..out.len()).step_by(4) {
            let a = fg[i + 3];
            if a > 0 {
                blend_straight_over(&mut out[i..i + 4], [fg[i], fg[i + 1], fg[i + 2], a]);
            }
        }

        Some(RasterBitmap {
            width: width as u32,
            height: height as u32,
            rgba: out,
        })
    }
}

fn load_fallback_fonts(font_system: &mut FontSystem) {
    if let Some(custom) = std::env::var_os("LEONIDASUB_FONT_PATH") {
        if !custom.is_empty() {
            load_font_path(font_system, Path::new(&custom));
        }
    }

    let mut steam_dirs: Vec<PathBuf> = Vec::with_capacity(3);
    if let Some(home) = std::env::var_os("HOME") {
        let home_path = Path::new(&home);
        steam_dirs.push(home_path.join(".steam/root/fonts"));
        steam_dirs.push(home_path.join(".local/share/Steam/fonts"));
    }
    steam_dirs.push(PathBuf::from("/usr/share/steam/fonts"));
    for dir in steam_dirs {
        load_font_dir_if_present(font_system, &dir);
    }

    let win_fonts = Path::new("/mnt/c/Windows/Fonts");
    if win_fonts.is_dir() {
        for &(filename, family) in WINDOWS_CORE_FONTS {
            if !db_has_family(font_system, family) {
                load_font_file_if_reasonable(font_system, &win_fonts.join(filename));
            }
        }
    }
}

fn load_font_path(font_system: &mut FontSystem, path: &Path) {
    if path.is_file() {
        load_font_file_if_reasonable(font_system, path);
    } else if path.is_dir() {
        load_font_dir_if_present(font_system, path);
    }
}

fn load_font_dir_if_present(font_system: &mut FontSystem, dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if is_font_file(&path) {
            load_font_file_if_reasonable(font_system, &path);
        }
    }
}

fn load_font_file_if_reasonable(font_system: &mut FontSystem, path: &Path) {
    let Ok(meta) = fs::metadata(path) else {
        return;
    };
    if !meta.is_file() || meta.len() == 0 || meta.len() >= MAX_FALLBACK_FONT_BYTES {
        return;
    }
    let _ = font_system.db_mut().load_font_file(path);
}

fn is_font_file(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            ext.eq_ignore_ascii_case("ttf")
                || ext.eq_ignore_ascii_case("otf")
                || ext.eq_ignore_ascii_case("ttc")
                || ext.eq_ignore_ascii_case("otc")
        })
}

fn db_has_family(font_system: &FontSystem, family: &str) -> bool {
    font_system.db().faces().any(|face| {
        face.families
            .iter()
            .any(|(name, _)| name.eq_ignore_ascii_case(family))
    })
}

#[inline]
fn blend_straight_over(dst: &mut [u8], src: [u8; 4]) {
    let sa = src[3] as u32;
    if sa == 0 {
        return;
    }
    let da = dst[3] as u32;
    if sa == 255 || da == 0 {
        dst.copy_from_slice(&src);
        return;
    }
    let inv_sa = 255 - sa;
    let out_a = sa + (da * inv_sa + 127) / 255;
    if out_a == 0 {
        dst.copy_from_slice(&[0, 0, 0, 0]);
        return;
    }
    for c in 0..3 {
        let num = src[c] as u32 * sa + ((dst[c] as u32 * da * inv_sa + 127) / 255);
        dst[c] = ((num + out_a / 2) / out_a).min(255) as u8;
    }
    dst[3] = out_a.min(255) as u8;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_font_loader_ignores_missing_and_invalid_paths() {
        let mut font_system = FontSystem::new();
        let before = font_system.db().faces().count();

        load_font_path(
            &mut font_system,
            Path::new("nonexistent-leonidasub-font-dir/missing.ttf"),
        );
        load_font_file_if_reasonable(
            &mut font_system,
            Path::new("nonexistent-leonidasub-font-dir/missing.ttc"),
        );
        load_font_dir_if_present(
            &mut font_system,
            Path::new("nonexistent-leonidasub-font-dir"),
        );

        assert_eq!(font_system.db().faces().count(), before);
        assert!(is_font_file(Path::new("font.TTF")));
        assert!(is_font_file(Path::new("font.ttc")));
        assert!(!is_font_file(Path::new("readme.txt")));
    }

    #[test]
    fn rasterizes_multilingual_cjk_cyrillic_korean_thai_with_outline() {
        let mut raster = TextRasterizer::new();
        let samples = [
            "LeonidaSub English Subtitle",
            "简体中文与繁體中文字幕测试",
            "Полиция Леониды: подозреваемый замечен",
            "레오니다 경찰 무전 자막 테스트",
            "ทดสอบซับไตเติลภาษาไทยพร้อมวรรณยุกต์",
        ];

        for text in samples {
            let bmp = raster
                .rasterize_lines(
                    &[StyledLine {
                        text: text.to_owned(),
                        font_size: 24.0,
                        line_height: 32.0,
                        color: [255, 255, 255, 255],
                        bold: false,
                        align: TextAlign::Center,
                    }],
                    640.0,
                    OutlineStyle::default(),
                )
                .expect("non-empty bitmap");

            assert!(bmp.width > 10 && bmp.height > 10, "text={text}");
            assert_eq!(bmp.rgba.len(), (bmp.width * bmp.height * 4) as usize);

            let opaque_pixels = bmp
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|px| px[3] > 0)
                .count();
            assert!(opaque_pixels > 20, "expected visible glyphs for {text}");

            let dark_outline_pixels = bmp
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|px| px[3] > 0 && px[0] < 32 && px[1] < 32 && px[2] < 32)
                .count();
            assert!(
                dark_outline_pixels > 10,
                "expected outline pixels around glyphs for {text}"
            );
        }
    }
}
