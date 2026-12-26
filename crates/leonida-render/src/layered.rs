//! Classic Win32 `UpdateLayeredWindow` renderer using D3D11 GDI-compatible offscreen texture
//! and Direct2D 1.1, bypassing DirectComposition / DXGI SwapChainForComposition / DWM MPO.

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
    _d2d_factory: ID2D1Factory1,
    _d2d_device: ID2D1Device,
    d2d_ctx: ID2D1DeviceContext,
    _texture: ID3D11Texture2D,
    surface1: IDXGISurface1,
    target_bitmap: ID2D1Bitmap1,
    text_engine: TextEngine,
    overhead_anim: OverheadAnimator,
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

        let d3d_device = unsafe {
            let selected = crate::dcomp::select_adapter_for_rect(rect)
                .and_then(|a| a.cast::<IDXGIAdapter>().ok());
            let mut device: Option<ID3D11Device> = None;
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
            if created.is_err() {
                device = None;
                created = D3D11CreateDevice(
                    None,
                    D3D_DRIVER_TYPE_WARP,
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
            device.context("D3D11CreateDevice returned null device")?
        };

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
            _d2d_factory: d2d_factory,
            _d2d_device: d2d_device,
            d2d_ctx,
            _texture: texture,
            surface1,
            target_bitmap,
            text_engine,
            overhead_anim: OverheadAnimator::default(),
            display_info,
            os_sdr_white_nits,
            width,
            height,
        })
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

        Ok(true)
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
