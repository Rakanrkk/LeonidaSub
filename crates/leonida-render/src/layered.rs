//! Classic Win32 `UpdateLayeredWindow` renderer using a WARP software D3D11 GDI-compatible
//! offscreen texture and Direct2D 1.1, bypassing DirectComposition / DXGI SwapChainForComposition
//! / DWM MPO and avoiding hardware GPU / DX12 frame-generation contention.

use crate::hdr::{DisplayColorInfo, DEFAULT_SDR_WHITE_NITS};
use crate::lyrics::panel_visible;
use crate::overhead::OverheadAnimator;
use crate::police::PoliceView;
use crate::text::TextEngine;
use anyhow::{Context, Result};
use leonida_core::config::{ChannelDisplayMode, LeonidaConfig};
use leonida_core::snapshot::HudSnapshot;
use windows::core::Interface;
use windows::Win32::Foundation::{COLORREF, D2DERR_RECREATE_TARGET, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap1, ID2D1Device, ID2D1DeviceContext, ID2D1Factory1,
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_GDI_COMPATIBLE,
    D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_FACTORY_TYPE_SINGLE_THREADED,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_UNKNOWN, D3D_DRIVER_TYPE_WARP,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11Texture2D, D3D11_BIND_RENDER_TARGET,
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_RESOURCE_MISC_GDI_COMPATIBLE, D3D11_SDK_VERSION,
    D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{
    IDXGIAdapter, IDXGIDevice, IDXGISurface1, DXGI_ERROR_DEVICE_HUNG, DXGI_ERROR_DEVICE_REMOVED,
    DXGI_ERROR_DEVICE_RESET, DXGI_ERROR_DRIVER_INTERNAL_ERROR,
};
use windows::Win32::Graphics::Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION, HDC};
use windows::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LayeredFrameKey {
    hwnd: isize,
    rect: (i32, i32, i32, i32),
    hud_hash: Option<u64>,
    lyrics_hash: Option<u64>,
    outline: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct LayeredFrameCache {
    last_frame_empty: bool,
    last_frame_key: Option<LayeredFrameKey>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LayeredFrameDecision {
    Skip,
    Render {
        key: Option<LayeredFrameKey>,
        is_empty: bool,
    },
}

impl LayeredFrameCache {
    fn invalidate(&mut self) {
        self.last_frame_empty = false;
        self.last_frame_key = None;
    }

    #[allow(clippy::too_many_arguments)]
    fn evaluate(
        &self,
        hwnd: isize,
        rect: RECT,
        hud_hash: Option<u64>,
        lyrics_hash: Option<u64>,
        has_lyrics: bool,
        has_overhead: bool,
        hud_animating: bool,
        outline: bool,
    ) -> LayeredFrameDecision {
        if has_overhead || hud_animating || (has_lyrics && lyrics_hash.is_none()) {
            return LayeredFrameDecision::Render {
                key: None,
                is_empty: false,
            };
        }
        let is_empty = hud_hash.is_none() && lyrics_hash.is_none() && !has_lyrics;
        let key = LayeredFrameKey {
            hwnd,
            rect: (rect.left, rect.top, rect.right, rect.bottom),
            hud_hash,
            lyrics_hash,
            outline,
        };
        if self.last_frame_key == Some(key) && (!is_empty || self.last_frame_empty) {
            return LayeredFrameDecision::Skip;
        }
        LayeredFrameDecision::Render {
            key: Some(key),
            is_empty,
        }
    }

    fn commit(&mut self, key: Option<LayeredFrameKey>, is_empty: bool) {
        self.last_frame_key = key;
        self.last_frame_empty = is_empty;
    }
}

struct DcGuard<'a> {
    surface: &'a IDXGISurface1,
    hdc: HDC,
}

impl<'a> DcGuard<'a> {
    unsafe fn acquire(surface: &'a IDXGISurface1) -> Result<Self> {
        let hdc = surface
            .GetDC(false)
            .context("IDXGISurface1::GetDC failed")?;
        Ok(Self { surface, hdc })
    }
}

impl Drop for DcGuard<'_> {
    fn drop(&mut self) {
        unsafe {
            let _ = self.surface.ReleaseDC(None);
        }
    }
}

pub struct LayeredRenderer {
    d3d_device: ID3D11Device,
    is_warp: bool,
    _d2d_factory: ID2D1Factory1,
    _d2d_device: ID2D1Device,
    d2d_ctx: ID2D1DeviceContext,
    _texture: ID3D11Texture2D,
    surface1: IDXGISurface1,
    target_bitmap: ID2D1Bitmap1,
    text_engine: TextEngine,
    overhead_anim: OverheadAnimator,
    frame_cache: LayeredFrameCache,
    display_info: DisplayColorInfo,
    os_sdr_white_nits: f32,
    width: u32,
    height: u32,
}

impl LayeredRenderer {
    pub fn new(rect: RECT, cfg: &LeonidaConfig) -> Result<Self> {
        let width = (rect.right - rect.left).max(1) as u32;
        let height = (rect.bottom - rect.top).max(1) as u32;

        // Always SDR BGRA8; Windows DWM maps UpdateLayeredWindow output to the desktop SDR white level.
        let display_info = DisplayColorInfo::sdr();
        let os_sdr_white_nits = DEFAULT_SDR_WHITE_NITS;

        let (d3d_device, is_warp) = create_layered_d3d_device(rect)?;

        let dxgi_device: IDXGIDevice = d3d_device.cast()?;
        let d2d_factory: ID2D1Factory1 =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
        let d2d_device = unsafe { d2d_factory.CreateDevice(&dxgi_device)? };
        let d2d_ctx = unsafe { d2d_device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)? };

        let (texture, surface1, target_bitmap) =
            unsafe { create_layered_target(&d3d_device, &d2d_ctx, width, height)? };

        let mut text_engine = TextEngine::new(
            cfg.render.native_font_path.as_deref(),
            cfg.render.native_font_family.as_deref(),
            cfg.render.ui_font_family.as_deref(),
        )?;
        text_engine.outline = cfg.render.outline;

        Ok(Self {
            d3d_device,
            is_warp,
            _d2d_factory: d2d_factory,
            _d2d_device: d2d_device,
            d2d_ctx,
            _texture: texture,
            surface1,
            target_bitmap,
            text_engine,
            overhead_anim: OverheadAnimator::default(),
            frame_cache: LayeredFrameCache::default(),
            display_info,
            os_sdr_white_nits,
            width,
            height,
        })
    }

    pub fn is_warp(&self) -> bool {
        self.is_warp
    }

    pub fn display_info(&self) -> DisplayColorInfo {
        self.display_info
    }

    pub fn os_sdr_white_nits(&self) -> f32 {
        self.os_sdr_white_nits
    }

    pub fn native_font_family(&self) -> &str {
        self.text_engine.native_family()
    }

    pub fn ui_font_family(&self) -> &str {
        self.text_engine.ui_family()
    }

    pub fn display_refresh_hz(&self, rect: RECT) -> u32 {
        crate::dcomp::query_display_refresh_hz(rect)
    }

    pub fn check_device_ok(&self) -> bool {
        unsafe { self.d3d_device.GetDeviceRemovedReason().is_ok() }
    }

    pub fn has_active_lyrics(&self, snapshot: &HudSnapshot, cfg: &LeonidaConfig) -> bool {
        snapshot.visible && panel_visible(&snapshot.lyrics, &cfg.music, cfg.render.opacity)
    }

    pub fn has_active_overhead(&self, snapshot: &HudSnapshot, cfg: &LeonidaConfig) -> bool {
        if !snapshot.visible
            || cfg.npc.display == ChannelDisplayMode::Off
            || cfg.render.opacity <= 0.01
        {
            return self.overhead_anim.has_any();
        }
        !snapshot.overhead_captions.is_empty() || self.overhead_anim.has_any()
    }

    pub fn has_active_hud_animations(&self, snapshot: &HudSnapshot, cfg: &LeonidaConfig) -> bool {
        if !snapshot.visible || cfg.render.opacity <= 0.01 {
            return false;
        }
        PoliceView::from_hud(snapshot, cfg).pulsing()
    }

    pub(crate) fn device_lost(err: &anyhow::Error) -> bool {
        err.chain().any(|cause| {
            cause
                .downcast_ref::<windows::core::Error>()
                .is_some_and(|e| {
                    matches!(
                        e.code(),
                        DXGI_ERROR_DEVICE_REMOVED
                            | DXGI_ERROR_DEVICE_RESET
                            | DXGI_ERROR_DEVICE_HUNG
                            | DXGI_ERROR_DRIVER_INTERNAL_ERROR
                            | D2DERR_RECREATE_TARGET
                    )
                })
        })
    }

    pub(crate) fn reset_animations(&mut self) {
        self.overhead_anim = OverheadAnimator::default();
        self.frame_cache.invalidate();
    }

    pub fn resize(&mut self, width: u32, height: u32) -> Result<()> {
        let width = width.max(1);
        let height = height.max(1);
        if self.width == width && self.height == height {
            return Ok(());
        }
        unsafe {
            self.d2d_ctx.SetTarget(None);
            let (texture, surface1, target_bitmap) =
                create_layered_target(&self.d3d_device, &self.d2d_ctx, width, height)?;
            self._texture = texture;
            self.surface1 = surface1;
            self.target_bitmap = target_bitmap;
        }
        self.width = width;
        self.height = height;
        self.frame_cache.invalidate();
        Ok(())
    }

    pub fn render_frame(
        &mut self,
        hwnd: HWND,
        rect: RECT,
        snapshot: &HudSnapshot,
        cfg: &LeonidaConfig,
        dt_sec: f32,
        elapsed_sec: f32,
    ) -> Result<bool> {
        let width = (rect.right - rect.left).max(1) as u32;
        let height = (rect.bottom - rect.top).max(1) as u32;
        if width != self.width || height != self.height {
            self.resize(width, height)?;
        }

        let hud_hash = crate::inline::compute_hud_content_hash(snapshot, cfg);
        let lyrics_hash = crate::dcomp::lyrics_content_hash(snapshot, cfg);
        let has_lyrics = self.has_active_lyrics(snapshot, cfg);
        let has_overhead = self.has_active_overhead(snapshot, cfg);
        let hud_animating = self.has_active_hud_animations(snapshot, cfg);
        let (next_key, next_empty) = match self.frame_cache.evaluate(
            hwnd.0 as isize,
            rect,
            hud_hash,
            lyrics_hash,
            has_lyrics,
            has_overhead,
            hud_animating,
            cfg.render.outline,
        ) {
            LayeredFrameDecision::Skip => return Ok(true),
            LayeredFrameDecision::Render { key, is_empty } => (key, is_empty),
        };
        self.frame_cache.invalidate();

        self.text_engine.outline = cfg.render.outline;

        let w = self.width as f32;
        let h = self.height as f32;
        let opacity = cfg.render.opacity.clamp(0.0, 1.0);
        let ui_scale = cfg.render.ui_scale.clamp(0.5, 2.5);

        unsafe {
            self.d2d_ctx.SetTarget(&self.target_bitmap);
            self.d2d_ctx.BeginDraw();
            self.d2d_ctx.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));

            let draw_result = (|| -> Result<()> {
                if snapshot.settings.is_some() || snapshot.layout_cursor.is_some() {
                    crate::dcomp::draw_lyrics_inline(
                        &self.d2d_ctx,
                        &self.text_engine,
                        &self.display_info,
                        snapshot,
                        cfg,
                        w,
                        h,
                    )?;
                    crate::dcomp::draw_overhead_inline(
                        &self.d2d_ctx,
                        &self.text_engine,
                        &self.display_info,
                        &mut self.overhead_anim,
                        snapshot,
                        cfg,
                        w,
                        h,
                        dt_sec,
                    )?;
                    crate::dcomp::draw_hud_layers(
                        &self.d2d_ctx,
                        &self.text_engine,
                        &self.display_info,
                        snapshot,
                        cfg,
                        w,
                        h,
                        elapsed_sec,
                    )?;
                } else {
                    crate::dcomp::draw_hud_layers(
                        &self.d2d_ctx,
                        &self.text_engine,
                        &self.display_info,
                        snapshot,
                        cfg,
                        w,
                        h,
                        elapsed_sec,
                    )?;
                    crate::dcomp::draw_lyrics_inline(
                        &self.d2d_ctx,
                        &self.text_engine,
                        &self.display_info,
                        snapshot,
                        cfg,
                        w,
                        h,
                    )?;
                    crate::dcomp::draw_overhead_inline(
                        &self.d2d_ctx,
                        &self.text_engine,
                        &self.display_info,
                        &mut self.overhead_anim,
                        snapshot,
                        cfg,
                        w,
                        h,
                        dt_sec,
                    )?;
                }

                if snapshot.visible && opacity > 0.01 {
                    if let Some(probe) = snapshot.probe_status.as_deref() {
                        crate::dcomp::draw_probe_status_line(
                            &self.d2d_ctx,
                            &self.text_engine,
                            &self.display_info,
                            probe,
                            w,
                            h,
                            ui_scale,
                            opacity,
                        )?;
                    }
                }
                Ok(())
            })();

            let end_res = self.d2d_ctx.EndDraw(None, None);
            draw_result?;
            end_res.context("Direct2D EndDraw failed in layered renderer")?;

            let guard = DcGuard::acquire(&self.surface1)?;
            let pt_dst = POINT {
                x: rect.left,
                y: rect.top,
            };
            let size = SIZE {
                cx: self.width as i32,
                cy: self.height as i32,
            };
            let pt_src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            UpdateLayeredWindow(
                hwnd,
                None,
                Some(&pt_dst),
                Some(&size),
                guard.hdc,
                Some(&pt_src),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
            .context("UpdateLayeredWindow failed")?;
        }

        self.frame_cache.commit(next_key, next_empty);
        Ok(true)
    }
}

fn create_layered_d3d_device(rect: RECT) -> Result<(ID3D11Device, bool)> {
    unsafe {
        // Prefer WARP software rasterization so the layered fallback never touches DXGI factories
        // or contends with the hardware GPU running DX12 + DLSS Frame Generation.
        let mut device: Option<ID3D11Device> = None;
        if D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_WARP,
            None,
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            None,
        )
        .is_ok()
        {
            if let Some(dev) = device {
                return Ok((dev, true));
            }
        }

        // Fall back to hardware only if WARP is unavailable on an unusual system.
        let selected =
            crate::dcomp::select_adapter_for_rect(rect).and_then(|a| a.cast::<IDXGIAdapter>().ok());
        device = None;
        let mut created = if let Some(adapter) = selected.as_ref() {
            D3D11CreateDevice(
                adapter,
                D3D_DRIVER_TYPE_UNKNOWN,
                None,
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )
        } else {
            Err(windows::core::Error::empty())
        };
        if created.is_err() {
            device = None;
            created = D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                None,
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            );
        }
        created.context("D3D11CreateDevice failed for layered renderer")?;
        let dev = device.context("D3D11CreateDevice returned null device")?;
        Ok((dev, false))
    }
}

unsafe fn create_layered_target(
    d3d_device: &ID3D11Device,
    d2d_ctx: &ID2D1DeviceContext,
    width: u32,
    height: u32,
) -> Result<(ID3D11Texture2D, IDXGISurface1, ID2D1Bitmap1)> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: width,
        Height: height,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
        CPUAccessFlags: 0,
        MiscFlags: D3D11_RESOURCE_MISC_GDI_COMPATIBLE.0 as u32,
    };
    let mut texture: Option<ID3D11Texture2D> = None;
    d3d_device
        .CreateTexture2D(&desc, None, Some(&mut texture))
        .context("CreateTexture2D(GDI_COMPATIBLE) failed")?;
    let texture = texture.context("CreateTexture2D returned null texture")?;
    let surface1: IDXGISurface1 = texture.cast()?;

    let props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET
            | D2D1_BITMAP_OPTIONS_GDI_COMPATIBLE
            | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
        ..Default::default()
    };
    let bitmap = d2d_ctx
        .CreateBitmapFromDxgiSurface(&surface1, Some(&props))
        .context("CreateBitmapFromDxgiSurface failed for layered target")?;
    d2d_ctx.SetTarget(&bitmap);
    Ok((texture, surface1, bitmap))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_rect() -> RECT {
        RECT {
            left: 0,
            top: 0,
            right: 320,
            bottom: 180,
        }
    }

    #[test]
    fn layered_device_prefers_warp_and_supports_d2d_gdi_surface() {
        let rect = test_rect();
        let (device, is_warp) =
            create_layered_d3d_device(rect).expect("WARP D3D11 device creation should succeed");
        assert!(is_warp, "layered renderer must prefer WARP software device");

        let dxgi_device: IDXGIDevice = device.cast().expect("IDXGIDevice cast should succeed");
        let adapter = unsafe { dxgi_device.GetAdapter() }.expect("GetAdapter should succeed");
        let desc = unsafe { adapter.GetDesc() }.expect("adapter GetDesc should succeed");
        let name = String::from_utf16_lossy(
            &desc.Description[..desc
                .Description
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(desc.Description.len())],
        );
        assert!(
            name.contains("Basic Render Driver") || name.contains("WARP"),
            "expected WARP software adapter, got {name:?}"
        );

        let d2d_factory: ID2D1Factory1 =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }
                .expect("D2D1CreateFactory should succeed");
        let d2d_device = unsafe { d2d_factory.CreateDevice(&dxgi_device) }
            .expect("D2D1 CreateDevice on WARP should succeed");
        let d2d_ctx = unsafe { d2d_device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE) }
            .expect("D2D1 CreateDeviceContext on WARP should succeed");
        let (_tex, surface1, bitmap) =
            unsafe { create_layered_target(&device, &d2d_ctx, 320, 180) }
                .expect("GDI-compatible BGRA8 target on WARP should succeed");

        unsafe {
            d2d_ctx.SetTarget(&bitmap);
            d2d_ctx.BeginDraw();
            d2d_ctx.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));
            d2d_ctx
                .EndDraw(None, None)
                .expect("D2D1 EndDraw on WARP should succeed");
            let guard = DcGuard::acquire(&surface1).expect("IDXGISurface1::GetDC on WARP failed");
            assert!(!guard.hdc.is_invalid());
        }
    }

    #[test]
    fn layered_renderer_initializes_with_warp_and_sdr_display_info() {
        let cfg = LeonidaConfig::default();
        let renderer =
            LayeredRenderer::new(test_rect(), &cfg).expect("LayeredRenderer::new should succeed");
        assert!(renderer.is_warp());
        assert_eq!(renderer.display_info(), DisplayColorInfo::sdr());
        assert_eq!(renderer.os_sdr_white_nits(), DEFAULT_SDR_WHITE_NITS);
        assert!(renderer.check_device_ok());
    }

    #[test]
    fn frame_cache_skips_redundant_empty_and_static_blits() {
        let rect = test_rect();
        let moved_rect = RECT {
            left: 10,
            top: 20,
            right: 330,
            bottom: 200,
        };
        let mut cache = LayeredFrameCache::default();

        // First empty frame must render once to clear the layered surface.
        let d1 = cache.evaluate(1, rect, None, None, false, false, false, true);
        let LayeredFrameDecision::Render { key, is_empty } = d1 else {
            panic!("first empty frame should render");
        };
        assert!(is_empty);
        cache.commit(key, is_empty);

        // Consecutive identical empty frame must skip GDI blit.
        assert_eq!(
            cache.evaluate(1, rect, None, None, false, false, false, true),
            LayeredFrameDecision::Skip
        );

        // Moving rect while empty invalidates and renders once.
        let d2 = cache.evaluate(1, moved_rect, None, None, false, false, false, true);
        assert!(matches!(
            d2,
            LayeredFrameDecision::Render { is_empty: true, .. }
        ));

        // Static non-empty frame renders once, then skips while unchanged.
        let d3 = cache.evaluate(1, rect, Some(42), Some(99), true, false, false, true);
        let LayeredFrameDecision::Render { key, is_empty } = d3 else {
            panic!("new static content should render");
        };
        assert!(!is_empty);
        cache.commit(key, is_empty);

        assert_eq!(
            cache.evaluate(1, rect, Some(42), Some(99), true, false, false, true),
            LayeredFrameDecision::Skip
        );

        // Content or outline change invalidates.
        assert!(matches!(
            cache.evaluate(1, rect, Some(43), Some(99), true, false, false, true),
            LayeredFrameDecision::Render {
                is_empty: false,
                ..
            }
        ));
        assert!(matches!(
            cache.evaluate(1, rect, Some(42), Some(99), true, false, false, false),
            LayeredFrameDecision::Render {
                is_empty: false,
                ..
            }
        ));

        // Active overhead or pulsing HUD animation never skips and clears cache key.
        let d4 = cache.evaluate(1, rect, Some(42), None, false, true, false, true);
        assert_eq!(
            d4,
            LayeredFrameDecision::Render {
                key: None,
                is_empty: false
            }
        );
        let d5 = cache.evaluate(1, rect, Some(42), None, false, false, true, true);
        assert_eq!(
            d5,
            LayeredFrameDecision::Render {
                key: None,
                is_empty: false
            }
        );

        // Unhashable active lyrics never skips.
        let d6 = cache.evaluate(1, rect, None, None, true, false, false, true);
        assert_eq!(
            d6,
            LayeredFrameDecision::Render {
                key: None,
                is_empty: false
            }
        );

        // Explicit invalidation (e.g. after resize) forces next frame to render.
        cache.invalidate();
        assert!(matches!(
            cache.evaluate(1, rect, Some(42), Some(99), true, false, false, true),
            LayeredFrameDecision::Render {
                is_empty: false,
                ..
            }
        ));
    }
}
