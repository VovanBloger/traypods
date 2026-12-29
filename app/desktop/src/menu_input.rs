//! Only process our own thread's modal menu. Keep the checklist in HMENU
//! until TrackPopupMenu returns, without re-entering App from USER32.
use super::*;
use core::{
    cell::Cell,
    ffi::c_void,
    sync::atomic::{AtomicPtr, Ordering},
};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;

// The no_std app has a single UI thread. Keep only the owner HWND here.
// Prepared is borrowed via with_owner for the lifetime of the modal loop.
static OWNER: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
pub(super) struct Filter(HHOOK);
impl Filter {
    pub(super) unsafe fn install(host: HWND) -> Option<Self> {
        OWNER
            .compare_exchange(null_mut(), host, Ordering::AcqRel, Ordering::Acquire)
            .ok()?;
        let hook = SetWindowsHookExW(WH_MSGFILTER, Some(filter), null_mut(), GetCurrentThreadId());
        if hook.is_null() {
            #[cfg(test)]
            println!("menu filter registration unavailable: {}", GetLastError());
            OWNER.store(null_mut(), Ordering::Release);
            return None; // Preserve the normal one-shot Win32 command path.
        }
        Some(Self(hook))
    }
}
impl Drop for Filter {
    fn drop(&mut self) {
        OWNER.store(null_mut(), Ordering::Release);
        unsafe {
            UnhookWindowsHookEx(self.0);
        }
    }
}
unsafe extern "system" fn filter(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == MSGF_MENU as i32 && lp != 0 {
        let m = &*(lp as *const MSG);
        if matches!(
            m.message,
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_LBUTTONUP | WM_KEYDOWN
        ) {
            let host = OWNER.load(Ordering::Acquire);
            if !host.is_null() && GetWindowThreadProcessId(host, null_mut()) == GetCurrentThreadId()
            {
                let ptr = GetWindowLongPtrW(host, GWLP_USERDATA) as *const Prepared;
                if let Some(menu) = ptr.as_ref() {
                    if !menu.in_context.get() && menu.input_event(m) {
                        return 1;
                    }
                }
            }
        }
    }
    CallNextHookEx(null_mut(), code, wp, lp)
}

#[derive(Default)]
pub(super) struct Selection {
    down: Cell<Option<u32>>,
    clicked: Cell<Option<u32>>,
    dirty: Cell<bool>,
}
impl Selection {
    pub(super) fn reset(&self) {
        self.down.set(None);
        self.clicked.set(None);
        self.dirty.set(false);
    }
    pub(super) fn validate(&self, cmd: u32) -> u32 {
        // A cascading submenu can cover the output list. A mouse gesture
        // that began in Settings must never dispatch the output underneath.
        if (cmd == CYCLE || (cmd >= FIRST && (cmd - FIRST) % ACTIONS == 0))
            && self.clicked.get().is_some_and(|click| click != cmd)
        {
            return 0;
        }
        cmd
    }
}

impl Prepared {
    fn checkbox(&self, id: u32) -> bool {
        self.native.devices.iter().any(|d| d.command + 2 == id)
    }
    unsafe fn hit(&self, point: POINT) -> u32 {
        // Use the frontmost popup at the actual event position. An ancestor
        // can contain the same screen point when the cascade changes sides.
        let hwnd = WindowFromPoint(point);
        let mut bar = MENUBARINFO {
            cbSize: bytes::<MENUBARINFO>(),
            ..Default::default()
        };
        if hwnd.is_null()
            || GetWindowThreadProcessId(hwnd, null_mut()) != GetCurrentThreadId()
            || GetMenuBarInfo(hwnd, OBJID_CLIENT, 0, &mut bar) == 0
            || bar.hMenu.is_null()
        {
            return 0;
        }
        let pos = MenuItemFromPoint(hwnd, bar.hMenu, point);
        if pos < 0 {
            return 0;
        }
        let cmd = GetMenuItemID(bar.hMenu, pos);
        if bar.hMenu == self.native.cycle && self.checkbox(cmd)
            || bar.hMenu == self.root() && cmd == CYCLE
            || self
                .native
                .devices
                .iter()
                .any(|d| d.source == bar.hMenu && d.command == cmd)
        {
            cmd
        } else {
            0
        }
    }
    unsafe fn input_event(&self, m: &MSG) -> bool {
        if m.message != WM_KEYDOWN
            && self
                .style
                .as_ref()
                .is_some_and(|s| s.gaps.contains(m.pt, px(s.dpi, 4)))
        {
            if m.message != WM_MOUSEMOVE {
                self.input.down.set(None);
                self.input.clicked.set(Some(0));
            }
            return true;
        }
        match m.message {
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let cmd = self.hit(m.pt);
                self.input.down.set(Some(cmd));
                self.input.clicked.set(Some(0));
                self.checkbox(cmd)
            }
            WM_LBUTTONUP => {
                let down = self.input.down.take();
                let cmd = self.hit(m.pt);
                let same = down == Some(cmd);
                self.input.clicked.set(Some(if same { cmd } else { 0 }));
                if same && self.checkbox(cmd) {
                    return self.toggle(cmd);
                }
                down.is_some_and(|id| self.checkbox(id)) || self.checkbox(cmd)
            }
            WM_KEYDOWN if m.wParam == VK_SPACE as usize || m.wParam == VK_RETURN as usize => {
                self.input.clicked.set(None);
                self.input.down.set(None);
                let cycle = self.native.cycle;
                let hwnd = frame::window(cycle);
                if !hwnd.is_null() && IsWindowVisible(hwnd) != 0 {
                    for d in &self.native.devices {
                        let cmd = d.command + 2;
                        let state = GetMenuState(cycle, cmd, MF_BYCOMMAND);
                        if state != u32::MAX && state & MF_HILITE != 0 {
                            return m.lParam & (1 << 30) != 0 || self.toggle(cmd);
                        }
                    }
                }
                false
            }
            _ => false,
        }
    }
    unsafe fn toggle(&self, cmd: u32) -> bool {
        let cycle = self.native.cycle;
        let state = GetMenuState(cycle, cmd, MF_BYCOMMAND);
        if state & MFS_DISABLED != 0 {
            return false;
        }
        let mark = (state ^ MF_CHECKED) & MF_CHECKED;
        if CheckMenuItem(cycle, cmd, MF_BYCOMMAND | mark) == u32::MAX {
            return false;
        }
        self.input.dirty.set(true);
        let any = self.native.devices.iter().any(|d| {
            if !d.alternative {
                return false;
            }
            let flags = GetMenuState(cycle, d.command + 2, MF_BYCOMMAND);
            flags != u32::MAX && flags & MF_CHECKED != 0
        });
        let old = GetMenuState(self.root(), CYCLE, MF_BYCOMMAND);
        if (old & MFS_DISABLED == 0) != any {
            EnableMenuItem(
                self.root(),
                CYCLE,
                MF_BYCOMMAND | if any { MF_ENABLED } else { MF_GRAYED },
            );
            repaint(self.root());
        }
        repaint(cycle);
        true
    }
    pub(in crate::ui) fn cycle_changes(&self, ds: &[Device], s: &Settings) -> Option<Settings> {
        if !self.input.dirty.get() {
            return None;
        }
        let mut next = None;
        for d in &self.native.devices {
            let id = &ds.get(((d.command - FIRST) / ACTIONS) as usize)?.id;
            let state = unsafe { GetMenuState(self.native.cycle, d.command + 2, MF_BYCOMMAND) };
            if state == u32::MAX {
                continue;
            }
            let checked = state & MF_CHECKED != 0;
            if checked != s.rule(id)?.in_cycle {
                next.get_or_insert_with(|| s.clone()).edit(id)?.in_cycle = checked;
            }
        }
        next
    }
}
unsafe fn repaint(menu: HMENU) {
    let window = frame::window(menu);
    if !window.is_null() {
        RedrawWindow(window, null(), null_mut(), RDW_INVALIDATE | RDW_UPDATENOW);
    }
}
