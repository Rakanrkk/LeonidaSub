//! DXGI adapter selection and monitor refresh-rate queries.

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIAdapter1, IDXGIFactory2};

pub(crate) fn select_adapter_for_rect(rect: RECT) -> Option<IDXGIAdapter1> {
    let factory: IDXGIFactory2 = unsafe { CreateDXGIFactory1() }.ok()?;
    let mut best_adapter: Option<IDXGIAdapter1> = None;
    let mut best_area: i64 = 0;

    let mut adapter_idx = 0u32;
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(adapter_idx) } {
        adapter_idx += 1;
        let mut output_idx = 0u32;
        while let Ok(output) = unsafe { adapter.EnumOutputs(output_idx) } {
            output_idx += 1;
            if let Ok(desc) = unsafe { output.GetDesc() } {
                let coords = desc.DesktopCoordinates;
                let ox = (rect.right.min(coords.right) - rect.left.max(coords.left)).max(0) as i64;
                let oy = (rect.bottom.min(coords.bottom) - rect.top.max(coords.top)).max(0) as i64;
                let area = ox * oy;
                if area > best_area {
                    best_area = area;
                    best_adapter = Some(adapter.clone());
                }
            }
        }
    }
    best_adapter
}

pub(crate) fn query_display_refresh_hz(rect: RECT) -> u32 {
    use windows::Win32::Graphics::Gdi::{
        EnumDisplaySettingsW, GetMonitorInfoW, MonitorFromRect, DEVMODEW, ENUM_CURRENT_SETTINGS,
        MONITORINFOEXW, MONITOR_DEFAULTTONEAREST,
    };
    unsafe {
        let monitor = MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(monitor, &mut info.monitorInfo).as_bool() {
            let mut mode = DEVMODEW {
                dmSize: std::mem::size_of::<DEVMODEW>() as u16,
                ..Default::default()
            };
            if EnumDisplaySettingsW(
                windows::core::PCWSTR(info.szDevice.as_ptr()),
                ENUM_CURRENT_SETTINGS,
                &mut mode,
            )
            .as_bool()
                && mode.dmDisplayFrequency >= 30
            {
                return mode.dmDisplayFrequency.clamp(60, 240);
            }
        }
    }
    60
}
