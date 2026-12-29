use crate::win_util::{click_and_restore, rect_contains, rect_height, rect_width};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationCacheRequest, IUIAutomationCondition,
    TreeScope_Descendants, UIA_BoundingRectanglePropertyId, UIA_ClassNamePropertyId,
    UIA_HasKeyboardFocusPropertyId, UIA_IsOffscreenPropertyId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, IsIconic, IsWindowVisible, PostMessageW,
};

#[derive(Clone, Debug)]
pub struct PaneInfo {
    pub rect: RECT,
}

#[derive(Clone, Debug)]
pub struct DividerInfo {
    pub is_vertical: bool,
    pub center: i32,
    pub start: i32,
    pub end: i32,
    pub span_size: i32,
    pub min_bound: i32,
    pub max_bound: i32,
    pub first_pane: PaneInfo,
    pub second_pane: PaneInfo,
    pub first_has_outer_neighbor: bool,
    pub second_has_outer_neighbor: bool,
}

#[derive(Clone, Default)]
pub struct TerminalSnapshot {
    pub hwnd_raw: isize,
    pub panes: Vec<PaneInfo>,
    pub dividers: Vec<DividerInfo>,
}

impl TerminalSnapshot {
    pub fn hwnd(&self) -> HWND {
        HWND(self.hwnd_raw as *mut _)
    }
}

pub enum UiaRequest {
    Refresh {
        wt_hwnd: isize,
    },
    PrepareMenu {
        wt_hwnd: isize,
        pt: POINT,
    },
    FocusForDrag {
        wt_hwnd: isize,
        pane: PaneInfo,
        token: u64,
        force_click: bool,
    },
    CalibrateDrag {
        wt_hwnd: isize,
        token: u64,
    },
    Shutdown,
}

pub enum UiaReply {
    Refreshed(TerminalSnapshot),
    MenuReady {
        snap: TerminalSnapshot,
        pt: POINT,
        has_pane: bool,
    },
    DragFocused {
        token: u64,
    },
    DragCalibrated {
        token: u64,
        snap: TerminalSnapshot,
    },
}

/// Dedicated background STA thread for all cross-process UIA COM calls so the main UI / WH_MOUSE_LL
/// thread NEVER blocks or stutters the mouse cursor while Windows Terminal is resizing panes.
pub struct UiaWorker {
    tx: mpsc::Sender<UiaRequest>,
    replies: Arc<Mutex<VecDeque<UiaReply>>>,
    join: Option<JoinHandle<()>>,
}

impl UiaWorker {
    pub fn spawn(notify_hwnd: HWND, notify_msg: u32) -> Option<Self> {
        let (tx, rx) = mpsc::channel::<UiaRequest>();
        let replies = Arc::new(Mutex::new(VecDeque::new()));
        let replies_bg = Arc::clone(&replies);
        let hwnd_raw = notify_hwnd.0 as isize;

        let handle = thread::Builder::new()
            .name("uia-worker".into())
            .stack_size(256 * 1024)
            .spawn(move || {
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                }

                let client = UiaClient::new();
                let post_reply = |reply: UiaReply| {
                    if let Ok(mut q) = replies_bg.lock() {
                        q.push_back(reply);
                    }
                    unsafe {
                        let _ = PostMessageW(
                            Some(HWND(hwnd_raw as *mut _)),
                            notify_msg,
                            WPARAM(0),
                            LPARAM(0),
                        );
                    }
                };

                while let Ok(first_req) = rx.recv() {
                    // Coalesce queued Refresh / CalibrateDrag requests to avoid backlog
                    let mut req = first_req;
                    let mut pending_batch = Vec::new();
                    while let Ok(next) = rx.try_recv() {
                        match (&req, &next) {
                            (UiaRequest::Refresh { .. }, UiaRequest::Refresh { .. }) => {
                                req = next;
                            }
                            (
                                UiaRequest::CalibrateDrag { .. },
                                UiaRequest::CalibrateDrag { .. },
                            ) => {
                                req = next;
                            }
                            _ => pending_batch.push(next),
                        }
                    }

                    let mut all = Vec::with_capacity(1 + pending_batch.len());
                    all.push(req);
                    all.extend(pending_batch);

                    let mut stop = false;
                    for item in all {
                        match item {
                            UiaRequest::Shutdown => {
                                stop = true;
                                break;
                            }
                            UiaRequest::Refresh { wt_hwnd } => {
                                if let Some(ref uia) = client {
                                    let snap = uia.inspect(HWND(wt_hwnd as *mut _));
                                    post_reply(UiaReply::Refreshed(snap));
                                }
                            }
                            UiaRequest::PrepareMenu { wt_hwnd, pt } => {
                                if let Some(ref uia) = client {
                                    let hwnd = HWND(wt_hwnd as *mut _);
                                    let snap = uia.inspect(hwnd);
                                    let clicked = snap
                                        .panes
                                        .iter()
                                        .find(|p| rect_contains(&p.rect, pt.x, pt.y))
                                        .cloned();
                                    let has_pane = if let Some(ref pane) = clicked {
                                        let _ = uia.ensure_pane_focused(hwnd, pane, false);
                                        true
                                    } else {
                                        false
                                    };
                                    post_reply(UiaReply::MenuReady { snap, pt, has_pane });
                                }
                            }
                            UiaRequest::FocusForDrag {
                                wt_hwnd,
                                pane,
                                token,
                                force_click,
                            } => {
                                if let Some(ref uia) = client {
                                    let hwnd = HWND(wt_hwnd as *mut _);
                                    let already = uia.ensure_pane_focused(hwnd, &pane, force_click);
                                    if !already {
                                        thread::sleep(Duration::from_millis(25));
                                    }
                                }
                                post_reply(UiaReply::DragFocused { token });
                            }
                            UiaRequest::CalibrateDrag { wt_hwnd, token } => {
                                if let Some(ref uia) = client {
                                    let snap = uia.inspect(HWND(wt_hwnd as *mut _));
                                    post_reply(UiaReply::DragCalibrated { token, snap });
                                }
                            }
                        }
                    }

                    if stop {
                        break;
                    }
                }

                drop(client);
                unsafe {
                    CoUninitialize();
                }
            })
            .ok()?;

        Some(Self {
            tx,
            replies,
            join: Some(handle),
        })
    }

    pub fn send(&self, req: UiaRequest) {
        let _ = self.tx.send(req);
    }

    pub fn drain_replies(&self) -> Vec<UiaReply> {
        let mut out = Vec::new();
        if let Ok(mut q) = self.replies.lock() {
            while let Some(r) = q.pop_front() {
                out.push(r);
            }
        }
        out
    }
}

impl Drop for UiaWorker {
    fn drop(&mut self) {
        let _ = self.tx.send(UiaRequest::Shutdown);
        if let Some(h) = self.join.take() {
            let _ = h.join();
        }
    }
}

struct UiaClient {
    automation: IUIAutomation,
    term_cond: IUIAutomationCondition,
    cache_req: IUIAutomationCacheRequest,
}

impl UiaClient {
    fn new() -> Option<Self> {
        unsafe {
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            let val = VARIANT::from("TermControl");
            let term_cond = automation
                .CreatePropertyCondition(UIA_ClassNamePropertyId, &val)
                .ok()?;
            let cache_req = automation.CreateCacheRequest().ok()?;
            cache_req.AddProperty(UIA_BoundingRectanglePropertyId).ok()?;
            cache_req.AddProperty(UIA_HasKeyboardFocusPropertyId).ok()?;
            cache_req.AddProperty(UIA_IsOffscreenPropertyId).ok()?;
            Some(Self {
                automation,
                term_cond,
                cache_req,
            })
        }
    }

    fn inspect(&self, wt_hwnd: HWND) -> TerminalSnapshot {
        let mut snap = TerminalSnapshot {
            hwnd_raw: wt_hwnd.0 as isize,
            panes: Vec::new(),
            dividers: Vec::new(),
        };

        if wt_hwnd.0.is_null() {
            return snap;
        }
        unsafe {
            if !IsWindowVisible(wt_hwnd).as_bool() || IsIconic(wt_hwnd).as_bool() {
                return snap;
            }
            let mut wr = RECT::default();
            if GetWindowRect(wt_hwnd, &mut wr).is_err() {
                return snap;
            }

            let Ok(root) = self.automation.ElementFromHandle(wt_hwnd) else {
                return snap;
            };
            let Ok(arr) = root.FindAllBuildCache(
                TreeScope_Descendants,
                &self.term_cond,
                &self.cache_req,
            ) else {
                return snap;
            };
            let count = arr.Length().unwrap_or(0);
            for i in 0..count {
                let Ok(el) = arr.GetElement(i) else { continue };
                let offscreen = el.CachedIsOffscreen().map(|b| b.as_bool()).unwrap_or(true);
                if offscreen {
                    continue;
                }
                let Ok(r) = el.CachedBoundingRectangle() else {
                    continue;
                };
                if rect_width(&r) < 24 || rect_height(&r) < 24 || r.left < -10000 || r.top < -10000
                {
                    continue;
                }
                snap.panes.push(PaneInfo { rect: r });
            }
        }

        build_dividers(&mut snap);
        snap
    }

    /// Returns `true` if focus was already on this pane, `false` if focus was just switched.
    fn ensure_pane_focused(&self, wt_hwnd: HWND, pane: &PaneInfo, force_click: bool) -> bool {
        if wt_hwnd.0.is_null() {
            return true;
        }

        if force_click {
            let cx = pane.rect.left + (rect_width(&pane.rect) / 4).clamp(6, 20);
            let cy = pane.rect.top + (rect_height(&pane.rect) / 4).clamp(6, 20);
            click_and_restore(cx, cy);
            return false;
        }

        let mut already_focused = false;
        let mut focus_requested = false;

        unsafe {
            if let Ok(root) = self.automation.ElementFromHandle(wt_hwnd) {
                if let Ok(arr) = root.FindAllBuildCache(
                    TreeScope_Descendants,
                    &self.term_cond,
                    &self.cache_req,
                ) {
                    let cx = (pane.rect.left + pane.rect.right) / 2;
                    let cy = (pane.rect.top + pane.rect.bottom) / 2;
                    let count = arr.Length().unwrap_or(0);
                    for i in 0..count {
                        if let Ok(el) = arr.GetElement(i) {
                            if let Ok(r) = el.CachedBoundingRectangle() {
                                if rect_contains(&r, cx, cy) {
                                    let already = el
                                        .CachedHasKeyboardFocus()
                                        .map(|b| b.as_bool())
                                        .unwrap_or(false);
                                    if already {
                                        already_focused = true;
                                    } else if el.SetFocus().is_ok() {
                                        focus_requested = true;
                                    }
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }

        if already_focused {
            return true;
        }

        if !focus_requested {
            let cx = pane.rect.left + (rect_width(&pane.rect) / 4).clamp(6, 20);
            let cy = pane.rect.top + (rect_height(&pane.rect) / 4).clamp(6, 20);
            click_and_restore(cx, cy);
        }

        false
    }
}

fn build_dividers(snap: &mut TerminalSnapshot) {
    let panes = &snap.panes;
    if panes.len() < 2 {
        return;
    }

    const MAX_GAP: i32 = 24;
    const MIN_OVERLAP: i32 = 24;

    for i in 0..panes.len() {
        for j in 0..panes.len() {
            if i == j {
                continue;
            }
            let a = &panes[i];
            let b = &panes[j];

            // Vertical divider: a left of b
            let h_gap = b.rect.left - a.rect.right;
            if (-2..=MAX_GAP).contains(&h_gap) {
                let ov_top = a.rect.top.max(b.rect.top);
                let ov_bot = a.rect.bottom.min(b.rect.bottom);
                if ov_bot - ov_top >= MIN_OVERLAP {
                    snap.dividers.push(DividerInfo {
                        is_vertical: true,
                        center: (a.rect.right + b.rect.left) / 2,
                        start: ov_top,
                        end: ov_bot,
                        span_size: (b.rect.right - a.rect.left).max(100),
                        min_bound: a.rect.left + 48,
                        max_bound: b.rect.right - 48,
                        first_pane: a.clone(),
                        second_pane: b.clone(),
                        first_has_outer_neighbor: has_neighbor(panes, i, -1, 0),
                        second_has_outer_neighbor: has_neighbor(panes, j, 1, 0),
                    });
                }
            }

            // Horizontal divider: a above b
            let v_gap = b.rect.top - a.rect.bottom;
            if (-2..=MAX_GAP).contains(&v_gap) {
                let ov_left = a.rect.left.max(b.rect.left);
                let ov_right = a.rect.right.min(b.rect.right);
                if ov_right - ov_left >= MIN_OVERLAP {
                    snap.dividers.push(DividerInfo {
                        is_vertical: false,
                        center: (a.rect.bottom + b.rect.top) / 2,
                        start: ov_left,
                        end: ov_right,
                        span_size: (b.rect.bottom - a.rect.top).max(100),
                        min_bound: a.rect.top + 48,
                        max_bound: b.rect.bottom - 48,
                        first_pane: a.clone(),
                        second_pane: b.clone(),
                        first_has_outer_neighbor: has_neighbor(panes, i, 0, -1),
                        second_has_outer_neighbor: has_neighbor(panes, j, 0, 1),
                    });
                }
            }
        }
    }
}

fn has_neighbor(panes: &[PaneInfo], target_idx: usize, dx: i32, dy: i32) -> bool {
    const MAX_GAP: i32 = 24;
    let t = &panes[target_idx].rect;
    for (idx, other) in panes.iter().enumerate() {
        if idx == target_idx {
            continue;
        }
        let o = &other.rect;
        if dx < 0 {
            let gap = t.left - o.right;
            let ov = t.bottom.min(o.bottom) - t.top.max(o.top);
            if (-2..=MAX_GAP).contains(&gap) && ov >= 20 {
                return true;
            }
        } else if dx > 0 {
            let gap = o.left - t.right;
            let ov = t.bottom.min(o.bottom) - t.top.max(o.top);
            if (-2..=MAX_GAP).contains(&gap) && ov >= 20 {
                return true;
            }
        } else if dy < 0 {
            let gap = t.top - o.bottom;
            let ov = t.right.min(o.right) - t.left.max(o.left);
            if (-2..=MAX_GAP).contains(&gap) && ov >= 20 {
                return true;
            }
        } else if dy > 0 {
            let gap = o.top - t.bottom;
            let ov = t.right.min(o.right) - t.left.max(o.left);
            if (-2..=MAX_GAP).contains(&gap) && ov >= 20 {
                return true;
            }
        }
    }
    false
}
