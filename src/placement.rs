//! Persist the main window's normal client size and desktop position.

use crate::settings;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::{
        GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, MONITORINFO,
        MonitorFromPoint,
    },
    UI::{
        HiDpi::AdjustWindowRectExForDpi,
        WindowsAndMessaging::{
            GWL_EXSTYLE, GWL_STYLE, GetWindowLongW, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos,
        },
    },
};
use winit::{
    dpi::{LogicalSize, PhysicalSize},
    event_loop::ActiveEventLoop,
    platform::windows::MonitorHandleExtWindows,
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};

pub const DEFAULT: [u32; 2] = [1120, 760];
const MINIMUM: [u32; 2] = [900, 620];
const FILE: &str = "window.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Placement {
    // Virtual desktop coordinates are physical and can be negative. Client size is in DIPs.
    position: [i32; 2],
    client_size: [u32; 2],
}

pub fn load() -> Option<Placement> {
    let bytes = std::fs::read(settings::directory().join(FILE)).ok()?;
    let placement: Placement = serde_json::from_slice(&bytes).ok()?;
    placement
        .client_size
        .into_iter()
        .all(|side| side > 0)
        .then_some(placement)
}

pub fn save(placement: Placement) -> Result<()> {
    if load() != Some(placement) {
        settings::write_json(&settings::directory().join(FILE), &placement)?;
    }
    Ok(())
}

pub fn read(window: &Window) -> Option<Placement> {
    if window.is_visible() == Some(false)
        || window.is_minimized() == Some(true)
        || window.is_maximized()
    {
        return None;
    }
    let position = window.outer_position().ok()?;
    let scale = window.scale_factor();
    let size = window.inner_size().to_logical::<u32>(scale);
    let caption = POINT {
        x: position.x.saturating_add((48. * scale).round() as i32),
        y: position.y.saturating_add((18. * scale).round() as i32),
    };
    // SAFETY: MonitorFromPoint takes a point by value in the virtual desktop.
    let work = work_area(unsafe { MonitorFromPoint(caption, MONITOR_DEFAULTTONULL) })?;
    if !(work.left..work.right).contains(&caption.x)
        || !(work.top..work.bottom).contains(&caption.y)
    {
        return None;
    }
    (size.width > 0 && size.height > 0).then_some(Placement {
        position: position.into(),
        client_size: size.into(),
    })
}

pub fn restore(window: &Window, event_loop: &ActiveEventLoop, saved: Option<Placement>) {
    let Ok(handle) = window.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return;
    };
    let hwnd: HWND = handle.hwnd.get() as _;
    let target = saved.and_then(|placement| {
        let [x, y] = placement.position;
        // SAFETY: MonitorFromPoint takes a point by value in the virtual desktop.
        let nearest = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) };
        event_loop
            .available_monitors()
            .find(|monitor| monitor.hmonitor() as HMONITOR == nearest)
    });
    let Some(monitor) = target
        .or_else(|| window.current_monitor())
        .or_else(|| event_loop.primary_monitor())
    else {
        return;
    };
    let Some(work) = work_area(monitor.hmonitor() as HMONITOR) else {
        return;
    };
    let scale = monitor.scale_factor();
    let decoration = frame_size(hwnd, scale);
    let requested = saved.map_or(DEFAULT, |placement| placement.client_size);
    let position = saved.map(|placement| placement.position).or_else(|| {
        let position = window.outer_position().ok()?;
        Some(position.into())
    });
    let fitted = fit(work, position, requested, decoration, scale);
    set_bounds(hwnd, fitted);
    // Crossing monitors can make Windows apply a suggested DPI rectangle. At this
    // point the hidden window has entered its target monitor, so apply our exact fit.
    if (window.scale_factor() - scale).abs() < f64::EPSILON
        && (window.inner_size() != PhysicalSize::from(fitted.client)
            || window
                .outer_position()
                .is_ok_and(|actual| <[i32; 2]>::from(actual) != fitted.position))
    {
        set_bounds(hwnd, fitted);
    }
    window.set_min_inner_size(Some(
        PhysicalSize::<u32>::from(fitted.minimum).to_logical::<f64>(scale),
    ));
}

fn work_area(monitor: HMONITOR) -> Option<RECT> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: The handle came from Windows and info is initialized with its structure size.
    let ok = unsafe { GetMonitorInfoW(monitor, &mut info) } != 0;
    (ok && info.rcWork.left < info.rcWork.right && info.rcWork.top < info.rcWork.bottom)
        .then_some(info.rcWork)
}

fn frame_size(window: HWND, scale: f64) -> [u32; 2] {
    let mut rect = RECT::default();
    // SAFETY: The HWND is alive on its owning thread, and rect is writable for the call.
    let ok = unsafe {
        let style = GetWindowLongW(window, GWL_STYLE) as u32;
        let extended_style = GetWindowLongW(window, GWL_EXSTYLE) as u32;
        AdjustWindowRectExForDpi(
            &mut rect,
            style,
            0,
            extended_style,
            (scale * 96.).round() as u32,
        )
    } != 0;
    if ok {
        [
            (rect.right - rect.left) as u32,
            (rect.bottom - rect.top) as u32,
        ]
    } else {
        [0, 0]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Fit {
    position: [i32; 2],
    client: [u32; 2],
    outer: [i32; 2],
    minimum: [u32; 2],
}

fn fit(
    work: RECT,
    position: Option<[i32; 2]>,
    requested: [u32; 2],
    decoration: [u32; 2],
    scale: f64,
) -> Fit {
    let physical =
        |size| <[u32; 2]>::from(LogicalSize::<u32>::from(size).to_physical::<u32>(scale));
    let requested = physical(requested);
    let preferred_minimum = physical(MINIMUM);
    let start = [work.left, work.top];
    let end = [work.right, work.bottom];
    let mut result = Fit {
        position: start,
        client: [0; 2],
        outer: [0; 2],
        minimum: [0; 2],
    };
    for axis in 0..2 {
        let extent = end[axis].saturating_sub(start[axis]) as u32;
        let border = decoration[axis].min(extent - 1);
        let available = extent - border;
        let minimum = preferred_minimum[axis].min(available);
        let client = requested[axis].clamp(minimum, available);
        let outer = (client + border) as i32;
        let default = start[axis] + (extent as i32 - outer) / 2;
        result.position[axis] = position
            .map_or(default, |point| point[axis])
            .clamp(start[axis], end[axis] - outer);
        result.client[axis] = client;
        result.outer[axis] = outer;
        result.minimum[axis] = minimum;
    }
    result
}

fn set_bounds(window: HWND, fit: Fit) {
    // SAFETY: The live window is still hidden and owned by the event-loop thread.
    unsafe {
        SetWindowPos(
            window,
            std::ptr::null_mut(),
            fit.position[0],
            fit.position[1],
            fit.outer[0],
            fit.outer[1],
            SWP_NOACTIVATE | SWP_NOZORDER,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_negative_secondary_monitor_coordinates_and_scales_dips() {
        let work = RECT {
            left: -1920,
            top: -80,
            right: 0,
            bottom: 960,
        };
        let fitted = fit(work, Some([-1710, 8]), [960, 640], [20, 54], 1.5);
        assert_eq!(fitted.position, [-1710, -54]);
        assert_eq!(fitted.client, [1440, 960]);
        assert_eq!(fitted.outer, [1460, 1014]);
    }

    #[test]
    fn shrinks_a_detached_monitor_window_inside_the_remaining_work_area() {
        let work = RECT {
            left: 80,
            top: 48,
            right: 1080,
            bottom: 708,
        };
        let fitted = fit(
            work,
            Some([i32::MIN, i32::MAX]),
            [u32::MAX, 1400],
            [20, 50],
            1.25,
        );
        assert_eq!(fitted.position, [80, 48]);
        assert_eq!(fitted.client, [980, 610]);
        assert_eq!(fitted.minimum, [980, 610]);
    }

    #[test]
    fn preserves_usable_default_bounds_and_lifts_tiny_saved_sizes_to_the_minimum() {
        let work = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        };
        let fitted = fit(work, None, DEFAULT, [16, 39], 1.);
        assert_eq!(fitted.position, [392, 120]);
        let fitted = fit(work, Some([1560, -20]), [1, 2], [16, 39], 1.);
        assert_eq!(fitted.position, [1004, 0]);
        assert_eq!(fitted.client, MINIMUM);
    }
}
