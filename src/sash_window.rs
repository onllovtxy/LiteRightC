use crate::theme::is_dark_theme;
use crate::uia::DividerInfo;
use crate::win_util::{get_dpi_scale_at_point, update_layered_pixmap};
use resvg::tiny_skia::{Paint, Pixmap, Rect as SkRect, Transform};
use std::cell::RefCell;
use std::mem::size_of;
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, HWND_TOPMOST, IDC_SIZENS, IDC_SIZEWE,
    LoadCursorW, MA_NOACTIVATE, RegisterClassW, SW_HIDE, SWP_NOACTIVATE, SWP_NOSIZE, SWP_SHOWWINDOW,
    SetCursor, SetWindowPos, ShowWindow, WM_MOUSEACTIVATE, WM_SETCURSOR, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

thread_local! {
    static SASH_CLASS_REGISTERED: RefCell<bool> = const { RefCell::new(false) };
    static SASH_IS_VERTICAL: RefCell<bool> = const { RefCell::new(true) };
}

pub struct SashOverlay {
    pub hwnd: HWND,
    pub wt_hwnd: HWND,
    pub divider: Option<DividerInfo>,
    visible: bool,
    dragging: bool,
    last_x: i32,
    last_y: i32,
    last_w: i32,
    last_h: i32,
    last_vertical: bool,
    last_dark: bool,
    last_scale: f32,
    has_layout: bool,
}

impl SashOverlay {
    pub fn new() -> Self {
        ensure_class_registered();
        let hwnd = unsafe {
            let hinst = GetModuleHandleW(None).unwrap_or_default();
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                w!("LiteRightC_SashOverlay"),
                w!(""),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(hinst.into()),
                None,
            )
            .unwrap_or_default()
        };

        Self {
            hwnd,
            wt_hwnd: HWND::default(),
            divider: None,
            visible: false,
            dragging: false,
            last_x: 0,
            last_y: 0,
            last_w: 0,
            last_h: 0,
            last_vertical: true,
            last_dark: false,
            last_scale: 1.0,
            has_layout: false,
        }
    }

    pub fn show_for_divider(&mut self, wt_hwnd: HWND, divider: DividerInfo, dragging: bool) {
        self.wt_hwnd = wt_hwnd;

        let mid_x = if divider.is_vertical {
            divider.center
        } else {
            (divider.start + divider.end) / 2
        };
        let mid_y = if divider.is_vertical {
            (divider.start + divider.end) / 2
        } else {
            divider.center
        };
        let scale = get_dpi_scale_at_point(mid_x, mid_y);
        let dark = is_dark_theme();

        let thickness = (10.0 * scale).round().max(10.0) as i32;
        let corner_trim = (2.0 * scale).round().max(2.0) as i32;

        // Clamp strictly inside the monitor's work area so the sash NEVER draws over the Windows taskbar
        let mut work_left = i32::MIN / 2;
        let mut work_top = i32::MIN / 2;
        let mut work_right = i32::MAX / 2;
        let mut work_bottom = i32::MAX / 2;
        unsafe {
            let mon = MonitorFromPoint(POINT { x: mid_x, y: mid_y }, MONITOR_DEFAULTTONEAREST);
            if !mon.is_invalid() {
                let mut mi = MONITORINFO {
                    cbSize: size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(mon, &mut mi).as_bool() {
                    work_left = mi.rcWork.left;
                    work_top = mi.rcWork.top;
                    work_right = mi.rcWork.right;
                    work_bottom = mi.rcWork.bottom;
                }
            }
        }

        let (x, y, w, h) = if divider.is_vertical {
            let y1 = (divider.start + corner_trim).max(work_top);
            let y2 = (divider.end - corner_trim).min(work_bottom);
            if y2 <= y1 + 8 {
                self.hide();
                return;
            }
            (divider.center - thickness / 2, y1, thickness, y2 - y1)
        } else {
            let x1 = (divider.start + corner_trim).max(work_left);
            let x2 = (divider.end - corner_trim).min(work_right);
            if x2 <= x1 + 8 {
                self.hide();
                return;
            }
            (x1, divider.center - thickness / 2, x2 - x1, thickness)
        };

        let is_vertical = divider.is_vertical;
        self.divider = Some(divider);
        SASH_IS_VERTICAL.with(|v| *v.borrow_mut() = is_vertical);

        if self.visible
            && self.has_layout
            && x == self.last_x
            && y == self.last_y
            && w == self.last_w
            && h == self.last_h
            && is_vertical == self.last_vertical
            && dark == self.last_dark
            && dragging == self.dragging
        {
            return;
        }

        self.last_x = x;
        self.last_y = y;
        self.last_w = w;
        self.last_h = h;
        self.last_vertical = is_vertical;
        self.last_dark = dark;
        self.last_scale = scale;
        self.dragging = dragging;
        self.has_layout = true;
        self.visible = true;

        let pm = render_sash_pixmap(w, h, scale, is_vertical, dark, dragging);
        update_layered_pixmap(self.hwnd, Some(POINT { x, y }), &pm);

        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                x,
                y,
                0,
                0,
                SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOSIZE,
            );
        }
    }

    pub fn hide(&mut self) {
        if !self.visible {
            return;
        }
        self.visible = false;
        self.dragging = false;
        self.has_layout = false;
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }
}

impl Drop for SashOverlay {
    fn drop(&mut self) {
        if !self.hwnd.0.is_null() {
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

fn ensure_class_registered() {
    SASH_CLASS_REGISTERED.with(|flag| {
        if *flag.borrow() {
            return;
        }
        unsafe {
            let hinst = GetModuleHandleW(None).unwrap_or_default();
            let wc = WNDCLASSW {
                lpfnWndProc: Some(sash_wnd_proc),
                hInstance: hinst.into(),
                lpszClassName: w!("LiteRightC_SashOverlay"),
                ..Default::default()
            };
            RegisterClassW(&wc);
        }
        *flag.borrow_mut() = true;
    });
}

fn render_sash_pixmap(
    w: i32,
    h: i32,
    scale: f32,
    is_vertical: bool,
    dark: bool,
    dragging: bool,
) -> Pixmap {
    let pw = w.max(1) as u32;
    let ph = h.max(1) as u32;
    let mut pm = Pixmap::new(pw, ph).unwrap();

    // Alpha = 1 across the hit strip ensures consistent resize cursor across the gap
    for px in pm.data_mut().chunks_exact_mut(4) {
        px[3] = 1;
    }

    let opacity: u8 = if dragging { 180 } else { 115 };
    let mut paint = Paint::default();
    if dark {
        paint.set_color_rgba8(0x89, 0xB4, 0xFA, opacity);
    } else {
        paint.set_color_rgba8(0x1E, 0x66, 0xF5, opacity);
    }

    let bar_t = (2.0 * scale).round().max(2.0);
    let rect = if is_vertical {
        SkRect::from_xywh(
            ((pw as f32 - bar_t) * 0.5).floor(),
            0.0,
            bar_t,
            ph as f32,
        )
    } else {
        SkRect::from_xywh(
            0.0,
            ((ph as f32 - bar_t) * 0.5).floor(),
            pw as f32,
            bar_t,
        )
    };
    if let Some(r) = rect {
        pm.fill_rect(r, &paint, Transform::identity(), None);
    }

    pm
}

unsafe extern "system" fn sash_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_SETCURSOR => {
            let is_vert = SASH_IS_VERTICAL.with(|v| *v.borrow());
            unsafe {
                let id = if is_vert { IDC_SIZEWE } else { IDC_SIZENS };
                if let Ok(cur) = LoadCursorW(None, id) {
                    SetCursor(Some(cur));
                }
            }
            return LRESULT(1);
        }
        _ => {}
    }

    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}
