use crate::appearance::{BEIGE, INK, INTER_REGULAR, INTER_SEMIBOLD, PAPER, win32_color as rgb};
use crate::platform::wide;
use std::io;
use std::mem::size_of;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hud {
    pub label: String,
    pub status: String,
    pub stop: String,
    pub running: bool,
}

pub struct Overlay {
    window: HWND,
    data: Box<Hud>,
    fonts: [HANDLE; 2],
    showing: bool,
    bounds: Option<(i32, i32, i32, i32)>,
}

impl Overlay {
    pub fn new() -> io::Result<Self> {
        let mut data = Box::<Hud>::default();
        let name = wide("ClickoOverlay");
        let title = wide("Clicko Overlay");
        let window = unsafe {
            let instance = GetModuleHandleW(null());
            let class = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                lpszClassName: name.as_ptr(),
                ..Default::default()
            };
            RegisterClassW(&class);
            CreateWindowExW(
                WS_EX_TOPMOST
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOOLWINDOW
                    | WS_EX_LAYERED
                    | WS_EX_TRANSPARENT,
                name.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                0,
                0,
                280,
                78,
                null_mut(),
                null_mut(),
                instance,
                null(),
            )
        };
        if window.is_null() {
            return Err(io::Error::last_os_error());
        }
        unsafe {
            SetWindowLongPtrW(window, GWLP_USERDATA, &mut *data as *mut Hud as isize);
            if SetLayeredWindowAttributes(window, 0, 255, LWA_ALPHA) == 0 {
                let error = io::Error::last_os_error();
                DestroyWindow(window);
                return Err(error);
            }
        }
        Ok(Self {
            window,
            data,
            fonts: [INTER_REGULAR, INTER_SEMIBOLD].map(|bytes| {
                let mut count = 0;
                unsafe {
                    AddFontMemResourceEx(
                        bytes.as_ptr().cast(),
                        bytes.len() as u32,
                        null(),
                        &raw mut count,
                    )
                }
            }),
            showing: false,
            bounds: None,
        })
    }

    pub fn show(&mut self, data: Option<Hud>) {
        let Some(data) = data else {
            if self.showing {
                unsafe {
                    SetWindowPos(
                        self.window,
                        null_mut(),
                        0,
                        0,
                        0,
                        0,
                        SWP_HIDEWINDOW | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
                    )
                };
                self.showing = false;
                self.bounds = None;
            }
            return;
        };
        let changed = *self.data != data;
        if changed {
            *self.data = data;
        }
        unsafe {
            let monitor = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
            // Size for the monitor the overlay moves to, not the one it is on.
            let (mut dpi, mut unused) = (0, 0);
            if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut unused) != 0 {
                dpi = GetDpiForWindow(self.window);
            }
            let dpi = dpi.max(96);
            let scale = |value: i32| value * dpi as i32 / 96;
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(monitor, &mut info) == 0 {
                return;
            }
            let width = scale(300);
            let height = scale(78);
            let x = info.rcWork.right - width - scale(20);
            let y = info.rcWork.top + scale(20);
            let bounds = (x, y, width, height);
            if self.bounds != Some(bounds) || !self.showing {
                SetWindowPos(
                    self.window,
                    HWND_TOPMOST,
                    x,
                    y,
                    width,
                    height,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                self.bounds = Some(bounds);
                self.showing = true;
            }
            if changed {
                InvalidateRect(self.window, null(), 0);
            }
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.window);
            for font in self.fonts.into_iter().filter(|font| !font.is_null()) {
                RemoveFontMemResourceEx(font);
            }
        }
    }
}

unsafe extern "system" fn window_proc(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_ERASEBKGND => 1,
        // show() sizes the overlay for its target monitor itself.
        WM_DPICHANGED => 0,
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            let hdc = unsafe { BeginPaint(window, &mut paint) };
            let data = unsafe { (GetWindowLongPtrW(window, GWLP_USERDATA) as *const Hud).as_ref() };
            if let Some(data) = data {
                paint_hud(window, hdc, data);
            }
            unsafe { EndPaint(window, &paint) };
            0
        }
        _ => unsafe { DefWindowProcW(window, message, w, l) },
    }
}

fn fill(dc: HDC, rect: RECT, color: u32) {
    unsafe {
        let brush = CreateSolidBrush(color);
        if !brush.is_null() {
            FillRect(dc, &rect, brush);
            DeleteObject(brush);
        }
    }
}

fn paint_hud(window: HWND, dc: HDC, data: &Hud) {
    unsafe {
        let mut bounds = RECT::default();
        GetClientRect(window, &mut bounds);
        if bounds.right <= 0 || bounds.bottom <= 0 {
            return;
        }
        let buffer = CreateCompatibleDC(dc);
        let bitmap = CreateCompatibleBitmap(dc, bounds.right, bounds.bottom);
        if buffer.is_null() || bitmap.is_null() {
            if !buffer.is_null() {
                DeleteDC(buffer);
            }
            if !bitmap.is_null() {
                DeleteObject(bitmap);
            }
            return;
        }
        let previous = SelectObject(buffer, bitmap);
        let scale = |n: i32| n * bounds.bottom / 78;
        let text = |text: &str, x: i32, y: i32, height: i32, size: i32, weight: u32, color: u32| {
            let name = wide("Inter");
            let font = CreateFontW(
                -scale(size),
                0,
                0,
                0,
                weight as i32,
                0,
                0,
                0,
                u32::from(DEFAULT_CHARSET),
                0,
                0,
                u32::from(CLEARTYPE_QUALITY),
                0,
                name.as_ptr(),
            );
            let old = SelectObject(buffer, font);
            SetTextColor(buffer, color);
            let mut rect = RECT {
                left: scale(x),
                top: scale(y),
                right: bounds.right - scale(12),
                bottom: scale(y + height),
            };
            let units = wide(text);
            DrawTextW(
                buffer,
                units.as_ptr(),
                (units.len() - 1) as i32,
                &mut rect,
                DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
            SelectObject(buffer, old);
            DeleteObject(font);
        };
        fill(buffer, bounds, rgb(INK));
        let square = RECT {
            left: scale(15),
            top: scale(13),
            right: scale(22),
            bottom: scale(20),
        };
        fill(buffer, square, rgb(BEIGE));
        if !data.running {
            fill(
                buffer,
                RECT {
                    left: square.left + scale(1),
                    top: square.top + scale(1),
                    right: square.right - scale(1),
                    bottom: square.bottom - scale(1),
                },
                rgb(INK),
            );
        }
        SetBkMode(buffer, TRANSPARENT as i32);
        text(&data.status, 29, 7, 19, 12, FW_SEMIBOLD, rgb(BEIGE));
        text(&data.label, 15, 26, 24, 18, FW_SEMIBOLD, rgb(PAPER));
        text(&data.stop, 15, 51, 18, 12, FW_NORMAL, rgb(BEIGE));
        BitBlt(dc, 0, 0, bounds.right, bounds.bottom, buffer, 0, 0, SRCCOPY);
        SelectObject(buffer, previous);
        DeleteObject(bitmap);
        DeleteDC(buffer);
    }
}
