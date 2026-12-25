//! HDR10 scRGB / SDR display detection and color-space math.

use leonida_core::config::HdrWhiteLevelMode;
use windows::core::Interface;
use windows::Win32::Devices::Display::{
    DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QueryDisplayConfig,
    DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL, DISPLAYCONFIG_DEVICE_INFO_HEADER,
    DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SDR_WHITE_LEVEL,
    QDC_ONLY_ACTIVE_PATHS,
};
use windows::Win32::Foundation::{ERROR_SUCCESS, LUID, RECT};
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709, DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020,
    DXGI_COLOR_SPACE_TYPE, DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT,
};
use windows::Win32::Graphics::Dxgi::{IDXGIFactory2, IDXGIOutput6};

/// Standard scRGB reference white in nits (1.0 in linear scRGB == 80 nits).
pub const SCRGB_REFERENCE_WHITE_NITS: f32 = 80.0;
/// Fallback SDR paper white in nits when Windows SDR white level query is unavailable.
pub const DEFAULT_SDR_WHITE_NITS: f32 = 240.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DisplayColorInfo {
    pub is_hdr: bool,
    pub display_is_hdr: bool,
    pub swapchain_format: DXGI_FORMAT,
    pub color_space: DXGI_COLOR_SPACE_TYPE,
    pub paper_white_nits: f32,
    pub white_scale: f32,
}

impl DisplayColorInfo {
    pub fn sdr() -> Self {
        Self {
            is_hdr: false,
            display_is_hdr: false,
            swapchain_format: DXGI_FORMAT_B8G8R8A8_UNORM,
            color_space: DXGI_COLOR_SPACE_TYPE(0),
            paper_white_nits: 80.0,
            white_scale: 1.0,
        }
    }

    pub fn hdr(paper_white_nits: f32) -> Self {
        let clamped = paper_white_nits.clamp(80.0, 1000.0);
        Self {
            is_hdr: true,
            display_is_hdr: true,
            swapchain_format: DXGI_FORMAT_R16G16B16A16_FLOAT,
            color_space: DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709,
            paper_white_nits: clamped,
            white_scale: compute_white_scale(clamped),
        }
    }

    /// Convert an sRGB RGBA color (0.0..=1.0, straight alpha) into the target render color space.
    ///
    /// - In SDR mode: returns sRGB values directly (D2D handles straight alpha on premultiplied target).
    /// - In HDR10 scRGB mode: linearizes sRGB RGB channels and scales by `paper_white_nits / 80.0`.
    ///   Alpha remains in [0.0, 1.0] so Direct2D's premultiplied blending produces exact HDR luminance.
    #[inline]
    pub fn color(&self, r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
        let a = a.clamp(0.0, 1.0);
        // Never apply scRGB linear white scaling to a BGRA8 swap chain.
        if self.is_hdr && self.swapchain_format == DXGI_FORMAT_R16G16B16A16_FLOAT {
            D2D1_COLOR_F {
                r: srgb_to_linear(r) * self.white_scale,
                g: srgb_to_linear(g) * self.white_scale,
                b: srgb_to_linear(b) * self.white_scale,
                a,
            }
        } else {
            D2D1_COLOR_F {
                r: r.clamp(0.0, 1.0),
                g: g.clamp(0.0, 1.0),
                b: b.clamp(0.0, 1.0),
                a,
            }
        }
    }

    /// Convert a 0xRRGGBB hex color + alpha (0.0..=1.0) into target render color space.
    #[inline]
    pub fn hex(&self, rgb: u32, a: f32) -> D2D1_COLOR_F {
        let r = ((rgb >> 16) & 0xFF) as f32 / 255.0;
        let g = ((rgb >> 8) & 0xFF) as f32 / 255.0;
        let b = (rgb & 0xFF) as f32 / 255.0;
        self.color(r, g, b, a)
    }

    /// Update paper white nits at runtime (e.g. config hot-reload or preview hotkey).
    /// Strictly preserves BGRA8 SDR mode so hot-reloading `FixedNits` never overexposes a BGRA8 target.
    pub fn with_white_mode(&self, mode: HdrWhiteLevelMode, os_sdr_white_nits: f32) -> Self {
        if !self.is_hdr || self.swapchain_format != DXGI_FORMAT_R16G16B16A16_FLOAT {
            return *self;
        }
        let nits = resolve_paper_white_nits(mode, os_sdr_white_nits);
        Self::hdr(nits)
    }
}

/// Exact IEC 61966-2-1 sRGB to linear light transfer function.
#[inline]
pub fn srgb_to_linear(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Compute scRGB white scale factor from paper white in nits.
#[inline]
pub fn compute_white_scale(paper_white_nits: f32) -> f32 {
    paper_white_nits.clamp(80.0, 1000.0) / SCRGB_REFERENCE_WHITE_NITS
}

/// Resolve effective paper white in nits from `HdrWhiteLevelMode` and OS SDR white level.
#[inline]
pub fn resolve_paper_white_nits(mode: HdrWhiteLevelMode, os_sdr_white_nits: f32) -> f32 {
    match mode {
        HdrWhiteLevelMode::Auto => os_sdr_white_nits.clamp(80.0, 1000.0),
        HdrWhiteLevelMode::FixedNits(nits) => nits.clamp(80.0, 1000.0),
    }
}

/// Detect whether the display overlapping `target_rect` is running in HDR10 (ST.2084 / BT.2020),
/// and query the Windows SDR white level slider for that monitor.
pub fn detect_display_color_info(
    factory: &IDXGIFactory2,
    target_rect: RECT,
    white_mode: HdrWhiteLevelMode,
    force_sdr: bool,
) -> (DisplayColorInfo, f32) {
    let mut best_overlap: i64 = -1;
    let mut best_is_hdr = false;
    let mut best_adapter_luid = LUID::default();

    let mut adapter_idx = 0u32;
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(adapter_idx) } {
        adapter_idx += 1;
        let adapter_desc = match unsafe { adapter.GetDesc1() } {
            Ok(d) => d,
            Err(_) => continue,
        };

        let mut output_idx = 0u32;
        while let Ok(output) = unsafe { adapter.EnumOutputs(output_idx) } {
            output_idx += 1;
            if let Ok(output6) = output.cast::<IDXGIOutput6>() {
                if let Ok(desc1) = unsafe { output6.GetDesc1() } {
                    let area = rect_overlap_area(target_rect, desc1.DesktopCoordinates);
                    let is_hdr = desc1.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020;
                    if area > best_overlap || (area == best_overlap && is_hdr && !best_is_hdr) {
                        best_overlap = area;
                        best_is_hdr = is_hdr;
                        best_adapter_luid = adapter_desc.AdapterLuid;
                    }
                }
            }
        }
    }

    let os_sdr_white_nits =
        query_os_sdr_white_level_nits(best_adapter_luid).unwrap_or(DEFAULT_SDR_WHITE_NITS);

    if !force_sdr && best_is_hdr {
        let paper_white = resolve_paper_white_nits(white_mode, os_sdr_white_nits);
        (DisplayColorInfo::hdr(paper_white), os_sdr_white_nits)
    } else {
        let mut sdr = DisplayColorInfo::sdr();
        sdr.display_is_hdr = best_is_hdr;
        (sdr, os_sdr_white_nits)
    }
}

fn rect_overlap_area(a: RECT, b: RECT) -> i64 {
    let left = a.left.max(b.left);
    let right = a.right.min(b.right);
    let top = a.top.max(b.top);
    let bottom = a.bottom.min(b.bottom);
    if right > left && bottom > top {
        (right - left) as i64 * (bottom - top) as i64
    } else {
        0
    }
}

/// Query Windows DisplayConfig SDR white level in nits (`SDRWhiteLevel / 1000.0 * 80.0`).
pub fn query_os_sdr_white_level_nits(preferred_adapter: LUID) -> Option<f32> {
    let mut path_count = 0u32;
    let mut mode_count = 0u32;
    let status = unsafe {
        GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count)
    };
    if status != ERROR_SUCCESS || path_count == 0 {
        return None;
    }

    let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
    let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
    let status = unsafe {
        QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut path_count,
            paths.as_mut_ptr(),
            &mut mode_count,
            modes.as_mut_ptr(),
            None,
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }

    let mut fallback: Option<f32> = None;
    for path in &paths[..path_count as usize] {
        let mut sdr_info = DISPLAYCONFIG_SDR_WHITE_LEVEL {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL,
                size: std::mem::size_of::<DISPLAYCONFIG_SDR_WHITE_LEVEL>() as u32,
                adapterId: path.targetInfo.adapterId,
                id: path.targetInfo.id,
            },
            SDRWhiteLevel: 0,
        };
        let rc = unsafe { DisplayConfigGetDeviceInfo(&mut sdr_info.header) };
        if rc == 0 && sdr_info.SDRWhiteLevel > 0 {
            // Windows encodes SDRWhiteLevel in 1/1000ths of 80 nits (e.g. 3000 => 240 nits).
            let nits = (sdr_info.SDRWhiteLevel as f32 / 1000.0) * SCRGB_REFERENCE_WHITE_NITS;
            if path.targetInfo.adapterId.LowPart == preferred_adapter.LowPart
                && path.targetInfo.adapterId.HighPart == preferred_adapter.HighPart
            {
                return Some(nits);
            }
            if fallback.is_none() {
                fallback = Some(nits);
            }
        }
    }
    fallback
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srgb_linearization_endpoints_and_midpoint() {
        assert!((srgb_to_linear(0.0) - 0.0).abs() < 1e-6);
        assert!((srgb_to_linear(1.0) - 1.0).abs() < 1e-6);
        // 0.5 sRGB is approximately 0.214041 linear
        assert!((srgb_to_linear(0.5) - 0.214041).abs() < 1e-4);
        // Low-end linear segment
        assert!((srgb_to_linear(0.03) - (0.03 / 12.92)).abs() < 1e-6);
    }

    #[test]
    fn hdr_white_scale_matches_renodx_500_nits() {
        let info = DisplayColorInfo::hdr(500.0);
        assert!(info.is_hdr);
        assert!((info.white_scale - 6.25).abs() < 1e-6);

        let white = info.hex(0xFFFFFF, 0.8);
        assert!((white.r - 6.25).abs() < 1e-5);
        assert!((white.g - 6.25).abs() < 1e-5);
        assert!((white.b - 6.25).abs() < 1e-5);
        // Alpha is preserved for D2D premultiplied compositing
        assert!((white.a - 0.8).abs() < 1e-6);
    }

    #[test]
    fn sdr_color_passes_through_without_scaling() {
        let info = DisplayColorInfo::sdr();
        assert!(!info.is_hdr);
        let c = info.hex(0x808080, 0.6);
        assert!((c.r - (128.0 / 255.0)).abs() < 1e-5);
        assert!((c.a - 0.6).abs() < 1e-6);
    }

    #[test]
    fn resolve_white_level_modes() {
        assert!((resolve_paper_white_nits(HdrWhiteLevelMode::Auto, 240.0) - 240.0).abs() < 1e-6);
        assert!(
            (resolve_paper_white_nits(HdrWhiteLevelMode::FixedNits(500.0), 240.0) - 500.0).abs()
                < 1e-6
        );
        // Clamping guard
        assert!(
            (resolve_paper_white_nits(HdrWhiteLevelMode::FixedNits(20.0), 240.0) - 80.0).abs()
                < 1e-6
        );
    }

    #[test]
    fn bgra8_never_applies_hdr_white_scale_on_config_switch() {
        let sdr = DisplayColorInfo::sdr();
        let after_fixed = sdr.with_white_mode(HdrWhiteLevelMode::FixedNits(500.0), 240.0);
        assert!(!after_fixed.is_hdr);
        assert_eq!(after_fixed.swapchain_format, DXGI_FORMAT_B8G8R8A8_UNORM);
        assert!((after_fixed.white_scale - 1.0).abs() < 1e-6);
        let white = after_fixed.hex(0xFFFFFF, 1.0);
        assert!((white.r - 1.0).abs() < 1e-6);

        // FP16 scRGB target updates white_scale cleanly on hot-reload
        let hdr = DisplayColorInfo::hdr(240.0);
        let hdr_500 = hdr.with_white_mode(HdrWhiteLevelMode::FixedNits(500.0), 240.0);
        assert!(hdr_500.is_hdr);
        assert!((hdr_500.white_scale - 6.25).abs() < 1e-6);
        let hdr_auto = hdr_500.with_white_mode(HdrWhiteLevelMode::Auto, 320.0);
        assert!((hdr_auto.white_scale - 4.0).abs() < 1e-6);
    }
}
