use crate::hdr::DisplayColorInfo;
use crate::layout;
use crate::lyrics::{
    contrast_veil_feathers, draw_contrast_veil, draw_lyrics_header, header_visible, panel_visible,
    select_lyric_lines, LyricMeasureInput, LyricsWindow,
};
use crate::overhead::{
    compute_overhead_font_px, place_hud_overhead, select_overhead_lines, OverheadAnimator,
    OverheadBoxInput, OverheadLayout, MAX_DISTANCE_SCALE,
};
use crate::police::PoliceView;
use crate::text::{has_cjk, outline_color, TextAlign, TextEngine};
use anyhow::{Context, Result};
use leonida_core::config::{ChannelDisplayMode, LeonidaConfig, RenderBackend};
use leonida_core::i18n::Locale;
use leonida_core::placement::{Bounds, LyricsAlign, LyricsViewport, RadioViewport};
use leonida_core::snapshot::{HudSnapshot, LyricsPanelState};
use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::{Hash, Hasher};
use std::time::Instant;
use windows::core::{s, w, Interface};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::{RPC_E_CHANGED_MODE, S_FALSE, S_OK};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1DeviceContext, ID2D1Factory, D2D1_ANTIALIAS_MODE_ALIASED,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_DEFAULT,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapCacheOnDemand, WICBitmapLockRead, WICRect,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EnvironmentProbe {
    pub is_macos_fds: bool,
    pub is_macos_winmac: bool,
    pub is_wine: bool,
    pub vicehook_supports_pixel_textures: bool,
}

impl EnvironmentProbe {
    pub fn detect(vicehook_supports_pixel_textures: bool) -> Self {
        static CACHED: std::sync::OnceLock<(bool, bool, bool)> = std::sync::OnceLock::new();
        let &(is_macos_fds, is_macos_winmac, is_wine) = CACHED.get_or_init(|| {
            let is_macos_fds = std::env::var_os("FDS_MOD_HOST_API").is_some()
                || has_module_export(None, s!("FdsGetModHostApi"))
                || has_module_export(Some(w!("ViceHook.dll")), s!("FdsGetModHostApi"));

            let is_macos_winmac = std::env::vars_os()
                .any(|(k, _)| k.to_string_lossy().starts_with("WINMAC_"))
                || std::env::current_exe()
                    .ok()
                    .and_then(|p| {
                        p.file_name()
                            .map(|n| n.to_string_lossy().eq_ignore_ascii_case("winmac.exe"))
                    })
                    .unwrap_or(false);

            let is_wine = has_module_export(Some(w!("ntdll.dll")), s!("wine_get_version"));
            (is_macos_fds, is_macos_winmac, is_wine)
        });

        Self {
            is_macos_fds,
            is_macos_winmac,
            is_wine,
            vicehook_supports_pixel_textures,
        }
    }
}

fn has_module_export(
    module_name: Option<windows::core::PCWSTR>,
    export: windows::core::PCSTR,
) -> bool {
    unsafe {
        let Ok(module) = GetModuleHandleW(module_name.unwrap_or(windows::core::PCWSTR::null()))
        else {
            return false;
        };
        if module.is_invalid() {
            return false;
        }
        GetProcAddress(module, export).is_some()
    }
}

pub fn resolve_auto_backend(probe: &EnvironmentProbe) -> RenderBackend {
    if probe.is_macos_fds || probe.is_macos_winmac || probe.is_wine {
        if probe.vicehook_supports_pixel_textures {
            RenderBackend::Vicehook
        } else {
            RenderBackend::Layered
        }
    } else {
        RenderBackend::Dcomp
    }
}

pub fn backend_fallback_chain(
    requested: RenderBackend,
    probe: &EnvironmentProbe,
) -> Vec<RenderBackend> {
    let initial = match requested {
        RenderBackend::Auto => resolve_auto_backend(probe),
        other => other,
    };
    let mut chain = Vec::with_capacity(4);
    let mut push = |b: RenderBackend| {
        if !chain.contains(&b) {
            chain.push(b);
        }
    };
    match initial {
        RenderBackend::Auto | RenderBackend::Dcomp => {
            push(RenderBackend::Dcomp);
            push(RenderBackend::SingleSwapchain);
            push(RenderBackend::Layered);
            if probe.vicehook_supports_pixel_textures {
                push(RenderBackend::Vicehook);
            }
        }
        RenderBackend::SingleSwapchain => {
            push(RenderBackend::SingleSwapchain);
            push(RenderBackend::Layered);
            if probe.vicehook_supports_pixel_textures {
                push(RenderBackend::Vicehook);
            }
        }
        RenderBackend::Layered => {
            push(RenderBackend::Layered);
            if probe.vicehook_supports_pixel_textures {
                push(RenderBackend::Vicehook);
            }
        }
        RenderBackend::Vicehook => {
            if probe.vicehook_supports_pixel_textures {
                push(RenderBackend::Vicehook);
            }
            push(RenderBackend::Layered);
        }
    }
    chain
}

pub trait VicehookTextureOps: Send {
    fn create_texture_from_pixels(&mut self, bgra: &[u32], width: i32, height: i32) -> Option<i32>;
    fn set_texture_pixels(&mut self, texture: i32, bgra: &[u32], width: i32, height: i32) -> bool;
    fn release_texture(&mut self, texture: i32);
    fn draw_image(&mut self, texture: i32, x: f32, y: f32, w: f32, h: f32, opacity: f32);
}

#[derive(Debug, Clone)]
struct OffscreenTexture {
    width: u32,
    height: u32,
    pixels: Vec<u32>,
}

#[derive(Debug, Clone, Copy)]
struct OffscreenDrawCommand {
    texture_id: i32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    opacity: f32,
}

#[derive(Default)]
pub struct OffscreenTextureOps {
    next_id: i32,
    textures: HashMap<i32, OffscreenTexture>,
    draws: Vec<OffscreenDrawCommand>,
}

impl OffscreenTextureOps {
    pub fn clear_draws(&mut self) {
        self.draws.clear();
    }

    pub fn composite_rgba(&self, width: u32, height: u32, bg_rgba: [u8; 4]) -> Vec<u8> {
        let w = width.max(1) as usize;
        let h = height.max(1) as usize;
        let mut out = bg_rgba.repeat(w * h);
        let wf = w as f32;
        let hf = h as f32;
        for cmd in &self.draws {
            let Some(tex) = self.textures.get(&cmd.texture_id) else {
                continue;
            };
            let op = cmd.opacity.clamp(0.0, 1.0);
            if op <= 0.0 || tex.width == 0 || tex.height == 0 {
                continue;
            }
            let dst_x0 = (cmd.x * wf).round() as i32;
            let dst_y0 = (cmd.y * hf).round() as i32;
            let dst_w = (cmd.w * wf).round().max(1.0) as i32;
            let dst_h = (cmd.h * hf).round().max(1.0) as i32;
            let x_start = dst_x0.max(0);
            let y_start = dst_y0.max(0);
            let x_end = (dst_x0 + dst_w).min(w as i32);
            let y_end = (dst_y0 + dst_h).min(h as i32);
            if x_start >= x_end || y_start >= y_end {
                continue;
            }
            let same_size = dst_w as u32 == tex.width && dst_h as u32 == tex.height;
            for dy in y_start..y_end {
                let sy = if same_size {
                    (dy - dst_y0) as u32
                } else {
                    (((dy - dst_y0) as f32 / dst_h as f32) * tex.height as f32)
                        .floor()
                        .clamp(0.0, (tex.height - 1) as f32) as u32
                };
                let src_row = (sy * tex.width) as usize;
                let dst_row = (dy as usize) * w;
                for dx in x_start..x_end {
                    let sx = if same_size {
                        (dx - dst_x0) as u32
                    } else {
                        (((dx - dst_x0) as f32 / dst_w as f32) * tex.width as f32)
                            .floor()
                            .clamp(0.0, (tex.width - 1) as f32) as u32
                    };
                    let p = tex.pixels[src_row + sx as usize];
                    if p == 0 {
                        continue;
                    }
                    let a = ((p >> 24) & 0xFF) as f32 * (1.0 / 255.0) * op;
                    let inv_a = (1.0 - a).max(0.0);
                    let sr = ((p >> 16) & 0xFF) as f32 * op;
                    let sg = ((p >> 8) & 0xFF) as f32 * op;
                    let sb = (p & 0xFF) as f32 * op;
                    let idx = (dst_row + dx as usize) * 4;
                    out[idx] = (sr + out[idx] as f32 * inv_a).round().clamp(0.0, 255.0) as u8;
                    out[idx + 1] =
                        (sg + out[idx + 1] as f32 * inv_a).round().clamp(0.0, 255.0) as u8;
                    out[idx + 2] =
                        (sb + out[idx + 2] as f32 * inv_a).round().clamp(0.0, 255.0) as u8;
                    out[idx + 3] = (a * 255.0 + out[idx + 3] as f32 * inv_a)
                        .round()
                        .clamp(0.0, 255.0) as u8;
                }
            }
        }
        out
    }
}

impl VicehookTextureOps for OffscreenTextureOps {
    fn create_texture_from_pixels(&mut self, bgra: &[u32], width: i32, height: i32) -> Option<i32> {
        if width <= 0 || height <= 0 {
            return None;
        }
        let w = width as u32;
        let h = height as u32;
        let expected = (w as usize).checked_mul(h as usize)?;
        if bgra.len() < expected {
            return None;
        }
        self.next_id += 1;
        let id = self.next_id;
        self.textures.insert(
            id,
            OffscreenTexture {
                width: w,
                height: h,
                pixels: bgra[..expected].to_vec(),
            },
        );
        Some(id)
    }

    fn set_texture_pixels(&mut self, texture: i32, bgra: &[u32], width: i32, height: i32) -> bool {
        if width <= 0 || height <= 0 {
            return false;
        }
        let w = width as u32;
        let h = height as u32;
        let Some(expected) = (w as usize).checked_mul(h as usize) else {
            return false;
        };
        if bgra.len() < expected {
            return false;
        }
        let Some(entry) = self.textures.get_mut(&texture) else {
            return false;
        };
        entry.width = w;
        entry.height = h;
        entry.pixels.resize(expected, 0);
        entry.pixels.copy_from_slice(&bgra[..expected]);
        true
    }

    fn release_texture(&mut self, texture: i32) {
        self.textures.remove(&texture);
    }

    fn draw_image(&mut self, texture: i32, x: f32, y: f32, w: f32, h: f32, opacity: f32) {
        self.draws.push(OffscreenDrawCommand {
            texture_id: texture,
            x,
            y,
            w,
            h,
            opacity,
        });
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SlotKey {
    RadioCaption,
    PoliceCaption,
    PoliceCard,
    PoliceBanner,
    LyricsPanel,
    ProbeStatus,
    SettingsPanel,
    LayoutCursor,
    Overhead(u32),
}

struct TextureSlot {
    texture_id: i32,
    content_hash: u64,
    width: u32,
    height: u32,
}

fn align16(v: u32) -> u32 {
    v.max(1).div_ceil(16) * 16
}

// Keep texture dimensions stable when a drag reaches a screen edge.
fn movable_subrect(bounds: Bounds, pad: f32) -> (f32, f32, u32, u32) {
    (
        (bounds.left - pad).round(),
        (bounds.top - pad).round(),
        (bounds.right - bounds.left + 2.0 * pad).round().max(1.0) as u32,
        (bounds.bottom - bounds.top + 2.0 * pad).round().max(1.0) as u32,
    )
}

fn clamp_subrect(
    sw: f32,
    sh: f32,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
) -> (u32, u32, u32, u32) {
    let max_w = sw.max(1.0).ceil() as u32;
    let max_h = sh.max(1.0).ceil() as u32;
    let x0 = (left.floor().max(0.0) as u32).min(max_w.saturating_sub(1));
    let y0 = (top.floor().max(0.0) as u32).min(max_h.saturating_sub(1));
    let x1 = (right.ceil().max(0.0) as u32).clamp(x0 + 1, max_w);
    let y1 = (bottom.ceil().max(0.0) as u32).clamp(y0 + 1, max_h);
    (x0, y0, x1 - x0, y1 - y0)
}

#[allow(clippy::too_many_arguments)]
fn draw_lyrics_panel(
    ctx: &ID2D1DeviceContext,
    text: &TextEngine,
    display: &DisplayColorInfo,
    panel: &LyricsPanelState,
    cfg: &LeonidaConfig,
    viewport: &LyricsViewport,
    window: &LyricsWindow<'_>,
    opacity: f32,
    feather_left: bool,
    feather_right: bool,
) -> Result<()> {
    let alpha = (panel.alpha * opacity).clamp(0.0, 1.0);
    if alpha <= 0.01 {
        return Ok(());
    }
    let music = &cfg.music;
    let show_header = header_visible(panel, music);
    let LyricsViewport {
        hud_scale,
        pad_x,
        panel_x,
        panel_w,
        lyrics_y,
        lyrics_h,
        align,
        ..
    } = *viewport;
    let veil_rect = D2D_RECT_F {
        left: viewport.veil_left,
        top: viewport.veil_top,
        right: viewport.veil_right,
        bottom: viewport.veil_bottom,
    };
    draw_contrast_veil(
        ctx,
        display,
        veil_rect,
        alpha * music.background_opacity,
        align,
        feather_left,
        feather_right,
    )?;
    if show_header {
        draw_lyrics_header(
            ctx,
            text,
            display,
            &panel.track_title,
            &panel.artist,
            panel_x,
            lyrics_y - 10.0 * hud_scale,
            panel_w,
            hud_scale,
            alpha,
            align,
        )?;
    }
    if !window.lines.is_empty() {
        let text_align = match align {
            LyricsAlign::Left => TextAlign::Left,
            LyricsAlign::Center => TextAlign::Center,
            LyricsAlign::Right => TextAlign::Right,
        };
        let active_px = 28.0 * hud_scale * music.font_scale;
        let inactive_px = 22.0 * hud_scale * music.font_scale;
        let sub_px = 18.0 * hud_scale * music.font_scale;
        let sub_locale = Locale::resolve(&cfg.general.language, "en");
        let sub_ui_family = text.ui_family_for_locale(sub_locale);
        let sub_bcp47 = sub_locale.bcp47();
        let mut prepared = Vec::with_capacity(window.lines.len());
        let mut measured = Vec::with_capacity(window.lines.len());
        for line in window.lines {
            let is_active = window.active == Some(line.index);
            let (primary, secondary) =
                select_lyric_lines(&line.source, &line.translated, music.display, is_active);
            if primary.trim().is_empty() {
                continue;
            }
            let main_px = if is_active { active_px } else { inactive_px };
            let family = if has_cjk(primary) || crate::text::has_tall_script(primary) {
                sub_ui_family.as_str()
            } else {
                text.english_family()
            };
            let fmt = text.create_format_for_locale(
                family,
                main_px,
                if is_active {
                    TextEngine::weight_semibold()
                } else {
                    TextEngine::weight_normal()
                },
                false,
                text_align,
                true,
                false,
                sub_bcp47,
            )?;
            let main_layout = text.create_layout(primary, &fmt, panel_w, lyrics_h)?;
            let (_, mh) = TextEngine::measure_layout(&main_layout);
            let sub_layout = if let Some(sec) = secondary {
                let sfamily = if has_cjk(sec) || crate::text::has_tall_script(sec) {
                    sub_ui_family.as_str()
                } else {
                    text.english_family()
                };
                let sfmt = text.create_format_for_locale(
                    sfamily,
                    sub_px,
                    TextEngine::weight_normal(),
                    false,
                    text_align,
                    true,
                    false,
                    sub_bcp47,
                )?;
                let sl = text.create_layout(sec, &sfmt, panel_w, lyrics_h)?;
                let (_, sh_l) = TextEngine::measure_layout(&sl);
                Some((sl, sh_l))
            } else {
                None
            };
            let total_h = mh
                + sub_layout
                    .as_ref()
                    .map_or(0.0, |(_, h)| h + 4.0 * hud_scale);
            measured.push(LyricMeasureInput {
                index: line.index,
                height: total_h,
            });
            prepared.push((main_layout, mh, sub_layout));
        }
        let placed = window.place(&measured, lyrics_h, hud_scale);
        let clip_rect = D2D_RECT_F {
            left: panel_x - pad_x,
            top: lyrics_y,
            right: panel_x + panel_w + pad_x,
            bottom: lyrics_y + lyrics_h,
        };
        unsafe {
            ctx.PushAxisAlignedClip(&clip_rect, D2D1_ANTIALIAS_MODE_ALIASED);
        }
        let draw_res = (|| -> Result<()> {
            for (p, (main_layout, mh, sub_layout)) in placed.iter().zip(prepared.iter()) {
                let line_alpha = (p.target_opacity * alpha).clamp(0.0, 1.0);
                if line_alpha <= 0.01 {
                    continue;
                }
                let y = lyrics_y + p.top;
                text.draw_outlined_layout(
                    ctx,
                    main_layout,
                    panel_x,
                    y,
                    display.hex(if p.is_active { 0xFAFAFA } else { 0xD2D4DC }, line_alpha),
                    outline_color(display, 0.85 * line_alpha),
                    (if p.is_active { 1.4 } else { 1.0 }) * hud_scale,
                    0.0,
                )?;
                if let Some((ref sl, _)) = sub_layout {
                    text.draw_outlined_layout(
                        ctx,
                        sl,
                        panel_x,
                        y + mh + 4.0 * hud_scale,
                        display.hex(0xC8CBD4, 0.88 * line_alpha),
                        outline_color(display, 0.78 * line_alpha),
                        0.95 * hud_scale,
                        0.0,
                    )?;
                }
            }
            Ok(())
        })();
        unsafe {
            ctx.PopAxisAlignedClip();
        }
        draw_res?;
    }
    Ok(())
}

fn hash_str(h: &mut std::collections::hash_map::DefaultHasher, s: &str) {
    s.hash(h);
    0u8.hash(h);
}

struct ComGuard(bool);

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

const DEFERRED_RELEASE_FRAMES: u8 = 8;

pub struct VicehookRenderer<O: VicehookTextureOps> {
    ops: O,
    wic: IWICImagingFactory,
    d2d: ID2D1Factory,
    text: TextEngine,
    display: DisplayColorInfo,
    slots: HashMap<SlotKey, TextureSlot>,
    deferred_releases: VecDeque<(i32, u8)>,
    overhead_animator: OverheadAnimator,
    start_time: Instant,
    width: u32,
    height: u32,
    skip_overhead: bool,
    _com_guard: ComGuard,
}

impl<O: VicehookTextureOps> VicehookRenderer<O> {
    pub fn new(ops: O, width: u32, height: u32, cfg: &LeonidaConfig) -> Result<Self> {
        let com_hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let com_guard = if com_hr == S_OK || com_hr == S_FALSE {
            ComGuard(true)
        } else if com_hr == RPC_E_CHANGED_MODE {
            ComGuard(false)
        } else {
            com_hr.ok().context("CoInitializeEx failed")?;
            ComGuard(false)
        };
        let wic: IWICImagingFactory =
            unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
                .context("CoCreateInstance(WICImagingFactory) failed")?;
        let d2d: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }
                .context("D2D1CreateFactory failed")?;
        let mut text = TextEngine::new(
            cfg.render
                .native_font_path
                .as_deref()
                .map(std::path::Path::new),
            cfg.render.native_font_family.as_deref(),
            cfg.render.ui_font_family.as_deref(),
        )?;
        text.outline = cfg.render.outline;
        Ok(Self {
            ops,
            wic,
            d2d,
            text,
            display: DisplayColorInfo::sdr(),
            slots: HashMap::new(),
            deferred_releases: VecDeque::new(),
            overhead_animator: OverheadAnimator::default(),
            start_time: Instant::now(),
            width: width.max(1),
            height: height.max(1),
            skip_overhead: false,
            _com_guard: com_guard,
        })
    }

    pub fn set_skip_overhead(&mut self, skip: bool) {
        self.skip_overhead = skip;
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.width = width.max(1);
        self.height = height.max(1);
    }

    pub fn ops(&self) -> &O {
        &self.ops
    }

    pub fn ops_mut(&mut self) -> &mut O {
        &mut self.ops
    }

    pub fn native_font_family(&self) -> &str {
        self.text.native_family()
    }

    pub fn ui_font_family(&self) -> &str {
        self.text.ui_family()
    }

    pub fn display_info(&self) -> DisplayColorInfo {
        self.display
    }

    fn rasterize_slot<F>(&self, width: u32, height: u32, draw: F) -> Result<Vec<u32>>
    where
        F: FnOnce(&ID2D1DeviceContext) -> Result<()>,
    {
        let w = width.clamp(1, 8192);
        let h = height.clamp(1, 8192);
        unsafe {
            let bitmap = self
                .wic
                .CreateBitmap(w, h, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnDemand)
                .context("WIC CreateBitmap failed")?;
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            let rt = self
                .d2d
                .CreateWicBitmapRenderTarget(&bitmap, &props)
                .context("CreateWicBitmapRenderTarget failed")?;
            let ctx: ID2D1DeviceContext = rt.cast().context("ID2D1DeviceContext cast failed")?;
            ctx.BeginDraw();
            ctx.Clear(Some(&D2D1_COLOR_F::default()));
            let res = draw(&ctx);
            ctx.EndDraw(None, None)?;
            res?;

            let lock_rect = WICRect {
                X: 0,
                Y: 0,
                Width: w as i32,
                Height: h as i32,
            };
            let lock = bitmap.Lock(&lock_rect, WICBitmapLockRead.0 as u32)?;
            let stride = lock.GetStride()? as usize;
            let mut buf_size = 0u32;
            let mut ptr = std::ptr::null_mut();
            lock.GetDataPointer(&mut buf_size, &mut ptr)?;
            let w_usize = w as usize;
            let h_usize = h as usize;
            let row_bytes = w_usize.saturating_mul(4);
            let required = h_usize
                .saturating_sub(1)
                .saturating_mul(stride)
                .saturating_add(row_bytes);
            anyhow::ensure!(
                !ptr.is_null() && stride >= row_bytes && required <= buf_size as usize,
                "invalid WIC lock buffer"
            );
            let mut pixels = vec![0u32; w_usize * h_usize];
            for row in 0..h_usize {
                let src = std::slice::from_raw_parts(ptr.add(row * stride).cast::<u32>(), w_usize);
                pixels[row * w_usize..(row + 1) * w_usize].copy_from_slice(src);
            }
            Ok(pixels)
        }
    }

    fn sync_slot<F>(
        &mut self,
        key: SlotKey,
        content_hash: u64,
        raw_w: u32,
        raw_h: u32,
        draw: F,
    ) -> Result<Option<(i32, u32, u32)>>
    where
        F: FnOnce(&ID2D1DeviceContext) -> Result<()>,
    {
        let w = align16(raw_w).min(8192);
        let h = align16(raw_h).min(8192);
        if let Some(slot) = self.slots.get(&key) {
            if slot.content_hash == content_hash && slot.width == w && slot.height == h {
                return Ok(Some((slot.texture_id, slot.width, slot.height)));
            }
        }
        let pixels = self.rasterize_slot(w, h, draw)?;
        // Always queue release and recreate on actual content changes rather than calling
        // `setTexturePixels` in place: some host ViceHook builds return true without
        // re-uploading the GPU texture, freezing same-size updates like settings edits.
        if let Some(old_id) = self.slots.get(&key).map(|slot| slot.texture_id) {
            self.queue_release(old_id);
        }
        let Some(tex_id) = self
            .ops
            .create_texture_from_pixels(&pixels, w as i32, h as i32)
        else {
            self.slots.remove(&key);
            return Ok(None);
        };
        self.slots.insert(
            key,
            TextureSlot {
                texture_id: tex_id,
                content_hash,
                width: w,
                height: h,
            },
        );
        Ok(Some((tex_id, w, h)))
    }

    fn queue_release(&mut self, texture_id: i32) {
        self.deferred_releases
            .push_back((texture_id, DEFERRED_RELEASE_FRAMES));
    }

    fn drain_deferred_releases(&mut self) {
        for (_, remaining) in &mut self.deferred_releases {
            *remaining = remaining.saturating_sub(1);
        }
        while self
            .deferred_releases
            .front()
            .is_some_and(|(_, rem)| *rem == 0)
        {
            if let Some((tex_id, _)) = self.deferred_releases.pop_front() {
                self.ops.release_texture(tex_id);
            }
        }
    }

    fn release_inactive(&mut self, active: &HashSet<SlotKey>) {
        let stale: Vec<SlotKey> = self
            .slots
            .keys()
            .copied()
            .filter(|k| !active.contains(k))
            .collect();
        for key in stale {
            if let Some(slot) = self.slots.remove(&key) {
                self.queue_release(slot.texture_id);
            }
        }
    }

    pub fn render_frame(
        &mut self,
        snap: &HudSnapshot,
        cfg: &LeonidaConfig,
        dt_sec: f32,
    ) -> Result<()> {
        let elapsed_sec = self.start_time.elapsed().as_secs_f32();
        self.render_frame_with_elapsed(snap, cfg, dt_sec, elapsed_sec)
    }

    pub fn render_frame_with_elapsed(
        &mut self,
        snap: &HudSnapshot,
        cfg: &LeonidaConfig,
        dt_sec: f32,
        elapsed_sec: f32,
    ) -> Result<()> {
        self.drain_deferred_releases();
        self.text.outline = cfg.render.outline;
        let mut active = HashSet::new();
        if self.width < 16 || self.height < 16 {
            self.overhead_animator.step(&[], &cfg.npc, dt_sec);
            self.release_inactive(&active);
            return Ok(());
        }
        let sw = self.width as f32;
        let sh = self.height as f32;
        let hud_scale = (sw / 1920.0).min(sh / 1080.0) * cfg.render.ui_scale;
        let opacity = cfg.render.opacity.clamp(0.0, 1.0);

        let sub_locale = Locale::resolve(&cfg.general.language, "en");
        let ui_locale = Locale::resolve_system(&cfg.general.ui_language);
        let dialogue_lines = snap.effective_dialogue_lines();

        if !self.skip_overhead && snap.visible && cfg.npc.display != ChannelDisplayMode::Off {
            self.overhead_animator
                .step(&snap.overhead_captions, &cfg.npc, dt_sec);
            let resolved = self.overhead_animator.resolved_captions();
            let max_box_w_upper = (sw * 0.42).max(1.0);
            let max_box_w =
                (320.0 * hud_scale).clamp(160.0_f32.min(max_box_w_upper), max_box_w_upper);
            let mut inputs = Vec::new();
            let mut layouts = Vec::new();
            for cap in resolved.into_iter().take(cfg.npc.max_simultaneous) {
                let lines = select_overhead_lines(&cap.source, &cap.translated, cfg.npc.display);
                if lines.0.is_empty() {
                    continue;
                }
                let alpha = (cap.alpha * opacity).clamp(0.0, 1.0);
                if alpha <= 0.01 {
                    continue;
                }
                let base_font_px = compute_overhead_font_px(
                    sw,
                    sh,
                    cfg.render.ui_scale,
                    snap.native_subtitle_size,
                    &cfg.npc,
                    1.0,
                )
                .round()
                .max(12.0);
                let target_scale = cap.distance_scale.clamp(0.60, MAX_DISTANCE_SCALE);
                let layout = OverheadLayout::new(
                    &self.text,
                    lines,
                    base_font_px,
                    max_box_w,
                    sh,
                    hud_scale,
                    MAX_DISTANCE_SCALE,
                    sub_locale,
                )?;
                inputs.push(OverheadBoxInput {
                    entity_id: cap.entity_id,
                    anchor_x: cap.screen_x * sw,
                    anchor_y: cap.screen_y * sh,
                    width: layout.width * target_scale,
                    height: layout.height * target_scale,
                    distance_m: cap.distance_m,
                });
                layouts.push((cap, alpha, target_scale, layout));
            }
            let placed = place_hud_overhead(&inputs, sw, sh, 10.0 * hud_scale, snap, cfg);
            for p_box in placed {
                let Some((cap, alpha, target_scale, layout)) = layouts
                    .iter()
                    .find(|(c, _, _, _)| c.entity_id == p_box.entity_id)
                else {
                    continue;
                };
                let key = SlotKey::Overhead(cap.entity_id);
                let pad = 8u32;
                let bw = (layout.width.ceil() as u32) + pad * 2;
                let bh = (layout.height.ceil() as u32) + pad * 2;
                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                hash_str(&mut hasher, &cap.source);
                hash_str(&mut hasher, &cap.translated);
                (cfg.npc.display as u8).hash(&mut hasher);
                sub_locale.hash(&mut hasher);
                layout.font_px.to_bits().hash(&mut hasher);
                cfg.render.ui_scale.to_bits().hash(&mut hasher);
                cfg.npc.scale_multiplier.to_bits().hash(&mut hasher);
                cfg.npc.follow_native_subtitle_size.hash(&mut hasher);
                snap.native_subtitle_size
                    .scale_factor()
                    .to_bits()
                    .hash(&mut hasher);
                cfg.render.outline.hash(&mut hasher);
                self.width.hash(&mut hasher);
                self.height.hash(&mut hasher);
                let hash = hasher.finish();
                let outline_r = (layout.font_px * 0.065).clamp(1.2, 2.4);
                let shadow_y = (layout.font_px * 0.08).clamp(1.2, 2.8);
                let draw_x = pad as f32 - (max_box_w - layout.width) * 0.5;
                let draw_y = pad as f32;
                let display = self.display;
                let primary = layout.primary.clone();
                let secondary = layout.secondary.clone();
                let secondary_y = layout.secondary_y;
                let text_ptr: *const TextEngine = &self.text;
                if let Some((tex_id, tw, th)) = self.sync_slot(key, hash, bw, bh, |ctx| {
                    let text = unsafe { &*text_ptr };
                    text.draw_outlined_layout(
                        ctx,
                        &primary,
                        draw_x,
                        draw_y,
                        display.hex(0xFAFAFA, 1.0),
                        outline_color(&display, 0.92),
                        outline_r,
                        shadow_y,
                    )?;
                    if let Some(ref sl) = secondary {
                        text.draw_outlined_layout(
                            ctx,
                            sl,
                            draw_x,
                            draw_y + secondary_y,
                            display.hex(0xE2E2E6, 0.90),
                            outline_color(&display, 0.86),
                            (outline_r * 0.85).max(1.0),
                            shadow_y * 0.75,
                        )?;
                    }
                    Ok(())
                })? {
                    active.insert(key);
                    let scaled_pad = pad as f32 * *target_scale;
                    let nx = (p_box.rect.x - scaled_pad) / sw;
                    let ny = (p_box.rect.y - scaled_pad) / sh;
                    let nw = (tw as f32 * *target_scale) / sw;
                    let nh = (th as f32 * *target_scale) / sh;
                    self.ops.draw_image(tex_id, nx, ny, nw, nh, *alpha);
                }
            }
        } else {
            self.overhead_animator.step(&[], &cfg.npc, dt_sec);
        }

        if snap.visible && panel_visible(&snap.lyrics, &cfg.music, opacity) {
            let key = SlotKey::LyricsPanel;
            let window = LyricsWindow::new(&snap.lyrics, cfg.music.max_visible_lines.max(1));
            let viewport = LyricsViewport::new(
                sw,
                sh,
                cfg.render.ui_scale,
                &cfg.music,
                header_visible(&snap.lyrics, &cfg.music),
                !window.lines.is_empty(),
            );
            let (feather_left, feather_right) =
                contrast_veil_feathers(viewport.veil_left, viewport.veil_right, sw);
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            hash_str(&mut hasher, &snap.lyrics.station_name);
            hash_str(&mut hasher, &snap.lyrics.track_title);
            hash_str(&mut hasher, &snap.lyrics.artist);
            snap.lyrics.active_index.hash(&mut hasher);
            window.anchor.hash(&mut hasher);
            window.active.hash(&mut hasher);
            (cfg.music.display as u8).hash(&mut hasher);
            cfg.music.show_header_card.hash(&mut hasher);
            cfg.music.max_visible_lines.hash(&mut hasher);
            cfg.music.width_px.to_bits().hash(&mut hasher);
            cfg.music.right_margin_px.to_bits().hash(&mut hasher);
            cfg.music.font_scale.to_bits().hash(&mut hasher);
            cfg.music.background_opacity.to_bits().hash(&mut hasher);
            viewport.align.hash(&mut hasher);
            feather_left.hash(&mut hasher);
            feather_right.hash(&mut hasher);
            snap.layout_cursor.is_some().hash(&mut hasher);
            cfg.render.ui_scale.to_bits().hash(&mut hasher);
            cfg.render.outline.hash(&mut hasher);
            sub_locale.hash(&mut hasher);
            snap.lyrics.alpha.to_bits().hash(&mut hasher);
            opacity.to_bits().hash(&mut hasher);
            self.width.hash(&mut hasher);
            self.height.hash(&mut hasher);
            for line in window.lines {
                line.index.hash(&mut hasher);
                hash_str(&mut hasher, &line.source);
                hash_str(&mut hasher, &line.translated);
            }
            let hash = hasher.finish();
            let pad = 4.0 * layout::scale(sw, sh);
            let (rx, ry, rw, rh) = movable_subrect(viewport.bounds(), pad);
            let display = self.display;
            let text_ptr: *const TextEngine = &self.text;
            if let Some((tex_id, tw, th)) = self.sync_slot(key, hash, rw, rh, |ctx| {
                let text = unsafe { &*text_ptr };
                unsafe {
                    ctx.SetTransform(&Matrix3x2::translation(-rx, -ry));
                }
                let res = draw_lyrics_panel(
                    ctx,
                    text,
                    &display,
                    &snap.lyrics,
                    cfg,
                    &viewport,
                    &window,
                    opacity,
                    feather_left,
                    feather_right,
                );
                if snap.layout_cursor.is_some() {
                    layout::frame(ctx, &display, viewport.bounds(), layout::scale(sw, sh))?;
                }
                unsafe {
                    ctx.SetTransform(&Matrix3x2::identity());
                }
                res
            })? {
                active.insert(key);
                self.ops.draw_image(
                    tex_id,
                    rx / sw,
                    ry / sh,
                    tw as f32 / sw,
                    th as f32 / sh,
                    1.0,
                );
            }
        }

        let police_view = PoliceView::from_hud(snap, cfg);
        let (has_card, has_banner, has_caption) = police_view.layers();
        if snap.visible && (has_card || has_banner) {
            if let Some(bounds) =
                crate::police::board_bounds(&police_view, sw, sh, cfg.render.ui_scale)
            {
                let key = SlotKey::PoliceCard;
                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                police_view.hash(&mut hasher);
                snap.layout_cursor.is_some().hash(&mut hasher);
                cfg.render.ui_scale.to_bits().hash(&mut hasher);
                cfg.render.outline.hash(&mut hasher);
                self.width.hash(&mut hasher);
                self.height.hash(&mut hasher);
                if police_view.pulsing() {
                    ((elapsed_sec * 4.0).floor() as i64).hash(&mut hasher);
                }
                let hash = hasher.finish();
                let anchor = police_view.anchor();
                let right = matches!(
                    anchor,
                    leonida_core::config::OverlayAnchor::TopRight
                        | leonida_core::config::OverlayAnchor::BottomRight
                        | leonida_core::config::OverlayAnchor::BelowWanted
                );
                let bottom_anchored = matches!(
                    anchor,
                    leonida_core::config::OverlayAnchor::BottomLeft
                        | leonida_core::config::OverlayAnchor::BottomRight
                        | leonida_core::config::OverlayAnchor::AboveMinimap
                );
                let pad = 16.0 * (sw / 1920.0).min(sh / 1080.0).max(1.0);
                let max_w = (sw * 0.33).max(bounds.right - bounds.left);
                let (sub_left, sub_right) = if right {
                    (
                        (bounds.right - max_w).min(bounds.left) - pad,
                        bounds.right + pad,
                    )
                } else {
                    (
                        bounds.left - pad,
                        (bounds.left + max_w).max(bounds.right) + pad,
                    )
                };
                let lane_h = sh * 0.535;
                let (sub_top, sub_bottom) = if bottom_anchored {
                    (
                        (bounds.bottom - lane_h).min(bounds.top).max(0.0) - pad,
                        bounds.bottom.max(lane_h.min(sh)) + pad,
                    )
                } else {
                    (
                        bounds.top.min((sh - lane_h).max(0.0)) - pad,
                        (bounds.top + lane_h).max(bounds.bottom).min(sh) + pad,
                    )
                };
                let (rx, ry, rw, rh) =
                    clamp_subrect(sw, sh, sub_left, sub_top, sub_right, sub_bottom);
                let display = self.display;
                let text_ptr: *const TextEngine = &self.text;
                if let Some((tex_id, tw, th)) = self.sync_slot(key, hash, rw, rh, |ctx| {
                    let text = unsafe { &*text_ptr };
                    unsafe {
                        ctx.SetTransform(&Matrix3x2::translation(-(rx as f32), -(ry as f32)));
                    }
                    let res = crate::police::draw_tactical_board(
                        ctx,
                        text,
                        &display,
                        &police_view,
                        sw,
                        sh,
                        cfg.render.ui_scale,
                        elapsed_sec,
                    );
                    if snap.layout_cursor.is_some() {
                        layout::frame(ctx, &display, bounds, layout::scale(sw, sh))?;
                    }
                    unsafe {
                        ctx.SetTransform(&Matrix3x2::identity());
                    }
                    res
                })? {
                    active.insert(key);
                    self.ops.draw_image(
                        tex_id,
                        rx as f32 / sw,
                        ry as f32 / sh,
                        tw as f32 / sw,
                        th as f32 / sh,
                        1.0,
                    );
                }
            }
        }

        if snap.visible && crate::radio::caption_visible(&snap.radio_caption, &cfg.radio, opacity) {
            let key = SlotKey::RadioCaption;
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            opacity.to_bits().hash(&mut hasher);
            snap.radio_caption.alpha.to_bits().hash(&mut hasher);
            hash_str(&mut hasher, &snap.radio_caption.station_name);
            snap.radio_caption.speaker.hash(&mut hasher);
            hash_str(&mut hasher, &snap.radio_caption.source);
            hash_str(&mut hasher, &snap.radio_caption.translated);
            (cfg.radio.display as u8).hash(&mut hasher);
            cfg.radio.bottom_margin_px.to_bits().hash(&mut hasher);
            snap.layout_cursor.is_some().hash(&mut hasher);
            cfg.radio.max_width_px.to_bits().hash(&mut hasher);
            cfg.render.ui_scale.to_bits().hash(&mut hasher);
            cfg.render.outline.hash(&mut hasher);
            sub_locale.hash(&mut hasher);
            dialogue_lines.hash(&mut hasher);
            snap.native_subtitle_size
                .scale_factor()
                .to_bits()
                .hash(&mut hasher);
            self.width.hash(&mut hasher);
            self.height.hash(&mut hasher);
            let hash = hasher.finish();
            let px = sh / 1080.0;
            let pad = 16.0 * (sw / 1920.0).min(px).max(1.0);
            let viewport = RadioViewport::new_for_dialogue(
                sw,
                sh,
                cfg.render.ui_scale,
                &cfg.radio,
                snap.native_subtitle_size,
                dialogue_lines,
            );
            let (rx, ry, rw, rh) = movable_subrect(viewport, pad);
            let display = self.display;
            let text_ptr: *const TextEngine = &self.text;
            if let Some((tex_id, tw, th)) = self.sync_slot(key, hash, rw, rh, |ctx| {
                let text = unsafe { &*text_ptr };
                unsafe {
                    ctx.SetTransform(&Matrix3x2::translation(-rx, -ry));
                }
                let broadcasts = crate::radio::Broadcasts {
                    ctx,
                    text,
                    display: &display,
                    width: sw,
                    height: sh,
                    ui_scale: cfg.render.ui_scale,
                    native_size: snap.native_subtitle_size,
                    native_dialogue_lines: dialogue_lines,
                    cfg,
                };
                let res = broadcasts.radio(&snap.radio_caption, opacity);
                if snap.layout_cursor.is_some() {
                    layout::frame(ctx, &display, viewport, layout::scale(sw, sh))?;
                }
                unsafe {
                    ctx.SetTransform(&Matrix3x2::identity());
                }
                res
            })? {
                active.insert(key);
                self.ops.draw_image(
                    tex_id,
                    rx / sw,
                    ry / sh,
                    tw as f32 / sw,
                    th as f32 / sh,
                    1.0,
                );
            }
        }

        if snap.visible && has_caption {
            let key = SlotKey::PoliceCaption;
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            opacity.to_bits().hash(&mut hasher);
            snap.police.caption_alpha.to_bits().hash(&mut hasher);
            hash_str(&mut hasher, &snap.police.caption_source);
            hash_str(&mut hasher, &snap.police.caption_translated);
            (cfg.police.display as u8).hash(&mut hasher);
            cfg.police
                .caption_bottom_margin_px
                .to_bits()
                .hash(&mut hasher);
            cfg.police.show_caption.hash(&mut hasher);
            cfg.police.caption_max_width_px.to_bits().hash(&mut hasher);
            if cfg.police.caption_max_width_px == 0.0 {
                cfg.radio.max_width_px.to_bits().hash(&mut hasher);
            }
            snap.layout_cursor.is_some().hash(&mut hasher);
            cfg.render.ui_scale.to_bits().hash(&mut hasher);
            cfg.render.outline.hash(&mut hasher);
            snap.native_subtitle_size
                .scale_factor()
                .to_bits()
                .hash(&mut hasher);
            police_view.locale().hash(&mut hasher);
            sub_locale.hash(&mut hasher);
            self.width.hash(&mut hasher);
            self.height.hash(&mut hasher);
            let hash = hasher.finish();
            let px = sh / 1080.0;
            let pad = 16.0 * (sw / 1920.0).min(px).max(1.0);
            let viewport = Bounds::dispatch(sw, sh, cfg.render.ui_scale, cfg);
            let (rx, ry, rw, rh) = movable_subrect(viewport, pad);
            let display = self.display;
            let text_ptr: *const TextEngine = &self.text;
            if let Some((tex_id, tw, th)) = self.sync_slot(key, hash, rw, rh, |ctx| {
                let text = unsafe { &*text_ptr };
                unsafe {
                    ctx.SetTransform(&Matrix3x2::translation(-rx, -ry));
                }
                let broadcasts = crate::radio::Broadcasts {
                    ctx,
                    text,
                    display: &display,
                    width: sw,
                    height: sh,
                    ui_scale: cfg.render.ui_scale,
                    native_size: snap.native_subtitle_size,
                    native_dialogue_lines: dialogue_lines,
                    cfg,
                };
                let res = broadcasts.dispatch(&police_view);
                if snap.layout_cursor.is_some() {
                    layout::frame(ctx, &display, viewport, layout::scale(sw, sh))?;
                }
                unsafe {
                    ctx.SetTransform(&Matrix3x2::identity());
                }
                res
            })? {
                active.insert(key);
                self.ops.draw_image(
                    tex_id,
                    rx / sw,
                    ry / sh,
                    tw as f32 / sw,
                    th as f32 / sh,
                    1.0,
                );
            }
        }

        if snap.visible && opacity > 0.01 {
            if let Some(probe) = snap.probe_status.as_deref().filter(|s| !s.is_empty()) {
                let key = SlotKey::ProbeStatus;
                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                hash_str(&mut hasher, probe);
                opacity.to_bits().hash(&mut hasher);
                cfg.render.ui_scale.to_bits().hash(&mut hasher);
                self.width.hash(&mut hasher);
                self.height.hash(&mut hasher);
                let hash = hasher.finish();
                let ui_scale = cfg.render.ui_scale.clamp(0.5, 2.5);
                let s = (sw / 1920.0).min(sh / 1080.0) * ui_scale;
                let (rx, ry, rw, rh) =
                    clamp_subrect(sw, sh, sw * 0.40 - 4.0, 0.0, sw, (36.0 * s).max(32.0));
                let display = self.display;
                let text_ptr: *const TextEngine = &self.text;
                if let Some((tex_id, tw, th)) = self.sync_slot(key, hash, rw, rh, |ctx| {
                    let text = unsafe { &*text_ptr };
                    unsafe {
                        ctx.SetTransform(&Matrix3x2::translation(-(rx as f32), -(ry as f32)));
                    }
                    let res = crate::dcomp::draw_probe_status_line(
                        ctx, text, &display, probe, sw, sh, ui_scale, opacity,
                    );
                    unsafe {
                        ctx.SetTransform(&Matrix3x2::identity());
                    }
                    res
                })? {
                    active.insert(key);
                    self.ops.draw_image(
                        tex_id,
                        rx as f32 / sw,
                        ry as f32 / sh,
                        tw as f32 / sw,
                        th as f32 / sh,
                        1.0,
                    );
                }
            }
        }

        if let Some((x, y)) = snap
            .layout_cursor
            .filter(|_| snap.visible && opacity > 0.01)
        {
            let key = SlotKey::LayoutCursor;
            let display = self.display;
            let scale = layout::scale(sw, sh);
            let center = (12.0 * scale).ceil();
            let size = 2 * center as u32;
            if let Some((id, tw, th)) =
                self.sync_slot(key, scale.to_bits() as u64, size, size, |ctx| {
                    layout::cursor(ctx, &display, center, center, scale)
                })?
            {
                active.insert(key);
                self.ops.draw_image(
                    id,
                    x - center / sw,
                    y - center / sh,
                    tw as f32 / sw,
                    th as f32 / sh,
                    1.0,
                );
            }
        }

        if let Some(ref view) = snap.settings {
            let key = SlotKey::SettingsPanel;
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            ui_locale.hash(&mut hasher);
            view.page.hash(&mut hasher);
            view.tabs.hash(&mut hasher);
            view.selected.hash(&mut hasher);
            view.capturing.hash(&mut hasher);
            view.notice.hash(&mut hasher);
            hash_str(&mut hasher, &view.close_key);
            view.hints.hash(&mut hasher);
            self.width.hash(&mut hasher);
            self.height.hash(&mut hasher);
            for row in &view.rows {
                hash_str(&mut hasher, row.label);
                hash_str(&mut hasher, &row.language);
                hash_str(&mut hasher, &row.value);
                row.switch.hash(&mut hasher);
            }
            let hash = hasher.finish();
            let (_row_h, _first_y, panel_h) = crate::settings::panel_row_metrics(view.rows.len());
            let scale = (sh / 1080.0)
                .max(0.80)
                .min(sw / (620.0 + 48.0))
                .min(sh / (panel_h + 64.0));
            let px = ((sw - 620.0 * scale) * 0.5).round();
            let py = ((sh - panel_h * scale) * 0.5).round();
            let pad = 8.0;
            let (rx, ry, rw, rh) = clamp_subrect(
                sw,
                sh,
                px - pad,
                py - pad,
                px + 620.0 * scale + pad,
                py + panel_h * scale + pad,
            );
            let display = self.display;
            let text_ptr: *const TextEngine = &self.text;
            if let Some((tex_id, tw, th)) = self.sync_slot(key, hash, rw, rh, |ctx| {
                let text = unsafe { &*text_ptr };
                unsafe {
                    ctx.SetTransform(&Matrix3x2::translation(-(rx as f32), -(ry as f32)));
                }
                let res = crate::settings::draw(ctx, text, &display, view, sw, sh, ui_locale);
                unsafe {
                    ctx.SetTransform(&Matrix3x2::identity());
                }
                res
            })? {
                active.insert(key);
                self.ops.draw_image(
                    tex_id,
                    rx as f32 / sw,
                    ry as f32 / sh,
                    tw as f32 / sw,
                    th as f32 / sh,
                    1.0,
                );
            }
        }

        self.release_inactive(&active);
        Ok(())
    }
}

impl VicehookRenderer<OffscreenTextureOps> {
    pub fn render_and_composite_rgba(
        &mut self,
        snap: &HudSnapshot,
        cfg: &LeonidaConfig,
        dt_sec: f32,
        elapsed_sec: f32,
        bg_rgba: [u8; 4],
    ) -> Result<Vec<u8>> {
        self.ops.clear_draws();
        self.render_frame_with_elapsed(snap, cfg, dt_sec, elapsed_sec)?;
        Ok(self.ops.composite_rgba(self.width, self.height, bg_rgba))
    }
}

impl<O: VicehookTextureOps> Drop for VicehookRenderer<O> {
    fn drop(&mut self) {
        while let Some((tex_id, _)) = self.deferred_releases.pop_front() {
            self.ops.release_texture(tex_id);
        }
        let keys: Vec<SlotKey> = self.slots.keys().copied().collect();
        for key in keys {
            if let Some(slot) = self.slots.remove(&key) {
                self.ops.release_texture(slot.texture_id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::draggable_captions;
    use leonida_core::caption_layout::ScreenRect;
    use leonida_core::config::OverlayAnchor;
    use leonida_core::snapshot::OverheadCaption;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

    #[derive(Default)]
    struct MockOps {
        next_id: i32,
        creates: usize,
        updates: usize,
        releases: usize,
        draws: usize,
        last_dims: (i32, i32),
        last_nonzero_pixels: usize,
    }

    impl VicehookTextureOps for MockOps {
        fn create_texture_from_pixels(
            &mut self,
            bgra: &[u32],
            width: i32,
            height: i32,
        ) -> Option<i32> {
            self.creates += 1;
            self.next_id += 1;
            self.last_dims = (width, height);
            self.last_nonzero_pixels = bgra.iter().filter(|&&p| p != 0).count();
            Some(self.next_id)
        }

        fn set_texture_pixels(
            &mut self,
            _texture: i32,
            bgra: &[u32],
            width: i32,
            height: i32,
        ) -> bool {
            self.updates += 1;
            self.last_dims = (width, height);
            self.last_nonzero_pixels = bgra.iter().filter(|&&p| p != 0).count();
            true
        }

        fn release_texture(&mut self, _texture: i32) {
            self.releases += 1;
        }

        fn draw_image(&mut self, _texture: i32, _x: f32, _y: f32, _w: f32, _h: f32, _opacity: f32) {
            self.draws += 1;
        }
    }

    #[test]
    fn auto_backend_matrix_selects_expected_backends() {
        let win11 = EnvironmentProbe {
            vicehook_supports_pixel_textures: true,
            ..Default::default()
        };
        assert_eq!(resolve_auto_backend(&win11), RenderBackend::Dcomp);
        assert_eq!(
            backend_fallback_chain(RenderBackend::Auto, &win11),
            vec![
                RenderBackend::Dcomp,
                RenderBackend::SingleSwapchain,
                RenderBackend::Layered,
                RenderBackend::Vicehook,
            ]
        );

        let wine_modern = EnvironmentProbe {
            is_wine: true,
            vicehook_supports_pixel_textures: true,
            ..Default::default()
        };
        assert_eq!(resolve_auto_backend(&wine_modern), RenderBackend::Vicehook);

        let wine_legacy = EnvironmentProbe {
            is_wine: true,
            vicehook_supports_pixel_textures: false,
            ..Default::default()
        };
        assert_eq!(resolve_auto_backend(&wine_legacy), RenderBackend::Layered);

        let mac_fds = EnvironmentProbe {
            is_macos_fds: true,
            vicehook_supports_pixel_textures: true,
            ..Default::default()
        };
        assert_eq!(resolve_auto_backend(&mac_fds), RenderBackend::Vicehook);

        let mac_winmac = EnvironmentProbe {
            is_macos_winmac: true,
            vicehook_supports_pixel_textures: true,
            ..Default::default()
        };
        assert_eq!(resolve_auto_backend(&mac_winmac), RenderBackend::Vicehook);
    }

    #[test]
    fn moving_overhead_caption_uploads_texture_only_once_across_60_frames() -> Result<()> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let cfg = LeonidaConfig::default();
        let mut renderer = VicehookRenderer::new(MockOps::default(), 1920, 1080, &cfg)?;
        let mut snap = HudSnapshot {
            visible: true,
            overhead_captions: vec![OverheadCaption {
                entity_id: 7,
                screen_x: 0.30,
                screen_y: 0.35,
                distance_m: 5.0,
                distance_scale: 1.0,
                alpha: 1.0,
                source: "Hey there!".into(),
                translated: "嗨，你好！".into(),
            }],
            ..Default::default()
        };

        for frame in 0..60 {
            snap.overhead_captions[0].screen_x = 0.30 + frame as f32 * 0.004;
            renderer.render_frame(&snap, &cfg, 0.016)?;
        }

        assert_eq!(renderer.ops().creates, 1);
        assert_eq!(renderer.ops().updates, 0);
        assert_eq!(renderer.ops().draws, 60);

        snap.overhead_captions.clear();
        for _ in 0..30 {
            renderer.render_frame(&snap, &cfg, 0.05)?;
        }
        assert_eq!(renderer.ops().releases, 1);
        Ok(())
    }

    #[test]
    fn lyrics_panel_and_compact_slot_bounds_render_under_budget() -> Result<()> {
        use leonida_core::panel::{PanelView, Row};
        use leonida_core::snapshot::{LyricsLine, PoliceVisualState, RadioCaptionState};

        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let mut cfg = LeonidaConfig::default();
        let mut renderer = VicehookRenderer::new(MockOps::default(), 1920, 1080, &cfg)?;

        let mut snap = HudSnapshot {
            visible: true,
            ..Default::default()
        };
        snap.lyrics.visible = true;
        snap.lyrics.alpha = 1.0;
        snap.lyrics.station_name = "Flash FM".into();
        snap.lyrics.track_title = "Night Drive".into();
        snap.lyrics.artist = "Vice Synth".into();
        snap.lyrics.active_index = Some(0);
        snap.lyrics.lines = vec![LyricsLine {
            index: 0,
            start_sec: 0.0,
            end_sec: 5.0,
            source: "Cruising down the neon strip".into(),
            translated: "穿行在霓虹大道".into(),
            is_active: true,
            progress: 0.5,
        }];
        let t0 = std::time::Instant::now();
        renderer.render_frame(&snap, &cfg, 0.016)?;
        let lyrics_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let (lw, lh) = renderer.ops().last_dims;
        assert_eq!(renderer.ops().creates, 1);
        assert!(renderer.ops().last_nonzero_pixels > 0);
        assert!(lw < 1000 && lh < 600, "lyrics slot too large: {lw}x{lh}");

        snap.settings = Some(PanelView {
            page: 0,
            tabs: [
                "Channels", "Style", "Dispatch", "Advanced", "Keys", "Layout",
            ],
            rows: vec![Row {
                label: "Language",
                language: String::new(),
                value: "English".into(),
                switch: None,
            }],
            selected: 0,
            capturing: false,
            notice: None,
            close_key: "Esc".into(),
            hints: vec![("Enter", "OK")],
        });
        let t1 = std::time::Instant::now();
        renderer.render_frame(&snap, &cfg, 0.016)?;
        let settings_ms = t1.elapsed().as_secs_f64() * 1000.0;
        let (sw_dim, sh_dim) = renderer.ops().last_dims;
        assert!(renderer.ops().last_nonzero_pixels > 0);
        assert!(
            sw_dim < 800 && sh_dim < 600,
            "settings slot too large: {sw_dim}x{sh_dim}"
        );
        snap.settings = None;

        snap.police.visible = true;
        snap.police.card_alpha = 1.0;
        snap.police.visual_state = PoliceVisualState::VisualConfirmed;
        snap.police.visual_headline = "Target sighted".into();
        snap.police.location_text = Some("Ocean Beach".into());
        let t2 = std::time::Instant::now();
        renderer.render_frame(&snap, &cfg, 0.016)?;
        let police_ms = t2.elapsed().as_secs_f64() * 1000.0;
        let (pw, ph) = renderer.ops().last_dims;
        assert!(
            renderer.ops().last_nonzero_pixels > 0,
            "TopLeft PoliceCard produced 0 pixels"
        );
        assert!(pw < 1000 && ph < 700, "police slot too large: {pw}x{ph}");

        // Verify TopRight anchor when lyrics panel is hidden
        snap.lyrics.visible = false;
        cfg.police.anchor = OverlayAnchor::TopRight;
        renderer.render_frame(&snap, &cfg, 0.016)?;
        assert!(
            renderer.ops().last_nonzero_pixels > 0,
            "TopRight PoliceCard produced 0 pixels"
        );
        snap.lyrics.visible = true;
        cfg.police.anchor = OverlayAnchor::TopLeft;

        snap.radio_caption = RadioCaptionState {
            visible: true,
            alpha: 1.0,
            station_name: "Flash FM".into(),
            speaker: Some("DJ".into()),
            source: "Good evening Vice City".into(),
            translated: "罪恶都市晚上好".into(),
            ..Default::default()
        };
        let t3 = std::time::Instant::now();
        renderer.render_frame(&snap, &cfg, 0.016)?;
        let radio_ms = t3.elapsed().as_secs_f64() * 1000.0;
        let (rw, rh) = renderer.ops().last_dims;
        assert!(
            renderer.ops().last_nonzero_pixels > 0,
            "RadioCaption produced 0 pixels"
        );
        assert!(rw < 1300 && rh < 500, "radio slot too large: {rw}x{rh}");

        snap.police.caption_visible = true;
        snap.police.caption_alpha = 1.0;
        snap.police.caption_source = "All units respond to Ocean Drive.".into();
        snap.police.caption_translated = "各单位注意，立即前往海洋大道。".into();
        renderer.render_frame(&snap, &cfg, 0.016)?;
        let (pcw, pch) = renderer.ops().last_dims;
        assert!(
            renderer.ops().last_nonzero_pixels > 0,
            "PoliceCaption produced 0 pixels"
        );
        assert!(
            pcw < 1300 && pch < 200,
            "police caption slot too large: {pcw}x{pch}"
        );

        eprintln!(
            "compact slot timings (ms): lyrics={lyrics_ms:.2} ({lw}x{lh}), settings={settings_ms:.2} ({sw_dim}x{sh_dim}), police={police_ms:.2} ({pw}x{ph}), radio={radio_ms:.2} ({rw}x{rh}), dispatch=({pcw}x{pch})"
        );
        Ok(())
    }

    fn count_nonbg_pixels(
        rgba: &[u8],
        width: u32,
        x_range: std::ops::Range<u32>,
        y_range: std::ops::Range<u32>,
        bg: [u8; 4],
    ) -> usize {
        let mut count = 0usize;
        for y in y_range {
            for x in x_range.clone() {
                let idx = ((y * width + x) * 4) as usize;
                if rgba[idx..idx + 4] != bg {
                    count += 1;
                }
            }
        }
        count
    }

    #[test]
    fn composite_four_hud_channels_occupy_expected_screen_regions() -> Result<()> {
        use leonida_core::snapshot::{LyricsLine, PoliceVisualState, RadioCaptionState};

        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let mut cfg = LeonidaConfig::default();
        cfg.general.ui_language = "zh-Hans".into();
        let mut renderer = VicehookRenderer::new(OffscreenTextureOps::default(), 1920, 1080, &cfg)?;
        let mut snap = HudSnapshot {
            visible: true,
            ..Default::default()
        };
        snap.overhead_captions = vec![OverheadCaption {
            entity_id: 42,
            screen_x: 0.50,
            screen_y: 0.48,
            distance_m: 6.0,
            distance_scale: 1.0,
            alpha: 1.0,
            source: "Watch out behind you!".into(),
            translated: "小心你身后！".into(),
        }];
        snap.lyrics.visible = true;
        snap.lyrics.alpha = 1.0;
        snap.lyrics.station_name = "Emotion 98.3".into();
        snap.lyrics.track_title = "Neon Harbor".into();
        snap.lyrics.artist = "Vice Wave".into();
        snap.lyrics.active_index = Some(0);
        snap.lyrics.lines = vec![
            LyricsLine {
                index: 0,
                start_sec: 0.0,
                end_sec: 4.0,
                source: "Driving through the midnight rain".into(),
                translated: "穿行在午夜的雨幕之中".into(),
                is_active: true,
                progress: 0.5,
            },
            LyricsLine {
                index: 1,
                start_sec: 4.0,
                end_sec: 8.0,
                source: "City lights reflect the bay".into(),
                translated: "城市霓虹映照海湾".into(),
                is_active: false,
                progress: 0.0,
            },
        ];
        snap.police.visible = true;
        snap.police.card_alpha = 1.0;
        snap.police.visual_state = PoliceVisualState::VisualConfirmed;
        snap.police.visual_headline = "Target sighted".into();
        snap.police.location_text = Some("Ocean Beach".into());
        snap.police.caption_visible = true;
        snap.police.caption_alpha = 1.0;
        snap.police.caption_source = "Suspect heading south on Washington Ave.".into();
        snap.police.caption_translated = "嫌疑人正沿华盛顿大道向南逃窜。".into();
        snap.radio_caption = RadioCaptionState {
            visible: true,
            alpha: 1.0,
            station_name: "Emotion 98.3".into(),
            speaker: Some("DJ".into()),
            source: "Good evening Vice City, stay tuned.".into(),
            translated: "罪恶都市晚上好，请继续收听。".into(),
            ..Default::default()
        };

        let bg = [0u8, 0u8, 0u8, 255u8];
        for i in 0..8 {
            renderer.render_frame_with_elapsed(&snap, &cfg, 0.1, i as f32 * 0.1)?;
        }
        let rgba = renderer.render_and_composite_rgba(&snap, &cfg, 0.1, 0.8, bg)?;

        // TopLeft tactical card sits at y ≈ 0.155 * 1080 = 167px (not shifted down by 151px)
        let card_top_px = count_nonbg_pixels(&rgba, 1920, 20..480, 165..220, bg);
        assert!(
            card_top_px > 200,
            "TopLeft PoliceCard missing at expected y≈0.155*H (got {card_top_px} px)"
        );

        let lyrics_px = count_nonbg_pixels(&rgba, 1920, 1250..1920, 280..750, bg);
        assert!(
            lyrics_px > 500,
            "Right LyricsPanel missing (got {lyrics_px} px)"
        );

        let overhead_px = count_nonbg_pixels(&rgba, 1920, 700..1220, 350..600, bg);
        assert!(
            overhead_px > 200,
            "Center Overhead caption missing (got {overhead_px} px)"
        );

        let radio_px = count_nonbg_pixels(
            &rgba,
            1920,
            400..1520,
            (1080 * 70 / 100)..(1080 * 78 / 100),
            bg,
        );
        assert!(
            radio_px > 200,
            "Car RadioCaption missing in 70%..78% H (got {radio_px} px)"
        );

        let dispatch_px = count_nonbg_pixels(&rgba, 1920, 400..1520, (1080 * 93 / 100)..1080, bg);
        assert!(
            dispatch_px > 200,
            "PoliceCaption missing in 93%..100% H (got {dispatch_px} px)"
        );

        // Verify TopRight PoliceCard when LyricsPanel is hidden
        snap.lyrics.visible = false;
        cfg.police.anchor = OverlayAnchor::TopRight;
        let rgba_right = renderer.render_and_composite_rgba(&snap, &cfg, 0.1, 0.9, bg)?;
        let card_right_px = count_nonbg_pixels(&rgba_right, 1920, 1400..1900, 275..450, bg);
        assert!(
            card_right_px > 200,
            "TopRight PoliceCard missing at expected y≈0.26*H (got {card_right_px} px)"
        );

        Ok(())
    }

    #[test]
    fn repositioned_captions_move_with_their_clip_and_leave_dispatch_untouched() -> Result<()> {
        let mut cfg = LeonidaConfig::default();
        cfg.music.show_header_card = true;
        let mut renderer = VicehookRenderer::new(OffscreenTextureOps::default(), 1280, 720, &cfg)?;
        let mut snap = draggable_captions();
        let bg = [0, 0, 0, 255];
        let pixels = |rgba: &[u8], x, y| count_nonbg_pixels(rgba, 1280, x, y, bg);
        let before = renderer.render_and_composite_rgba(&snap, &cfg, 0.1, 0.0, bg)?;
        assert!(pixels(&before, 550..730, 505..630) > 50);
        assert!(pixels(&before, 940..1280, 185..500) > 50);
        assert!(pixels(&before, 550..730, 670..720) > 50);

        cfg.radio.offset_x = 0.2;
        cfg.radio.offset_y = -0.5;
        cfg.music.offset_x = -0.6;
        cfg.music.offset_y = -0.2;
        let moved = renderer.render_and_composite_rgba(&snap, &cfg, 0.1, 0.0, bg)?;
        assert_eq!(pixels(&moved, 0..1280, 500..660), 0);
        assert_eq!(pixels(&moved, 950..1280, 285..500), 0);
        assert!(pixels(&moved, 805..985, 145..270) > 50);
        assert!(pixels(&moved, 170..515, 40..115) > 50);
        assert!(pixels(&moved, 170..515, 115..355) > 50);
        let dispatch_start = 670 * 1280 * 4;
        assert!(before[dispatch_start..] == moved[dispatch_start..]);

        snap.layout_cursor = Some((0.5, 0.1));
        let editing = renderer.render_and_composite_rgba(&snap, &cfg, 0.1, 0.0, bg)?;
        assert!(pixels(&editing, 630..650, 62..82) > 20);
        assert!(pixels(&editing, 870..920, 140..155) > 20);
        assert!(pixels(&editing, 315..370, 40..60) > 20);

        let inline = renderer.rasterize_slot(1280, 720, |ctx| {
            crate::dcomp::draw_lyrics_inline(
                ctx,
                &renderer.text,
                &renderer.display,
                &snap,
                &cfg,
                1280.0,
                720.0,
            )?;
            crate::dcomp::draw_hud_layers(
                ctx,
                &renderer.text,
                &renderer.display,
                &snap,
                &cfg,
                1280.0,
                720.0,
                0.0,
            )
        })?;
        let ink = |x: std::ops::Range<usize>, y: std::ops::Range<usize>| {
            inline
                .as_chunks::<1280>()
                .0
                .iter()
                .skip(y.start)
                .take(y.len())
                .flat_map(|row| &row[x.clone()])
                .filter(|pixel| **pixel & 0xff > 120)
                .count()
        };
        assert!(ink(630..650, 62..82) > 20);
        assert!(ink(805..985, 160..200) > 50);
        assert!(ink(180..505, 120..335) > 50);
        assert_eq!(ink(0..1280, 500..660), 0);
        snap.layout_cursor = None;
        let restored = renderer.render_and_composite_rgba(&snap, &cfg, 0.1, 0.0, bg)?;
        assert!(moved == restored);
        Ok(())
    }

    #[test]
    fn dragging_all_three_channels_to_screen_edges_reuses_their_textures() -> Result<()> {
        let mut cfg = LeonidaConfig::default();
        let mut snap = draggable_captions();
        let mut renderer = VicehookRenderer::new(MockOps::default(), 1920, 1080, &cfg)?;
        for step in 0..=60 {
            let t = step as f32 / 60.0;
            snap.layout_cursor = Some((t, 1.0 - t));
            cfg.radio.offset_x = t;
            cfg.radio.offset_y = -t;
            cfg.music.offset_x = -t;
            cfg.music.offset_y = t;
            cfg.police.caption_offset_x = -t;
            cfg.police.caption_offset_y = -t;
            renderer.render_frame(&snap, &cfg, 0.016)?;
        }
        assert_eq!(renderer.ops().updates, 0);
        assert!(
            renderer.ops().creates <= 10,
            "expected only initial + alignment/feather recreates, got {}",
            renderer.ops().creates
        );
        assert_eq!(renderer.ops().draws, 61 * 4);
        Ok(())
    }

    #[test]
    fn settings_panel_in_place_edits_recreate_texture_without_set_texture_pixels() -> Result<()> {
        use leonida_core::controls::Chord;
        use leonida_core::panel::Settings;
        use std::collections::BTreeMap;

        let mut cfg = LeonidaConfig::default();
        cfg.general.ui_language = "zh-Hans".into();
        let mut settings = Settings::default();
        let channels = BTreeMap::new();
        settings.input(Chord { vk: 0xdc, mods: 0 }, &mut cfg, &[]);

        let mut renderer = VicehookRenderer::new(MockOps::default(), 1920, 1080, &cfg)?;
        let mut snap = HudSnapshot {
            visible: true,
            settings: Some(settings.view(&cfg, "zh-Hans", &channels)),
            ..Default::default()
        };
        renderer.render_frame(&snap, &cfg, 0.016)?;
        assert_eq!(renderer.ops().creates, 1);
        assert_eq!(renderer.ops().updates, 0);

        // Same-size row navigation (PgDn) must recreate the texture rather than calling setTexturePixels.
        settings.input(Chord { vk: 0x22, mods: 0 }, &mut cfg, &[]);
        snap.settings = Some(settings.view(&cfg, "zh-Hans", &channels));
        renderer.render_frame(&snap, &cfg, 0.016)?;
        assert_eq!(renderer.ops().creates, 2);
        assert_eq!(renderer.ops().releases, 0);
        assert_eq!(renderer.deferred_releases.len(), 1);
        assert_eq!(renderer.ops().updates, 0);

        // Idle frame with unchanged selection reuses cached texture with zero uploads.
        renderer.render_frame(&snap, &cfg, 0.016)?;
        assert_eq!(renderer.ops().creates, 2);
        assert_eq!(renderer.ops().updates, 0);

        // Remaining grace-period ticks drain the deferred release cleanly.
        for _ in 1..DEFERRED_RELEASE_FRAMES {
            renderer.render_frame(&snap, &cfg, 0.016)?;
        }
        assert_eq!(renderer.ops().releases, 1);
        assert!(renderer.deferred_releases.is_empty());
        Ok(())
    }

    #[test]
    fn dispatch_moves_and_resizes_independently_in_both_drawing_paths() -> Result<()> {
        let mut cfg = LeonidaConfig::default();
        let mut snap = draggable_captions();
        snap.layout_cursor = Some((0.5, 0.1));
        let mut renderer = VicehookRenderer::new(OffscreenTextureOps::default(), 1280, 720, &cfg)?;
        let bg = [0, 0, 0, 255];
        let before = renderer.render_and_composite_rgba(&snap, &cfg, 0.1, 0.0, bg)?;
        let old_width = renderer.slots[&SlotKey::PoliceCaption].width;
        cfg.police.caption_offset_x = -0.25;
        cfg.police.caption_offset_y = -0.5;
        cfg.police.caption_max_width_px = 480.0;
        let moved = renderer.render_and_composite_rgba(&snap, &cfg, 0.1, 0.0, bg)?;
        assert!(renderer.slots[&SlotKey::PoliceCaption].width < old_width);
        assert_eq!(count_nonbg_pixels(&moved, 1280, 0..1280, 670..720, bg), 0);
        assert!(before[500 * 1280 * 4..650 * 1280 * 4] == moved[500 * 1280 * 4..650 * 1280 * 4]);
        let inline = renderer.rasterize_slot(1280, 720, |ctx| {
            crate::dcomp::draw_hud_layers(
                ctx,
                &renderer.text,
                &renderer.display,
                &snap,
                &cfg,
                1280.0,
                720.0,
                0.0,
            )
        })?;
        for (x, y) in [
            (220..420, 328..353),
            (305..335, 313..324),
            (158..163, 320..345),
        ] {
            assert!(count_nonbg_pixels(&moved, 1280, x.clone(), y.clone(), bg) > 12);
            let x = x.start as usize..x.end as usize;
            let y = y.start as usize..y.end as usize;
            assert!(
                inline.as_chunks::<1280>().0[y]
                    .iter()
                    .flat_map(|row| &row[x.clone()])
                    .filter(|p| **p & 255 > 90)
                    .count()
                    > 12
            );
        }
        Ok(())
    }

    #[test]
    fn lyric_font_and_background_change_independently_in_both_drawing_paths() -> Result<()> {
        let mut cfg = LeonidaConfig::default();
        let snap = draggable_captions();
        let mut renderer = VicehookRenderer::new(OffscreenTextureOps::default(), 1280, 720, &cfg)?;
        let mut measure = |cfg: &LeonidaConfig| -> Result<_> {
            renderer.render_frame(&snap, cfg, 0.016)?;
            let inline = renderer.rasterize_slot(1280, 720, |ctx| {
                crate::dcomp::draw_lyrics_inline(
                    ctx,
                    &renderer.text,
                    &renderer.display,
                    &snap,
                    cfg,
                    1280.0,
                    720.0,
                )
            })?;
            let tex = &renderer.ops().textures[&renderer.slots[&SlotKey::LyricsPanel].texture_id];
            Ok([&tex.pixels, &inline].map(|pixels| {
                (
                    pixels.iter().filter(|p| **p >> 24 > 0).count(),
                    pixels.iter().filter(|p| **p & 255 > 120).count(),
                )
            }))
        };
        let normal = measure(&cfg)?;
        cfg.music.background_opacity = 0.0;
        let transparent = measure(&cfg)?;
        cfg.music.font_scale = 2.0;
        let enlarged = measure(&cfg)?;
        for i in 0..2 {
            assert!(normal[i].0 > transparent[i].0 * 3);
            assert_eq!(normal[i].1, transparent[i].1);
            assert!(enlarged[i].1 > transparent[i].1 * 2);
        }
        Ok(())
    }

    fn ink_bounds(renderer: &VicehookRenderer<OffscreenTextureOps>, key: SlotKey) -> ScreenRect {
        let id = renderer.slots[&key].texture_id;
        let draw = renderer
            .ops()
            .draws
            .iter()
            .find(|draw| draw.texture_id == id)
            .unwrap();
        let texture = &renderer.ops().textures[&id];
        let mut x0 = texture.width;
        let mut y0 = texture.height;
        let (mut x1, mut y1) = (0, 0);
        for (index, &pixel) in texture.pixels.iter().enumerate() {
            if pixel >> 24 == 0 {
                continue;
            }
            let x = index as u32 % texture.width;
            let y = index as u32 / texture.width;
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x + 1);
            y1 = y1.max(y + 1);
        }
        assert!(x1 > x0 && y1 > y0, "{key:?} is blank");
        ScreenRect {
            x: (draw.x * renderer.width as f32).round() + x0 as f32,
            y: (draw.y * renderer.height as f32).round() + y0 as f32,
            w: (x1 - x0) as f32,
            h: (y1 - y0) as f32,
        }
    }

    #[test]
    fn overhead_avoids_the_actual_positions_of_all_three_dragged_panels() -> Result<()> {
        let mut cfg = LeonidaConfig::default();
        cfg.music.offset_x = -0.7;
        cfg.radio.offset_x = 0.18;
        cfg.radio.offset_y = -0.43;
        cfg.police.caption_max_width_px = 500.0;
        cfg.police.caption_offset_x = 0.26;
        cfg.police.caption_offset_y = -0.38;
        let mut snap = draggable_captions();
        let mut renderer = VicehookRenderer::new(OffscreenTextureOps::default(), 1920, 1080, &cfg)?;
        for (entity_id, screen_x, screen_y) in [(1, 0.16, 0.5), (2, 0.68, 0.34), (3, 0.76, 0.61)] {
            snap.overhead_captions.push(OverheadCaption {
                entity_id,
                screen_x,
                screen_y,
                distance_m: 5.0,
                distance_scale: 1.0,
                alpha: 1.0,
                source: "Look out!".into(),
                translated: String::new(),
            });
        }
        renderer.render_frame(&snap, &cfg, 0.2)?;
        let panels = [
            SlotKey::LyricsPanel,
            SlotKey::RadioCaption,
            SlotKey::PoliceCaption,
        ]
        .map(|key| ink_bounds(&renderer, key));
        for (i, panel) in panels.iter().enumerate() {
            let head = ink_bounds(&renderer, SlotKey::Overhead(i as u32 + 1));
            assert!(
                panels.iter().all(|r| !head.intersects(r, 0.0)),
                "{head:?} {panels:?}"
            );
            assert!(head.y + head.h < panel.y, "{head:?} {panel:?}");
        }
        Ok(())
    }

    #[test]
    fn simultaneous_wrapped_captions_leave_multiline_story_area_clear() -> Result<()> {
        use leonida_core::{LyricsLine, NativeSubtitleSize};
        let mut cfg = LeonidaConfig::default();
        cfg.radio.display = ChannelDisplayMode::Bilingual;
        cfg.music.show_header_card = true;
        let mut snap = HudSnapshot {
            visible: true,
            native_subtitle_size: NativeSubtitleSize::Large,
            ..Default::default()
        };
        snap.radio_caption.visible = true;
        snap.radio_caption.alpha = 1.0;
        snap.radio_caption.source = "There is a traffic delay on the causeway. ".repeat(4);
        snap.radio_caption.translated = "海湾大桥前方有车辆缓行，请提前绕行。".repeat(4);
        snap.lyrics.visible = true;
        snap.lyrics.alpha = 1.0;
        snap.lyrics.track_title = "Coast".into();
        snap.lyrics.active_index = Some(0);
        snap.lyrics.lines.push(LyricsLine {
            index: 0,
            start_sec: 0.0,
            end_sec: 4.0,
            source: "An extended bilingual line with wrapping. ".repeat(3),
            translated: "测试一段跨行的双语字幕。".repeat(3),
            is_active: true,
            progress: 0.0,
        });
        for (entity_id, screen_x, screen_y) in [(1, 0.5, 0.76), (2, 0.92, 0.6)] {
            snap.overhead_captions.push(OverheadCaption {
                entity_id,
                screen_x,
                screen_y,
                distance_m: 5.0,
                distance_scale: 1.0,
                alpha: 1.0,
                source: "Look out!".into(),
                translated: String::new(),
            });
        }
        let mut renderer = VicehookRenderer::new(OffscreenTextureOps::default(), 1280, 720, &cfg)?;
        for (w, h, scale) in [
            (1280, 720, 1.0),
            (1920, 1080, 2.5),
            (2560, 1080, 0.5),
            (3840, 2160, 1.5),
        ] {
            renderer.resize(w, h);
            cfg.render.ui_scale = scale;
            renderer.ops_mut().clear_draws();
            renderer.render_frame(&snap, &cfg, 0.2)?;
            let bounds = |key| ink_bounds(&renderer, key);
            let radio = bounds(SlotKey::RadioCaption);
            let lyrics = bounds(SlotKey::LyricsPanel);
            let radio_vp = RadioViewport::new_for_dialogue(
                w as f32,
                h as f32,
                scale,
                &cfg.radio,
                snap.native_subtitle_size,
                0,
            );
            assert!(
                radio.y >= radio_vp.top - 2.0 && radio.y + radio.h <= h as f32 * 0.78,
                "{radio:?} vp={radio_vp:?}"
            );
            let heads = [bounds(SlotKey::Overhead(1)), bounds(SlotKey::Overhead(2))];
            assert!(!heads[0].intersects(&heads[1], 0.0));
            for head in heads {
                assert!(head.y + head.h <= h as f32 * 0.78);
                assert!(
                    !head.intersects(&radio, 0.0) && !head.intersects(&lyrics, 0.0),
                    "{head:?} {radio:?} {lyrics:?}"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn overhead_distance_scale_changes_reuse_texture_without_recreating() -> Result<()> {
        struct CountingOps {
            inner: OffscreenTextureOps,
            creates: usize,
            updates: usize,
            releases: usize,
        }
        impl VicehookTextureOps for CountingOps {
            fn create_texture_from_pixels(
                &mut self,
                bgra: &[u32],
                width: i32,
                height: i32,
            ) -> Option<i32> {
                self.creates += 1;
                self.inner.create_texture_from_pixels(bgra, width, height)
            }
            fn set_texture_pixels(
                &mut self,
                texture: i32,
                bgra: &[u32],
                width: i32,
                height: i32,
            ) -> bool {
                self.updates += 1;
                self.inner.set_texture_pixels(texture, bgra, width, height)
            }
            fn release_texture(&mut self, texture: i32) {
                self.releases += 1;
                self.inner.release_texture(texture);
            }
            fn draw_image(&mut self, texture: i32, x: f32, y: f32, w: f32, h: f32, opacity: f32) {
                self.inner.draw_image(texture, x, y, w, h, opacity);
            }
        }

        let cfg = LeonidaConfig::default();
        let mut snap = HudSnapshot {
            visible: true,
            ..Default::default()
        };
        snap.overhead_captions.push(OverheadCaption {
            entity_id: 42,
            screen_x: 0.45,
            screen_y: 0.35,
            distance_m: 6.0,
            distance_scale: 1.0,
            alpha: 1.0,
            source: "Watch it!".into(),
            translated: "小心点！".into(),
        });
        let ops = CountingOps {
            inner: OffscreenTextureOps::default(),
            creates: 0,
            updates: 0,
            releases: 0,
        };
        let mut renderer = VicehookRenderer::new(ops, 1920, 1080, &cfg)?;
        for step in 0..20 {
            snap.overhead_captions[0].distance_scale = 0.65 + (step as f32) * 0.02;
            renderer.ops_mut().inner.clear_draws();
            renderer.render_frame(&snap, &cfg, 0.016)?;
        }
        assert_eq!(renderer.ops().creates, 1);
        assert_eq!(renderer.ops().updates, 0);
        assert_eq!(renderer.ops().releases, 0);
        Ok(())
    }

    #[test]
    fn small_and_zero_viewports_render_without_panicking() -> Result<()> {
        use leonida_core::snapshot::{LyricsLine, PoliceVisualState, RadioCaptionState};

        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let cfg = LeonidaConfig::default();
        let mut renderer = VicehookRenderer::new(OffscreenTextureOps::default(), 0, 0, &cfg)?;

        let mut snap = HudSnapshot {
            visible: true,
            ..Default::default()
        };
        snap.overhead_captions = vec![OverheadCaption {
            entity_id: 1,
            screen_x: 0.5,
            screen_y: 0.5,
            distance_m: 4.0,
            distance_scale: 1.0,
            alpha: 1.0,
            source: "Hey!".into(),
            translated: "嗨！".into(),
        }];
        snap.lyrics.visible = true;
        snap.lyrics.alpha = 1.0;
        snap.lyrics.active_index = Some(0);
        snap.lyrics.lines = vec![LyricsLine {
            index: 0,
            start_sec: 0.0,
            end_sec: 4.0,
            source: "Neon drive".into(),
            translated: "霓虹夜驾".into(),
            is_active: true,
            progress: 0.0,
        }];
        snap.police.visible = true;
        snap.police.card_alpha = 1.0;
        snap.police.visual_state = PoliceVisualState::VisualConfirmed;
        snap.police.location_text = Some("Ocean Beach".into());
        snap.police.caption_visible = true;
        snap.police.caption_alpha = 1.0;
        snap.police.caption_source = "All units respond.".into();
        snap.police.caption_translated = "各单位注意。".into();
        snap.radio_caption = RadioCaptionState {
            visible: true,
            alpha: 1.0,
            station_name: "Vice FM".into(),
            speaker: Some("DJ".into()),
            source: "Stay tuned.".into(),
            translated: "请继续收听。".into(),
            ..Default::default()
        };

        let bg = [0u8, 0u8, 0u8, 255u8];
        let _ = renderer.render_and_composite_rgba(&snap, &cfg, 0.1, 0.1, bg)?;

        renderer.resize(0, 0);
        let _ = renderer.render_and_composite_rgba(&snap, &cfg, 0.1, 0.2, bg)?;

        renderer.resize(320, 240);
        for i in 0..4 {
            let _ =
                renderer.render_and_composite_rgba(&snap, &cfg, 0.1, 0.3 + i as f32 * 0.1, bg)?;
        }
        Ok(())
    }

    #[test]
    fn lyrics_panel_scrolls_when_active_index_is_none_and_position_advances() -> Result<()> {
        use leonida_core::snapshot::LyricsLine;

        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let cfg = LeonidaConfig::default();
        let mut renderer = VicehookRenderer::new(OffscreenTextureOps::default(), 1920, 1080, &cfg)?;
        let mut snap = HudSnapshot {
            visible: true,
            ..Default::default()
        };
        snap.lyrics.visible = true;
        snap.lyrics.alpha = 1.0;
        snap.lyrics.active_index = None;
        snap.lyrics.lines = (0..10)
            .map(|i| LyricsLine {
                index: i,
                start_sec: i as f32 * 5.0,
                end_sec: (i + 1) as f32 * 5.0,
                source: format!("Stanza line {i} along Vice Beach"),
                translated: format!("罪恶海滩第 {i} 行歌词"),
                is_active: false,
                progress: 0.0,
            })
            .collect();

        let bg = [0u8, 0u8, 0u8, 255u8];
        snap.lyrics.position_sec = 1.0;
        let early = renderer.render_and_composite_rgba(&snap, &cfg, 0.016, 0.0, bg)?;
        snap.lyrics.position_sec = 46.0;
        let late = renderer.render_and_composite_rgba(&snap, &cfg, 0.016, 1.0, bg)?;
        assert_ne!(
            early, late,
            "LyricsPanel cache failed to update when active_index == None and position_sec scrolled"
        );
        Ok(())
    }

    #[test]
    fn police_board_tracks_card_offset_and_draws_layout_frame() -> Result<()> {
        use leonida_core::snapshot::PoliceVisualState;

        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let mut cfg = LeonidaConfig::default();
        let mut renderer = VicehookRenderer::new(OffscreenTextureOps::default(), 1920, 1080, &cfg)?;
        let mut snap = HudSnapshot {
            visible: true,
            ..Default::default()
        };
        snap.police.visible = true;
        snap.police.card_alpha = 1.0;
        snap.police.visual_state = PoliceVisualState::VisualConfirmed;
        snap.police.visual_headline = "Target sighted".into();
        snap.police.location_text = Some("Ocean Beach".into());

        let bg = [0u8, 0u8, 0u8, 255u8];
        let before = renderer.render_and_composite_rgba(&snap, &cfg, 0.016, 0.0, bg)?;
        assert!(count_nonbg_pixels(&before, 1920, 20..420, 160..320, bg) > 200);

        cfg.police.card_offset_x = 0.55;
        cfg.police.card_offset_y = 0.35;
        snap.layout_cursor = Some((0.5, 0.5));
        let moved = renderer.render_and_composite_rgba(&snap, &cfg, 0.016, 0.1, bg)?;
        assert_eq!(count_nonbg_pixels(&moved, 1920, 20..420, 160..320, bg), 0);
        assert!(count_nonbg_pixels(&moved, 1920, 1050..1500, 530..820, bg) > 200);
        Ok(())
    }

    #[test]
    fn deferred_texture_release_waits_for_grace_period_and_flushes_on_drop() -> Result<()> {
        use std::sync::{Arc, Mutex};

        struct RecordingOps {
            next_id: i32,
            released: Arc<Mutex<Vec<i32>>>,
        }

        impl VicehookTextureOps for RecordingOps {
            fn create_texture_from_pixels(
                &mut self,
                _bgra: &[u32],
                _width: i32,
                _height: i32,
            ) -> Option<i32> {
                self.next_id += 1;
                Some(self.next_id)
            }

            fn set_texture_pixels(
                &mut self,
                _texture: i32,
                _bgra: &[u32],
                _width: i32,
                _height: i32,
            ) -> bool {
                true
            }

            fn release_texture(&mut self, texture: i32) {
                self.released.lock().unwrap().push(texture);
            }

            fn draw_image(
                &mut self,
                _texture: i32,
                _x: f32,
                _y: f32,
                _w: f32,
                _h: f32,
                _opacity: f32,
            ) {
            }
        }

        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let released = Arc::new(Mutex::new(Vec::new()));
        let cfg = LeonidaConfig::default();
        let mut renderer = VicehookRenderer::new(
            RecordingOps {
                next_id: 0,
                released: Arc::clone(&released),
            },
            1920,
            1080,
            &cfg,
        )?;
        let mut snap = HudSnapshot {
            visible: true,
            probe_status: Some("status-1".into()),
            ..Default::default()
        };

        // Frame 0: creates texture #1.
        renderer.render_frame(&snap, &cfg, 0.016)?;
        assert!(released.lock().unwrap().is_empty());

        // Trigger replacement: creates texture #2 and queues #1 for deferred release.
        snap.probe_status = Some("status-2".into());
        renderer.render_frame(&snap, &cfg, 0.016)?;
        assert!(released.lock().unwrap().is_empty());

        // For DEFERRED_RELEASE_FRAMES - 1 subsequent ticks, #1 must remain unreleased.
        for _ in 0..(DEFERRED_RELEASE_FRAMES - 1) {
            renderer.render_frame(&snap, &cfg, 0.016)?;
            assert!(released.lock().unwrap().is_empty());
        }

        // On the DEFERRED_RELEASE_FRAMES-th subsequent tick, #1 is released.
        renderer.render_frame(&snap, &cfg, 0.016)?;
        assert_eq!(*released.lock().unwrap(), vec![1]);

        // Queue #2 via inactive slot and drop before grace period expires: Drop must flush #2.
        snap.probe_status = None;
        renderer.render_frame(&snap, &cfg, 0.016)?;
        assert_eq!(*released.lock().unwrap(), vec![1]);

        drop(renderer);
        assert_eq!(*released.lock().unwrap(), vec![1, 2]);
        Ok(())
    }
}
