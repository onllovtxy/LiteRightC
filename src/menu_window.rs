use crate::icons::{QuickAction, render_action_icon};
use crate::theme::is_dark_theme;
use crate::win_util::{
    get_dpi_scale_at_point, to_wide, update_layered_pixmap, wide_ptr,
};
use resvg::tiny_skia::{
    Color, FillRule, Paint, Path, PathBuilder, Pixmap, Rect as SkRect, Stroke, Transform,
};
use std::cell::RefCell;
use std::mem::size_of;
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{
    ICC_BAR_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx, TTDT_INITIAL, TTDT_RESHOW,
    TTF_SUBCLASS, TTTOOLINFOW, TTM_ADDTOOLW, TTM_DELTOOLW, TTM_SETDELAYTIME, TTS_ALWAYSTIP,
    TTS_NOPREFIX, WM_MOUSELEAVE,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowRect, HWND_TOPMOST, IDC_ARROW,
    IDC_HAND, LoadCursorW, MA_NOACTIVATE, RegisterClassW, SW_HIDE, SWP_NOACTIVATE, SWP_NOSIZE,
    SWP_SHOWWINDOW, SendMessageW, SetCursor, SetWindowPos, ShowWindow, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_SETCURSOR, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const PAD_LEFT_DIP: f32 = 14.0;
const PAD_TOP_DIP: f32 = 10.0;
const PAD_RIGHT_DIP: f32 = 14.0;
const PAD_BOTTOM_DIP: f32 = 18.0;

const CARD_PAD_DIP: f32 = 4.0;
const BTN_W_DIP: f32 = 34.0;
const BTN_H_DIP: f32 = 32.0;
const BTN_GAP_DIP: f32 = 2.0;
const SEP_SPACE_DIP: f32 = 7.0;
const ICON_SIZE_DIP: f32 = 16.0;

const ACTIONS: [QuickAction; 5] = [
    QuickAction::Paste,
    QuickAction::SplitRight,
    QuickAction::SplitDown,
    QuickAction::ClosePane,
    QuickAction::MoreMenu,
];

#[derive(Copy, Clone)]
struct ButtonSlot {
    action: QuickAction,
    // Card-relative DIP coordinates
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

struct MenuLayout {
    card_w_dip: f32,
    card_h_dip: f32,
    win_w_dip: f32,
    win_h_dip: f32,
    slots: [ButtonSlot; 5],
    sep_xs_dip: [f32; 2],
}

fn compute_layout() -> MenuLayout {
    let mut x = CARD_PAD_DIP;
    let y = CARD_PAD_DIP;

    let slot0 = ButtonSlot {
        action: ACTIONS[0],
        x,
        y,
        w: BTN_W_DIP,
        h: BTN_H_DIP,
    };
    x += BTN_W_DIP;

    let sep0 = x + SEP_SPACE_DIP * 0.5;
    x += SEP_SPACE_DIP;

    let slot1 = ButtonSlot {
        action: ACTIONS[1],
        x,
        y,
        w: BTN_W_DIP,
        h: BTN_H_DIP,
    };
    x += BTN_W_DIP + BTN_GAP_DIP;

    let slot2 = ButtonSlot {
        action: ACTIONS[2],
        x,
        y,
        w: BTN_W_DIP,
        h: BTN_H_DIP,
    };
    x += BTN_W_DIP;

    let sep1 = x + SEP_SPACE_DIP * 0.5;
    x += SEP_SPACE_DIP;

    let slot3 = ButtonSlot {
        action: ACTIONS[3],
        x,
        y,
        w: BTN_W_DIP,
        h: BTN_H_DIP,
    };
    x += BTN_W_DIP + BTN_GAP_DIP;

    let slot4 = ButtonSlot {
        action: ACTIONS[4],
        x,
        y,
        w: BTN_W_DIP,
        h: BTN_H_DIP,
    };
    x += BTN_W_DIP + CARD_PAD_DIP;

    let card_w = x;
    let card_h = BTN_H_DIP + CARD_PAD_DIP * 2.0;

    MenuLayout {
        card_w_dip: card_w,
        card_h_dip: card_h,
        win_w_dip: card_w + PAD_LEFT_DIP + PAD_RIGHT_DIP,
        win_h_dip: card_h + PAD_TOP_DIP + PAD_BOTTOM_DIP,
        slots: [slot0, slot1, slot2, slot3, slot4],
        sep_xs_dip: [sep0, sep1],
    }
}

struct MenuState {
    hwnd: HWND,
    tooltip_hwnd: HWND,
    visible: bool,
    dark: bool,
    scale: f32,
    hover_idx: Option<usize>,
    press_idx: Option<usize>,
    tracking_mouse: bool,
    on_action: Option<Box<dyn Fn(QuickAction)>>,
}

thread_local! {
    static MENU_STATE: RefCell<Option<MenuState>> = const { RefCell::new(None) };
}

pub struct FloatingMenu;

impl FloatingMenu {
    pub fn init(on_action: impl Fn(QuickAction) + 'static) {
        unsafe {
            let icc = INITCOMMONCONTROLSEX {
                dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_BAR_CLASSES,
            };
            let _ = InitCommonControlsEx(&icc);

            let hinst = GetModuleHandleW(None).unwrap_or_default();
            let class_name = w!("LiteRightC_FloatingMenu");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(menu_wnd_proc),
                hInstance: hinst.into(),
                lpszClassName: class_name,
                ..Default::default()
            };
            RegisterClassW(&wc);

            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class_name,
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
            .unwrap_or_default();

            let tt_hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                w!("tooltips_class32"),
                w!(""),
                WS_POPUP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(TTS_ALWAYSTIP | TTS_NOPREFIX),
                0,
                0,
                0,
                0,
                Some(hwnd),
                None,
                Some(hinst.into()),
                None,
            )
            .unwrap_or_default();

            if !tt_hwnd.0.is_null() {
                SendMessageW(tt_hwnd, TTM_SETDELAYTIME, Some(WPARAM(TTDT_INITIAL as usize)), Some(LPARAM(220)));
                SendMessageW(tt_hwnd, TTM_SETDELAYTIME, Some(WPARAM(TTDT_RESHOW as usize)), Some(LPARAM(80)));
            }

            MENU_STATE.with(|cell| {
                *cell.borrow_mut() = Some(MenuState {
                    hwnd,
                    tooltip_hwnd: tt_hwnd,
                    visible: false,
                    dark: is_dark_theme(),
                    scale: 1.0,
                    hover_idx: None,
                    press_idx: None,
                    tracking_mouse: false,
                    on_action: Some(Box::new(on_action)),
                });
            });
        }
    }

    pub fn is_visible() -> bool {
        MENU_STATE.with(|cell| cell.borrow().as_ref().map(|s| s.visible).unwrap_or(false))
    }

    pub fn hide() {
        MENU_STATE.with(|cell| {
            if let Some(s) = cell.borrow_mut().as_mut() {
                if !s.visible {
                    return;
                }
                s.visible = false;
                s.hover_idx = None;
                s.press_idx = None;
                s.tracking_mouse = false;
                unsafe {
                    let _ = ShowWindow(s.hwnd, SW_HIDE);
                }
            }
        });
    }

    pub fn show_at(phys_x: i32, phys_y: i32) {
        let dark = is_dark_theme();
        let scale = get_dpi_scale_at_point(phys_x, phys_y);
        let layout = compute_layout();

        let phys_w = (layout.win_w_dip * scale).ceil() as i32;
        let phys_h = (layout.win_h_dip * scale).ceil() as i32;
        let pad_l = (PAD_LEFT_DIP * scale).round() as i32;
        let pad_t = (PAD_TOP_DIP * scale).round() as i32;
        let pad_b = (PAD_BOTTOM_DIP * scale).round() as i32;
        let card_h = phys_h - pad_t - pad_b;

        let mut target_x = phys_x - pad_l - (16.0 * scale).round() as i32;
        let mut target_y = phys_y - pad_t - card_h - (10.0 * scale).round() as i32;

        unsafe {
            let mon = MonitorFromPoint(POINT { x: phys_x, y: phys_y }, MONITOR_DEFAULTTONEAREST);
            if !mon.is_invalid() {
                let mut mi = MONITORINFO {
                    cbSize: size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(mon, &mut mi).as_bool() {
                    if target_y + pad_t < mi.rcWork.top + 4 {
                        target_y = phys_y - pad_t + (12.0 * scale).round() as i32;
                    }
                    if target_x + pad_l < mi.rcWork.left + 4 {
                        target_x = mi.rcWork.left + 4 - pad_l;
                    }
                    if target_x + phys_w - pad_l > mi.rcWork.right - 4 {
                        target_x = mi.rcWork.right - 4 - (phys_w - pad_l);
                    }
                    if target_y + phys_h - pad_b > mi.rcWork.bottom - 4 {
                        target_y = mi.rcWork.bottom - 4 - (phys_h - pad_b);
                    }
                }
            }
        }

        MENU_STATE.with(|cell| {
            if let Some(s) = cell.borrow_mut().as_mut() {
                s.dark = dark;
                s.scale = scale;
                s.hover_idx = None;
                s.press_idx = None;
                s.tracking_mouse = false;
                s.visible = true;

                let pixmap = render_menu_pixmap(&layout, scale, dark, None, None);
                update_layered_pixmap(
                    s.hwnd,
                    Some(POINT {
                        x: target_x,
                        y: target_y,
                    }),
                    &pixmap,
                );
                rebuild_tooltips(s.hwnd, s.tooltip_hwnd, &layout, scale);

                unsafe {
                    let _ = SetWindowPos(
                        s.hwnd,
                        Some(HWND_TOPMOST),
                        target_x,
                        target_y,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    );
                }
            }
        });
    }

    pub fn contains_card_point(phys_x: i32, phys_y: i32) -> bool {
        MENU_STATE.with(|cell| {
            let b = cell.borrow();
            let Some(s) = b.as_ref() else { return false };
            if !s.visible || s.hwnd.0.is_null() {
                return false;
            }
            let mut r = RECT::default();
            if unsafe { GetWindowRect(s.hwnd, &mut r) }.is_err() {
                return false;
            }
            let pl = (PAD_LEFT_DIP * s.scale).round() as i32;
            let pt = (PAD_TOP_DIP * s.scale).round() as i32;
            let pr = (PAD_RIGHT_DIP * s.scale).round() as i32;
            let pb = (PAD_BOTTOM_DIP * s.scale).round() as i32;
            phys_x >= r.left + pl - 2
                && phys_x <= r.right - pr + 2
                && phys_y >= r.top + pt - 2
                && phys_y <= r.bottom - pb + 2
        })
    }

    pub fn destroy() {
        MENU_STATE.with(|cell| {
            if let Some(s) = cell.borrow_mut().take() {
                unsafe {
                    if !s.tooltip_hwnd.0.is_null() {
                        let _ = DestroyWindow(s.tooltip_hwnd);
                    }
                    if !s.hwnd.0.is_null() {
                        let _ = DestroyWindow(s.hwnd);
                    }
                }
            }
        });
    }
}

pub fn render_preview_png(path: &str) -> Result<(), String> {
    let layout = compute_layout();
    let scale = 2.0f32;
    let menu_pm = render_menu_pixmap(&layout, scale, false, None, None);

    let bg_w = (menu_pm.width() + 120).max(600);
    let bg_h = (menu_pm.height() + 90).max(240);
    let mut canvas = Pixmap::new(bg_w, bg_h).ok_or("failed to allocate preview pixmap")?;
    canvas.fill(Color::from_rgba8(0xEF, 0xF1, 0xF5, 0xFF));

    let ox = ((bg_w - menu_pm.width()) / 2) as i32;
    let oy = ((bg_h - menu_pm.height()) / 2) as i32;
    canvas.draw_pixmap(
        ox,
        oy,
        menu_pm.as_ref(),
        &resvg::tiny_skia::PixmapPaint::default(),
        Transform::identity(),
        None,
    );

    canvas.save_png(path).map_err(|e| format!("{e:?}"))
}

fn rebuild_tooltips(menu_hwnd: HWND, tt_hwnd: HWND, layout: &MenuLayout, scale: f32) {
    if tt_hwnd.0.is_null() {
        return;
    }
    unsafe {
        for i in 0..layout.slots.len() {
            let mut del = TTTOOLINFOW {
                cbSize: size_of::<TTTOOLINFOW>() as u32,
                hwnd: menu_hwnd,
                uId: i + 1,
                ..Default::default()
            };
            SendMessageW(
                tt_hwnd,
                TTM_DELTOOLW,
                Some(WPARAM(0)),
                Some(LPARAM(&mut del as *mut TTTOOLINFOW as isize)),
            );
        }

        for (i, slot) in layout.slots.iter().enumerate() {
            let mut text_wide = to_wide(slot.action.tooltip());
            let mut ti = TTTOOLINFOW {
                cbSize: size_of::<TTTOOLINFOW>() as u32,
                uFlags: TTF_SUBCLASS,
                hwnd: menu_hwnd,
                uId: i + 1,
                rect: RECT {
                    left: ((PAD_LEFT_DIP + slot.x) * scale).round() as i32,
                    top: ((PAD_TOP_DIP + slot.y) * scale).round() as i32,
                    right: ((PAD_LEFT_DIP + slot.x + slot.w) * scale).round() as i32,
                    bottom: ((PAD_TOP_DIP + slot.y + slot.h) * scale).round() as i32,
                },
                lpszText: windows::core::PWSTR(text_wide.as_mut_ptr()),
                ..Default::default()
            };
            SendMessageW(
                tt_hwnd,
                TTM_ADDTOOLW,
                Some(WPARAM(0)),
                Some(LPARAM(&mut ti as *mut TTTOOLINFOW as isize)),
            );
            let _ = wide_ptr(&text_wide);
        }
    }
}

fn hit_test_button(layout: &MenuLayout, scale: f32, client_x: i32, client_y: i32) -> Option<usize> {
    let dip_x = (client_x as f32 / scale) - PAD_LEFT_DIP;
    let dip_y = (client_y as f32 / scale) - PAD_TOP_DIP;
    for (i, slot) in layout.slots.iter().enumerate() {
        if dip_x >= slot.x && dip_x <= slot.x + slot.w && dip_y >= slot.y && dip_y <= slot.y + slot.h
        {
            return Some(i);
        }
    }
    None
}

fn redraw_current() {
    let layout = compute_layout();
    MENU_STATE.with(|cell| {
        if let Some(s) = cell.borrow().as_ref() {
            if !s.visible {
                return;
            }
            let pm = render_menu_pixmap(&layout, s.scale, s.dark, s.hover_idx, s.press_idx);
            update_layered_pixmap(s.hwnd, None, &pm);
        }
    });
}

fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w * 0.5).min(h * 0.5);
    let k = r * 0.55228475;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

fn draw_soft_shadow(
    pixmap: &mut Pixmap,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    blur_px: usize,
    opacity: f32,
) {
    let pw = pixmap.width() as usize;
    let ph = pixmap.height() as usize;
    let Some(mut mask) = Pixmap::new(pw as u32, ph as u32) else {
        return;
    };

    if let Some(path) = rounded_rect_path(x, y, w, h, radius) {
        let mut paint = Paint::default();
        paint.set_color_rgba8(0, 0, 0, 255);
        paint.anti_alias = true;
        mask.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }

    let mut alpha = vec![0.0f32; pw * ph];
    let src = mask.data();
    for i in 0..(pw * ph) {
        alpha[i] = src[i * 4 + 3] as f32 / 255.0;
    }

    let r = blur_px.max(1);
    let mut tmp = vec![0.0f32; pw * ph];
    for _ in 0..3 {
        box_blur_h(&alpha, &mut tmp, pw, ph, r);
        box_blur_v(&tmp, &mut alpha, pw, ph, r);
    }

    let dst = pixmap.data_mut();
    for i in 0..(pw * ph) {
        let a = (alpha[i] * opacity * 255.0).round().clamp(0.0, 255.0) as u8;
        if a > 0 {
            // Pure black shadow in premultiplied RGBA is (0, 0, 0, a)
            dst[i * 4] = 0;
            dst[i * 4 + 1] = 0;
            dst[i * 4 + 2] = 0;
            dst[i * 4 + 3] = a;
        }
    }
}

fn box_blur_h(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize) {
    let inv = 1.0 / (2 * r + 1) as f32;
    for y in 0..h {
        let row = y * w;
        let mut sum = 0.0f32;
        for dx in 0..=r {
            sum += src[row + dx.min(w - 1)];
        }
        sum += src[row] * r as f32;
        for x in 0..w {
            dst[row + x] = sum * inv;
            let add_idx = (x + r + 1).min(w - 1);
            let sub_idx = x.saturating_sub(r);
            sum += src[row + add_idx] - src[row + sub_idx];
        }
    }
}

fn box_blur_v(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize) {
    let inv = 1.0 / (2 * r + 1) as f32;
    for x in 0..w {
        let mut sum = 0.0f32;
        for dy in 0..=r {
            sum += src[dy.min(h - 1) * w + x];
        }
        sum += src[x] * r as f32;
        for y in 0..h {
            dst[y * w + x] = sum * inv;
            let add_y = (y + r + 1).min(h - 1);
            let sub_y = y.saturating_sub(r);
            sum += src[add_y * w + x] - src[sub_y * w + x];
        }
    }
}

fn render_menu_pixmap(
    layout: &MenuLayout,
    scale: f32,
    dark: bool,
    hover_idx: Option<usize>,
    press_idx: Option<usize>,
) -> Pixmap {
    let w = (layout.win_w_dip * scale).ceil().max(1.0) as u32;
    let h = (layout.win_h_dip * scale).ceil().max(1.0) as u32;
    let mut pm = Pixmap::new(w, h).unwrap();

    let card_x = PAD_LEFT_DIP * scale;
    let card_y = PAD_TOP_DIP * scale;
    let card_w = layout.card_w_dip * scale;
    let card_h = layout.card_h_dip * scale;
    let corner_r = 8.0 * scale;

    // 1. Soft Win11 Fluent drop shadow
    let blur_r = (4.5 * scale).round().max(2.0) as usize;
    let shadow_dy = 3.5 * scale;
    draw_soft_shadow(
        &mut pm,
        card_x,
        card_y + shadow_dy,
        card_w,
        card_h,
        corner_r,
        blur_r,
        if dark { 0.34 } else { 0.16 },
    );

    // 2. Card surface fill
    if let Some(card_path) = rounded_rect_path(card_x, card_y, card_w, card_h, corner_r) {
        let mut fill = Paint::default();
        fill.anti_alias = true;
        if dark {
            fill.set_color_rgba8(0x2B, 0x2D, 0x3A, 0xFF);
        } else {
            fill.set_color_rgba8(0xFC, 0xFC, 0xFD, 0xFF);
        }
        pm.fill_path(&card_path, &fill, FillRule::Winding, Transform::identity(), None);
    }

    // 3. Crisp 1px hairline border
    if let Some(border_path) = rounded_rect_path(
        card_x + 0.5,
        card_y + 0.5,
        card_w - 1.0,
        card_h - 1.0,
        (corner_r - 0.5).max(1.0),
    ) {
        let mut stroke_paint = Paint::default();
        stroke_paint.anti_alias = true;
        if dark {
            stroke_paint.set_color_rgba8(0xFF, 0xFF, 0xFF, 0x28);
        } else {
            stroke_paint.set_color_rgba8(0x00, 0x00, 0x00, 0x1E);
        }
        let stroke = Stroke {
            width: 1.0,
            ..Default::default()
        };
        pm.stroke_path(
            &border_path,
            &stroke_paint,
            &stroke,
            Transform::identity(),
            None,
        );
    }

    // 4. Subtle vertical separators
    let mut sep_paint = Paint::default();
    if dark {
        sep_paint.set_color_rgba8(0xFF, 0xFF, 0xFF, 0x22);
    } else {
        sep_paint.set_color_rgba8(0x00, 0x00, 0x00, 0x18);
    }
    let sep_h = 16.0 * scale;
    let sep_w = (1.0 * scale).max(1.0).round();
    let sep_y = card_y + (card_h - sep_h) * 0.5;
    for sx_dip in layout.sep_xs_dip {
        let sx = (card_x + sx_dip * scale - sep_w * 0.5).round();
        if let Some(r) = SkRect::from_xywh(sx, sep_y, sep_w, sep_h) {
            pm.fill_rect(r, &sep_paint, Transform::identity(), None);
        }
    }

    // 5. Button backgrounds (hover / press) and crisp SVG icons
    for (i, slot) in layout.slots.iter().enumerate() {
        let bx = card_x + slot.x * scale;
        let by = card_y + slot.y * scale;
        let bw = slot.w * scale;
        let bh = slot.h * scale;
        let is_hovered = hover_idx == Some(i);
        let is_pressed = press_idx == Some(i);
        let is_danger = slot.action == QuickAction::ClosePane;

        if is_hovered || is_pressed {
            if let Some(btn_path) = rounded_rect_path(bx, by, bw, bh, 5.0 * scale) {
                let mut bg = Paint::default();
                bg.anti_alias = true;
                if is_danger {
                    if dark {
                        bg.set_color_rgba8(0xF3, 0x8B, 0xA8, 0x35);
                    } else {
                        bg.set_color_rgba8(0xD2, 0x0F, 0x39, 0x1E);
                    }
                } else if is_pressed {
                    if dark {
                        bg.set_color_rgba8(0xFF, 0xFF, 0xFF, 0x26);
                    } else {
                        bg.set_color_rgba8(0x00, 0x00, 0x00, 0x18);
                    }
                } else if dark {
                    bg.set_color_rgba8(0xFF, 0xFF, 0xFF, 0x18);
                } else {
                    bg.set_color_rgba8(0x00, 0x00, 0x00, 0x0E);
                }
                pm.fill_path(&btn_path, &bg, FillRule::Winding, Transform::identity(), None);
            }
        }

        let icon_px = ICON_SIZE_DIP * scale;
        let ix = bx + (bw - icon_px) * 0.5;
        let iy = by + (bh - icon_px) * 0.5;
        let mut pm_mut = pm.as_mut();
        render_action_icon(
            slot.action,
            dark,
            is_danger && (is_hovered || is_pressed),
            &mut pm_mut,
            ix,
            iy,
            icon_px,
        );
    }

    pm
}

unsafe extern "system" fn menu_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_SETCURSOR => {
            let over_btn = MENU_STATE.with(|cell| {
                cell.borrow()
                    .as_ref()
                    .and_then(|s| s.hover_idx)
                    .is_some()
            });
            unsafe {
                let cursor_id = if over_btn { IDC_HAND } else { IDC_ARROW };
                if let Ok(cur) = LoadCursorW(None, cursor_id) {
                    SetCursor(Some(cur));
                }
            }
            return LRESULT(1);
        }
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let layout = compute_layout();
            let mut need_redraw = false;
            MENU_STATE.with(|cell| {
                if let Some(s) = cell.borrow_mut().as_mut() {
                    if !s.tracking_mouse {
                        s.tracking_mouse = true;
                        let mut tme = TRACKMOUSEEVENT {
                            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: hwnd,
                            dwHoverTime: 0,
                        };
                        let _ = unsafe { TrackMouseEvent(&mut tme) };
                    }
                    let new_hover = hit_test_button(&layout, s.scale, x, y);
                    if new_hover != s.hover_idx {
                        s.hover_idx = new_hover;
                        if s.press_idx.is_some() && s.press_idx != new_hover {
                            s.press_idx = None;
                        }
                        need_redraw = true;
                    }
                }
            });
            if need_redraw {
                redraw_current();
            }
            return LRESULT(0);
        }
        WM_MOUSELEAVE => {
            let mut need_redraw = false;
            MENU_STATE.with(|cell| {
                if let Some(s) = cell.borrow_mut().as_mut() {
                    s.tracking_mouse = false;
                    if s.hover_idx.is_some() || s.press_idx.is_some() {
                        s.hover_idx = None;
                        s.press_idx = None;
                        need_redraw = true;
                    }
                }
            });
            if need_redraw {
                redraw_current();
            }
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let layout = compute_layout();
            let mut need_redraw = false;
            MENU_STATE.with(|cell| {
                if let Some(s) = cell.borrow_mut().as_mut() {
                    let hit = hit_test_button(&layout, s.scale, x, y);
                    if s.press_idx != hit {
                        s.press_idx = hit;
                        need_redraw = true;
                    }
                }
            });
            if need_redraw {
                redraw_current();
            }
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let layout = compute_layout();
            let triggered = MENU_STATE.with(|cell| {
                if let Some(s) = cell.borrow_mut().as_mut() {
                    let hit = hit_test_button(&layout, s.scale, x, y);
                    let matched = hit.is_some() && hit == s.press_idx;
                    s.press_idx = None;
                    if matched {
                        return hit.map(|idx| layout.slots[idx].action);
                    }
                }
                None
            });
            if let Some(action) = triggered {
                MENU_STATE.with(|cell| {
                    if let Some(s) = cell.borrow().as_ref() {
                        if let Some(cb) = s.on_action.as_ref() {
                            cb(action);
                        }
                    }
                });
            } else {
                redraw_current();
            }
            return LRESULT(0);
        }
        _ => {}
    }

    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}
