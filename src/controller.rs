use crate::icons::QuickAction;
use crate::menu_window::FloatingMenu;
use crate::sash_window::SashOverlay;
use crate::uia::{DividerInfo, PaneInfo, TerminalSnapshot, UiaClient};
use crate::win_util::{
    VK_CLOSE_PANE, VK_PASTE, VK_RESIZE_DOWN, VK_RESIZE_LEFT, VK_RESIZE_RIGHT, VK_RESIZE_UP,
    VK_SPLIT_DOWN, VK_SPLIT_RIGHT, get_dpi_scale_at_point, is_own_window, is_shift_held,
    is_windows_terminal, rect_contains, send_virtual_key,
};
use std::cell::Cell;
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateWindowExW, DefWindowProcW, DestroyWindow, EVENT_OBJECT_LOCATIONCHANGE,
    EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, GA_ROOT,
    GetAncestor, GetCursorPos, GetForegroundWindow, GetWindowRect, HHOOK, HWND_MESSAGE, IsIconic,
    KBDLLHOOKSTRUCT, KillTimer, LLMHF_INJECTED, MSLLHOOKSTRUCT, PostMessageW, RegisterClassW,
    SetForegroundWindow, SetTimer, SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL,
    WH_MOUSE_LL, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_APP, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MOUSEMOVE, WM_RBUTTONDOWN, WM_RBUTTONUP,
    WM_SYSKEYDOWN, WM_TIMER, WNDCLASSW, WINDOW_EX_STYLE, WINDOW_STYLE, WindowFromPoint,
};

const WM_APP_OPEN_MENU: u32 = WM_APP + 10;
const WM_APP_HIDE_MENU: u32 = WM_APP + 11;
const WM_APP_SHOW_SASH: u32 = WM_APP + 12;
const WM_APP_HIDE_SASH: u32 = WM_APP + 13;
const WM_APP_BEGIN_DRAG: u32 = WM_APP + 14;
const WM_APP_END_DRAG: u32 = WM_APP + 15;
const WM_APP_REFRESH: u32 = WM_APP + 16;
const WM_APP_DEBOUNCE_REFRESH: u32 = WM_APP + 17;
const WM_APP_MENU_ACTION: u32 = WM_APP + 18;

const TIMER_SYNC: usize = 1;
const TIMER_DEBOUNCE: usize = 2;
const TIMER_DRAG: usize = 3;
const TIMER_DELAYED_1: usize = 4;
const TIMER_DELAYED_2: usize = 5;

struct DragSession {
    divider: DividerInfo,
    wt_hwnd: HWND,
    active_pane: PaneInfo,
    alt_pane: PaneInfo,
    tried_alt: bool,
    tried_click_focus: bool,
    last_div_pos: f64,
    step_px: f64,
    last_move_dir: i32,
    stuck_dir: i32,
    ready_at: Instant,
    // Non-blocking pending resize tracking (so 4-pane ConPTY/XAML layouts have time to complete)
    pending_send_at: Option<Instant>,
    pending_pre_pos: f64,
    pending_dir: i32,
}

pub struct Controller {
    msg_hwnd: HWND,
    uia: UiaClient,
    // Single pre-created reusable sash shown ONLY while hovering or dragging a divider
    // (zero layered windows sitting over Windows Terminal during normal typing or splitting)
    sash: SashOverlay,

    mouse_hook: HHOOK,
    key_hook: HHOOK,
    fg_event_hook: HWINEVENTHOOK,
    loc_event_hook: HWINEVENTHOOK,

    is_dragging_sash: bool,
    swallowing_right: bool,
    right_down_pt: POINT,
    right_down_wt: HWND,

    active_wt_hwnd: HWND,
    cached_snapshot: TerminalSnapshot,
    hovered_divider_idx: Option<usize>,

    pending_open_wt: HWND,
    pending_open_pt: POINT,
    pending_drag_divider_idx: usize,

    menu_target_wt: HWND,
    drag_session: Option<DragSession>,
}

thread_local! {
    static CTRL_PTR: Cell<*mut Controller> = const { Cell::new(std::ptr::null_mut()) };
}

fn with_ctrl<R>(f: impl FnOnce(&mut Controller) -> R) -> Option<R> {
    CTRL_PTR.with(|c| {
        let ptr = c.get();
        if ptr.is_null() {
            None
        } else {
            Some(f(unsafe { &mut *ptr }))
        }
    })
}

impl Controller {
    pub fn start() -> Option<Box<Self>> {
        let uia = UiaClient::new()?;
        let msg_hwnd = create_message_window()?;

        let msg_hwnd_copy = msg_hwnd;
        FloatingMenu::init(move |action| {
            let code = match action {
                QuickAction::Paste => 0,
                QuickAction::SplitRight => 1,
                QuickAction::SplitDown => 2,
                QuickAction::ClosePane => 3,
                QuickAction::MoreMenu => 4,
            };
            unsafe {
                let _ = PostMessageW(
                    Some(msg_hwnd_copy),
                    WM_APP_MENU_ACTION,
                    WPARAM(code),
                    LPARAM(0),
                );
            }
        });

        let mut ctrl = Box::new(Self {
            msg_hwnd,
            uia,
            sash: SashOverlay::new(),
            mouse_hook: HHOOK::default(),
            key_hook: HHOOK::default(),
            fg_event_hook: HWINEVENTHOOK::default(),
            loc_event_hook: HWINEVENTHOOK::default(),
            is_dragging_sash: false,
            swallowing_right: false,
            right_down_pt: POINT::default(),
            right_down_wt: HWND::default(),
            active_wt_hwnd: HWND::default(),
            cached_snapshot: TerminalSnapshot::default(),
            hovered_divider_idx: None,
            pending_open_wt: HWND::default(),
            pending_open_pt: POINT::default(),
            pending_drag_divider_idx: 0,
            menu_target_wt: HWND::default(),
            drag_session: None,
        });

        let raw: *mut Controller = &mut *ctrl;
        CTRL_PTR.with(|c| c.set(raw));

        ctrl.install_hooks();
        unsafe {
            SetTimer(Some(ctrl.msg_hwnd), TIMER_SYNC, 1000, None);
        }
        ctrl.refresh_active_terminal();

        Some(ctrl)
    }

    fn install_hooks(&mut self) {
        unsafe {
            let hmod = GetModuleHandleW(None).unwrap_or_default();
            self.mouse_hook =
                SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook_proc), Some(hmod.into()), 0)
                    .unwrap_or_default();
            self.key_hook =
                SetWindowsHookExW(WH_KEYBOARD_LL, Some(key_hook_proc), Some(hmod.into()), 0)
                    .unwrap_or_default();

            self.fg_event_hook = SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_MINIMIZEEND,
                None,
                Some(win_event_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            );
            self.loc_event_hook = SetWinEventHook(
                EVENT_OBJECT_LOCATIONCHANGE,
                EVENT_OBJECT_LOCATIONCHANGE,
                None,
                Some(win_event_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            );
        }
    }

    fn is_point_in_terminal_content(&self, pt: POINT) -> Option<HWND> {
        let wnd = unsafe { WindowFromPoint(pt) };
        if wnd.0.is_null() {
            return None;
        }
        let root = unsafe { GetAncestor(wnd, GA_ROOT) };
        if !is_windows_terminal(root) {
            return None;
        }

        if self.cached_snapshot.hwnd == root && !self.cached_snapshot.panes.is_empty() {
            for p in &self.cached_snapshot.panes {
                if rect_contains(&p.rect, pt.x, pt.y) {
                    return Some(root);
                }
            }
            return None;
        }

        let mut r = RECT::default();
        if unsafe { GetWindowRect(root, &mut r) }.is_ok() {
            let scale = get_dpi_scale_at_point(pt.x, pt.y);
            let top_excl = (42.0 * scale).round() as i32;
            if pt.y > r.top + top_excl
                && pt.x > r.left + 4
                && pt.x < r.right - 4
                && pt.y < r.bottom - 4
            {
                return Some(root);
            }
        }
        None
    }

    fn hit_divider_index(&self, pt: POINT) -> Option<usize> {
        if self.active_wt_hwnd.0.is_null() || self.cached_snapshot.dividers.is_empty() {
            return None;
        }
        let hit_half = 6;
        for (i, d) in self.cached_snapshot.dividers.iter().enumerate() {
            let in_band = if d.is_vertical {
                (pt.x - d.center).abs() <= hit_half && pt.y >= d.start + 3 && pt.y <= d.end - 3
            } else {
                (pt.y - d.center).abs() <= hit_half && pt.x >= d.start + 3 && pt.x <= d.end - 3
            };
            if in_band {
                let wnd = unsafe { WindowFromPoint(pt) };
                if !wnd.0.is_null() {
                    let root = unsafe { GetAncestor(wnd, GA_ROOT) };
                    if root == self.active_wt_hwnd || root == self.sash.hwnd {
                        return Some(i);
                    }
                }
            }
        }
        None
    }

    fn show_sash_for_index(&mut self, idx: usize) {
        if self.is_dragging_sash || FloatingMenu::is_visible() {
            return;
        }
        if let Some(d) = self.cached_snapshot.dividers.get(idx).cloned() {
            let wt = self.cached_snapshot.hwnd;
            if !wt.0.is_null() {
                self.sash.show_for_divider(wt, d, false);
            }
        }
    }

    fn hide_sash(&mut self) {
        self.hovered_divider_idx = None;
        self.sash.hide();
    }

    fn open_menu_at(&mut self, wt_hwnd: HWND, pt: POINT) {
        if wt_hwnd.0.is_null() {
            return;
        }
        self.hide_sash();

        unsafe {
            if GetForegroundWindow() != wt_hwnd {
                let _ = SetForegroundWindow(wt_hwnd);
            }
        }

        let snap = self.uia.inspect(wt_hwnd);
        let clicked = snap
            .panes
            .iter()
            .find(|p| rect_contains(&p.rect, pt.x, pt.y))
            .cloned();

        self.cached_snapshot = snap;
        self.active_wt_hwnd = wt_hwnd;

        let Some(clicked_pane) = clicked else {
            FloatingMenu::hide();
            return;
        };

        self.menu_target_wt = wt_hwnd;
        // Focus the clicked pane once now; our WS_EX_NOACTIVATE menu never steals focus from it
        self.uia.ensure_pane_focused(wt_hwnd, &clicked_pane, true);

        FloatingMenu::show_at(pt.x, pt.y);
    }

    fn handle_menu_action(&mut self, action: QuickAction) {
        let wt_hwnd = self.menu_target_wt;
        FloatingMenu::hide();

        if wt_hwnd.0.is_null() {
            return;
        }

        if action == QuickAction::MoreMenu {
            // Reserved for user's future custom actions
            return;
        }

        unsafe {
            if GetForegroundWindow() != wt_hwnd {
                let _ = SetForegroundWindow(wt_hwnd);
            }
        }

        let vk = match action {
            QuickAction::Paste => VK_PASTE,
            QuickAction::SplitRight => VK_SPLIT_RIGHT,
            QuickAction::SplitDown => VK_SPLIT_DOWN,
            QuickAction::ClosePane => VK_CLOSE_PANE,
            QuickAction::MoreMenu => return,
        };

        send_virtual_key(vk);

        if action != QuickAction::Paste {
            self.schedule_delayed_refreshes();
        }
    }

    fn begin_drag_session(&mut self, div_idx: usize) {
        let wt_hwnd = self.cached_snapshot.hwnd;
        if wt_hwnd.0.is_null() {
            self.is_dragging_sash = false;
            return;
        }

        // Grab a fresh UIA snapshot so pane rects & divider geometry are 100% up-to-date
        let prev_div = self.cached_snapshot.dividers.get(div_idx).cloned();
        let fresh = self.uia.inspect(wt_hwnd);
        let divider = match prev_div {
            Some(ref pd) => find_matching_divider(&fresh, pd, pd.center).or_else(|| fresh.dividers.get(div_idx).cloned()),
            None => fresh.dividers.get(div_idx).cloned(),
        };
        self.cached_snapshot = fresh;

        let Some(divider) = divider else {
            self.is_dragging_sash = false;
            return;
        };

        FloatingMenu::hide();

        let (active_pane, alt_pane) = if !divider.first_has_outer_neighbor {
            (divider.first_pane.clone(), divider.second_pane.clone())
        } else if !divider.second_has_outer_neighbor {
            (divider.second_pane.clone(), divider.first_pane.clone())
        } else {
            (divider.first_pane.clone(), divider.second_pane.clone())
        };

        let last_div_pos = divider.center as f64;
        let step_px = (divider.span_size as f64 * 0.05).max(18.0);

        self.sash.show_for_divider(wt_hwnd, divider.clone(), true);

        unsafe {
            if GetForegroundWindow() != wt_hwnd {
                let _ = SetForegroundWindow(wt_hwnd);
            }
        }
        let was_focused = self.uia.ensure_pane_focused(wt_hwnd, &active_pane, true);
        let ready_at = if was_focused {
            Instant::now()
        } else {
            Instant::now() + Duration::from_millis(35)
        };

        self.drag_session = Some(DragSession {
            divider,
            wt_hwnd,
            active_pane,
            alt_pane,
            tried_alt: false,
            tried_click_focus: false,
            last_div_pos,
            step_px,
            last_move_dir: 0,
            stuck_dir: 0,
            ready_at,
            pending_send_at: None,
            pending_pre_pos: last_div_pos,
            pending_dir: 0,
        });

        unsafe {
            SetTimer(Some(self.msg_hwnd), TIMER_DRAG, 20, None);
        }
    }

    fn on_drag_tick(&mut self) {
        if !self.is_dragging_sash || self.drag_session.is_none() {
            unsafe {
                let _ = KillTimer(Some(self.msg_hwnd), TIMER_DRAG);
            }
            return;
        }

        // Note: Do NOT check GetAsyncKeyState(VK_LBUTTON) here — because WH_MOUSE_LL swallowed
        // WM_LBUTTONDOWN, Windows does not mark VK_LBUTTON down in the async key state table.
        // Physical WM_LBUTTONUP in WH_MOUSE_LL (and Esc / focus loss) terminates the drag cleanly.
        let fg = unsafe { GetForegroundWindow() };
        if let Some(ref s) = self.drag_session {
            if fg != s.wt_hwnd && !is_own_window(fg) {
                self.end_drag_session();
                return;
            }
        }

        let now = Instant::now();
        let mut pt = POINT::default();
        if unsafe { GetCursorPos(&mut pt) }.is_err() {
            return;
        }

        // Phase 1: If a resize keystroke is currently in flight, poll UIA asynchronously until WT applies it
        let pending_info = self.drag_session.as_ref().and_then(|s| {
            s.pending_send_at.map(|sent| {
                (
                    s.wt_hwnd,
                    s.divider.clone(),
                    s.pending_pre_pos,
                    s.pending_dir,
                    sent,
                )
            })
        });

        if let Some((wt_hwnd, prev_div, pre_pos, pending_dir, sent_at)) = pending_info {
            let updated = self.uia.inspect(wt_hwnd);
            if let Some(matched) =
                find_matching_divider(&updated, &prev_div, pre_pos.round() as i32)
            {
                let moved = (matched.center as f64 - pre_pos).abs();
                if moved >= 2.0 {
                    if let Some(sess) = self.drag_session.as_mut() {
                        if (10.0..=220.0).contains(&moved) {
                            sess.step_px = sess.step_px * 0.4 + moved * 0.6;
                        }
                        sess.last_div_pos = matched.center as f64;
                        sess.last_move_dir = pending_dir;
                        sess.divider = matched.clone();
                        sess.pending_send_at = None;
                        sess.stuck_dir = 0;
                    }
                    self.sash.move_to_center(matched.center);
                    self.cached_snapshot = updated;
                    return;
                }
            }

            // Give Windows Terminal up to 160ms to complete a multi-pane ConPTY/XAML resize
            if sent_at.elapsed() < Duration::from_millis(160) {
                return;
            }

            // Timed out without movement -> try stronger focus or alternate pane once before declaring limit
            let recovery = self.drag_session.as_mut().map(|s| {
                s.pending_send_at = None;
                if !s.tried_click_focus {
                    s.tried_click_focus = true;
                    s.ready_at = now + Duration::from_millis(40);
                    Some((s.active_pane.clone(), true))
                } else if !s.tried_alt {
                    s.tried_alt = true;
                    std::mem::swap(&mut s.active_pane, &mut s.alt_pane);
                    s.ready_at = now + Duration::from_millis(40);
                    Some((s.active_pane.clone(), false))
                } else {
                    s.stuck_dir = pending_dir;
                    None
                }
            });

            if let Some(Some((pane, force_click))) = recovery {
                if force_click {
                    let cx = pane.rect.left + ((pane.rect.right - pane.rect.left) / 4).clamp(6, 20);
                    let cy = pane.rect.top + ((pane.rect.bottom - pane.rect.top) / 4).clamp(6, 20);
                    crate::win_util::click_and_restore(cx, cy);
                } else {
                    self.uia.ensure_pane_focused(wt_hwnd, &pane, true);
                }
            }
            return;
        }

        // Phase 2: Ready to check cursor delta and dispatch next resize step
        let Some(sess) = self.drag_session.as_mut() else {
            return;
        };

        if now < sess.ready_at {
            return;
        }

        let cursor_coord = if sess.divider.is_vertical {
            pt.x as f64
        } else {
            pt.y as f64
        };
        let delta = cursor_coord - sess.last_div_pos;
        let dir = if delta > 0.0 {
            1
        } else if delta < 0.0 {
            -1
        } else {
            0
        };
        if dir == 0 {
            return;
        }

        if sess.stuck_dir != 0 {
            if dir == sess.stuck_dir {
                return;
            }
            sess.stuck_dir = 0;
        }

        // Hysteresis threshold: responsive (~36%) in current drag direction, anti-oscillation (~68%) to reverse
        let ratio = if sess.last_move_dir != 0 && dir != sess.last_move_dir {
            0.68
        } else {
            0.36
        };
        let threshold = (sess.step_px * ratio).max(10.0);
        if delta.abs() < threshold {
            return;
        }

        let vk = if sess.divider.is_vertical {
            if dir > 0 {
                VK_RESIZE_RIGHT
            } else {
                VK_RESIZE_LEFT
            }
        } else if dir > 0 {
            VK_RESIZE_DOWN
        } else {
            VK_RESIZE_UP
        };

        sess.pending_send_at = Some(now);
        sess.pending_pre_pos = sess.last_div_pos;
        sess.pending_dir = dir;

        send_virtual_key(vk);
    }

    fn end_drag_session(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.msg_hwnd), TIMER_DRAG);
        }
        self.is_dragging_sash = false;
        self.drag_session = None;
        self.sash.set_dragging_visual(false);
        self.hide_sash();
        self.schedule_delayed_refreshes();
    }

    fn schedule_delayed_refreshes(&self) {
        // Wait for Windows Terminal to finish layout updates before refreshing cache
        unsafe {
            SetTimer(Some(self.msg_hwnd), TIMER_DELAYED_1, 180, None);
            SetTimer(Some(self.msg_hwnd), TIMER_DELAYED_2, 480, None);
        }
    }

    fn refresh_active_terminal(&mut self) {
        if self.is_dragging_sash {
            return;
        }
        let fg = unsafe { GetForegroundWindow() };
        if is_own_window(fg) {
            return;
        }
        if !is_windows_terminal(fg) || unsafe { IsIconic(fg).as_bool() } {
            self.active_wt_hwnd = HWND::default();
            self.cached_snapshot = TerminalSnapshot::default();
            FloatingMenu::hide();
            self.hide_sash();
            return;
        }

        self.active_wt_hwnd = fg;
        self.cached_snapshot = self.uia.inspect(fg);

        if self.cached_snapshot.dividers.is_empty() {
            self.hide_sash();
        } else if let Some(idx) = self.hovered_divider_idx {
            if idx >= self.cached_snapshot.dividers.len() {
                self.hide_sash();
            }
        }
    }
}

impl Drop for Controller {
    fn drop(&mut self) {
        CTRL_PTR.with(|c| c.set(std::ptr::null_mut()));
        unsafe {
            let _ = KillTimer(Some(self.msg_hwnd), TIMER_SYNC);
            let _ = KillTimer(Some(self.msg_hwnd), TIMER_DEBOUNCE);
            let _ = KillTimer(Some(self.msg_hwnd), TIMER_DRAG);
            let _ = KillTimer(Some(self.msg_hwnd), TIMER_DELAYED_1);
            let _ = KillTimer(Some(self.msg_hwnd), TIMER_DELAYED_2);

            if !self.mouse_hook.0.is_null() {
                let _ = UnhookWindowsHookEx(self.mouse_hook);
            }
            if !self.key_hook.0.is_null() {
                let _ = UnhookWindowsHookEx(self.key_hook);
            }
            if !self.fg_event_hook.0.is_null() {
                let _ = UnhookWinEvent(self.fg_event_hook);
            }
            if !self.loc_event_hook.0.is_null() {
                let _ = UnhookWinEvent(self.loc_event_hook);
            }
        }
        self.sash.hide();
        FloatingMenu::destroy();
        if !self.msg_hwnd.0.is_null() {
            unsafe {
                let _ = DestroyWindow(self.msg_hwnd);
            }
        }
    }
}

fn find_matching_divider(
    snap: &TerminalSnapshot,
    prev: &DividerInfo,
    prev_center: i32,
) -> Option<DividerInfo> {
    let prev_mid = (prev.start + prev.end) / 2;
    let mut best: Option<&DividerInfo> = None;
    let mut best_dist = i32::MAX;

    for cand in &snap.dividers {
        if cand.is_vertical != prev.is_vertical {
            continue;
        }
        if prev_mid < cand.start - 10 || prev_mid > cand.end + 10 {
            continue;
        }
        let dist = (cand.center - prev_center).abs();
        if dist < best_dist {
            best_dist = dist;
            best = Some(cand);
        }
    }
    best.cloned()
}

fn create_message_window() -> Option<HWND> {
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let class_name = w!("LiteRightC_MsgWindow");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(msg_wnd_proc),
            hInstance: hinst.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassW(&wc);

        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class_name,
            w!(""),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(hinst.into()),
            None,
        )
        .ok()
    }
}

unsafe extern "system" fn msg_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_APP_OPEN_MENU => {
            with_ctrl(|c| {
                let wt = c.pending_open_wt;
                let pt = c.pending_open_pt;
                c.open_menu_at(wt, pt);
            });
            return LRESULT(0);
        }
        WM_APP_HIDE_MENU => {
            FloatingMenu::hide();
            return LRESULT(0);
        }
        WM_APP_SHOW_SASH => {
            with_ctrl(|c| c.show_sash_for_index(wparam.0));
            return LRESULT(0);
        }
        WM_APP_HIDE_SASH => {
            with_ctrl(|c| c.hide_sash());
            return LRESULT(0);
        }
        WM_APP_BEGIN_DRAG => {
            with_ctrl(|c| {
                let idx = c.pending_drag_divider_idx;
                c.begin_drag_session(idx);
            });
            return LRESULT(0);
        }
        WM_APP_END_DRAG => {
            with_ctrl(|c| c.end_drag_session());
            return LRESULT(0);
        }
        WM_APP_REFRESH => {
            with_ctrl(|c| c.refresh_active_terminal());
            return LRESULT(0);
        }
        WM_APP_DEBOUNCE_REFRESH => {
            unsafe {
                SetTimer(Some(hwnd), TIMER_DEBOUNCE, 100, None);
            }
            return LRESULT(0);
        }
        WM_APP_MENU_ACTION => {
            let action = match wparam.0 {
                0 => QuickAction::Paste,
                1 => QuickAction::SplitRight,
                2 => QuickAction::SplitDown,
                3 => QuickAction::ClosePane,
                4 => QuickAction::MoreMenu,
                _ => return LRESULT(0),
            };
            with_ctrl(|c| c.handle_menu_action(action));
            return LRESULT(0);
        }
        WM_TIMER => {
            match wparam.0 {
                TIMER_SYNC => {
                    with_ctrl(|c| c.refresh_active_terminal());
                }
                TIMER_DEBOUNCE => {
                    unsafe {
                        let _ = KillTimer(Some(hwnd), TIMER_DEBOUNCE);
                    }
                    with_ctrl(|c| c.refresh_active_terminal());
                }
                TIMER_DRAG => {
                    with_ctrl(|c| c.on_drag_tick());
                }
                TIMER_DELAYED_1 | TIMER_DELAYED_2 => {
                    unsafe {
                        let _ = KillTimer(Some(hwnd), wparam.0);
                    }
                    with_ctrl(|c| c.refresh_active_terminal());
                }
                _ => {}
            }
            return LRESULT(0);
        }
        _ => {}
    }

    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    event_type: u32,
    hwnd: HWND,
    id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    with_ctrl(|c| {
        if event_type == EVENT_OBJECT_LOCATIONCHANGE {
            if id_object != 0 || hwnd.0.is_null() || hwnd != c.active_wt_hwnd {
                return;
            }
            unsafe {
                let _ = PostMessageW(
                    Some(c.msg_hwnd),
                    WM_APP_DEBOUNCE_REFRESH,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
            return;
        }
        if event_type == EVENT_SYSTEM_FOREGROUND
            || event_type == EVENT_SYSTEM_MINIMIZESTART
            || event_type == EVENT_SYSTEM_MINIMIZEEND
        {
            unsafe {
                let _ = PostMessageW(Some(c.msg_hwnd), WM_APP_REFRESH, WPARAM(0), LPARAM(0));
            }
        }
    });
}

unsafe extern "system" fn key_hook_proc(n_code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if n_code >= 0 {
        let msg = wparam.0 as u32;
        if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
            let kb = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
            if kb.vkCode == VK_ESCAPE.0 as u32 {
                let handled = with_ctrl(|c| {
                    let mut swallowed = false;
                    if FloatingMenu::is_visible() {
                        unsafe {
                            let _ =
                                PostMessageW(Some(c.msg_hwnd), WM_APP_HIDE_MENU, WPARAM(0), LPARAM(0));
                        }
                        swallowed = true;
                    }
                    if c.is_dragging_sash {
                        unsafe {
                            let _ =
                                PostMessageW(Some(c.msg_hwnd), WM_APP_END_DRAG, WPARAM(0), LPARAM(0));
                        }
                        swallowed = true;
                    }
                    swallowed
                })
                .unwrap_or(false);
                if handled {
                    return LRESULT(1);
                }
            }
        }
    }
    unsafe { CallNextHookEx(None, n_code, wparam, lparam) }
}

unsafe extern "system" fn mouse_hook_proc(n_code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if n_code >= 0 {
        let msg = wparam.0 as u32;
        if msg == WM_MOUSEMOVE {
            let hs = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
            if (hs.flags & LLMHF_INJECTED) == 0 {
                let pt = hs.pt;
                with_ctrl(|c| {
                    if c.is_dragging_sash
                        || FloatingMenu::is_visible()
                        || c.cached_snapshot.dividers.is_empty()
                    {
                        return;
                    }
                    let new_hover = c.hit_divider_index(pt);
                    if new_hover != c.hovered_divider_idx {
                        c.hovered_divider_idx = new_hover;
                        unsafe {
                            if let Some(idx) = new_hover {
                                let _ = PostMessageW(
                                    Some(c.msg_hwnd),
                                    WM_APP_SHOW_SASH,
                                    WPARAM(idx),
                                    LPARAM(0),
                                );
                            } else {
                                let _ = PostMessageW(
                                    Some(c.msg_hwnd),
                                    WM_APP_HIDE_SASH,
                                    WPARAM(0),
                                    LPARAM(0),
                                );
                            }
                        }
                    }
                });
            }
            return unsafe { CallNextHookEx(None, n_code, wparam, lparam) };
        }

        if msg == WM_LBUTTONDOWN
            || msg == WM_LBUTTONUP
            || msg == WM_MBUTTONDOWN
            || msg == WM_RBUTTONDOWN
            || msg == WM_RBUTTONUP
        {
            let hs = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
            if (hs.flags & LLMHF_INJECTED) != 0 {
                return unsafe { CallNextHookEx(None, n_code, wparam, lparam) };
            }

            let pt = hs.pt;
            let swallow = with_ctrl(|c| {
                // Finish active drag cleanly from anywhere on screen
                if c.is_dragging_sash {
                    if msg == WM_LBUTTONUP {
                        c.is_dragging_sash = false;
                        unsafe {
                            let _ =
                                PostMessageW(Some(c.msg_hwnd), WM_APP_END_DRAG, WPARAM(0), LPARAM(0));
                        }
                        return true;
                    }
                    return false;
                }

                // Handle clicks while floating menu is visible
                if FloatingMenu::is_visible() {
                    let inside = FloatingMenu::contains_card_point(pt.x, pt.y);
                    if inside {
                        return msg == WM_RBUTTONDOWN || msg == WM_RBUTTONUP;
                    }
                    if msg == WM_LBUTTONDOWN || msg == WM_MBUTTONDOWN {
                        unsafe {
                            let _ =
                                PostMessageW(Some(c.msg_hwnd), WM_APP_HIDE_MENU, WPARAM(0), LPARAM(0));
                        }
                    }
                }

                // Left-click on a pane divider -> start drag
                if msg == WM_LBUTTONDOWN {
                    if let Some(idx) = c.hit_divider_index(pt) {
                        c.is_dragging_sash = true;
                        c.pending_drag_divider_idx = idx;
                        unsafe {
                            let _ = PostMessageW(
                                Some(c.msg_hwnd),
                                WM_APP_BEGIN_DRAG,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                        return true;
                    }
                }

                // Right-click inside Windows Terminal content
                if msg == WM_RBUTTONDOWN {
                    if !is_shift_held() {
                        if let Some(wt) = c.is_point_in_terminal_content(pt) {
                            c.swallowing_right = true;
                            c.right_down_pt = pt;
                            c.right_down_wt = wt;
                            return true;
                        }
                    }
                    if FloatingMenu::is_visible() {
                        unsafe {
                            let _ =
                                PostMessageW(Some(c.msg_hwnd), WM_APP_HIDE_MENU, WPARAM(0), LPARAM(0));
                        }
                    }
                } else if msg == WM_RBUTTONUP && c.swallowing_right {
                    c.swallowing_right = false;
                    let dx = (pt.x - c.right_down_pt.x).abs();
                    let dy = (pt.y - c.right_down_pt.y).abs();
                    if dx <= 14 && dy <= 14 && !c.right_down_wt.0.is_null() {
                        c.pending_open_wt = c.right_down_wt;
                        c.pending_open_pt = pt;
                        unsafe {
                            let _ = PostMessageW(
                                Some(c.msg_hwnd),
                                WM_APP_OPEN_MENU,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    }
                    return true;
                }

                false
            })
            .unwrap_or(false);

            if swallow {
                return LRESULT(1);
            }
        }
    }

    unsafe { CallNextHookEx(None, n_code, wparam, lparam) }
}
