//! Owner-drawn Win32 popup. Windows still owns hit testing, keyboard
//! navigation, submenus, scrolling and the command returned to the app.
use super::*;
use crate::art::mix;
#[path = "menu_frame.rs"]
mod frame;
#[path = "menu_input.rs"]
mod input;
#[cfg(feature = "airpods-controls")]
#[path = "listening_menu.rs"]
mod listening;
#[cfg(test)]
#[path = "menu_tests.rs"]
mod tests;
use windows_sys::Win32::UI::{
    Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW, MSAAMENUINFO, MSAA_MENU_SIG},
    Controls::{
        DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODS_CHECKED, ODS_DISABLED, ODS_GRAYED, ODS_SELECTED,
        ODT_MENU,
    },
};

// Drop order matters: destroy the menu tree before its image handles,
// accessibility strings and background brush.
pub(super) struct Prepared {
    native: MenuTree,
    style: Option<Style>,
    in_context: core::cell::Cell<bool>,
    command: core::cell::Cell<u32>,
    input: input::Selection,
    #[cfg(feature = "airpods-controls")]
    pub(super) listening: listening::Listening,
}

impl Prepared {
    pub(super) fn plain(native: MenuTree) -> Self {
        Self {
            native,
            style: None,
            in_context: core::cell::Cell::new(false),
            command: core::cell::Cell::new(0),
            input: input::Selection::default(),
            #[cfg(feature = "airpods-controls")]
            listening: Default::default(),
        }
    }
    pub(super) fn new(
        native: MenuTree,
        colors: &'static Palette,
        dpi: u32,
        work_width: i32,
    ) -> Option<Self> {
        let mut menu = Self::plain(native);
        let root = menu.root();
        let style = Style::new(colors, dpi)?;
        menu.style = Some(style);
        let style = menu.style.as_mut()?;
        unsafe {
            style.collect(root, Some(&menu.native), work_width)?;
            for device in &menu.native.devices {
                style.collect(device.options.0, None, work_width)?;
            }
            style.apply()?;
        }
        Some(menu)
    }
    pub(super) fn root(&self) -> HMENU {
        self.native.root.0
    }
    #[cfg(test)]
    pub(super) fn themed(&self) -> bool {
        self.style.is_some()
    }
    fn with_owner<R>(&self, hwnd: HWND, run: impl FnOnce() -> R) -> R {
        // The host belongs only to this UI thread. TrackPopupMenu invokes
        // the owner synchronously; the data is never attached to a posted event.
        struct Restore(HWND, isize);
        impl Drop for Restore {
            fn drop(&mut self) {
                unsafe {
                    SetWindowLongPtrW(self.0, GWLP_USERDATA, self.1);
                }
            }
        }
        let _guard = unsafe {
            Restore(
                hwnd,
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, self as *const Prepared as isize),
            )
        };
        run()
    }
    pub(super) fn track(&self, host: HWND, p: POINT) -> u32 {
        self.command.set(0);
        self.with_owner(host, || unsafe {
            self.input.reset();
            let _filter = input::Filter::install(host);
            // Only left-click activates a device. Right-click is handled via
            // WM_MENURBUTTONUP, never as a second route-selection gesture.
            let result = TrackPopupMenu(
                self.root(),
                TPM_RIGHTALIGN | TPM_BOTTOMALIGN | TPM_LEFTBUTTON | TPM_RETURNCMD,
                p.x,
                p.y,
                0,
                host,
                null(),
            ) as u32;
            match self.command.take() {
                0 => self.input.validate(result),
                chosen => chosen,
            }
        })
    }
    unsafe fn shortcut(&self, host: HWND, menu: HMENU, index: usize) {
        if self.in_context.get() {
            return;
        }
        let Some(opts) = self.native.options_for(menu, index) else {
            return;
        };
        let parent = frame::window(menu);
        let mut row = RECT::default();
        if GetMenuItemRect(parent, menu, index as u32, &mut row) == 0 {
            return;
        }
        let mut bounds = RECT::default();
        if parent.is_null() || GetWindowRect(parent, &mut bounds) == 0 {
            bounds = row
        }
        let gap = px(self.style.as_ref().map_or(96, |s| s.dpi), 4);
        bounds.left -= gap;
        bounds.right += gap;
        let mut work = MONITORINFO {
            cbSize: bytes::<MONITORINFO>(),
            ..Default::default()
        };
        let mut root_bounds = RECT::default();
        let left = if menu != self.root()
            && GetWindowRect(frame::window(self.root()), &mut root_bounds) != 0
        {
            bounds.left < root_bounds.left
        } else {
            GetMonitorInfoW(
                MonitorFromRect(&bounds, MONITOR_DEFAULTTONEAREST),
                &mut work,
            ) != 0
                && bounds.left - work.rcWork.left > work.rcWork.right - bounds.right
        };
        let params = TPMPARAMS {
            cbSize: bytes::<TPMPARAMS>(),
            rcExclude: bounds,
        };
        self.in_context.set(true);
        #[cfg(feature = "airpods-controls")]
        self.listening.begin(host, &self.native, opts);
        // Defer command dispatch until both native menu loops have unwound.
        let cmd = TrackPopupMenuEx(
            opts,
            TPM_RECURSE
                | TPM_RETURNCMD
                | TPM_LEFTBUTTON
                | if left { TPM_RIGHTALIGN } else { TPM_LEFTALIGN },
            if left { bounds.left } else { bounds.right },
            row.top - gap,
            host,
            &params,
        ) as u32;
        #[cfg(feature = "airpods-controls")]
        self.listening.end(host, cmd);
        self.in_context.set(false);
        if cmd != 0 && GetMenuState(opts, cmd, MF_BYCOMMAND) != u32::MAX {
            self.command.set(cmd);
            EndMenu();
        }
    }
}

struct Style {
    pending: core::cell::Cell<HMENU>,
    gaps: frame::Gaps,
    colors: &'static Palette,
    dpi: u32,
    dc: HDC,
    font: HFONT,
    small: HFONT,
    symbol: HFONT,
    arrow: HFONT,
    line_height: i32,
    background: HBRUSH,
    rows: Vec<Row>,
}
impl Drop for Style {
    fn drop(&mut self) {
        unsafe {
            if !self.dc.is_null() {
                DeleteDC(self.dc);
            }
            for h in [
                self.font,
                self.small,
                self.symbol,
                self.arrow,
                self.background,
            ] {
                if !h.is_null() {
                    DeleteObject(h);
                }
            }
        }
    }
}
struct Row {
    menu: HMENU,
    index: u32,
    item_type: u32,
    bitmap: HBITMAP,
    symbol: u16,
    branch: bool,
    text: Vec<u16>,
    title_len: usize,
    reader: MSAAMENUINFO,
    width: i32,
    height: i32,
    inset: i32,
    last: bool,
    key_width: i32,
}
impl Row {
    fn line(&self) -> bool {
        self.item_type & MFT_SEPARATOR != 0
    }
    fn data(&self) -> usize {
        &self.reader as *const MSAAMENUINFO as usize
    }
}

fn bgr(c: u32) -> u32 {
    ((c & 255) << 16) | (c & 0xff00) | (c >> 16)
}
fn px(dpi: u32, v: i32) -> i32 {
    (v * dpi as i32 + 48) / 96
}

fn root_symbol(cmd: u32, sub: HMENU, tree: &MenuTree) -> u16 {
    // Identify branches by live handles, never by user-facing text.
    if !sub.is_null() {
        return if sub == tree.preferences {
            0xe713
        } else if sub == tree.other_outputs {
            0xe712
        } else {
            0
        };
    }
    match cmd {
        CYCLE => 0xe8ab,
        UPDATE_INSTALL => 0xe896,
        CANCEL => 0xe711,
        _ => 0,
    }
}

fn device_symbol(cmd: u32) -> u16 {
    match cmd {
        EDIT_CYCLE => 0xe765, // Keyboard
        #[cfg(feature = "mini2")]
        MINI_START => 0xe7e8, // Power
        #[cfg(feature = "mini2")]
        MINI_BUFFER => 0xe702, // Bluetooth
        n if n >= FIRST => match (n - FIRST) % ACTIONS {
            1 => 0xe765, // Keyboard
            3 => 0xe703, // Connect
            4 => 0xe779, // Card
            _ => 0,
        },
        _ => 0,
    }
}

impl Style {
    fn new(colors: &'static Palette, dpi: u32) -> Option<Self> {
        unsafe {
            // Let Windows choose the face, weight and smoothing. Respect large
            // menu fonts while keeping a 14-DIP minimum for device labels.
            let mut nc = NONCLIENTMETRICSW {
                cbSize: bytes::<NONCLIENTMETRICSW>(),
                ..Default::default()
            };
            if SystemParametersInfoForDpi(
                SPI_GETNONCLIENTMETRICS,
                nc.cbSize,
                (&mut nc as *mut NONCLIENTMETRICSW).cast(),
                0,
                dpi,
            ) == 0
            {
                return None;
            }
            let mut label = nc.lfMenuFont;
            let line_height = label.lfHeight.abs().max(px(dpi, 14));
            label.lfHeight = -line_height;
            let mut key = label;
            key.lfHeight += px(dpi, 1);
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return None;
            }
            let symbol = |size| {
                let mut lf = LOGFONTW {
                    lfHeight: -px(dpi, size),
                    lfWeight: 400,
                    lfCharSet: DEFAULT_CHARSET,
                    ..Default::default()
                };
                put(&mut lf.lfFaceName, "Segoe Fluent Icons");
                let fluent = CreateFontIndirectW(&lf);
                if !fluent.is_null() {
                    let prev = SelectObject(dc, fluent);
                    let mut glyph = 0xffffu16;
                    let available = GetGlyphIndicesW(
                        dc,
                        &0xe73eu16,
                        1,
                        &mut glyph,
                        GGI_MARK_NONEXISTING_GLYPHS,
                    ) == 1
                        && glyph != 0xffff;
                    SelectObject(dc, prev);
                    if available {
                        return fluent;
                    }
                    DeleteObject(fluent);
                }
                put(&mut lf.lfFaceName, "Segoe MDL2 Assets");
                CreateFontIndirectW(&lf)
            };
            let s = Self {
                pending: core::cell::Cell::new(null_mut()),
                gaps: frame::Gaps::default(),
                colors,
                dpi,
                dc,
                font: CreateFontIndirectW(&label),
                small: CreateFontIndirectW(&key),
                symbol: symbol(15),
                arrow: symbol(12),
                line_height,
                background: CreateSolidBrush(bgr(mix(colors.top, colors.bottom, 0.5))),
                rows: Vec::new(),
            };
            if [s.dc, s.font, s.small, s.symbol, s.arrow, s.background]
                .iter()
                .any(|h| h.is_null())
            {
                return None;
            }
            Some(s)
        }
    }
    unsafe fn extent(&self, font: HFONT, text: &[u16]) -> Option<i32> {
        if text.is_empty() {
            return Some(0);
        }
        let old = SelectObject(self.dc, font);
        let mut size = SIZE::default();
        let ok = GetTextExtentPoint32W(self.dc, text.as_ptr(), text.len() as i32, &mut size);
        SelectObject(self.dc, old);
        (ok != 0).then_some(size.cx)
    }
    unsafe fn collect(
        &mut self,
        menu: HMENU,
        tree: Option<&MenuTree>,
        work_width: i32,
    ) -> Option<()> {
        let root = tree.is_some();
        let p = |v| px(self.dpi, v);
        let count = GetMenuItemCount(menu);
        if count <= 0 {
            return None;
        }
        let first = self.rows.len();
        let mut has_icon = root;
        let mut widest = 0;
        for i in 0..count as u32 {
            let mut info = MENUITEMINFOW::default();
            info.cbSize = bytes::<MENUITEMINFOW>();
            info.fMask =
                MIIM_ID | MIIM_FTYPE | MIIM_BITMAP | MIIM_STRING | MIIM_SUBMENU | MIIM_STATE;
            if GetMenuItemInfoW(menu, i, 1, &mut info) == 0 {
                return None;
            }
            let mut buf = alloc::vec![0u16;info.cch as usize+1];
            if info.cch > 0 {
                info.dwTypeData = buf.as_mut_ptr();
                info.cch = buf.len() as u32;
                if GetMenuItemInfoW(menu, i, 1, &mut info) == 0 {
                    return None;
                }
            }
            let name = os::text(&buf).replace("&&", "&");
            let mut text = wide(&name);
            let n = text.len() - 1;
            let title_len = text.iter().position(|&ch| ch == 9).unwrap_or(n);
            let branch = !info.hSubMenu.is_null();
            let symbol = if let Some(root) = tree {
                root_symbol(info.wID, info.hSubMenu, root)
            } else if !branch && info.fType & MFT_SEPARATOR == 0 {
                device_symbol(info.wID)
            } else {
                0
            };
            let icon = !info.hbmpItem.is_null();
            has_icon |= icon || symbol != 0;
            let label = self.extent(self.font, &text[..title_len])?;
            let key_width = if title_len < n {
                self.extent(self.small, &text[title_len + 1..n])?
            } else {
                0
            };
            widest = widest.max(label + if key_width > 0 { p(22) + key_width } else { 0 });
            self.rows.push(Row {
                menu,
                index: i,
                item_type: info.fType,
                bitmap: info.hbmpItem,
                symbol,
                branch,
                reader: MSAAMENUINFO {
                    dwMSAASignature: MSAA_MENU_SIG as u32,
                    cchWText: n as u32,
                    pszWText: text.as_mut_ptr(),
                },
                text,
                title_len,
                key_width,
                width: 0,
                height: if info.fType & MFT_SEPARATOR != 0 {
                    p(11)
                } else {
                    p(if icon { 39 } else { 35 }).max(self.line_height + p(14))
                } + if i == 0 { p(5) } else { 0 }
                    + if i + 1 == count as u32 { p(5) } else { 0 },
                last: i + 1 == count as u32,
                inset: 0,
            });
        }
        let inset = p(if has_icon { 45 } else { 18 });
        // Only entries on this level share column widths. A long secondary
        // device name should not make every other submenu wide.
        let width = (inset + widest + p(40))
            .max(p(if root { 284 } else { 178 }))
            .min(p(540))
            .min((work_width - p(48)).max(p(110)));
        for row in &mut self.rows[first..] {
            row.inset = inset;
            row.width = width;
        }
        for i in 0..count {
            let sub = GetSubMenu(menu, i);
            if !sub.is_null() {
                self.collect(sub, None, work_width)?;
            }
        }
        Some(())
    }
    unsafe fn apply(&self) -> Option<()> {
        let mut meta = MENUINFO::default();
        meta.cbSize = bytes::<MENUINFO>();
        meta.fMask = MIM_STYLE | MIM_BACKGROUND;
        meta.dwStyle = MNS_NOCHECK;
        meta.hbrBack = self.background;
        // No additions to rows from here on: the menu borrows each MSAA
        // record and its null-terminated UTF-16 name until DestroyMenu.
        for row in &self.rows {
            // Each menu, including detached device popups, has one first row.
            if row.index == 0 && SetMenuInfo(row.menu, &meta) == 0 {
                return None;
            }
            let mut info = MENUITEMINFOW::default();
            info.cbSize = bytes::<MENUITEMINFOW>();
            info.fMask = MIIM_FTYPE | MIIM_DATA | MIIM_BITMAP;
            info.fType = row.item_type | MFT_OWNERDRAW;
            info.dwItemData = row.data();
            if SetMenuItemInfoW(row.menu, row.index, 1, &info) == 0 {
                return None;
            }
        }
        Some(())
    }

    unsafe fn paint(&self, row: &Row, dc: HDC, mut r: RECT, state: u32) {
        let saved = SaveDC(dc);
        if saved == 0 {
            return;
        }
        let p = |v| px(self.dpi, v);
        let colors = self.colors;
        // Checkmarks and availability can change during this menu loop.
        let disabled = state & (ODS_DISABLED | ODS_GRAYED) != 0;
        let checked = state & ODS_CHECKED != 0 && !row.branch;
        let hot = !disabled && state & ODS_SELECTED != 0;
        let base = mix(colors.top, colors.bottom, 0.5);
        FillRect(dc, &r, self.background);
        if row.index == 0 {
            r.top += p(5)
        }
        if row.last {
            r.bottom -= p(5)
        }
        let cy = (r.top + r.bottom) / 2;
        let brush = GetStockObject(DC_BRUSH);
        if row.line() {
            SetDCBrushColor(dc, bgr(mix(base, colors.secondary, 0.17)));
            FillRect(
                dc,
                &RECT {
                    left: r.left + p(13),
                    right: r.right - p(13),
                    top: cy,
                    bottom: cy + p(1),
                },
                brush,
            );
            RestoreDC(dc, saved);
            return;
        }
        // Only the current output is a persistent selection. Multiple enabled
        // options use independent check marks and share one hover highlight.
        let selected = checked
            && self
                .rows
                .first()
                .is_some_and(|entry| entry.menu == row.menu);
        if hot || selected {
            SelectObject(dc, brush);
            SelectObject(dc, GetStockObject(NULL_PEN));
            let fill = if selected {
                mix(base, colors.accent, if hot { 0.18 } else { 0.092 })
            } else {
                mix(
                    base,
                    colors.ink,
                    if core::ptr::eq(colors, &theme::DARK) {
                        0.065
                    } else {
                        0.052
                    },
                )
            };
            SetDCBrushColor(dc, bgr(fill));
            RoundRect(
                dc,
                r.left + p(5),
                r.top + p(1),
                r.right - p(5) + 1,
                r.bottom - p(1) + 1,
                p(10),
                p(10),
            );
        }
        SetBkMode(dc, TRANSPARENT as i32);
        let draw = |font, text: &[u16], x0, x1, color, align| {
            if text.is_empty() || x0 >= x1 {
                return;
            }
            SelectObject(dc, font);
            SetTextColor(dc, bgr(if disabled { colors.muted } else { color }));
            let mut rect = RECT {
                left: x0,
                top: r.top,
                right: x1,
                bottom: r.bottom,
            };
            DrawTextW(
                dc,
                text.as_ptr(),
                text.len() as i32,
                &mut rect,
                DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS | align,
            );
        };
        if !row.bitmap.is_null() {
            let edge = p(22);
            crate::card::draw_glyph(
                dc,
                self.dc,
                row.bitmap,
                r.left + p(12),
                cy - edge / 2,
                edge,
                if disabled { 136 } else { 255 },
            );
        } else if row.symbol != 0 {
            draw(
                self.symbol,
                &[row.symbol],
                r.left + p(11),
                r.left + p(35),
                colors.secondary,
                DT_CENTER,
            )
        }
        let start = r.left + row.inset;
        let end = r.right - p(if row.branch || checked { 37 } else { 17 });
        let mut label_end = end;
        if row.key_width > 0 {
            let key_x = (end - row.key_width - p(2)).max(start + (end - start) / 3);
            label_end = key_x - p(14);
            draw(
                self.small,
                &row.text[row.title_len + 1..row.text.len() - 1],
                key_x,
                end,
                colors.secondary,
                DT_RIGHT,
            )
        }
        draw(
            self.font,
            &row.text[..row.title_len],
            start,
            label_end,
            colors.ink,
            DT_LEFT,
        );
        if row.branch || checked {
            draw(
                self.arrow,
                &[if checked { 0xe73e } else { 0xe76c }],
                r.right - p(32),
                r.right - p(10),
                if checked {
                    colors.accent
                } else {
                    colors.secondary
                },
                DT_CENTER,
            );
        }
        RestoreDC(dc, saved);
        // The menu manager can also paint a standard black arrow after
        // WM_DRAWITEM. Keep its pass out of our themed chevron column.
        if row.branch {
            ExcludeClipRect(dc, r.right - p(34), r.top, r.right, r.bottom);
        }
    }

    unsafe fn select_letter(&self, menu: HMENU, letter: u16) -> Option<LRESULT> {
        let mut first = None;
        let mut after = false;
        let mut next = None;
        for r in self.rows.iter().filter(|r| r.menu == menu && !r.line()) {
            let state = GetMenuState(menu, r.index, MF_BYPOSITION);
            if state & MFS_DISABLED != 0 {
                continue;
            }
            if r.title_len != 0 && same_letter(r.text[0], letter) {
                first.get_or_insert(r.index);
                if after {
                    next = Some(r.index);
                    break;
                }
            }
            after |= state & MF_HILITE != 0;
        }
        next.or(first).map(|i| ((MNC_SELECT << 16) | i) as LRESULT)
    }
}
pub(super) fn high_contrast() -> bool {
    let mut hc = HIGHCONTRASTW {
        cbSize: bytes::<HIGHCONTRASTW>(),
        ..Default::default()
    };
    unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cbSize,
            (&mut hc as *mut HIGHCONTRASTW).cast(),
            0,
        ) != 0
            && hc.dwFlags & HCF_HIGHCONTRASTON != 0
    }
}
fn same_letter(a: u16, b: u16) -> bool {
    // Only headings starting with a Latin or Cyrillic letter have a key.
    let lower = |c: u16| match c {
        65..=90 | 0x410..=0x42f => c + 32,
        0x401 => 0x451,
        _ => c,
    };
    lower(a) == lower(b)
}

pub(super) unsafe fn handle(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    let data = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Prepared;
    let menu = data.as_ref()?;
    if msg == WM_MENURBUTTONUP {
        menu.shortcut(hwnd, lp as HMENU, wp);
        return Some(0);
    }
    let style = menu.style.as_ref()?;
    if msg == WM_UNINITMENUPOPUP {
        style.gaps.close(wp as HMENU);
        if style.pending.get() == wp as HMENU {
            style.pending.set(null_mut());
        }
        return None;
    }
    if msg == WM_INITMENUPOPUP {
        if style.rows.iter().any(|r| r.menu == wp as HMENU) {
            style.pending.set(wp as HMENU);
        }
        return None;
    }
    if msg == WM_MENUSELECT || (msg == WM_ENTERIDLE && wp == MSGF_MENU as usize) {
        // If Windows reuses its cached drawing, it can skip both the measure
        // and draw callbacks. The owner still receives menu activation.
        if !style.pending.get().is_null() {
            frame::prepare(style, style.pending.get())
        }
        return None;
    }
    if msg == WM_MENUCHAR {
        return style.select_letter(lp as HMENU, wp as u16);
    }
    if wp != 0 || lp == 0 {
        return None;
    }
    // Only accept the exact identifiers belonging to this live menu.
    // Never dereference a row pointer supplied in a message.
    let lookup = |data| style.rows.iter().find(|row| row.data() == data);
    if msg == WM_MEASUREITEM {
        let m = &mut *(lp as *mut MEASUREITEMSTRUCT);
        if m.CtlType != ODT_MENU {
            return None;
        }
        let row = lookup(m.itemData)?;
        frame::prepare(style, row.menu);
        m.itemWidth = row.width as u32;
        m.itemHeight = row.height as u32;
        return Some(1);
    }
    if msg == WM_DRAWITEM {
        let d = &*(lp as *const DRAWITEMSTRUCT);
        if d.CtlType != ODT_MENU || d.hDC.is_null() {
            return None;
        }
        let row = lookup(d.itemData)?;
        if row.menu != d.hwndItem as HMENU {
            return None;
        }
        frame::prepare(style, row.menu);
        style.paint(row, d.hDC, d.rcItem, d.itemState);
        return Some(1);
    }
    None
}
