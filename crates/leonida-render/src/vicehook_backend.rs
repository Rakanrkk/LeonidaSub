use crate::hdr::DisplayColorInfo;
use crate::lyrics::{
    draw_contrast_veil, draw_lyrics_header, header_visible, panel_visible, select_lyric_lines,
    LyricMeasureInput, LyricsWindow,
};
use crate::overhead::{
    compute_overhead_font_px, select_overhead_lines, solve_overhead_layout, OverheadAnimator,
    OverheadBoxInput, OverheadLayout, MAX_DISTANCE_SCALE,
};
use crate::police::PoliceView;
use crate::text::{has_cjk, outline_color, TextAlign, TextEngine};
use anyhow::{Context, Result};
use leonida_core::config::{LeonidaConfig, OverlayAnchor, RenderBackend};
use leonida_core::snapshot::{HudSnapshot, LyricsPanelState};
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use windows::core::{s, w, Interface};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1DeviceContext, ID2D1Factory, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapCacheOnDemand, WICBitmapLockRead, WICRect,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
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
        RenderBackend::Dcomp => {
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
        RenderBackend::Auto => unreachable!(),
    }
    chain
}

pub trait VicehookTextureOps: Send {
    fn create_texture_from_pixels(&mut self, bgra: &[u32], width: i32, height: i32) -> Option<i32>;
    fn set_texture_pixels(&mut self, texture: i32, bgra: &[u32], width: i32, height: i32) -> bool;
    fn release_texture(&mut self, texture: i32);
    fn draw_image(&mut self, texture: i32, x: f32, y: f32, w: f32, h: f32, opacity: f32);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SlotKey {
    RadioCaption,
    PoliceCaption,
    PoliceCard,
    PoliceBanner,
    LyricsPanel,
    SettingsPanel,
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
    sw: f32,
    sh: f32,
    opacity: f32,
) -> Result<()> {
    let alpha = (panel.alpha * opacity).clamp(0.0, 1.0);
    if alpha <= 0.01 {
        return Ok(());
    }
    let music = &cfg.music;
    let show_header = header_visible(panel, music);
    let window = LyricsWindow::new(panel, music.max_visible_lines.max(1));
    let has_lines = !window.lines.is_empty();
    let top = (sh * 0.26).ceil();
    let bottom = (sh * 0.69).floor();
    let room = (bottom - top).max(1.0);
    let header_pad = if show_header { 104.0 } else { 24.0 };
    let footer_pad = 24.0;
    let desired = (sw / 1920.0).min(sh / 1080.0) * cfg.render.ui_scale.clamp(0.5, 2.5);
    let hud_scale = desired.min(room / (header_pad + 260.0 + footer_pad));
    let pad_x = (8.0 * hud_scale).ceil();
    let max_panel_w = (sw * 0.33) - 2.0 * pad_x;
    let panel_w = (music.width_px.max(280.0) * hud_scale)
        .min(max_panel_w)
        .max(1.0);
    let margin =
        (music.right_margin_px * hud_scale).clamp(pad_x, (sw * 0.33 - panel_w - pad_x).max(pad_x));
    let panel_x = sw - margin - panel_w;
    let header_h = if show_header {
        (header_pad * hud_scale).max(2.0 * 8.0 * 2.4 + 27.0 * hud_scale)
    } else {
        header_pad * hud_scale
    };
    let lyrics_y = (sh * 0.32)
        .min(bottom - (260.0 + footer_pad) * hud_scale)
        .max(top + header_h);
    let lyrics_h = if has_lines {
        (sh * 0.34)
            .max(260.0 * hud_scale)
            .min(bottom - lyrics_y - footer_pad * hud_scale)
            .max(1.0)
    } else {
        0.0
    };
    let veil_rect = D2D_RECT_F {
        left: (panel_x - 36.0 * hud_scale).max(0.0),
        top: (lyrics_y - header_h).max(top),
        right: sw,
        bottom: (lyrics_y + lyrics_h + footer_pad * hud_scale).min(bottom),
    };
    draw_contrast_veil(ctx, display, veil_rect, alpha)?;
    if show_header {
        draw_lyrics_header(
            ctx,
            text,
            display,
            &panel.track_title,
            &panel.artist,
            panel_x,
            lyrics_y,
            panel_w,
            hud_scale,
            alpha,
        )?;
    }
    if has_lines {
        let active_px = 28.0 * hud_scale;
        let inactive_px = 22.0 * hud_scale;
        let sub_px = 18.0 * hud_scale;
        let mut prepared = Vec::with_capacity(window.lines.len());
        let mut measured = Vec::with_capacity(window.lines.len());
        for line in window.lines {
            let (primary, secondary) =
                select_lyric_lines(&line.source, &line.translated, music.display, true);
            if primary.trim().is_empty() {
                continue;
            }
            let is_active = window.active == Some(line.index);
            let main_px = if is_active { active_px } else { inactive_px };
            let family = if has_cjk(primary) {
                text.ui_family()
            } else {
                text.english_family()
            };
            let fmt = text.create_format(
                family,
                main_px,
                if is_active {
                    TextEngine::weight_semibold()
                } else {
                    TextEngine::weight_normal()
                },
                false,
                TextAlign::Right,
                true,
                false,
            )?;
            let main_layout = text.create_layout(primary, &fmt, panel_w, lyrics_h)?;
            let (_, mh) = TextEngine::measure_layout(&main_layout);
            let sub_layout = if let Some(sec) = secondary {
                let sfamily = if has_cjk(sec) {
                    text.ui_family()
                } else {
                    text.english_family()
                };
                let sfmt = text.create_format(
                    sfamily,
                    sub_px,
                    TextEngine::weight_normal(),
                    false,
                    TextAlign::Right,
                    true,
                    false,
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
    }
    Ok(())
}

fn hash_str(h: &mut std::collections::hash_map::DefaultHasher, s: &str) {
    s.hash(h);
    0u8.hash(h);
}

pub struct VicehookRenderer<O: VicehookTextureOps> {
    ops: O,
    wic: IWICImagingFactory,
    d2d: ID2D1Factory,
    text: TextEngine,
    display: DisplayColorInfo,
    slots: HashMap<SlotKey, TextureSlot>,
    overhead_animator: OverheadAnimator,
    width: u32,
    height: u32,
}

impl<O: VicehookTextureOps> VicehookRenderer<O> {
    pub fn new(ops: O, width: u32, height: u32, cfg: &LeonidaConfig) -> Result<Self> {
        let wic: IWICImagingFactory =
            unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
                .context("CoCreateInstance(WICImagingFactory) failed")?;
        let d2d: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }
                .context("D2D1CreateFactory failed")?;
        let text = TextEngine::new(
            cfg.render
                .native_font_path
                .as_deref()
                .map(std::path::Path::new),
            cfg.render.native_font_family.as_deref(),
            cfg.render.ui_font_family.as_deref(),
        )?;
        Ok(Self {
            ops,
            wic,
            d2d,
            text,
            display: DisplayColorInfo::sdr(),
            slots: HashMap::new(),
            overhead_animator: OverheadAnimator::default(),
            width: width.max(1),
            height: height.max(1),
        })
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
            let mut pixels = vec![0u32; (w as usize) * (h as usize)];
            for row in 0..(h as usize) {
                let src =
                    std::slice::from_raw_parts(ptr.add(row * stride).cast::<u32>(), w as usize);
                pixels[row * (w as usize)..(row + 1) * (w as usize)].copy_from_slice(src);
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
        if let Some(slot) = self.slots.get_mut(&key) {
            if slot.width == w
                && slot.height == h
                && self
                    .ops
                    .set_texture_pixels(slot.texture_id, &pixels, w as i32, h as i32)
            {
                slot.content_hash = content_hash;
                return Ok(Some((slot.texture_id, w, h)));
            }
            self.ops.release_texture(slot.texture_id);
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

    fn release_inactive(&mut self, active: &HashSet<SlotKey>) {
        let stale: Vec<SlotKey> = self
            .slots
            .keys()
            .copied()
            .filter(|k| !active.contains(k))
            .collect();
        for key in stale {
            if let Some(slot) = self.slots.remove(&key) {
                self.ops.release_texture(slot.texture_id);
            }
        }
    }

    pub fn render_frame(
        &mut self,
        snap: &HudSnapshot,
        cfg: &LeonidaConfig,
        dt_sec: f32,
    ) -> Result<()> {
        let mut active = HashSet::new();
        let sw = self.width as f32;
        let sh = self.height as f32;
        let hud_scale = (sw / 1920.0).min(sh / 1080.0) * cfg.render.ui_scale;
        let opacity = cfg.render.opacity.clamp(0.0, 1.0);

        if snap.visible && cfg.npc.display != leonida_core::config::ChannelDisplayMode::Off {
            self.overhead_animator
                .step(&snap.overhead_captions, &cfg.npc, dt_sec);
            let resolved = self.overhead_animator.resolved_captions();
            let max_box_w = (320.0 * hud_scale).clamp(160.0, sw * 0.42);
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
                let font_px = compute_overhead_font_px(
                    sw,
                    sh,
                    cfg.render.ui_scale,
                    snap.native_subtitle_size,
                    &cfg.npc,
                    cap.distance_scale.min(MAX_DISTANCE_SCALE),
                );
                let layout = OverheadLayout::new(
                    &self.text,
                    lines,
                    font_px,
                    max_box_w,
                    sh,
                    hud_scale,
                    MAX_DISTANCE_SCALE,
                )?;
                inputs.push(OverheadBoxInput {
                    entity_id: cap.entity_id,
                    anchor_x: cap.screen_x * sw,
                    anchor_y: cap.screen_y * sh,
                    width: layout.width,
                    height: layout.height,
                    distance_m: cap.distance_m,
                });
                layouts.push((cap, alpha, layout));
            }
            let placed = solve_overhead_layout(&inputs, sw, sh, 10.0 * hud_scale);
            for p_box in placed {
                let Some((cap, alpha, layout)) = layouts
                    .iter()
                    .find(|(c, _, _)| c.entity_id == p_box.entity_id)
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
                (layout.font_px.round() as u32).hash(&mut hasher);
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
                    let nx = (p_box.rect.x - pad as f32) / sw;
                    let ny = (p_box.rect.y - pad as f32) / sh;
                    self.ops
                        .draw_image(tex_id, nx, ny, tw as f32 / sw, th as f32 / sh, *alpha);
                }
            }
        } else {
            self.overhead_animator.step(&[], &cfg.npc, dt_sec);
        }

        if let Some(ref view) = snap.settings {
            let key = SlotKey::SettingsPanel;
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            view.page.hash(&mut hasher);
            view.selected.hash(&mut hasher);
            view.capturing.hash(&mut hasher);
            view.notice.hash(&mut hasher);
            for row in &view.rows {
                hash_str(&mut hasher, row.label);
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
                let res = crate::settings::draw(ctx, text, &display, view, sw, sh);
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

        if snap.visible && panel_visible(&snap.lyrics, &cfg.music, opacity) {
            let key = SlotKey::LyricsPanel;
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            hash_str(&mut hasher, &snap.lyrics.station_name);
            hash_str(&mut hasher, &snap.lyrics.track_title);
            hash_str(&mut hasher, &snap.lyrics.artist);
            snap.lyrics.active_index.hash(&mut hasher);
            (cfg.music.display as u8).hash(&mut hasher);
            cfg.music.show_header_card.hash(&mut hasher);
            cfg.music.max_visible_lines.hash(&mut hasher);
            cfg.music.width_px.to_bits().hash(&mut hasher);
            cfg.music.right_margin_px.to_bits().hash(&mut hasher);
            cfg.render.ui_scale.to_bits().hash(&mut hasher);
            snap.lyrics.alpha.to_bits().hash(&mut hasher);
            opacity.to_bits().hash(&mut hasher);
            for line in &snap.lyrics.lines {
                line.index.hash(&mut hasher);
                hash_str(&mut hasher, &line.source);
                hash_str(&mut hasher, &line.translated);
                ((line.progress * 20.0) as u32).hash(&mut hasher);
            }
            let hash = hasher.finish();
            let pad = 16.0 * (sw / 1920.0).min(sh / 1080.0).max(1.0);
            let (rx, ry, rw, rh) = clamp_subrect(
                sw,
                sh,
                sw * 0.67 - pad,
                sh * 0.26 - pad,
                sw,
                sh * 0.69 + pad,
            );
            let display = self.display;
            let text_ptr: *const TextEngine = &self.text;
            if let Some((tex_id, tw, th)) = self.sync_slot(key, hash, rw, rh, |ctx| {
                let text = unsafe { &*text_ptr };
                unsafe {
                    ctx.SetTransform(&Matrix3x2::translation(-(rx as f32), -(ry as f32)));
                }
                let res =
                    draw_lyrics_panel(ctx, text, &display, &snap.lyrics, cfg, sw, sh, opacity);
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

        let police_view = PoliceView::from_hud(snap, cfg);
        let (has_card, has_banner, has_caption) = police_view.layers();
        if snap.visible && (has_card || has_banner) {
            let key = SlotKey::PoliceCard;
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            police_view.hash(&mut hasher);
            let hash = hasher.finish();
            let anchor = police_view.anchor();
            let right = matches!(
                anchor,
                OverlayAnchor::TopRight | OverlayAnchor::BottomRight | OverlayAnchor::BelowWanted
            );
            let pad = 16.0 * (sw / 1920.0).min(sh / 1080.0).max(1.0);
            let (left, right_x) = if right {
                (sw * 0.67 - pad, sw)
            } else {
                (0.0, sw * 0.33 + pad)
            };
            let top = sh * if right { 0.26 } else { 0.155 } - pad;
            let bottom =
                sh * if anchor == OverlayAnchor::AboveMinimap {
                    0.655
                } else {
                    0.69
                } + pad;
            let (rx, ry, rw, rh) = clamp_subrect(sw, sh, left, top, right_x, bottom);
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
                    0.0,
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

        if snap.visible && (snap.radio_caption.visible || has_caption) {
            let key = SlotKey::RadioCaption;
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            snap.radio_caption.visible.hash(&mut hasher);
            hash_str(&mut hasher, &snap.radio_caption.source);
            hash_str(&mut hasher, &snap.radio_caption.translated);
            has_caption.hash(&mut hasher);
            hash_str(&mut hasher, &snap.police.caption_source);
            hash_str(&mut hasher, &snap.police.caption_translated);
            let hash = hasher.finish();
            let px = sh / 1080.0;
            let pad = 16.0 * (sw / 1920.0).min(px).max(1.0);
            let top = if snap.radio_caption.visible {
                sh * 0.70 - pad
            } else {
                sh - 69.0 * px - pad
            };
            let bottom = if has_caption {
                sh
            } else {
                (sh * 942.0 / 1080.0).floor() + pad
            };
            let (rx, ry, rw, rh) =
                clamp_subrect(sw, sh, sw * 0.21 - pad, top, sw * 0.79 + pad, bottom);
            let display = self.display;
            let text_ptr: *const TextEngine = &self.text;
            if let Some((tex_id, tw, th)) = self.sync_slot(key, hash, rw, rh, |ctx| {
                let text = unsafe { &*text_ptr };
                unsafe {
                    ctx.SetTransform(&Matrix3x2::translation(-(rx as f32), -(ry as f32)));
                }
                let broadcasts = crate::radio::Broadcasts {
                    ctx,
                    text,
                    display: &display,
                    width: sw,
                    height: sh,
                    ui_scale: cfg.render.ui_scale,
                    native_size: snap.native_subtitle_size,
                    cfg: &cfg.radio,
                };
                let res = broadcasts
                    .radio(&snap.radio_caption, opacity)
                    .and_then(|()| {
                        broadcasts.dispatch(&police_view, cfg.police.caption_bottom_margin_px)
                    });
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

impl<O: VicehookTextureOps> Drop for VicehookRenderer<O> {
    fn drop(&mut self) {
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
        let cfg = LeonidaConfig::default();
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
        assert!(renderer.ops().creates == 1);
        assert!(renderer.ops().last_nonzero_pixels > 0);
        assert!(lw < 1000 && lh < 600, "lyrics slot too large: {lw}x{lh}");

        snap.settings = Some(PanelView {
            page: 0,
            tabs: ["Channels", "Style", "Dispatch", "Advanced", "Keys"],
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
        assert!(
            sw_dim < 800 && sh_dim < 600,
            "settings slot too large: {sw_dim}x{sh_dim}"
        );

        snap.police.visible = true;
        snap.police.card_alpha = 1.0;
        snap.police.visual_state = PoliceVisualState::VisualConfirmed;
        snap.police.visual_headline = "Target sighted".into();
        snap.police.location_text = Some("Ocean Beach".into());
        let t2 = std::time::Instant::now();
        renderer.render_frame(&snap, &cfg, 0.016)?;
        let police_ms = t2.elapsed().as_secs_f64() * 1000.0;
        let (pw, ph) = renderer.ops().last_dims;
        assert!(pw < 1000 && ph < 700, "police slot too large: {pw}x{ph}");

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
        assert!(rw < 1300 && rh < 500, "radio slot too large: {rw}x{rh}");

        eprintln!(
            "compact slot timings (ms): lyrics={lyrics_ms:.2} ({lw}x{lh}), settings={settings_ms:.2} ({sw_dim}x{sh_dim}), police={police_ms:.2} ({pw}x{ph}), radio={radio_ms:.2} ({rw}x{rh})"
        );
        Ok(())
    }
}
