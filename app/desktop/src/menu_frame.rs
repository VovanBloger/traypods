//! The menu manager creates a top-level HWND for each level. Only adapt a
//! window on this UI thread whose HMENU belongs to the currently tracked tree.
use super::*;
use windows_sys::Win32::{Graphics::Dwm::*, System::Threading::GetCurrentThreadId};

struct Find {
    menu: HMENU,
    hwnd: HWND,
}

unsafe extern "system" fn find(hwnd: HWND, data: LPARAM) -> i32 {
    let mut class = [0u16; 8];
    if GetClassNameW(hwnd, class.as_mut_ptr(), 8) != 6 || class[..6] != [35, 51, 50, 55, 54, 56] {
        return 1;
    }
    let search = &mut *(data as *mut Find);
    let mut bar = MENUBARINFO {
        cbSize: bytes::<MENUBARINFO>(),
        ..Default::default()
    };
    if GetMenuBarInfo(hwnd, OBJID_CLIENT, 0, &mut bar) != 0 && bar.hMenu == search.menu {
        search.hwnd = hwnd;
        return 0;
    }
    1
}

pub(super) unsafe fn window(menu: HMENU) -> HWND {
    let mut search = Find {
        menu,
        hwnd: null_mut(),
    };
    EnumThreadWindows(
        GetCurrentThreadId(),
        Some(find),
        (&mut search as *mut Find) as isize,
    );
    search.hwnd
}

unsafe fn set(h: HWND, attribute: i32, value: u32) -> bool {
    DwmSetWindowAttribute(h, attribute as u32, (&value as *const u32).cast(), 4) >= 0
}

unsafe fn parent_of(style: &Style, child: HMENU) -> Option<HMENU> {
    style
        .rows
        .iter()
        .find(|r| r.branch && GetSubMenu(r.menu, r.index as i32) == child)
        .map(|row| row.menu)
}

// Keep nested popups going away from the root, even if USER32 restarts
// its "prefer right" decision when a deeper popup is narrower.
const LEFT: usize = 1 << 29;
const RIGHT: usize = 1 << 30;
const CLIP: usize = 1 << 31;

// Only the narrow strip shared by two visible popup edges is protected.
// A cursor crossing it must not select a row on a menu further behind.
#[derive(Default)]
pub(super) struct Gaps(core::cell::RefCell<Vec<(HMENU, HWND, HWND)>>);
impl Gaps {
    pub(super) fn close(&self, menu: HMENU) {
        self.0.borrow_mut().retain(|e| e.0 != menu);
    }
    pub(super) unsafe fn contains(&self, point: POINT, gap: i32) -> bool {
        self.0.borrow().iter().rev().any(|&(_, parent, child)| {
            let (mut a, mut b) = (RECT::default(), RECT::default());
            IsWindowVisible(child) != 0
                && GetWindowRect(parent, &mut a) != 0
                && GetWindowRect(child, &mut b) != 0
                && between(a, b, point, gap)
        })
    }
}
pub(super) fn between(a: RECT, b: RECT, p: POINT, gap: i32) -> bool {
    let (left, right) = if a.left < b.left { (a, b) } else { (b, a) };
    p.x >= left.right
        && p.x < right.left
        && right.left - left.right <= gap
        && p.y >= a.top.max(b.top)
        && p.y < a.bottom.min(b.bottom)
}

unsafe fn direction(style: &Style, parent_menu: HMENU, parent: HWND) -> usize {
    let Some(grandparent) = parent_of(style, parent_menu) else {
        return 0;
    };
    let mut a = RECT::default();
    let mut b = RECT::default();
    if GetWindowRect(window(grandparent), &mut a) == 0 || GetWindowRect(parent, &mut b) == 0 {
        return 0;
    }
    if b.left < a.left {
        LEFT
    } else {
        RIGHT
    }
}

pub(super) unsafe fn prepare(style: &Style, menu: HMENU) {
    if style.pending.get() != menu {
        return;
    }
    style.pending.set(null_mut());
    let h = window(menu);
    if h.is_null() {
        style.pending.set(menu);
        return;
    }
    let (parent, side) = if let Some(p) = parent_of(style, menu) {
        let hwnd = window(p);
        (hwnd, direction(style, p, hwnd))
    } else {
        (null_mut(), 0)
    };
    let c = style.colors;
    let dark = core::ptr::eq(c, &theme::DARK);
    let bg = mix(c.top, c.bottom, 0.5);
    let edge = bgr(mix(bg, c.ink, if dark { 0.12 } else { 0.13 }));
    // Classic popup windows default to NC rendering off even on Windows 11.
    // Request the frame as well as the radius, and leave the shadow to Windows.
    let enabled = set(h, DWMWA_NCRENDERING_POLICY, DWMNCRP_ENABLED as u32);
    set(h, DWMWA_USE_IMMERSIVE_DARK_MODE, dark as u32);
    set(h, DWMWA_BORDER_COLOR, edge);
    let native = enabled && set(h, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND as u32);
    // Value-only context, safe even if the system retains a window past
    // TrackPopupMenu. No pointer to Style, the menu owner, or the calling stack.
    let gap = px(style.dpi, 4).clamp(1, 31);
    let props = edge as usize | (gap as usize) << 24 | side | if native { 0 } else { CLIP };
    if SetWindowSubclass(h, Some(frame), parent as usize, props) == 0 {
        return;
    }
    if !parent.is_null() {
        style.gaps.close(menu);
        style.gaps.0.borrow_mut().push((menu, parent, h));
    }
    if IsWindowVisible(h) != 0 {
        shown(h, parent, gap, props)
    }
}

unsafe fn shown(h: HWND, parent: HWND, gap: i32, props: usize) {
    // When a cached submenu is reopened, USER32 can skip measurement and
    // draw after positioning. Correct that one window before its first frame.
    let mut r = RECT::default();
    if GetWindowRect(h, &mut r) != 0 {
        let x = position(parent, r.left, width(r), gap, props & (LEFT | RIGHT));
        if x != r.left {
            SetWindowPos(
                h,
                null_mut(),
                x,
                r.top,
                0,
                0,
                SWP_NOZORDER | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
        if props & CLIP != 0 {
            clip(h, gap)
        }
    }
}

fn width(r: RECT) -> i32 {
    r.right - r.left
}

// Respect USER32's choice of side. Reserve a small clear space beside the
// parent. Only flip sides if needed, and keep Windows' scroll/column layout
// when this work area cannot accommodate both windows.
pub(super) fn offset(parent: RECT, work: RECT, x: i32, w: i32, gap: i32) -> i32 {
    if w <= 0 || work.right <= work.left || parent.left >= parent.right {
        return x;
    }
    let space_r = work.right - parent.right - w;
    let space_l = parent.left - work.left - w;
    let prefer_right = x + w / 2 >= parent.left + width(parent) / 2;
    if space_r >= 0 && (prefer_right || space_l < 0) {
        parent.right + space_r.min(gap)
    } else if space_l >= 0 {
        parent.left - w - space_l.min(gap)
    } else {
        x
    }
}

unsafe fn position(parent: HWND, x: i32, w: i32, gap: i32, side: usize) -> i32 {
    if parent.is_null()
        || IsWindowVisible(parent) == 0
        || GetWindowThreadProcessId(parent, null_mut()) != GetCurrentThreadId()
    {
        return x;
    }
    let mut r = RECT::default();
    if GetWindowRect(parent, &mut r) == 0 {
        return x;
    }
    let mut work = MONITORINFO {
        cbSize: bytes::<MONITORINFO>(),
        ..Default::default()
    };
    if GetMonitorInfoW(
        MonitorFromWindow(parent, MONITOR_DEFAULTTONEAREST),
        &mut work,
    ) == 0
    {
        return x;
    }
    let want = match side {
        LEFT => r.left - w,
        RIGHT => r.right,
        // Near the tray there may be room on the right for just one popup.
        // Start on the roomier side so the third level never doubles back
        // over the output list when the full cascade fits on the other side.
        _ if r.left - work.rcWork.left > work.rcWork.right - r.right => r.left - w,
        _ => r.right,
    };
    if work.rcWork.right - r.right < w && r.left - work.rcWork.left < w {
        return x;
    }
    offset(r, work.rcWork, want, w, gap)
}

unsafe fn place(parent: HWND, wp: &mut WINDOWPOS, gap: i32, side: usize) {
    if wp.flags & (SWP_NOMOVE | SWP_HIDEWINDOW) != 0 || parent.is_null() {
        return;
    }
    let mut child = RECT::default();
    let w = if wp.flags & SWP_NOSIZE == 0 {
        wp.cx
    } else if GetWindowRect(wp.hwnd, &mut child) != 0 {
        width(child)
    } else {
        return;
    };
    wp.x = position(parent, wp.x, w, gap, side);
}

// Windows 10 and non-composited sessions. An explicit region excludes the
// system rounding policy, so never combine the two methods on Windows 11.
unsafe fn clip(h: HWND, gap: i32) {
    let mut r = RECT::default();
    if GetWindowRect(h, &mut r) == 0 || width(r) < 2 || r.bottom <= r.top {
        return;
    }
    let d = gap * 4;
    let region = CreateRoundRectRgn(0, 0, width(r) + 1, r.bottom - r.top + 1, d, d);
    if !region.is_null() && SetWindowRgn(h, region, 0) == 0 {
        DeleteObject(region);
    }
}

unsafe fn border(h: HWND, dc: HDC, edge: u32) {
    let mut r = RECT::default();
    if dc.is_null() || GetWindowRect(h, &mut r) == 0 {
        return;
    }
    OffsetRect(&mut r, -r.left, -r.top);
    let old = SetDCBrushColor(dc, edge);
    FrameRect(dc, &r, GetStockObject(DC_BRUSH));
    SetDCBrushColor(dc, old);
}

unsafe extern "system" fn frame(
    h: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    let gap = (data >> 24 & 0x1f) as i32;
    let color = (data & 0xffffff) as u32;
    if msg == WM_NCDESTROY {
        RemoveWindowSubclass(h, Some(frame), id);
        return DefSubclassProc(h, msg, wp, lp);
    }
    let result = DefSubclassProc(h, msg, wp, lp);
    match msg {
        WM_WINDOWPOSCHANGING if lp != 0 => {
            let pos = &mut *(lp as *mut WINDOWPOS);
            place(id as HWND, pos, gap, data & (LEFT | RIGHT));
        }
        // A cached popup may attach during its fade, after CHANGING.
        // The corrective SetWindowPos never carries SWP_SHOWWINDOW.
        WM_WINDOWPOSCHANGED
            if lp != 0 && (*(lp as *const WINDOWPOS)).flags & SWP_SHOWWINDOW != 0 =>
        {
            shown(h, id as HWND, gap, data)
        }
        WM_NCPAINT => {
            let dc = GetWindowDC(h);
            if !dc.is_null() {
                border(h, dc, color);
                ReleaseDC(h, dc);
            }
        }
        WM_PRINT if (lp as i32 & PRF_NONCLIENT) != 0 => border(h, wp as HDC, color),
        _ => {}
    }
    result
}
