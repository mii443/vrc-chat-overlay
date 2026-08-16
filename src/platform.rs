use gpui::{
    App, Bounds, Pixels, Window, WindowBackgroundAppearance, WindowBounds, WindowKind,
    WindowOptions, point, px, size,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::config::{WINDOW_HEIGHT, WINDOW_WIDTH};

pub(crate) fn window_options(cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(centered_window_bounds(cx))),
        titlebar: None,
        focus: false,
        show: false,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    }
}

fn centered_window_bounds(cx: &App) -> Bounds<Pixels> {
    let window_size = size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT));
    let Some(display) = cx.primary_display() else {
        return Bounds::new(point(px(100.0), px(100.0)), window_size);
    };
    let display_bounds = display.bounds();
    Bounds::new(
        point(
            display_bounds.center().x - window_size.width / 2.0,
            display_bounds.center().y - window_size.height / 2.0,
        ),
        window_size,
    )
}

#[cfg(target_os = "windows")]
fn native_hwnd(window: &Window) -> Option<windows::Win32::Foundation::HWND> {
    use std::ffi::c_void;
    use windows::Win32::Foundation::HWND;

    let handle = HasWindowHandle::window_handle(window).ok()?.as_raw();
    match handle {
        RawWindowHandle::Win32(handle) => Some(HWND(handle.hwnd.get() as *mut c_void)),
        _ => None,
    }
}

#[cfg(target_os = "windows")]
pub(crate) fn show_window(window: &Window) {
    use std::{ffi::c_void, mem::size_of_val};
    use windows::Win32::{
        Foundation::{POINT, RECT},
        Graphics::{
            Dwm::{
                DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
                DwmSetWindowAttribute,
            },
            Gdi::{
                GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
                MonitorFromWindow,
            },
        },
        UI::WindowsAndMessaging::{
            GetCursorPos, GetForegroundWindow, GetWindowRect, HWND_TOPMOST, SW_SHOW,
            SWP_NOACTIVATE, SetWindowPos, ShowWindow,
        },
    };

    let Some(hwnd) = native_hwnd(window) else {
        return;
    };

    unsafe {
        let no_border = 0xffff_fffe_u32;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &no_border as *const _ as *const c_void,
            size_of_val(&no_border) as u32,
        );
        let corner_preference = DWMWCP_DONOTROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner_preference as *const _ as *const c_void,
            size_of_val(&corner_preference) as u32,
        );

        // 初回表示後に実寸を取得し、マウスがあるモニターの作業領域中央へ移動する。
        let _ = ShowWindow(hwnd, SW_SHOW);
        let mut cursor = POINT::default();
        let monitor = if GetCursorPos(&mut cursor).is_ok() {
            MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST)
        } else {
            MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTONEAREST)
        };
        let mut monitor_info = MONITORINFO {
            cbSize: size_of_val(&MONITORINFO::default()) as u32,
            ..Default::default()
        };
        let mut window_rect = RECT::default();
        if GetMonitorInfoW(monitor, &mut monitor_info).as_bool()
            && GetWindowRect(hwnd, &mut window_rect).is_ok()
        {
            let width = window_rect.right - window_rect.left;
            let height = window_rect.bottom - window_rect.top;
            let work_area = monitor_info.rcWork;
            let x = work_area.left + (work_area.right - work_area.left - width) / 2;
            let y = work_area.top + (work_area.bottom - work_area.top - height) / 2;
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                x,
                y,
                width,
                height,
                SWP_NOACTIVATE,
            );
        }
    }
}

#[cfg(target_os = "windows")]
pub(crate) fn hide_window(window: &Window) {
    use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, ShowWindow};

    if let Some(hwnd) = native_hwnd(window) {
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn show_window(window: &Window) {
    window.activate_window();
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn hide_window(_window: &Window) {}
