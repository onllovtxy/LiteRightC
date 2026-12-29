use crate::win_util::{click_and_restore, rect_contains, rect_height, rect_width};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationCacheRequest, IUIAutomationCondition,
    TreeScope_Descendants, UIA_BoundingRectanglePropertyId, UIA_ClassNamePropertyId,
    UIA_HasKeyboardFocusPropertyId, UIA_IsOffscreenPropertyId,
};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsIconic, IsWindowVisible};

#[derive(Clone, Debug)]
pub struct PaneInfo {
    pub rect: RECT,
    pub has_focus: bool,
}

#[derive(Clone, Debug)]
pub struct DividerInfo {
    pub is_vertical: bool,
    pub center: i32,
    pub start: i32,
    pub end: i32,
    pub span_size: i32,
    pub first_pane: PaneInfo,
    pub second_pane: PaneInfo,
    pub first_has_outer_neighbor: bool,
    pub second_has_outer_neighbor: bool,
}

#[derive(Clone, Default)]
pub struct TerminalSnapshot {
    pub hwnd: HWND,
    pub panes: Vec<PaneInfo>,
    pub dividers: Vec<DividerInfo>,
}

pub struct UiaClient {
    automation: IUIAutomation,
    term_cond: IUIAutomationCondition,
    cache_req: IUIAutomationCacheRequest,
}

impl UiaClient {
    pub fn new() -> Option<Self> {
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

    pub fn inspect(&self, wt_hwnd: HWND) -> TerminalSnapshot {
        let mut snap = TerminalSnapshot {
            hwnd: wt_hwnd,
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
                let has_focus = el
                    .CachedHasKeyboardFocus()
                    .map(|b| b.as_bool())
                    .unwrap_or(false);
                snap.panes.push(PaneInfo { rect: r, has_focus });
            }
        }

        build_dividers(&mut snap);
        snap
    }

    pub fn ensure_pane_focused(&self, wt_hwnd: HWND, pane: &PaneInfo) {
        if wt_hwnd.0.is_null() || pane.has_focus {
            return;
        }

        let focused = unsafe {
            let mut ok = false;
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
                                    if !already {
                                        if el.SetFocus().is_ok() {
                                            // SetFocus is async on XAML TermControl; trust success without warping cursor
                                            ok = true;
                                        }
                                    } else {
                                        ok = true;
                                    }
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            ok
        };

        if !focused {
            let cx = pane.rect.left + (rect_width(&pane.rect) / 4).clamp(4, 16);
            let cy = pane.rect.top + (rect_height(&pane.rect) / 4).clamp(4, 16);
            click_and_restore(cx, cy);
        }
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
