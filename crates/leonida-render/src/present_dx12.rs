//! Per-present D3D11On12 + Direct2D overhead caption renderer driven by ViceHook `presentRegister`.

use crate::hdr::{
    query_os_sdr_white_level_nits, resolve_paper_white_nits, DisplayColorInfo,
    DEFAULT_SDR_WHITE_NITS,
};
use crate::overhead::{
    compute_overhead_font_px, place_hud_overhead, select_overhead_lines, OverheadAnimator,
    OverheadBoxInput, OverheadLayout, MAX_DISTANCE_SCALE,
};
use crate::text::{outline_color, TextEngine};
use anyhow::{Context, Result};
use core::ffi::c_void;
use leonida_core::config::{ChannelDisplayMode, HdrWhiteLevelMode, LeonidaConfig};
use leonida_core::i18n::Locale;
use leonida_core::snapshot::{HudSnapshot, OverheadCaption};
use leonida_vicehook::abi::VhPresentInfo;
use parking_lot::{Mutex, RwLock};
use std::mem::ManuallyDrop;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use windows::core::{w, IUnknown, Interface};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::LUID;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_IGNORE, D2D1_PIXEL_FORMAT};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap1, ID2D1Device, ID2D1DeviceContext, ID2D1Factory1,
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_FACTORY_TYPE_MULTI_THREADED,
};
use windows::Win32::Graphics::Direct3D11::{
    ID3D11Device, ID3D11DeviceContext, ID3D11Resource, D3D11_BIND_RENDER_TARGET,
    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
};
use windows::Win32::Graphics::Direct3D11on12::{
    D3D11On12CreateDevice, ID3D11On12Device, D3D11_RESOURCE_FLAGS,
};
use windows::Win32::Graphics::Direct3D12::D3D12_RESOURCE_STATE_PRESENT;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT, DXGI_FORMAT_R16G16B16A16_FLOAT};
use windows::Win32::Graphics::Dxgi::{IDXGIDevice, IDXGISurface};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;

const MAX_OVERHEAD_BOX_W_CAP: f32 = 1024.0;

pub fn is_dlss_fg_active() -> bool {
    unsafe {
        GetModuleHandleW(w!("sl.dlss_g.dll")).is_ok_and(|h| !h.is_invalid())
            || GetModuleHandleW(w!("nvngx_dlssg.dll")).is_ok_and(|h| !h.is_invalid())
    }
}

type FontKey = (Option<PathBuf>, Option<String>, Option<String>);

fn font_key_from_config(cfg: &LeonidaConfig) -> FontKey {
    (
        cfg.render.native_font_path.clone(),
        cfg.render.native_font_family.clone(),
        cfg.render.ui_font_family.clone(),
    )
}

pub(crate) fn display_color_for_dxgi_format(
    format: u32,
    white_mode: HdrWhiteLevelMode,
    os_sdr_white_nits: f32,
) -> DisplayColorInfo {
    if format == DXGI_FORMAT_R16G16B16A16_FLOAT.0 as u32 {
        let nits = resolve_paper_white_nits(white_mode, os_sdr_white_nits);
        DisplayColorInfo::hdr(nits)
    } else {
        DisplayColorInfo::sdr()
    }
}

struct Dx12OverheadDevice {
    device_ptr: usize,
    queue_ptr: usize,
    width: u32,
    height: u32,
    format: u32,
    _d3d11_device: ID3D11Device,
    d3d11_ctx: ID3D11DeviceContext,
    d3d11on12: ID3D11On12Device,
    _d2d_factory: ID2D1Factory1,
    _d2d_device: ID2D1Device,
    d2d_ctx: ID2D1DeviceContext,
    text: TextEngine,
    font_key: FontKey,
    os_sdr_white_nits: f32,
    animator: OverheadAnimator,
    last_present: Instant,
}

impl Dx12OverheadDevice {
    unsafe fn new(info: &VhPresentInfo, cfg: &LeonidaConfig) -> Result<Self> {
        let dev_borrowed = ManuallyDrop::new(IUnknown::from_raw(info.device));
        let queue_borrowed = ManuallyDrop::new(IUnknown::from_raw(info.command_queue));
        let queue_owned: IUnknown = (*queue_borrowed).clone();

        let mut d3d11_device: Option<ID3D11Device> = None;
        let mut d3d11_ctx: Option<ID3D11DeviceContext> = None;
        D3D11On12CreateDevice(
            &*dev_borrowed,
            D3D11_CREATE_DEVICE_BGRA_SUPPORT.0,
            None,
            Some(&[Some(queue_owned)]),
            0,
            Some(&mut d3d11_device),
            Some(&mut d3d11_ctx),
            None,
        )
        .context("D3D11On12CreateDevice failed")?;

        let d3d11_device = d3d11_device.context("D3D11On12 device was null")?;
        let d3d11_ctx = d3d11_ctx.context("D3D11On12 context was null")?;
        let d3d11on12: ID3D11On12Device = d3d11_device
            .cast()
            .context("ID3D11On12Device cast failed")?;
        let dxgi_device: IDXGIDevice = d3d11_device.cast().context("IDXGIDevice cast failed")?;

        let d2d_factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, None)
            .context("D2D1CreateFactory failed")?;
        let d2d_device = d2d_factory
            .CreateDevice(&dxgi_device)
            .context("ID2D1Factory1::CreateDevice failed")?;
        let d2d_ctx = d2d_device
            .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
            .context("ID2D1Device::CreateDeviceContext failed")?;

        let mut text = TextEngine::new(
            cfg.render.native_font_path.as_deref(),
            cfg.render.native_font_family.as_deref(),
            cfg.render.ui_font_family.as_deref(),
        )?;
        text.outline = cfg.render.outline;

        let os_sdr_white_nits =
            query_os_sdr_white_level_nits(LUID::default()).unwrap_or(DEFAULT_SDR_WHITE_NITS);

        Ok(Self {
            device_ptr: info.device as usize,
            queue_ptr: info.command_queue as usize,
            width: info.width,
            height: info.height,
            format: info.format,
            _d3d11_device: d3d11_device,
            d3d11_ctx,
            d3d11on12,
            _d2d_factory: d2d_factory,
            _d2d_device: d2d_device,
            d2d_ctx,
            text,
            font_key: font_key_from_config(cfg),
            os_sdr_white_nits,
            animator: OverheadAnimator::default(),
            last_present: Instant::now(),
        })
    }

    fn update_dimensions(&mut self, width: u32, height: u32, format: u32) {
        self.width = width;
        self.height = height;
        self.format = format;
    }

    fn sync_fonts(&mut self, cfg: &LeonidaConfig) {
        let key = font_key_from_config(cfg);
        if key != self.font_key {
            if let Ok(mut text) = TextEngine::new(
                cfg.render.native_font_path.as_deref(),
                cfg.render.native_font_family.as_deref(),
                cfg.render.ui_font_family.as_deref(),
            ) {
                text.outline = cfg.render.outline;
                self.text = text;
                self.font_key = key;
            }
        }
        self.text.outline = cfg.render.outline;
    }

    /// Wrap the current back buffer ephemerally so no COM reference is retained across
    /// `Present` calls (retaining wrapped buffers would break `IDXGISwapChain::ResizeBuffers`).
    unsafe fn wrap_back_buffer(
        &self,
        back_buffer: *mut c_void,
        format: u32,
    ) -> Result<(ID3D11Resource, IDXGISurface, ID2D1Bitmap1)> {
        let res_borrowed = ManuallyDrop::new(IUnknown::from_raw(back_buffer));
        let flags = D3D11_RESOURCE_FLAGS {
            BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
            MiscFlags: 0,
            CPUAccessFlags: 0,
            StructureByteStride: 0,
        };
        let mut wrapped_res: Option<ID3D11Resource> = None;
        self.d3d11on12
            .CreateWrappedResource(
                &*res_borrowed,
                &flags,
                D3D12_RESOURCE_STATE_PRESENT,
                D3D12_RESOURCE_STATE_PRESENT,
                &mut wrapped_res,
            )
            .context("CreateWrappedResource failed")?;
        let wrapped_res = wrapped_res.context("CreateWrappedResource returned null")?;
        let dxgi_surface: IDXGISurface = wrapped_res
            .cast()
            .context("ID3D11Resource -> IDXGISurface cast failed")?;
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT(format as i32),
                alphaMode: D2D1_ALPHA_MODE_IGNORE,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            colorContext: ManuallyDrop::new(None),
        };
        let target_bmp = self
            .d2d_ctx
            .CreateBitmapFromDxgiSurface(&dxgi_surface, Some(&props))
            .context("CreateBitmapFromDxgiSurface(present) failed")?;
        Ok((wrapped_res, dxgi_surface, target_bmp))
    }

    fn draw_on_back_buffer(
        &mut self,
        back_buffer: *mut c_void,
        resolved: &[OverheadCaption],
        snap: &HudSnapshot,
        cfg: &LeonidaConfig,
    ) -> Result<()> {
        if resolved.is_empty() {
            return Ok(());
        }
        let (wrapped_res, dxgi_surface, target_bmp) =
            unsafe { self.wrap_back_buffer(back_buffer, self.format)? };
        let display = display_color_for_dxgi_format(
            self.format,
            cfg.render.hdr_white_level,
            self.os_sdr_white_nits,
        );
        let w = self.width as f32;
        let h = self.height as f32;

        unsafe {
            self.d3d11on12
                .AcquireWrappedResources(&[Some(wrapped_res.clone())]);
            self.d2d_ctx.SetTarget(&target_bmp);
            self.d2d_ctx.BeginDraw();
        }
        let draw_res = draw_resolved_overhead(
            &self.d2d_ctx,
            &self.text,
            &display,
            resolved,
            snap,
            cfg,
            w,
            h,
        );
        let end_res = unsafe {
            self.d2d_ctx.SetTransform(&Matrix3x2::identity());
            self.d2d_ctx.EndDraw(None, None)
        };
        unsafe {
            self.d2d_ctx.SetTarget(None);
            self.d3d11on12
                .ReleaseWrappedResources(&[Some(wrapped_res.clone())]);
            self.d3d11_ctx.Flush();
        }
        drop(target_bmp);
        drop(dxgi_surface);
        drop(wrapped_res);
        unsafe {
            self.d3d11_ctx.Flush();
        }
        draw_res?;
        end_res.context("D2D EndDraw(present) failed")?;
        Ok(())
    }
}

impl Drop for Dx12OverheadDevice {
    fn drop(&mut self) {
        unsafe {
            self.d2d_ctx.SetTarget(None);
            self.d3d11_ctx.Flush();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_resolved_overhead(
    ctx: &ID2D1DeviceContext,
    text: &TextEngine,
    display: &DisplayColorInfo,
    resolved: &[OverheadCaption],
    snap: &HudSnapshot,
    cfg: &LeonidaConfig,
    width: f32,
    height: f32,
) -> Result<()> {
    if width <= 0.0 || height <= 0.0 || resolved.is_empty() {
        return Ok(());
    }
    let global_opacity = cfg.render.opacity.clamp(0.0, 1.0);
    let ui_scale = cfg.render.ui_scale.clamp(0.5, 2.5);
    let hud_scale = (width / 1920.0).min(height / 1080.0) * ui_scale;
    let pad_px = (12.0 * hud_scale).ceil().max(8.0);
    let max_box_w = (460.0 * hud_scale)
        .min(width * 0.36)
        .min(MAX_OVERHEAD_BOX_W_CAP - 2.0 * pad_px)
        .max(1.0);

    let sub_locale = Locale::resolve(&cfg.general.language, "en");
    let limit = cfg.npc.max_simultaneous.max(1);

    struct PreparedOverhead {
        entity_id: u32,
        alpha: f32,
        target_scale: f32,
        layout: OverheadLayout,
    }

    let mut prepared = Vec::with_capacity(limit.min(resolved.len()));
    let mut box_inputs = Vec::with_capacity(limit.min(resolved.len()));

    for cap in resolved {
        if prepared.len() >= limit {
            break;
        }
        let alpha = (cap.alpha * global_opacity).clamp(0.0, 1.0);
        if alpha <= 0.01 {
            continue;
        }
        let lines = select_overhead_lines(&cap.source, &cap.translated, cfg.npc.display);
        if lines.0.is_empty() {
            continue;
        }

        let font_px = compute_overhead_font_px(
            width,
            height,
            ui_scale,
            snap.native_subtitle_size,
            &cfg.npc,
            1.0,
        )
        .round()
        .max(12.0);
        let target_scale = cap.distance_scale.clamp(0.60, MAX_DISTANCE_SCALE);
        let layout = OverheadLayout::new(
            text,
            lines,
            font_px,
            max_box_w,
            height,
            hud_scale,
            MAX_DISTANCE_SCALE,
            sub_locale,
        )?;

        box_inputs.push(OverheadBoxInput {
            entity_id: cap.entity_id,
            anchor_x: cap.screen_x * width,
            anchor_y: cap.screen_y * height,
            width: layout.width * target_scale,
            height: layout.height * target_scale,
            distance_m: cap.distance_m,
        });
        prepared.push(PreparedOverhead {
            entity_id: cap.entity_id,
            alpha,
            target_scale,
            layout,
        });
    }

    if prepared.is_empty() {
        return Ok(());
    }

    let placed = place_hud_overhead(&box_inputs, width, height, 10.0 * hud_scale, snap, cfg);
    let mut prev_transform = Matrix3x2::identity();
    unsafe {
        ctx.GetTransform(&mut prev_transform);
    }

    for p_box in &placed {
        let Some(item) = prepared.iter().find(|p| p.entity_id == p_box.entity_id) else {
            continue;
        };
        let pivot_x = p_box.rect.x + p_box.rect.w * 0.5;
        let pivot_y = p_box.rect.y + p_box.rect.h;
        let draw_x = pivot_x - max_box_w * 0.5;
        let draw_y = pivot_y - item.layout.height;
        let s = item.target_scale;
        let scale_mat = Matrix3x2 {
            M11: s,
            M12: 0.0,
            M21: 0.0,
            M22: s,
            M31: pivot_x * (1.0 - s),
            M32: pivot_y * (1.0 - s),
        };
        unsafe {
            ctx.SetTransform(&(scale_mat * prev_transform));
        }

        let outline_r = (item.layout.font_px * 0.065).clamp(1.2, 2.4);
        let shadow_y = (item.layout.font_px * 0.08).clamp(1.2, 2.8);
        let _ = text.draw_outlined_layout(
            ctx,
            &item.layout.primary,
            draw_x,
            draw_y,
            display.hex(0xFAFAFA, item.alpha),
            outline_color(display, 0.92 * item.alpha),
            outline_r,
            shadow_y,
        );
        if let Some(ref sl) = item.layout.secondary {
            let _ = text.draw_outlined_layout(
                ctx,
                sl,
                draw_x,
                draw_y + item.layout.secondary_y,
                display.hex(0xE2E2E6, 0.90 * item.alpha),
                outline_color(display, 0.86 * item.alpha),
                (outline_r * 0.85).max(1.0),
                shadow_y * 0.75,
            );
        }
    }

    unsafe {
        ctx.SetTransform(&prev_transform);
    }
    Ok(())
}

pub struct InFlightGuard<'a> {
    gate: &'a PresentCallbackGate,
}

impl Drop for InFlightGuard<'_> {
    fn drop(&mut self) {
        self.gate.in_flight.fetch_sub(1, Ordering::Release);
    }
}

#[derive(Default)]
pub struct PresentCallbackGate {
    closed: AtomicBool,
    in_flight: AtomicUsize,
}

impl PresentCallbackGate {
    pub const fn new() -> Self {
        Self {
            closed: AtomicBool::new(false),
            in_flight: AtomicUsize::new(0),
        }
    }

    pub fn try_enter(&self) -> Option<InFlightGuard<'_>> {
        if self.closed.load(Ordering::Acquire) {
            return None;
        }
        self.in_flight.fetch_add(1, Ordering::SeqCst);
        if self.closed.load(Ordering::SeqCst) {
            self.in_flight.fetch_sub(1, Ordering::Release);
            return None;
        }
        Some(InFlightGuard { gate: self })
    }

    pub fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
    }

    pub fn reopen(&self) {
        if self.in_flight.load(Ordering::Acquire) == 0 {
            self.closed.store(false, Ordering::Release);
        }
    }

    pub fn close_and_drain(&self, timeout: Duration) -> bool {
        self.closed.store(true, Ordering::SeqCst);
        if self.in_flight.load(Ordering::SeqCst) == 0 {
            return true;
        }
        let deadline = Instant::now() + timeout;
        let mut spins = 0u32;
        loop {
            if self.in_flight.load(Ordering::SeqCst) == 0 {
                return true;
            }
            if Instant::now() >= deadline {
                return self.in_flight.load(Ordering::SeqCst) == 0;
            }
            if spins < 64 {
                std::hint::spin_loop();
                spins += 1;
            } else if spins < 80 {
                std::thread::yield_now();
                spins += 1;
            } else {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }
}

static PRESENT_CALLBACK_GATE: PresentCallbackGate = PresentCallbackGate::new();
static ACTIVE_OVERHEAD: AtomicPtr<Dx12PresentOverhead> = AtomicPtr::new(std::ptr::null_mut());

pub fn activate_present_overhead(ptr: *mut Dx12PresentOverhead) {
    ACTIVE_OVERHEAD.store(ptr, Ordering::Release);
    PRESENT_CALLBACK_GATE.reopen();
}

pub fn close_present_gate() {
    ACTIVE_OVERHEAD.store(std::ptr::null_mut(), Ordering::SeqCst);
    PRESENT_CALLBACK_GATE.close();
}

pub fn drain_present_gate(timeout: Duration) -> bool {
    close_present_gate();
    PRESENT_CALLBACK_GATE.close_and_drain(timeout)
}

pub struct Dx12PresentOverhead {
    state: RwLock<(HudSnapshot, LeonidaConfig)>,
    active: AtomicBool,
    failed: AtomicBool,
    device: Mutex<Option<Dx12OverheadDevice>>,
}

impl Dx12PresentOverhead {
    pub fn new(snap: HudSnapshot, cfg: LeonidaConfig) -> Self {
        Self {
            state: RwLock::new((snap, cfg)),
            active: AtomicBool::new(false),
            failed: AtomicBool::new(false),
            device: Mutex::new(None),
        }
    }

    pub fn update(&self, snap: HudSnapshot, cfg: LeonidaConfig) {
        *self.state.write() = (snap, cfg);
    }

    #[inline]
    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::Acquire) && !self.failed.load(Ordering::Acquire)
    }

    #[inline]
    pub fn has_failed(&self) -> bool {
        self.failed.load(Ordering::Acquire)
    }

    pub fn on_present(&self, info: &VhPresentInfo) {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.on_present_inner(info);
        }));
    }

    fn on_present_inner(&self, info: &VhPresentInfo) {
        if self.failed.load(Ordering::Acquire) {
            return;
        }
        if info.size < size_of::<VhPresentInfo>() as u32
            || info.device.is_null()
            || info.command_queue.is_null()
            || info.back_buffer.is_null()
            || info.width < 16
            || info.height < 16
        {
            return;
        }

        let Some(mut dev_guard) = self.device.try_lock() else {
            return;
        };

        let (snap, cfg) = {
            let Some(state_guard) = self.state.try_read() else {
                return;
            };
            let (ref s, ref c) = *state_guard;
            let want_incoming = s.visible
                && c.npc.display != ChannelDisplayMode::Off
                && c.render.opacity > 0.01
                && !s.overhead_captions.is_empty();
            let has_anim = dev_guard.as_ref().is_some_and(|d| d.animator.has_any());
            if !want_incoming && !has_anim {
                return;
            }
            (s.clone(), c.clone())
        };

        let dev_ptr = info.device as usize;
        let queue_ptr = info.command_queue as usize;
        if dev_guard
            .as_ref()
            .is_some_and(|d| d.device_ptr != dev_ptr || d.queue_ptr != queue_ptr)
        {
            *dev_guard = None;
        }
        if dev_guard.is_none() {
            match unsafe { Dx12OverheadDevice::new(info, &cfg) } {
                Ok(dev) => *dev_guard = Some(dev),
                Err(_) => {
                    self.active.store(false, Ordering::Release);
                    self.failed.store(true, Ordering::Release);
                    return;
                }
            }
        }

        let Some(dev) = dev_guard.as_mut() else {
            return;
        };
        dev.update_dimensions(info.width, info.height, info.format);
        dev.sync_fonts(&cfg);

        let now = Instant::now();
        let dt_sec = now
            .saturating_duration_since(dev.last_present)
            .as_secs_f32()
            .clamp(0.001, 0.25);
        dev.last_present = now;

        let incoming = if snap.visible
            && cfg.npc.display != ChannelDisplayMode::Off
            && cfg.render.opacity > 0.01
        {
            snap.overhead_captions.as_slice()
        } else {
            &[]
        };
        dev.animator.step_at(incoming, &cfg.npc, dt_sec, now);
        if !dev.animator.has_any() {
            return;
        }

        let resolved = dev.animator.resolved_captions();
        match dev.draw_on_back_buffer(info.back_buffer, &resolved, &snap, &cfg) {
            Ok(()) => self.active.store(true, Ordering::Release),
            Err(_) => {
                self.active.store(false, Ordering::Release);
                self.failed.store(true, Ordering::Release);
            }
        }
    }
}

/// C ABI trampoline for `ViceHook::present_register`.
///
/// # Safety
/// `ctx` must be a valid pointer to the currently active `Dx12PresentOverhead` registered via
/// `activate_present_overhead`, or the static gate / pointer check will safely skip dereferencing.
pub unsafe extern "C" fn present_callback(info: *const VhPresentInfo, ctx: *mut c_void) {
    let Some(_guard) = PRESENT_CALLBACK_GATE.try_enter() else {
        return;
    };
    if info.is_null()
        || ctx.is_null()
        || ACTIVE_OVERHEAD.load(Ordering::Acquire) != ctx.cast::<Dx12PresentOverhead>()
    {
        return;
    }
    let overhead = &*(ctx as *const Dx12PresentOverhead);
    overhead.on_present(&*info);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::offset_of;
    use windows::Win32::Graphics::Dxgi::Common::{
        DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R10G10B10A2_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM,
    };

    #[test]
    fn vh_present_info_abi_layout_matches_vicehook() {
        assert_eq!(size_of::<VhPresentInfo>(), 72);
        assert_eq!(offset_of!(VhPresentInfo, size), 0x00);
        assert_eq!(offset_of!(VhPresentInfo, swapchain), 0x08);
        assert_eq!(offset_of!(VhPresentInfo, command_queue), 0x10);
        assert_eq!(offset_of!(VhPresentInfo, device), 0x18);
        assert_eq!(offset_of!(VhPresentInfo, command_list), 0x20);
        assert_eq!(offset_of!(VhPresentInfo, back_buffer), 0x28);
        assert_eq!(offset_of!(VhPresentInfo, rtv), 0x30);
        assert_eq!(offset_of!(VhPresentInfo, width), 0x38);
        assert_eq!(offset_of!(VhPresentInfo, height), 0x3C);
        assert_eq!(offset_of!(VhPresentInfo, format), 0x40);
    }

    #[test]
    fn dxgi_format_selects_hdr_for_fp16_and_sdr_for_standard_formats() {
        let fp16_auto = display_color_for_dxgi_format(
            DXGI_FORMAT_R16G16B16A16_FLOAT.0 as u32,
            HdrWhiteLevelMode::Auto,
            240.0,
        );
        assert!(fp16_auto.is_hdr);
        assert_eq!(fp16_auto.swapchain_format, DXGI_FORMAT_R16G16B16A16_FLOAT);
        assert!((fp16_auto.paper_white_nits - 240.0).abs() < 1e-4);

        let fp16_fixed = display_color_for_dxgi_format(
            DXGI_FORMAT_R16G16B16A16_FLOAT.0 as u32,
            HdrWhiteLevelMode::FixedNits(400.0),
            240.0,
        );
        assert!(fp16_fixed.is_hdr);
        assert!((fp16_fixed.white_scale - 5.0).abs() < 1e-4);

        for fmt in [
            DXGI_FORMAT_B8G8R8A8_UNORM,
            DXGI_FORMAT_R8G8B8A8_UNORM,
            DXGI_FORMAT_R10G10B10A2_UNORM,
        ] {
            let sdr = display_color_for_dxgi_format(
                fmt.0 as u32,
                HdrWhiteLevelMode::FixedNits(500.0),
                240.0,
            );
            assert!(!sdr.is_hdr);
            assert!((sdr.white_scale - 1.0).abs() < 1e-6);
        }
    }

    #[test]
    fn present_callback_gate_rejects_after_close() {
        let gate = PresentCallbackGate::new();
        {
            let guard = gate.try_enter();
            assert!(guard.is_some());
        }
        assert!(gate.close_and_drain(Duration::from_millis(50)));
        assert!(gate.try_enter().is_none());
    }

    #[test]
    fn present_callback_gate_waits_for_concurrent_in_flight() {
        use std::sync::{Arc, Barrier};

        let gate = Arc::new(PresentCallbackGate::new());
        let entered = Arc::new(Barrier::new(2));
        let worker_gate = Arc::clone(&gate);
        let worker_entered = Arc::clone(&entered);

        let handle = std::thread::spawn(move || {
            let guard = worker_gate.try_enter().expect("gate should be open");
            worker_entered.wait();
            std::thread::sleep(Duration::from_millis(30));
            drop(guard);
            assert!(worker_gate.try_enter().is_none());
        });

        entered.wait();
        assert!(gate.close_and_drain(Duration::from_millis(500)));
        handle.join().unwrap();
    }

    #[test]
    fn present_callback_gate_times_out_when_guard_held() {
        let gate = PresentCallbackGate::new();
        let guard = gate.try_enter().expect("gate should be open");
        assert!(!gate.close_and_drain(Duration::from_millis(15)));
        assert!(gate.try_enter().is_none());
        drop(guard);
        assert!(gate.close_and_drain(Duration::from_millis(15)));
    }

    #[test]
    fn dlss_fg_detection_is_false_without_streamline_modules() {
        assert!(!is_dlss_fg_active());
    }

    #[test]
    fn present_callback_skips_when_gate_closed_or_ctx_mismatched() {
        let mut info: VhPresentInfo = unsafe { std::mem::zeroed() };
        info.size = size_of::<VhPresentInfo>() as u32;
        info.width = 1920;
        info.height = 1080;
        let bogus_ctx = std::ptr::without_provenance_mut::<c_void>(0xDEAD_BEEF);

        close_present_gate();
        unsafe { present_callback(&info, bogus_ctx) };

        let other_ptr = std::ptr::without_provenance_mut::<Dx12PresentOverhead>(0x1000);
        activate_present_overhead(other_ptr);
        unsafe { present_callback(&info, bogus_ctx) };

        assert!(drain_present_gate(Duration::from_millis(50)));
    }
}
