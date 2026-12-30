//! A transient, DPI-aware system dialog. Standard controls keep native
//! keyboard and accessibility behavior. No application message loop yet.
use super::{dialog, Error, Plan};
use crate::{
    os::wide,
    theme::{self, Palette},
};
use alloc::string::String;
use core::{
    cell::{Cell, RefCell},
    ptr::{null, null_mut},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{LibraryLoader::GetModuleHandleW, SystemServices::*},
        UI::{Controls::*, HiDpi::*, Input::KeyboardAndMouse::SetFocus, WindowsAndMessaging::*},
    },
};

const BROWSE: i32 = 101;
const PORTABLE: i32 = 102;
const LOGIN: i32 = 103;
const PATH: i32 = 104;
const HEADING: i32 = 105;
const HELP: i32 = 106;
const LABEL: i32 = 107;
const LOGO: i32 = 108;
const WIDTH: i32 = 516;
const HEIGHT: i32 = 276;
const STYLE: u32 = WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN | DS_MODALFRAME as u32;

struct Page<'a> {
    exe: &'a str,
    default: Option<String>,
    custom: RefCell<Option<String>>,
    plan: Cell<Option<Plan>>,
    busy: Cell<bool>,
    colors: &'static Palette,
    fonts: [Cell<HFONT>; 2],
}

impl Drop for Page<'_> {
    fn drop(&mut self) {
        for f in &self.fonts {
            unsafe {
                DeleteObject(f.get());
            }
        }
    }
}

#[repr(C, align(4))]
struct Template(DLGTEMPLATE, [u16; 3]);

pub(super) fn show(exe: &str) -> Result<Option<Plan>, ()> {
    let template = Template(
        DLGTEMPLATE {
            style: STYLE,
            ..Default::default()
        },
        [0; 3],
    );
    let page = Page {
        exe,
        default: dialog::suggested(false),
        custom: RefCell::new(None),
        plan: Cell::new(None),
        busy: Cell::new(false),
        colors: theme::Theme::Windows.resolve(theme::windows_light),
        fonts: Default::default(),
    };
    // DialogBox is synchronous. Shared borrows and the busy flag also cover
    // the nested message loops in IFileDialog and the error prompt.
    let result = unsafe {
        DialogBoxIndirectParamW(
            GetModuleHandleW(null()),
            &template.0,
            null_mut(),
            Some(proc),
            &page as *const _ as isize,
        )
    };
    if result <= 0 {
        Err(())
    } else {
        Ok(page.plan.take())
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: usize, l: isize) -> isize {
    if msg == WM_INITDIALOG {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, l);
    }
    let state = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Page;
    let Some(page) = state.as_ref() else { return 0 };
    match msg {
        WM_INITDIALOG => {
            if !page.init(hwnd) {
                EndDialog(hwnd, -1);
            }
            return 0;
        }
        WM_DPICHANGED => {
            page.layout(hwnd, w as u32 & 0xffff, (l as *const RECT).as_ref());
        }
        WM_COMMAND if w >> 16 == BN_CLICKED as usize => {
            let id = (w & 0xffff) as i32;
            if !page.busy.replace(true) {
                if let Err(e) = page.command(hwnd, id) {
                    let text = if e == Error::Startup {
                        "Не удалось включить автозагрузку. Проверьте ярлык TrayPods или снимите галочку и продолжите."
                    } else {
                        e.message()
                    };
                    MessageBoxW(
                        hwnd,
                        wide(text).as_ptr(),
                        w!("TrayPods"),
                        MB_OK | MB_ICONINFORMATION,
                    );
                }
                page.busy.set(false);
            }
        }
        WM_CLOSE => {
            if !page.busy.get() {
                EndDialog(hwnd, IDCANCEL as isize);
            }
        }
        WM_CTLCOLORDLG | WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            let dc = w as HDC;
            let id = GetDlgCtrlID(l as HWND);
            let bg = if id == PATH {
                page.colors.close_face
            } else {
                page.colors.top
            };
            SetTextColor(
                dc,
                bgr(if id == HELP {
                    page.colors.secondary
                } else {
                    page.colors.ink
                }),
            );
            SetBkColor(dc, bgr(bg));
            SetDCBrushColor(dc, bgr(bg));
            return GetStockObject(DC_BRUSH) as isize;
        }
        WM_DRAWITEM => page.draw(hwnd, &*(l as *const DRAWITEMSTRUCT)),
        WM_NCDESTROY => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            return 0;
        }
        _ => return 0,
    }
    1
}

fn bgr(rgb: u32) -> u32 {
    rgb.swap_bytes() >> 8
}
fn px(value: i32, dpi: u32) -> i32 {
    (value * dpi as i32 + 48) / 96
}

impl Page<'_> {
    unsafe fn command(&self, hwnd: HWND, id: i32) -> Result<(), Error> {
        match id {
            IDCANCEL => {
                EndDialog(hwnd, IDCANCEL as isize);
            }
            BROWSE => {
                if let Some(path) = dialog::browse(hwnd)? {
                    SetDlgItemTextW(hwnd, PATH, wide(&path).as_ptr());
                    self.custom.replace(Some(path));
                }
            }
            IDOK | PORTABLE => {
                let dir = if id == PORTABLE {
                    None
                } else if let Some(path) = self.custom.borrow().as_ref() {
                    Some(path.clone())
                } else {
                    // Do not create the per-user Programs directory until
                    // Install, or accept a redirect after showing the path.
                    let dir = self.default.as_ref().ok_or(Error::Path)?;
                    if dialog::suggested(true).as_ref() != Some(dir) {
                        return Err(Error::Access);
                    }
                    Some(dir.clone())
                };
                let autorun = IsDlgButtonChecked(hwnd, LOGIN) == BST_CHECKED;
                self.plan.set(Some(Plan::prepare(self.exe, dir, autorun)?));
                EndDialog(hwnd, id as isize);
            }
            _ => {}
        }
        Ok(())
    }

    unsafe fn init(&self, hwnd: HWND) -> bool {
        let instance = GetModuleHandleW(null());
        SetWindowTextW(hwnd, w!("TrayPods"));
        let dark = u32::from(core::ptr::eq(self.colors, &theme::DARK));
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&dark as *const u32).cast(),
            4,
        );
        let label = SS_LEFTNOWORDWRAP | SS_NOPREFIX | SS_CENTERIMAGE;
        let action = WS_TABSTOP | BS_OWNERDRAW as u32;
        let path = self.default.as_deref().unwrap_or("Выберите папку");
        for (id, class, text, flags) in [
            (LOGO, w!("STATIC"), "", SS_OWNERDRAW),
            (HEADING, w!("STATIC"), "Настройка TrayPods", label),
            (
                HELP,
                w!("STATIC"),
                "После запуска ищите значок рядом с часами.",
                label,
            ),
            (LABEL, w!("STATIC"), "Папка приложения", label),
            (PATH, w!("STATIC"), path, SS_OWNERDRAW | SS_NOPREFIX),
            (BROWSE, w!("BUTTON"), "Изменить…", action),
            (
                LOGIN,
                w!("BUTTON"),
                "Запускать вместе с Windows",
                WS_TABSTOP | BS_AUTOCHECKBOX as u32,
            ),
            (PORTABLE, w!("BUTTON"), "Запустить без установки", action),
            (IDOK, w!("BUTTON"), "Установить и запустить", action),
        ] {
            if CreateWindowExW(
                0,
                class,
                wide(text).as_ptr(),
                WS_CHILD | WS_VISIBLE | flags,
                0,
                0,
                0,
                0,
                hwnd,
                id as HMENU,
                instance,
                null(),
            )
            .is_null()
            {
                return false;
            }
        }
        if !self.layout(hwnd, GetDpiForWindow(hwnd), None) {
            return false;
        }
        SendMessageW(hwnd, DM_SETDEFID, IDOK as usize, 0);
        SetFocus(GetDlgItem(hwnd, IDOK));
        true
    }

    unsafe fn layout(&self, hwnd: HWND, dpi: u32, suggested: Option<&RECT>) -> bool {
        let p = |n| px(n, dpi);
        let mut rect = RECT {
            right: p(WIDTH),
            bottom: p(HEIGHT),
            ..Default::default()
        };
        if AdjustWindowRectExForDpi(
            &mut rect,
            STYLE,
            0,
            GetWindowLongW(hwnd, GWL_EXSTYLE) as u32,
            dpi,
        ) == 0
        {
            return false;
        }
        let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
        let (x, y) = if let Some(r) = suggested {
            (r.left, r.top)
        } else {
            let mut info = MONITORINFO {
                cbSize: crate::os::bytes::<MONITORINFO>(),
                ..Default::default()
            };
            let mut cursor = POINT::default();
            GetCursorPos(&mut cursor);
            if GetMonitorInfoW(
                MonitorFromPoint(cursor, MONITOR_DEFAULTTOPRIMARY),
                &mut info,
            ) == 0
            {
                return false;
            }
            let r = info.rcWork;
            (
                r.left + ((r.right - r.left - width) / 2).max(0),
                r.top + ((r.bottom - r.top - height) / 2).max(0),
            )
        };
        SetWindowPos(
            hwnd,
            null_mut(),
            x,
            y,
            width,
            height,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
        // A move to the pointer's monitor can synchronously change the DPI.
        if GetDpiForWindow(hwnd) != dpi {
            return true;
        }
        let h = |id| GetDlgItem(hwnd, id);
        let icon = |size| {
            LoadImageW(
                GetModuleHandleW(null()),
                core::ptr::without_provenance(1), // MAKEINTRESOURCEW(1), the application icon.
                IMAGE_ICON,
                p(size),
                p(size),
                LR_SHARED,
            )
        };
        SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, icon(16) as isize);
        SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, icon(48) as isize);
        let mut old = [null_mut(); 2];
        for (i, (n, weight, face)) in [
            (14, 400, w!("Segoe UI")),
            (22, 600, w!("Segoe UI Semibold")),
        ]
        .into_iter()
        .enumerate()
        {
            old[i] = self.fonts[i].replace(CreateFontW(
                -p(n),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                CLEARTYPE_QUALITY as u32,
                0,
                face,
            ));
        }
        for (id, left, top, w, height) in [
            (LOGO, 24, 22, 48, 48),
            (HEADING, 86, 16, 406, 31),
            (HELP, 86, 48, 406, 22),
            (LABEL, 24, 91, 468, 21),
            (PATH, 24, 118, 348, 34),
            (BROWSE, 382, 118, 110, 34),
            (LOGIN, 25, 164, 462, 30),
            (PORTABLE, 24, 215, 227, 38),
            (IDOK, 263, 215, 229, 38),
        ] {
            SendMessageW(
                h(id),
                WM_SETFONT,
                self.fonts[usize::from(id == HEADING)].get() as usize,
                0,
            );
            MoveWindow(h(id), p(left), p(top), p(w), p(height), 1);
        }
        for f in old {
            DeleteObject(f);
        }
        true
    }

    unsafe fn draw(&self, hwnd: HWND, item: &DRAWITEMSTRUCT) {
        let dc = item.hDC;
        let saved = SaveDC(dc);
        let id = item.CtlID as i32;
        let c = self.colors;
        let primary = id == IDOK;
        let p = |v| px(v, GetDpiForWindow(hwnd));
        let mut rect = item.rcItem;
        let brush = GetStockObject(DC_BRUSH);
        SetDCBrushColor(dc, bgr(c.top));
        FillRect(dc, &rect, brush);
        if id == LOGO {
            let icon = SendMessageW(hwnd, WM_GETICON, ICON_BIG as usize, 0) as HICON;
            DrawIconEx(
                dc,
                0,
                0,
                icon,
                rect.right,
                rect.bottom,
                0,
                null_mut(),
                DI_NORMAL,
            );
            RestoreDC(dc, saved);
            return;
        }
        SelectObject(dc, brush);
        SelectObject(dc, GetStockObject(NULL_PEN));
        let pressed = item.itemState & ODS_SELECTED != 0;
        let fill = match (primary, pressed) {
            (true, false) => c.accent,
            (true, true) => c.ink,
            (false, false) => c.close_face,
            (false, true) => c.track,
        };
        SetDCBrushColor(dc, bgr(fill));
        RoundRect(
            dc,
            rect.left,
            rect.top,
            rect.right + 1,
            rect.bottom + 1,
            p(13),
            p(13),
        );
        if item.itemState & (ODS_FOCUS | ODS_NOFOCUSRECT) == ODS_FOCUS {
            let mut focus = rect;
            InflateRect(&mut focus, -p(3), -p(3));
            DrawFocusRect(dc, &focus);
        }
        let mut text = [0u16; MAX_PATH as usize + 5];
        let len = GetDlgItemTextW(hwnd, id, text.as_mut_ptr(), text.len() as i32);
        InflateRect(&mut rect, -p(10), 0);
        let style = if id == PATH {
            DT_LEFT | DT_PATH_ELLIPSIS
        } else {
            DT_CENTER
        };
        SetBkMode(dc, TRANSPARENT as i32);
        SelectObject(dc, self.fonts[0].get());
        SetTextColor(dc, bgr(if primary { c.on_accent } else { c.ink }));
        DrawTextW(
            dc,
            text.as_ptr(),
            len as i32,
            &mut rect,
            style | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
        );
        RestoreDC(dc, saved);
    }
}
