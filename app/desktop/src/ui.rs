//! Native tray UI. A hidden top-level window receives shell and power
//! broadcasts. The second HWND is a short-lived overlay with no taskbar button.
use crate::{
    battery::Charge,
    card::{island, Canvas, Card, Glyph, Panel},
    devices::{Device, Kind},
    models::{Appearance, FifineColor, StationColor},
    os::{self, bytes, put, wide},
    placement::{CardSize, CardStyle, Frame, Position},
    prefs::{Settings, OSD, SWITCH},
    theme::{self, Palette, Theme},
    update::{View, CURRENT},
};
use alloc::{rc::Rc, string::String, vec::Vec};
use core::ptr::{null, null_mut};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};
pub const TRAY: u32 = WM_APP + 21;
#[cfg(feature = "models-local")]
#[path = "sample_menu.rs"]
mod sample_menu;
#[path = "tray_menu.rs"]
mod tray_menu;
pub const STOP: u32 = WM_APP + 22;
pub const PAUSE: u32 = WM_APP + 23;
pub const RESUME: u32 = WM_APP + 24;
pub const HIDE: u32 = WM_APP + 25;
pub const TRAY_OPEN: u32 = WM_APP + 26;
pub const REFRESH_THEME: u32 = WM_APP + 27;
pub const WAKE_TIMER: usize = 1;
pub const FRAME_TIMER: usize = 2;
pub const DEBOUNCE: usize = 3;
pub const ID: u32 = 91;
pub const EXIT: u32 = 10;
pub const CYCLE: u32 = 11;
pub const SHOW: u32 = 12;
pub const EDIT_CYCLE: u32 = 13;
pub const EDIT_VOLUME: u32 = 14;
pub const AUTO: u32 = 15;
pub const HUD: u32 = 16;
pub const RADIUS: u32 = 17;
pub const RESTART: u32 = 18;
pub const CANCEL: u32 = 19;
pub const REPLAY: u32 = 20;
pub const PRIMARY: u32 = 21;
pub const CURSOR: u32 = 22;
pub const CARD_PREVIEW: u32 = 23;
#[cfg(feature = "mini2")]
pub const MINI_START: u32 = 24;
#[cfg(feature = "mini2")]
pub const MINI_BUFFER: u32 = 25;
pub const HUD_BOTTOM: u32 = 26;
pub const HUD_ISLAND: u32 = 27;
pub const CARD_SIZE: u32 = 30;
pub const CARD_POSITION: u32 = 40;
pub const CARD_THEME: u32 = 50;
pub const UPDATE_CHECK: u32 = 60;
pub const UPDATE_AUTO: u32 = 61;
pub const UPDATE_INSTALL: u32 = 62;
const UPDATE_VERSION: u32 = 63;
pub const STARTUP: u32 = 64;
pub const OPEN_FOLDER: u32 = 65;
pub const MOVE_FOLDER: u32 = 66;
#[cfg(feature = "airpods-bridge")]
pub const AIRPODS_SETUP: u32 = 67;
pub const LANGUAGE: u32 = 68;
pub const LANGUAGE_LAST: u32 = LANGUAGE + crate::i18n::Language::ALL.len() as u32 - 1;
pub const FIRST: u32 = 100;
const _: () = assert!(LANGUAGE_LAST < FIRST);
pub const COLOR: u32 = 5;
#[cfg(feature = "airpods-controls")]
use crate::noise::control as modes;
pub const NOISE: u32 = COLOR + crate::model_file::FINISHES as u32;
#[cfg(feature = "airpods-controls")]
pub const ACTIONS: u32 = NOISE + modes::CHOICES.len() as u32;
#[cfg(not(feature = "airpods-controls"))]
pub const ACTIONS: u32 = NOISE;
type MenuImages = Vec<((Kind, Appearance), Rc<Glyph>)>;

// A native menu borrows HBITMAPs until it is destroyed. Keep those handles
// alive even if the next menu uses a different DPI or newly installed data.
// Only the tiny DIBs stay resident, never the scene or decoded geometry.
#[derive(Default)]
struct Thumbnails {
    dpi: u32,
    epoch: u32,
    dark: bool,
    images: MenuImages,
}
impl Thumbnails {
    fn get(
        &mut self,
        key: (Kind, Appearance),
        dpi: u32,
        epoch: u32,
        dark: bool,
    ) -> Option<Rc<Glyph>> {
        if self.dpi != dpi || self.epoch != epoch || self.dark != dark {
            self.dark = dark;
            self.images.clear();
            self.dpi = dpi;
            self.epoch = epoch;
        }
        if let Some((_, g)) = self.images.iter().find(|(k, _)| *k == key) {
            return Some(g.clone());
        }
        let glyph = Rc::new(Canvas::glyph(key.0, dpi, key.1, dark)?);
        let edge = (dpi as usize * 22).div_ceil(96).max(1);
        if self.images.len() < (65536 / 4 / edge / edge).min(20) {
            self.images.push((key, glyph.clone()));
        }
        Some(glyph)
    }
}

#[test]
fn preview_cache_is_bounded_and_refreshes_when_the_file_arrives() {
    use crate::library::{
        tests::{finish, Lab},
        with_cache,
    };
    let lab = Lab::new();
    let mut thumbnails = Thumbnails::default();
    let key = (Kind::Phones, Appearance::Vault);
    let f = crate::mesh::Family::Vault;
    with_cache(lab.cache.clone(), || {
        let get = |cache: &mut Thumbnails, dpi, dark| {
            cache.get(key, dpi, crate::library::epoch(), dark).unwrap()
        };
        let fallback = get(&mut thumbnails, 96, true);
        lab.stock(f);
        let mut q = lab.queue();
        q.sync(f.bit(), 0, 1);
        assert_eq!(finish(&mut q, 2), f.bit());
        let exact = get(&mut thumbnails, 96, true);
        assert_ne!(fallback.0, exact.0);
        let epoch = thumbnails.epoch;
        let same = thumbnails.get(key, 96, epoch, true).unwrap();
        assert!(Rc::ptr_eq(&exact, &same));
        let light = get(&mut thumbnails, 96, false);
        assert_ne!(light.0, exact.0);
        let big = get(&mut thumbnails, 192, false);
        assert_ne!(light.0, big.0);
        // Handles from the first menu remain leased after invalidation.
        assert_ne!(fallback.0, big.0);
        let _ = get(&mut thumbnails, 384, true);
        for pair in crate::mesh::fidelity::CASES {
            let _ = thumbnails.get(pair, 384, epoch, true).unwrap();
        }
        assert!(thumbnails.images.len() * 88 * 88 * 4 <= 65536);
    })
}
// Each context menu has its own owner. Only the source lists belong to
// root. All menus must be destroyed before their shared bitmaps.
struct MenuTree {
    root: Menu,
    colors: &'static Palette,
    preferences: HMENU,
    other_outputs: HMENU,
    cycle: HMENU, // Borrowed from the settings submenu while root is alive.
    devices: Vec<DeviceMenu>,
    _images: MenuImages,
    #[cfg(feature = "airpods-controls")]
    _listening_images: Vec<Glyph>,
    #[cfg(all(test, feature = "airpods-controls"))]
    mode_fixture: Option<modes::Reading>,
}
struct DeviceMenu {
    source: HMENU,
    command: u32,
    alternative: bool,
    options: Menu,
    #[cfg(feature = "airpods-controls")]
    listening: Option<modes::Target>,
}
impl MenuTree {
    fn options_for(&self, source: HMENU, pos: usize) -> Option<HMENU> {
        // Only query a handle belonging to an actual output list. A position
        // in the other outputs branch is relative to that list, not to the root.
        if source.is_null() || !self.devices.iter().any(|d| d.source == source) {
            return None;
        }
        let pos = i32::try_from(pos).ok()?;
        let command = unsafe { GetMenuItemID(source, pos) };
        self.devices
            .iter()
            .find(|d| d.source == source && d.command == command)
            .map(|d| d.options.0)
    }
}
pub const BIND: i32 = 1000;
const CLASS: *const u16 = w!("TrayPods.Audio.Window.1");
const KEY_SELECT: u32 = NIN_SELECT + 1;

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MEASUREITEM | WM_DRAWITEM | WM_MENUCHAR | WM_INITMENUPOPUP | WM_UNINITMENUPOPUP
        | WM_ENTERIDLE | WM_MENUSELECT | WM_MENURBUTTONUP => {
            if let Some(result) = tray_menu::handle(h, msg, wp, lp) {
                return result;
            }
        }
        TRAY => {
            // Sent callbacks run here without ever being returned by GetMessage.
            // Queue only candidate activations. The main loop owns App and
            // must not be re-entered from the Shell, COM or a modal menu.
            if matches!(
                lp as u32 & 0xffff,
                NIN_SELECT
                    | KEY_SELECT
                    | WM_CONTEXTMENU
                    | WM_LBUTTONUP
                    | WM_RBUTTONUP
                    | NIN_BALLOONUSERCLICK
            ) {
                PostMessageW(h, TRAY_OPEN, wp, lp);
            }
            return 0;
        }
        WM_SETTINGCHANGE | WM_THEMECHANGED | WM_SYSCOLORCHANGE => {
            // Broadcasts can be delivered directly to the WndProc. Queue
            // only a signal, never a borrowed pointer from WM_SETTINGCHANGE.
            PostMessageW(h, REFRESH_THEME, 0, 0);
        }
        WM_CAPTURECHANGED => {
            PostMessageW(h, HIDE, 2, 0);
            return 0;
        }
        WM_CLOSE => {
            PostMessageW(h, HIDE, 0, 0);
            return 0;
        }
        WM_QUERYENDSESSION => return 1,
        WM_ENDSESSION if wp != 0 => {
            PostMessageW(h, STOP, 0, 0);
            return 0;
        }
        WM_POWERBROADCAST => {
            match wp as u32 {
                PBT_APMSUSPEND => {
                    PostMessageW(h, PAUSE, 0, 0);
                }
                PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND | PBT_APMRESUMECRITICAL => {
                    PostMessageW(h, RESUME, 0, 0);
                }
                _ => {}
            }
            return 1;
        }
        WM_ACTIVATE if wp as u32 & 65535 == WA_INACTIVE => {
            PostMessageW(h, HIDE, 1, 0);
            return 0;
        }
        WM_ERASEBKGND => return 1,
        _ => {}
    }
    DefWindowProcW(h, msg, wp, lp)
}
#[derive(Default)]
pub struct Popup {
    pub content: Option<Card>,
    pub watch: Option<crate::noise::Watch>,
    area: Option<(RECT, u32)>,
    start: u64,
    end: u64,
    rendered: u64,
    cadence: u32,
    pub dpi: u32,
    src: POINT,
    pub dragging: bool,
    pub preview: bool,
    pub closing: bool,
    palette: Option<&'static Palette>,
    volume_icon: Option<Glyph>,
    backdrop: crate::card::Backdrop,
    // A HUD moves and fades without changing its contents between updates.
    overlay: Option<Canvas>,
}
impl Popup {
    pub(crate) fn inline_controls(&self) -> bool {
        self.backdrop.slider
    }
    pub(crate) fn hit_slider(&self, x: i32, y: i32, drag: bool) -> Option<u8> {
        let c = self.content.as_ref()?;
        match c.panel {
            Panel::Device(_) if !self.inline_controls() => None,
            Panel::Island(_) => Card::on_track(island::track(self.backdrop.open?)?, x, y, drag),
            _ => c.hit(x, y, drag),
        }
    }
}
#[cfg(test)]
impl Popup {
    pub fn dark(&self) -> bool {
        self.palette.is_some_and(|p| core::ptr::eq(p, &theme::DARK))
    }
    #[cfg(feature = "mini2")]
    pub fn rendered_ms(&self) -> u64 {
        self.rendered
    }
}
pub struct Ui {
    pub host: HWND,
    pub screen: HWND,
    icon: HICON,
    marked: bool,
    pub taskbar: u32,
    pub shell_ok: bool,
    pub release: View,
    pub startup: crate::startup::State,
    v4: bool,
    pub popup: Popup,
    pub primary: bool,
    pub style: CardStyle,
    #[cfg(test)]
    pub frames: u32,
    #[cfg(test)]
    pub offscreen: bool,
    #[cfg(test)]
    pub menus_built: core::cell::Cell<usize>,
    registered: Vec<i32>,
    thumbnails: core::cell::RefCell<Thumbnails>,
    #[cfg(feature = "airpods-controls")]
    pub(crate) selected_mode: core::cell::Cell<Option<modes::Job>>,
    #[cfg(all(test, feature = "airpods-controls"))]
    mode_fixture: core::cell::Cell<Option<modes::Reading>>,
    #[cfg(all(test, feature = "airpods-controls"))]
    mode_dpi: core::cell::Cell<Option<u32>>,
}
impl Ui {
    pub fn new() -> Option<Self> {
        unsafe {
            let instance = GetModuleHandleW(null());
            let wc = WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: instance,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                lpszClassName: CLASS,
                ..Default::default()
            };
            if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return None;
            }
            let make = |style| {
                CreateWindowExW(
                    style | WS_EX_TOOLWINDOW,
                    CLASS,
                    w!("TrayPods"),
                    WS_POPUP,
                    0,
                    0,
                    1,
                    1,
                    null_mut(),
                    null_mut(),
                    instance,
                    null(),
                )
            };
            let host = make(0);
            if host.is_null() {
                return None;
            }
            let screen = make(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE);
            if screen.is_null() {
                DestroyWindow(host);
                return None;
            }
            let n = GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem()).max(16);
            let icon = LoadImageW(instance, 1 as *const u16, IMAGE_ICON, n, n, LR_DEFAULTCOLOR);
            let this = Self {
                host,
                screen,
                icon,
                marked: false,
                taskbar: RegisterWindowMessageW(w!("TaskbarCreated")),
                shell_ok: false,
                v4: false,
                popup: Popup::default(),
                primary: true,
                style: CardStyle::default(),
                #[cfg(test)]
                frames: 0,
                #[cfg(test)]
                offscreen: false,
                #[cfg(test)]
                menus_built: core::cell::Cell::new(0),
                release: View::Idle,
                startup: crate::startup::State::Off,
                registered: Vec::new(),
                thumbnails: Default::default(),
                #[cfg(feature = "airpods-controls")]
                selected_mode: Default::default(),
                #[cfg(all(test, feature = "airpods-controls"))]
                mode_fixture: Default::default(),
                #[cfg(all(test, feature = "airpods-controls"))]
                mode_dpi: Default::default(),
            };
            (!icon.is_null()).then_some(this)
        }
    }
    pub fn timer(&self, id: usize, ms: u32) {
        unsafe {
            if ms == 0 {
                KillTimer(self.host, id);
            } else {
                SetTimer(self.host, id, ms, None);
            }
        }
    }
    pub fn arm(&self, id: usize, ms: u32) -> bool {
        unsafe { SetTimer(self.host, id, ms, None) != 0 }
    }
    fn data(&self) -> NOTIFYICONDATAW {
        let mut data = NOTIFYICONDATAW::default();
        data.cbSize = bytes::<NOTIFYICONDATAW>();
        data.hWnd = self.host;
        data.uID = ID;
        data.hIcon = self.icon;
        data.uCallbackMessage = TRAY;
        data.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE | NIF_SHOWTIP;
        put(
            &mut data.szTip,
            if self.marked {
                tr!(UpdateTip)
            } else {
                tr!(OutputsTip)
            },
        );
        data
    }
    pub fn refresh_tip(&mut self) {
        if self.shell_ok && !cfg!(test) {
            let mut data = self.data();
            data.uFlags = NIF_TIP | NIF_SHOWTIP;
            self.shell_ok = unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) != 0 };
        }
    }
    pub fn mark_update(&mut self) {
        if self.marked {
            return;
        }
        self.marked = true;
        unsafe {
            let n = GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem()).max(16);
            if let Some(badge) = Canvas::update_icon(self.icon, n) {
                DestroyIcon(core::mem::replace(&mut self.icon, badge));
            }
            if self.shell_ok {
                let mut data = self.data();
                data.uFlags = NIF_ICON | NIF_TIP | NIF_SHOWTIP;
                self.shell_ok = Shell_NotifyIconW(NIM_MODIFY, &data) != 0;
            }
        }
    }
    pub fn tray(&mut self) {
        let mut d = self.data();
        unsafe {
            self.shell_ok =
                Shell_NotifyIconW(NIM_ADD, &d) != 0 || Shell_NotifyIconW(NIM_MODIFY, &d) != 0;
            if self.shell_ok {
                d.Anonymous.uVersion = NOTIFYICON_VERSION_4;
                self.v4 = Shell_NotifyIconW(NIM_SETVERSION, &d) != 0
            }
        }
    }
    #[cfg(feature = "mini2")]
    pub fn mini_warning(&self, body: &str) {
        self.notification(tr!(StationMini), body, NIIF_WARNING)
    }
    pub fn release_notice(&self, version: &str) {
        self.notification(
            &tr!(NewVersion, version),
            tr!(ClickUpdate),
            NIIF_INFO | NIIF_NOSOUND,
        )
    }
    fn notification(&self, title: &str, body: &str, flags: u32) {
        if !self.shell_ok {
            return;
        }
        let mut info = self.data();
        info.uFlags = NIF_INFO;
        info.dwInfoFlags = flags;
        put(&mut info.szInfoTitle, title);
        put(&mut info.szInfo, body);
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &info);
        }
    }
    pub fn gesture(&self, event: u32) -> bool {
        if event == NIN_BALLOONUSERCLICK {
            return true;
        }
        if self.v4 {
            matches!(event, NIN_SELECT | KEY_SELECT | WM_CONTEXTMENU)
        } else {
            matches!(event, WM_LBUTTONUP | WM_RBUTTONUP)
        }
    }
    #[cfg(test)]
    pub fn set_fixture_protocol(&mut self, v4: bool) {
        assert!(self.offscreen && !self.shell_ok);
        self.v4 = v4;
    }
    pub fn register(&mut self, settings: &Settings, devices: &[Device]) -> usize {
        self.unregister();
        let mut failed = 0;
        for (i, r) in settings.rules.iter().enumerate() {
            let Some(c) = r.hot else { continue };
            if i > 1 && !devices.iter().any(|d| d.id == r.id) {
                continue;
            }
            let id = BIND + i as i32;
            if unsafe { RegisterHotKey(self.host, id, c.mods | MOD_NOREPEAT, c.vk) } != 0 {
                self.registered.push(id)
            } else {
                failed += 1
            }
        }
        failed
    }
    fn unregister(&mut self) {
        for id in self.registered.drain(..) {
            unsafe {
                UnregisterHotKey(self.host, id);
            }
        }
    }
    pub fn reserved(&self, id: i32) -> bool {
        self.registered.contains(&id)
    }
    pub fn hide(&mut self) {
        if self.popup.dragging {
            unsafe {
                ReleaseCapture();
            }
        }
        self.timer(FRAME_TIMER, 0);
        self.popup = Popup::default();
        unsafe {
            SetWindowPos(
                self.screen,
                null_mut(),
                0,
                0,
                0,
                0,
                SWP_HIDEWINDOW | SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOMOVE | SWP_NOZORDER,
            );
        }
    }
    pub fn close_card(&mut self) {
        if !matches!(
            self.popup.content.as_ref().map(|c| &c.panel),
            Some(Panel::Device(_))
        ) || self.popup.dragging
        {
            self.hide();
            return;
        }
        let now = os::clock();
        let position = self.style.position;
        let shown = now.saturating_sub(self.popup.start).min(position.intro());
        self.popup.end = self
            .popup
            .end
            .min(now + position.outro() * shown / position.intro());
        self.popup.closing = true;
        self.paint(now, true)
    }
    pub fn show(&mut self, c: Card) {
        self.show_device(c, None)
    }
    pub fn show_device(&mut self, c: Card, watch: Option<crate::noise::Watch>) {
        let now = os::clock();
        let reuse = !self.popup.preview
            && !self.popup.closing
            && self.popup.content.as_ref().is_some_and(|prev| {
                prev.panel == c.panel
                    && prev.title == c.title
                    && (!c.panel.volume() || prev.appearance == c.appearance)
            });
        if !reuse {
            self.hide();
            self.popup.start = now;
        } else if matches!(c.panel, Panel::Island(_))
            && self.popup.end.saturating_sub(now) < island::OUT
            && !self.popup.dragging
        {
            // An adjustment during the collapse reverses from its current
            // width instead of snapping back to a fully expanded capsule.
            let width = self.popup.backdrop.open.unwrap_or(1.);
            let (mut lo, mut hi) = (0u64, 450u64);
            while lo < hi {
                let mid = (lo + hi) / 2;
                if island::opening(mid, 1000) < width {
                    lo = mid + 1
                } else {
                    hi = mid
                }
            }
            self.popup.start = now.saturating_sub(lo);
        }
        if !reuse || c.connect || c.level.is_none() {
            self.popup.backdrop.slider = false;
        }
        self.popup.end = now + c.timeout();
        self.popup.watch = watch;
        self.popup.content = Some(c);
        self.paint(now, true);
    }
    pub fn refresh_theme(&mut self, read_light: impl FnOnce() -> bool) {
        if self.popup.content.is_none() || self.style.theme != Theme::Windows {
            return;
        }
        let colors = self.style.theme.resolve(read_light);
        if self.popup.palette.is_some_and(|p| core::ptr::eq(p, colors)) {
            return;
        }
        self.popup.palette = Some(colors);
        // Preserve animation progress, deadline, input state and focus.
        self.paint(os::clock(), true);
    }
    pub(crate) fn hover_controls(&mut self, lp: LPARAM) {
        if self.popup.closing
            || self.popup.preview
            || self.popup.inline_controls()
            || !self.popup.content.as_ref().is_some_and(|c| {
                matches!(c.panel, Panel::Device(_)) && c.level.is_some() && !c.connect
            })
        {
            return;
        }
        let (x, y) = self.pos(lp);
        if (31..299).contains(&x)
            && (244..315).contains(&y)
            && self.popup.rendered >= self.style.position.intro()
        {
            self.popup.backdrop.slider = true;
            let mut event = TRACKMOUSEEVENT {
                cbSize: bytes::<TRACKMOUSEEVENT>(),
                dwFlags: TME_LEAVE,
                hwndTrack: self.screen,
                dwHoverTime: 0,
            };
            unsafe {
                TrackMouseEvent(&mut event);
            }
            let now = os::clock();
            self.popup.end = self.popup.end.max(now + 2200);
            self.paint(now, true);
        }
    }
    pub(crate) fn leave_controls(&mut self) {
        if self.popup.inline_controls() && !self.popup.dragging && !self.popup.closing {
            self.popup.backdrop.slider = false;
            self.paint(os::clock(), true);
        }
    }
    pub fn repaint(&mut self) {
        let now = os::clock();
        self.popup.end = now + 2200;
        self.paint(now, true)
    }
    #[cfg(feature = "device-catalog")]
    pub(crate) fn product_ready(&mut self, appearance: crate::models::Appearance, now: u64) {
        let Some(card) = self.popup.content.as_mut() else {
            return;
        };
        if matches!(
            card.panel,
            Panel::Device(_) | Panel::Volume(_) | Panel::Island(_)
        ) && matches!(appearance, crate::models::Appearance::Custom(_))
            && card.appearance != appearance
        {
            card.appearance = appearance;
            self.popup.volume_icon = None;
            self.paint(now, true);
        }
    }
    pub(crate) fn models_ready(&mut self, changed: u32, now: u64) {
        let Some(card) = self.popup.content.as_ref() else {
            return;
        };
        let (Panel::Volume(kind) | Panel::Island(kind) | Panel::Device(kind)) = card.panel else {
            return;
        };
        if crate::mesh::Family::find(kind, card.appearance).is_some_and(|f| f.bit() & changed != 0)
        {
            self.popup.volume_icon = None;
            self.paint(now, true)
        }
    }
    pub fn paint(&mut self, now: u64, force: bool) {
        let Some(c) = &self.popup.content else { return };
        if self.popup.dragging {
            self.popup.end = now + 2200
        }
        if now >= self.popup.end {
            self.hide();
            return;
        }
        let remain = self.popup.end - now;
        let elapsed = now.saturating_sub(self.popup.start);
        let product = matches!(c.panel, Panel::Device(_));
        let position = self.style.position;
        let island = matches!(c.panel, Panel::Island(_));
        let (intro, outro) = if island {
            (450, island::OUT)
        } else if product {
            (position.intro(), position.outro())
        } else {
            (290, 170)
        };
        let moving = match c.panel {
            Panel::Device(Kind::Max) => true,
            Panel::Device(_) => elapsed < 5460,
            Panel::Island(Kind::Max) => true,
            Panel::Island(_) => elapsed < 5450,
            _ => false,
        };
        let animating = elapsed < intro || remain <= outro || moving;
        let until_fade = remain.saturating_sub(outro).max(1) as u32;
        if !force && !animating && self.popup.rendered >= intro {
            self.popup.cadence = 0;
            self.timer(FRAME_TIMER, until_fade);
            return;
        }
        let (area, screen_dpi) = *self
            .popup
            .area
            .get_or_insert_with(|| monitor(product && self.primary));
        let dpi = if product {
            self.style.size.dpi(screen_dpi, area)
        } else if island {
            let fit = |n: i32, extent: i32| (n.max(0) as u32).saturating_mul(96) / extent as u32;
            screen_dpi
                .min(fit(area.right - area.left, island::SIZE.0))
                .min(fit(area.bottom - area.top, island::SIZE.1))
                .max(1)
        } else {
            screen_dpi
        };
        let colors = *self
            .popup
            .palette
            .get_or_insert_with(|| self.style.theme.resolve(theme::windows_light));
        // A new product is completely transparent at t=0. Leave the previous
        // window hidden and arm the clock before doing any heavy raster work.
        // Forced redraws, including theme changes, still paint immediately.
        if product
            && elapsed == 0
            && self.popup.cadence == 0
            && !self.popup.closing
            && self.arm(FRAME_TIMER, 15)
        {
            self.popup.dpi = dpi;
            self.popup.cadence = 15;
            return;
        }
        if matches!(c.panel, Panel::Volume(_)) && self.popup.volume_icon.is_none() {
            self.popup.volume_icon = Canvas::volume_icon(c, dpi);
        }
        self.popup.backdrop.open = island.then(|| {
            if self.popup.dragging {
                1.
            } else {
                island::opening(elapsed, remain)
            }
        });
        let previous = self.popup.overlay.take();
        self.popup.backdrop.mode = self
            .popup
            .watch
            .as_ref()
            .and_then(crate::noise::Watch::current);
        let Some(canvas) =
            (if !product && !island && !force && self.popup.dpi == dpi && previous.is_some() {
                previous
            } else {
                drop(previous);
                Canvas::draw_frame(
                    c,
                    dpi,
                    elapsed,
                    colors,
                    self.popup.volume_icon.as_ref(),
                    &mut self.popup.backdrop,
                )
            })
        else {
            self.hide();
            return;
        };
        self.popup.dpi = dpi;
        let frame = if product {
            position.frame(
                area,
                screen_dpi,
                canvas.width,
                canvas.height,
                elapsed,
                remain,
            )
        } else if island {
            let alpha = island::opacity(elapsed, remain);
            // Shadow padding is already included in the bitmap.
            Frame {
                pos: POINT {
                    x: area.left + ((area.right - area.left - canvas.width) / 2).max(0),
                    y: area.top,
                },
                src: POINT::default(),
                size: SIZE {
                    cx: canvas.width,
                    cy: canvas.height,
                },
                opacity: alpha,
            }
        } else {
            let (rise, opacity) = motion(elapsed, remain);
            let dx = (area.right - area.left - canvas.width) / 2;
            let dh = area.bottom - area.top - canvas.height;
            let y = if matches!(c.panel, Panel::Volume(_)) {
                dh - ((dpi * 54 / 96) as i32)
            } else {
                dh / 2
            };
            Frame {
                pos: POINT {
                    x: area.left + dx.max(0),
                    y: area.top
                        + (y + ((1. - rise) * dpi as f32 * 0.32) as i32).clamp(0, dh.max(0)),
                },
                src: POINT::default(),
                size: SIZE {
                    cx: canvas.width,
                    cy: canvas.height,
                },
                opacity,
            }
        };
        self.popup.src = frame.src;
        if !canvas.present(self.screen, &frame) {
            self.hide();
            return;
        }
        if !product && !island {
            self.popup.overlay = Some(canvas);
        }
        let edit = c.panel == Panel::Key;
        let show = unsafe { IsWindowVisible(self.screen) } == 0;
        #[cfg(test)]
        let show = show && !self.offscreen;
        if show {
            unsafe {
                let mut style = GetWindowLongW(self.screen, GWL_EXSTYLE) as u32;
                if edit {
                    style &= !WS_EX_NOACTIVATE
                } else {
                    style |= WS_EX_NOACTIVATE
                }
                SetWindowLongW(self.screen, GWL_EXSTYLE, style as i32);
                SetWindowPos(
                    self.screen,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_SHOWWINDOW | SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE,
                );
                if edit {
                    SetForegroundWindow(self.screen);
                    SetFocus(self.screen);
                }
            }
        }
        #[cfg(test)]
        {
            self.frames += 1;
        }
        self.popup.rendered = elapsed;
        // WM_TIMER is already periodic. Resetting it at the end of every
        // paint adds the entire raster time to each interval.
        // 15 ms normally fits in one Windows timer tick. 16+ can be
        // rounded up to two ticks. Do not change the system timer resolution.
        let period = if animating { 15 } else { 0 };
        if period == 0 || period != self.popup.cadence {
            self.popup.cadence = period;
            self.timer(FRAME_TIMER, if period == 0 { until_fade } else { period })
        }
    }
    pub fn pos(&self, lp: LPARAM) -> (i32, i32) {
        let dpi = self.popup.dpi.max(1) as i32;
        (
            ((lp as i16 as i32) + self.popup.src.x) * 96 / dpi,
            (((lp >> 16) as i16 as i32) + self.popup.src.y) * 96 / dpi,
        )
    }
    pub fn menu(
        &self,
        ds: &[Device],
        s: &Settings,
        current: &str,
        details: impl Fn(&Device) -> (Option<Charge>, Appearance),
        watch: bool,
        pending: Option<&str>,
    ) -> (u32, Option<Settings>) {
        #[cfg(feature = "airpods-controls")]
        self.selected_mode.take();
        let build = || self.build_menu(ds, s, current, &details, watch, pending);
        let Some(raw) = build() else {
            return (0, None);
        };
        let (area, dpi) = monitor(false);
        let colors = raw.colors;
        // Rebuild the stock menu on any GDI failure. A partially decorated
        // tree must never reach the native menu loop.
        let Some(built) = (if tray_menu::high_contrast() {
            Some(tray_menu::Prepared::plain(raw))
        } else {
            tray_menu::Prepared::new(raw, colors, dpi, area.right - area.left)
        })
        .or_else(|| build().map(tray_menu::Prepared::plain)) else {
            return (0, None);
        };
        #[cfg(test)]
        if self.offscreen {
            let root = built.root();
            assert!(built.themed() || tray_menu::high_contrast());
            assert!(unsafe { GetMenuItemCount(root) } > 0);
            assert_ne!(
                unsafe { GetMenuState(root, REPLAY, MF_BYCOMMAND) },
                u32::MAX
            );
            self.menus_built.set(self.menus_built.get() + 1);
            return (0, None);
        }
        unsafe {
            let mut p = POINT::default();
            GetCursorPos(&mut p);
            SetForegroundWindow(self.host);
            let cmd = built.track(self.host, p);
            #[cfg(feature = "airpods-controls")]
            self.selected_mode.set(built.listening.claim(cmd));
            PostMessageW(self.host, WM_NULL, 0, 0);
            (cmd, built.cycle_changes(ds, s))
        }
    }
    fn build_menu(
        &self,
        ds: &[Device],
        s: &Settings,
        current: &str,
        details: impl Fn(&Device) -> (Option<Charge>, Appearance),
        watch: bool,
        pending: Option<&str>,
    ) -> Option<MenuTree> {
        let colors = s.style.theme.resolve(theme::windows_light);
        let dark = core::ptr::eq(colors, &theme::DARK);
        let mut glyphs = MenuImages::new();
        #[cfg(feature = "airpods-controls")]
        let mut listening_images = Vec::new();
        let epoch = crate::library::epoch();
        let mut cache = self.thumbnails.try_borrow_mut().ok()?;
        let (_, dpi) = monitor(false);
        #[cfg(all(test, feature = "airpods-controls"))]
        let dpi = self.mode_dpi.get().unwrap_or(dpi);
        let m = Menu::new();
        if m.0.is_null() {
            return None;
        }
        let mut others = Menu::new();
        let mut prefs = Menu::new();
        let mut cycle = Menu::new();
        let mut devices = Vec::with_capacity(ds.len());
        let mut icon = |menu: &Menu, cmd: u32, d: &Device, appearance: Appearance| {
            let key = (d.kind, appearance);
            let bitmap = if let Some((_, g)) = glyphs.iter().find(|(k, _)| *k == key) {
                g.0
            } else {
                let image = cache.get(key, dpi, epoch, dark);
                let Some(g) = image else {
                    return;
                };
                let handle = g.0;
                glyphs.push((key, g));
                handle
            };
            menu.bitmap(cmd, bitmap);
        };
        let item = |id: &str, title: &str| -> String {
            let Some(i) = s.rules.iter().position(|r| r.id == id) else {
                return title.into();
            };
            if let Some(c) = s.rules[i].hot {
                format!(
                    "{title}\t{}{}",
                    c.label(),
                    if self.reserved(BIND + i as i32) {
                        ""
                    } else {
                        tr!(BusySuffix)
                    }
                )
            } else {
                title.into()
            }
        };
        cycle.add(EDIT_CYCLE, &item(SWITCH, tr!(SetShortcut)), false, true);
        if ds.iter().any(|d| s.rule(&d.id).is_some()) {
            cycle.line();
        }
        for (i, d) in ds.iter().enumerate() {
            let key = FIRST + i as u32 * ACTIONS;
            let menu = if d.auxiliary || (!d.active && !d.bluetooth) {
                &others
            } else {
                &m
            };
            let mut title = d.short_name().replace('&', "&&");
            let (charge, appearance) = details(d);
            if matches!(appearance, Appearance::Station(_))
                && ds
                    .iter()
                    .any(|x| x.kind == d.kind && !x.auxiliary && x.id != d.id)
            {
                let ordinal = ds
                    .iter()
                    .filter(|x| x.kind == d.kind && !x.auxiliary && x.id < d.id)
                    .count()
                    + 1;
                title.push_str(&format!(" №{ordinal}"));
            }
            let mut suffix = match charge {
                Some(Charge::System(x)) => format!("  ·  {x}%"),
                Some(Charge::Estimate(x, _)) => format!("  ·  ≈{x}%"),
                None => String::new(),
            };
            let waiting = pending.is_some_and(|id| id.eq_ignore_ascii_case(&d.id));
            if waiting {
                suffix.push_str(tr!(ConnectingSuffix));
            } else if !d.active {
                suffix.push_str(if d.bluetooth {
                    tr!(ConnectSuffix)
                } else {
                    tr!(UnavailableSuffix)
                })
            }
            menu.add(
                key,
                &item(&d.id, &format!("{title}{suffix}")),
                current == d.id,
                d.selectable() && !waiting,
            );
            icon(menu, key, d, appearance);
            if let Some(r) = s.rule(&d.id) {
                // Membership is editable even while the endpoint is offline.
                // Settings::next still considers active endpoints only.
                if d.active {
                    cycle.add(key + 2, &title, r.in_cycle, true);
                } else {
                    cycle.add(key + 2, &tr!(NotConnected, title), r.in_cycle, true);
                }
                icon(&cycle, key + 2, d, appearance);
                let opts = Menu::new();
                if opts.0.is_null() {
                    return None;
                }
                opts.add(key + 4, tr!(ShowCard), false, true);
                opts.add(key + 1, &item(&d.id, tr!(SetShortcut)), false, true);
                opts.add(key + 3, tr!(UseWhenConnected), r.auto, true);
                #[cfg(feature = "airpods-controls")]
                let listening = modes::Target::offered(d);
                #[cfg(all(test, feature = "airpods-controls"))]
                let listening = if self.mode_fixture.get().is_some() {
                    modes::Target::new(d)
                } else {
                    listening
                };
                #[cfg(feature = "airpods-controls")]
                if listening.is_some() {
                    opts.line();
                    for (i, (mode, label)) in modes::CHOICES.iter().copied().enumerate() {
                        let action = key + NOISE + i as u32;
                        opts.add(action, crate::i18n::text(label), false, false);
                        if let Some(glyph) = Canvas::listening_glyph(dpi, colors.ink, mode) {
                            opts.bitmap(action, glyph.0);
                            listening_images.push(glyph);
                        }
                    }
                }
                #[cfg(feature = "airpods-bridge")]
                if listening.is_none() && modes::Target::new(d).is_some() {
                    opts.line();
                    opts.add(AIRPODS_SETUP, tr!(ExperimentalNoise), false, true);
                }
                if let Some(look) = s.look(d).filter(|look| look.model.finishes.len() > 1) {
                    opts.line();
                    for (i, palette) in look.model.finishes.iter().enumerate() {
                        opts.add(
                            key + COLOR + i as u32,
                            &palette.label,
                            i == look.index as usize,
                            true,
                        )
                    }
                } else if let Appearance::Fifine(chosen) = appearance {
                    opts.line();
                    for (i, color) in FifineColor::ALL.into_iter().enumerate() {
                        let action = key + COLOR + i as u32;
                        opts.add(action, color.label(), color == chosen, true);
                        icon(&opts, action, d, Appearance::Fifine(color));
                    }
                } else if let Appearance::Station(chosen) = appearance {
                    #[cfg(feature = "mini2")]
                    if crate::mini::paired_device(d) {
                        opts.add(MINI_START, tr!(UseAtLogin), s.mini_start, true);
                        opts.add(MINI_BUFFER, tr!(ReduceLatency), s.mini_buffer, true);
                    }
                    opts.line();
                    for (i, color) in StationColor::ALL.into_iter().enumerate() {
                        let action = key + COLOR + i as u32;
                        opts.add(action, color.label(), color == chosen, true);
                        icon(&opts, action, d, Appearance::Station(color));
                    }
                }
                devices.push(DeviceMenu {
                    source: menu.0,
                    command: key,
                    alternative: d.active && d.id != current,
                    options: opts,
                    #[cfg(feature = "airpods-controls")]
                    listening,
                });
            }
        }
        let other_outputs = others.0;
        m.sub(&mut others, tr!(OtherOutputs));
        if !others.0.is_null() {
            devices.retain(|d| d.source == m.0);
        }
        if pending.is_some() {
            m.add(CANCEL, tr!(CancelConnection), false, true)
        }
        m.line();
        m.add(
            CYCLE,
            &item(SWITCH, tr!(NextOutput)),
            false,
            s.next(ds, current).is_some(),
        );
        let mut card = Menu::new();
        let mut themes = Menu::new();
        for (i, theme) in Theme::ALL.into_iter().enumerate() {
            themes.add(
                CARD_THEME + i as u32,
                theme.label(),
                s.style.theme == theme,
                true,
            );
        }
        card.sub(&mut themes, &tr!(ThemeSetting, s.style.theme.label()));
        let mut sizes = Menu::new();
        for (i, size) in CardSize::ALL.into_iter().enumerate() {
            sizes.add(
                CARD_SIZE + i as u32,
                size.label(),
                s.style.size == size,
                true,
            );
        }
        card.sub(&mut sizes, &tr!(SizeSetting, s.style.size.label()));
        let mut positions = Menu::new();
        for (i, position) in Position::ALL.into_iter().enumerate() {
            positions.add(
                CARD_POSITION + i as u32,
                position.label(),
                s.style.position == position,
                true,
            );
        }
        card.sub(
            &mut positions,
            &tr!(PositionSetting, s.style.position.label()),
        );
        let mut monitors = Menu::new();
        monitors.add(PRIMARY, tr!(PrimaryDisplay), s.primary, true);
        monitors.add(CURSOR, tr!(PointerDisplay), !s.primary, true);
        card.sub(
            &mut monitors,
            if s.primary {
                tr!(DisplayMain)
            } else {
                tr!(DisplayPointer)
            },
        );
        card.line();
        card.add(REPLAY, tr!(Replay), false, !ds.is_empty());
        card.add(CARD_PREVIEW, tr!(ShowPreview), false, true);
        let mut volume = Menu::new();
        volume.add(SHOW, tr!(OpenVolume), false, !current.is_empty());
        volume.add(EDIT_VOLUME, &item(OSD, tr!(SetShortcut)), false, true);
        volume.add(HUD, tr!(ShowOnChange), s.hud, true);
        volume.line();
        volume.add(HUD_BOTTOM, tr!(Bottom), !s.island, true);
        volume.add(HUD_ISLAND, tr!(Island), s.island, true);
        let checklist = cycle.0;
        prefs.sub(&mut cycle, tr!(CycleSettings));
        if checklist.is_null() || !cycle.0.is_null() {
            return None;
        }
        prefs.sub(&mut volume, tr!(Volume));
        prefs.line();
        prefs.sub(&mut card, tr!(Card));
        prefs.add(AUTO, tr!(AutoSelect), s.automatic, true);
        prefs.add(
            RADIUS,
            &tr!(
                RangeSetting,
                match s.threshold {
                    -48 => tr!(Near),
                    -65 => tr!(Far),
                    _ => tr!(Normal),
                }
            ),
            false,
            true,
        );
        prefs.add(
            RESTART,
            if watch {
                tr!(RefreshDiscovery)
            } else {
                tr!(StartDiscovery)
            },
            false,
            true,
        );
        #[cfg(feature = "airpods-bridge")]
        prefs.add(AIRPODS_SETUP, tr!(SetupExperimental), false, true);
        let mut updates = Menu::new();
        updates.add(UPDATE_VERSION, &tr!(Installed, CURRENT), false, false);
        let checking = matches!(self.release, View::Checking);
        let downloading = matches!(self.release, View::Downloading);
        updates.add(
            UPDATE_CHECK,
            if checking {
                tr!(Checking)
            } else {
                tr!(CheckNow)
            },
            false,
            !checking && !downloading,
        );
        updates.add(UPDATE_AUTO, tr!(AutoCheck), s.auto_updates, true);
        prefs.line();
        prefs.add(
            STARTUP,
            tr!(StartWindows),
            self.startup == crate::startup::State::On,
            true,
        );
        let mut folder = Menu::new();
        folder.add(OPEN_FOLDER, tr!(OpenFolder), false, true);
        folder.add(MOVE_FOLDER, tr!(MoveFolder), false, !downloading);
        prefs.sub(&mut folder, tr!(AppFolder));
        if !folder.0.is_null() {
            return None;
        }
        let updates_title = if s.auto_updates {
            tr!(UpdatesAuto)
        } else {
            tr!(UpdatesManual)
        };
        prefs.sub(&mut updates, updates_title);
        if !updates.0.is_null() {
            return None;
        }
        let mut languages = Menu::new();
        for (i, language) in crate::i18n::Language::ALL.into_iter().enumerate() {
            languages.add(
                LANGUAGE + i as u32,
                language.label(),
                language == s.language,
                true,
            );
        }
        prefs.sub(&mut languages, tr!(Language));
        if !languages.0.is_null() {
            return None;
        }
        if let View::Available(version) = self.release {
            m.add(UPDATE_INSTALL, &tr!(UpdateTo, version.label()), false, true);
        } else if downloading {
            m.add(UPDATE_INSTALL, tr!(Downloading), false, false);
        }
        let preferences = prefs.0;
        m.sub(&mut prefs, tr!(Settings));
        if !prefs.0.is_null() {
            return None;
        }
        m.line();
        m.add(EXIT, tr!(Exit), false, true);
        Some(MenuTree {
            root: m,
            colors,
            preferences,
            other_outputs,
            cycle: checklist,
            devices,
            _images: glyphs,
            #[cfg(feature = "airpods-controls")]
            _listening_images: listening_images,
            #[cfg(all(test, feature = "airpods-controls"))]
            mode_fixture: self.mode_fixture.get(),
        })
    }

    #[cfg(test)]
    pub(crate) fn verify_color_menu(&self, ds: &[Device], s: &Settings) -> Vec<(String, Vec<u32>)> {
        let built = self
            .build_menu(ds, s, "", |d| (None, s.product_appearance(d)), false, None)
            .unwrap();
        let root = &built.root;
        unsafe fn title(menu: HMENU, pos: i32) -> String {
            let mut line = [0u16; 160];
            let n = GetMenuStringW(
                menu,
                pos as u32,
                line.as_mut_ptr(),
                line.len() as i32,
                MF_BYPOSITION,
            );
            String::from_utf16_lossy(&line[..n as usize])
        }
        unsafe {
            assert!(!(0..GetMenuItemCount(root.0)).any(|i| title(root.0, i) == "Цвет Станции"));
            let submenu = (0..GetMenuItemCount(root.0)).find(|&i| title(root.0, i) == "Настройки");
            let prefs = GetSubMenu(root.0, submenu.unwrap());
            let shift = i32::from(cfg!(feature = "airpods-bridge"));
            assert_eq!(GetMenuItemCount(prefs), 12 + shift);
            assert_eq!(title(prefs, 11 + shift), tr!(Language));
            assert_eq!(
                GetMenuItemCount(GetSubMenu(prefs, 11 + shift)),
                crate::i18n::Language::ALL.len() as i32
            );
            assert_eq!(title(prefs, 8 + shift), "Запускать вместе с Windows");
            assert_eq!(title(prefs, 9 + shift), "Папка приложения");
            let folder = GetSubMenu(prefs, 9 + shift);
            assert_eq!(title(folder, 0), "Открыть в Проводнике");
            assert_eq!(title(folder, 1), "Перенести в другую папку…");
            assert_eq!(
                title(prefs, 10 + shift),
                if s.auto_updates {
                    tr!(UpdatesAuto)
                } else {
                    tr!(UpdatesManual)
                }
            );
            assert_eq!(title(prefs, 0), "Переключение выходов");
            let mut result = Vec::new();
            assert_eq!(
                built.devices.len(),
                ds.iter().filter(|d| s.rule(&d.id).is_some()).count()
            );
            for (index, d) in ds.iter().enumerate() {
                let key = FIRST + ACTIONS * index as u32;
                let Some(item) = built.devices.iter().find(|entry| entry.command == key) else {
                    assert!(s.rule(&d.id).is_none());
                    continue;
                };
                let pos = (0..GetMenuItemCount(item.source))
                    .find(|&i| GetMenuItemID(item.source, i) == key)
                    .unwrap();
                let pal = built.options_for(item.source, pos as usize).unwrap();
                assert_eq!(pal, item.options.0);
                assert_eq!(GetMenuItemID(pal, 0), key + 4);
                assert_eq!(GetMenuItemID(pal, 1), key + 1);
                assert_eq!(GetMenuItemID(pal, 2), key + 3);
                if let Some(look) = s.look(d).filter(|v| v.model.finishes.len() > 1) {
                    assert_eq!(
                        GetMenuItemCount(pal) as usize,
                        4 + look.model.finishes.len()
                    );
                    let mut ids = vec![];
                    for (i, p) in look.model.finishes.iter().enumerate() {
                        let cmd = key + COLOR + i as u32;
                        assert_eq!(GetMenuItemID(pal, 4 + i as i32), cmd);
                        assert_eq!(title(pal, 4 + i as i32), p.label);
                        assert_eq!(
                            (GetMenuState(pal, cmd, MF_BYCOMMAND) & MF_CHECKED) != 0,
                            i == look.index as usize
                        );
                        ids.push(cmd)
                    }
                    result.push((d.name.clone(), ids));
                    continue;
                }
                if let Appearance::Fifine(chosen) = s.product_appearance(d) {
                    assert_eq!(GetMenuItemCount(pal), 6);
                    let mut ids = vec![];
                    for (i, c) in FifineColor::ALL.into_iter().enumerate() {
                        let cmd = key + COLOR + i as u32;
                        assert_eq!(GetMenuItemID(pal, 4 + i as i32), cmd);
                        assert_eq!(title(pal, 4 + i as i32), c.label());
                        let mut info = MENUITEMINFOW::default();
                        info.cbSize = bytes::<MENUITEMINFOW>();
                        info.fMask = MIIM_STATE | MIIM_BITMAP;
                        assert_ne!(GetMenuItemInfoW(pal, cmd, 0, &mut info), 0);
                        assert_eq!(info.fState & MFS_CHECKED != 0, c == chosen);
                        assert!(!info.hbmpItem.is_null());
                        ids.push(cmd);
                    }
                    result.push((d.name.clone(), ids));
                    continue;
                }
                let Some(chosen) = s.station_color(d) else {
                    assert_eq!(GetMenuItemCount(pal), 3);
                    continue;
                };
                let row = title(item.source, pos);
                let name = row
                    .split('\t')
                    .next()
                    .unwrap()
                    .split("  ·  ")
                    .next()
                    .unwrap();
                let mut selected = None;
                let first = GetMenuItemCount(pal) - StationColor::ALL.len() as i32;
                assert!(first >= 4);
                let mut ids = Vec::new();
                for (j, c) in StationColor::ALL.into_iter().enumerate() {
                    assert_eq!(title(pal, first + j as i32), c.label());
                    let cmd = GetMenuItemID(pal, first + j as i32);
                    assert_eq!(cmd, FIRST + ACTIONS * index as u32 + COLOR + j as u32);
                    let mut info = MENUITEMINFOW::default();
                    info.cbSize = bytes::<MENUITEMINFOW>();
                    info.fMask = MIIM_STATE | MIIM_BITMAP;
                    assert_ne!(GetMenuItemInfoW(pal, cmd, 0, &mut info), 0);
                    assert_eq!(info.fState & MFS_CHECKED != 0, c == chosen);
                    if info.fState & MFS_CHECKED != 0 {
                        selected = Some(title(pal, first + j as i32));
                    }
                    assert_eq!(info.fState & MFS_DISABLED, 0);
                    assert!(!info.hbmpItem.is_null());
                    ids.push(cmd);
                }
                // Combine the output label and its checked context-menu color for the test report.
                result.push((format!("{name}  ·  {}", selected.unwrap()), ids));
            }
            result
        }
    }
}
impl Drop for Ui {
    fn drop(&mut self) {
        self.unregister();
        self.hide();
        unsafe {
            if self.shell_ok {
                Shell_NotifyIconW(NIM_DELETE, &self.data());
            }
            DestroyWindow(self.screen);
            DestroyWindow(self.host);
            DestroyIcon(self.icon);
        }
    }
}
fn monitor(primary: bool) -> (RECT, u32) {
    unsafe {
        let mut p = POINT::default();
        if !primary {
            GetCursorPos(&mut p);
        }
        let m = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO::default();
        mi.cbSize = bytes::<MONITORINFO>();
        let (mut x, mut y) = (96, 96);
        GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        if GetMonitorInfoW(m, &mut mi) == 0 {
            mi.rcWork.right = GetSystemMetrics(SM_CXSCREEN);
            mi.rcWork.bottom = GetSystemMetrics(SM_CYSCREEN)
        }
        (mi.rcWork, x.clamp(96, 336))
    }
}
struct Menu(HMENU);
impl Menu {
    fn bitmap(&self, cmd: u32, bitmap: HBITMAP) {
        let mut info = MENUITEMINFOW::default();
        info.cbSize = bytes::<MENUITEMINFOW>();
        info.fMask = MIIM_BITMAP;
        info.hbmpItem = bitmap;
        unsafe {
            SetMenuItemInfoW(self.0, cmd, 0, &info);
        }
    }
    fn new() -> Self {
        Self(unsafe { CreatePopupMenu() })
    }
    fn add(&self, id: u32, title: &str, check: bool, enabled: bool) {
        let flags = (if check { MF_CHECKED } else { 0 }) | (if enabled { 0 } else { MF_GRAYED });
        unsafe {
            AppendMenuW(self.0, flags, id as usize, wide(title).as_ptr());
        }
    }
    fn line(&self) {
        unsafe {
            AppendMenuW(self.0, MF_SEPARATOR, 0, null());
        }
    }
    fn sub(&self, other: &mut Menu, title: &str) {
        if !other.0.is_null()
            && unsafe {
                GetMenuItemCount(other.0) > 0
                    && AppendMenuW(self.0, MF_POPUP, other.0 as usize, wide(title).as_ptr()) != 0
            }
        {
            other.0 = null_mut()
        }
    }
}
impl Drop for Menu {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                DestroyMenu(self.0);
            }
        }
    }
}
pub(crate) fn motion(elapsed: u64, remaining: u64) -> (f32, u8) {
    let t = (elapsed as f32 / 280.).min(1.) - 1.;
    let rise = 1. + t * t * (1.8 * t + 0.8);
    let fade = ((elapsed + 22) as f32 / 164.)
        .min(1.)
        .min(remaining as f32 / 170.);
    (rise, (255. * fade) as u8)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Appearance;
    #[test]
    fn badge_keeps_the_original_tray_identity_at_all_sizes() {
        let mut ui = Ui::new().unwrap();
        ui.offscreen = true;
        unsafe {
            for n in [16, 20, 24, 32, 48] {
                let marked = Canvas::update_icon(ui.icon, n).unwrap();
                let mut info = ICONINFO::default();
                assert_ne!(GetIconInfo(marked, &mut info), 0);
                let color = Glyph(info.hbmColor);
                let _mask = Glyph(info.hbmMask);
                let dc = CreateCompatibleDC(null_mut());
                let mut bitmap = BITMAPINFO::default();
                bitmap.bmiHeader.biSize = 40;
                bitmap.bmiHeader.biWidth = n;
                bitmap.bmiHeader.biHeight = -n;
                bitmap.bmiHeader.biPlanes = 1;
                bitmap.bmiHeader.biBitCount = 32;
                let mut pixels = vec![0u32; (n * n) as usize];
                let rows = GetDIBits(
                    dc,
                    color.0,
                    0,
                    n as u32,
                    pixels.as_mut_ptr().cast(),
                    &mut bitmap,
                    DIB_RGB_COLORS,
                );
                DeleteDC(dc);
                DestroyIcon(marked);
                assert_eq!(rows, n);
                let c = n * 4 / 5;
                assert_eq!(pixels[(c * n + c) as usize] & 0xffffff, 0x48f2b2);
                assert!(pixels[(n * n / 2 + n / 2) as usize] >> 24 > 0);
                assert_eq!(pixels[0] >> 24, 0);
            }
        }
        let original = ui.data();
        ui.mark_update();
        let once = ui.data();
        assert_ne!(once.hIcon, original.hIcon);
        assert_eq!(once.uID, original.uID);
        ui.mark_update();
        assert_eq!(once.hIcon, ui.data().hIcon);
    }
    #[test]
    fn volume_reuses_one_icon_until_hide_or_change_of_device() {
        let mut ui = Ui::new().unwrap();
        ui.offscreen = true;
        let mut view = Card::status("Vault White", "");
        view.panel = Panel::Volume(Kind::Phones);
        view.appearance = Appearance::Vault;
        view.level = Some((70, false));
        ui.show(view.clone());
        let first = ui.popup.volume_icon.as_ref().unwrap().0;
        let dpi = ui.popup.dpi as i32;
        let mut bm = BITMAP::default();
        assert_ne!(
            unsafe {
                GetObjectW(
                    first,
                    bytes::<BITMAP>() as i32,
                    (&mut bm as *mut BITMAP).cast(),
                )
            },
            0
        );
        assert_eq!(bm.bmWidth, (44 * dpi + 48) / 96);
        assert_eq!(bm.bmHeight, bm.bmWidth);
        for (level, mute) in [(0, false), (1, false), (70, true), (100, false)] {
            view.level = Some((level, mute));
            ui.show(view.clone());
            assert_eq!(ui.popup.volume_icon.as_ref().unwrap().0, first);
            assert_eq!(unsafe { IsWindowVisible(ui.screen) }, 0);
        }
        for (x, expect) in [(35, None), (68, Some(0)), (158, Some(50)), (248, Some(100))] {
            let x = (x * dpi + 95) / 96;
            let y = (56 * dpi + 95) / 96;
            let (x, y) = ui.pos((x | (y << 16)) as LPARAM);
            assert_eq!(view.hit(x, y, false), expect);
        }
        let mut old = first;
        view.panel = Panel::Volume(Kind::Mini);
        view.title = "Станция Мини 2".into();
        for color in StationColor::ALL {
            view.appearance = Appearance::Station(color);
            ui.show(view.clone());
            let current = ui.popup.volume_icon.as_ref().unwrap().0;
            assert_ne!(current, old);
            old = current;
        }
        ui.paint(ui.popup.end, true);
        assert!(ui.popup.volume_icon.is_none() && ui.popup.content.is_none());
    }
    #[test]
    fn skip_transparent_product_but_present_and_reuse_visible_volume() {
        let mut ui = Ui::new().unwrap();
        ui.offscreen = true;
        let mut c = Card::status("Mini", "");
        c.panel = Panel::Device(Kind::Mini);
        ui.show(c.clone());
        assert_eq!(ui.frames, 0);
        assert!(ui.popup.overlay.is_none());
        ui.hide();
        ui.paint(os::clock(), false);
        assert_eq!(ui.frames, 0);
        c.panel = Panel::Volume(Kind::Mini);
        c.level = Some((72, false));
        ui.show(c);
        assert_eq!(ui.frames, 1);
        assert!(ui.popup.overlay.is_some());
        ui.paint(ui.popup.start + 30, false);
        assert_eq!(ui.frames, 2);
        assert!(ui.popup.overlay.is_some());
        ui.hide();
        assert!(ui.popup.overlay.is_none());
    }
    #[test]
    fn theme_change_preserves_animation_deadline_and_ignores_duplicates() {
        let mut ui = Ui::new().unwrap();
        ui.offscreen = true;
        ui.refresh_theme(|| panic!("nothing to repaint"));
        let mut c = Card::status("Пример", "Предпросмотр");
        c.panel = Panel::Device(Kind::Max);
        ui.show(c.clone());
        let timing = (ui.popup.start, ui.popup.end);
        let prev = ui.popup.dark();
        let n = ui.frames;
        ui.refresh_theme(|| prev);
        assert_eq!(ui.popup.dark(), !prev);
        assert_eq!(ui.frames, n + 1);
        ui.refresh_theme(|| prev);
        assert_eq!(ui.frames, n + 1);
        ui.refresh_theme(|| !prev);
        assert_eq!(ui.frames, n + 2);
        assert_eq!(ui.popup.dark(), prev);
        assert_eq!((ui.popup.start, ui.popup.end), timing);
        for (choice, dark) in [(Theme::Light, false), (Theme::Dark, true)] {
            ui.hide();
            ui.style.theme = choice;
            ui.show(c.clone());
            let n = ui.frames;
            ui.refresh_theme(|| panic!("fixed theme"));
            assert_eq!(ui.frames, n);
            assert_eq!(ui.popup.dark(), dark);
        }
    }
    #[test]
    fn tray_card_choices_only_check_the_saved_options() {
        let ui = Ui::new().unwrap();
        let mut s = Settings::default();
        unsafe fn title(menu: HMENU, pos: i32) -> String {
            let mut line = [0u16; 100];
            let n = GetMenuStringW(
                menu,
                pos as u32,
                line.as_mut_ptr(),
                line.len() as i32,
                MF_BYPOSITION,
            );
            String::from_utf16_lossy(&line[..n as usize])
        }
        for (idx, size) in CardSize::ALL.into_iter().enumerate() {
            for (j, position) in Position::ALL.into_iter().enumerate() {
                for (theme_index, theme) in Theme::ALL.into_iter().enumerate() {
                    s.style = CardStyle {
                        size,
                        position,
                        theme,
                    };
                    s.primary = j % 2 == 0;
                    let built = ui
                        .build_menu(
                            &[],
                            &s,
                            "",
                            |d| (None, s.product_appearance(d)),
                            false,
                            None,
                        )
                        .unwrap();
                    let root = built.root.0;
                    unsafe {
                        let settings = (0..GetMenuItemCount(root))
                            .find(|&i| title(root, i) == "Настройки")
                            .map(|i| GetSubMenu(root, i))
                            .unwrap();
                        assert!(!(0..GetMenuItemCount(root))
                            .any(|i| title(root, i) == "Карточка"
                                || GetMenuItemID(root, i) == REPLAY));
                        let i = (0..GetMenuItemCount(settings))
                            .find(|&i| title(settings, i) == "Карточка")
                            .unwrap();
                        let menu = GetSubMenu(settings, i);
                        assert_eq!(GetMenuItemCount(menu), 7);
                        assert_eq!(GetMenuItemID(menu, 5), REPLAY);
                        assert_ne!(GetMenuState(menu, REPLAY, MF_BYCOMMAND) & MF_GRAYED, 0);
                        assert_eq!(GetMenuItemID(menu, 6), CARD_PREVIEW);
                        for (slot, base, count, active) in [
                            (0, CARD_THEME, 3, theme_index),
                            (1, CARD_SIZE, 3, idx),
                            (2, CARD_POSITION, 7, j),
                            (3, PRIMARY, 2, (!s.primary) as usize),
                        ] {
                            let choices = GetSubMenu(menu, slot);
                            assert_eq!(GetMenuItemCount(choices), count);
                            for k in 0..count {
                                let id = GetMenuItemID(choices, k);
                                let state = GetMenuState(choices, id, MF_BYCOMMAND);
                                assert_eq!(id, base + k as u32);
                                assert_eq!(state & MF_CHECKED != 0, k as usize == active);
                                assert_eq!(state & (MF_GRAYED | MF_DISABLED), 0);
                                if k as usize == active && slot < 3 {
                                    assert!(title(menu, slot).ends_with(&title(choices, k)));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn hidden_device_windows_match_bounds_and_pointer_during_slide() {
        let mut ui = Ui::new().unwrap();
        ui.offscreen = true;
        let mut c = Card::status("AirPods Max", "Предпросмотр");
        c.panel = Panel::Device(Kind::Max);
        c.appearance = Appearance::SpaceGray;
        c.connect = true;
        let (area, screen_dpi) = monitor(true);
        for size in CardSize::ALL {
            for position in Position::ALL {
                ui.style = CardStyle {
                    size,
                    position,
                    ..Default::default()
                };
                ui.hide();
                ui.show(c.clone());
                let t0 = ui.popup.start;
                let dpi = size.dpi(screen_dpi, area);
                let (w, h) = c.size();
                let (w, h) = ((w * dpi as i32 + 48) / 96, (h * dpi as i32 + 48) / 96);
                for t in [0, 135, 600, 5965] {
                    ui.paint(t0 + t, true);
                    assert!(ui.popup.content.is_some());
                    let f = position.frame(area, screen_dpi, w, h, t, c.timeout() - t);
                    let mut actual = RECT::default();
                    assert_ne!(unsafe { GetWindowRect(ui.screen, &mut actual) }, 0);
                    assert_eq!(
                        (
                            actual.left,
                            actual.top,
                            actual.right - actual.left,
                            actual.bottom - actual.top
                        ),
                        (f.pos.x, f.pos.y, f.size.cx, f.size.cy)
                    );
                    assert_eq!(unsafe { IsWindowVisible(ui.screen) }, 0);
                    let hit = |x: i32, y: i32| {
                        let a = (x * dpi as i32 + 48) / 96 - f.src.x;
                        let b = (y * dpi as i32 + 48) / 96 - f.src.y;
                        ui.pos(((a as u16 as u32) | ((b as u16 as u32) << 16)) as LPARAM)
                    };
                    let (x, y) = hit(283, 46);
                    assert!(c.close_hit(x, y));
                    let (x, y) = hit(165, 293);
                    assert!(c.connect_hit(x, y));
                    let mut slider = c.clone();
                    slider.connect = false;
                    slider.level = Some((50, false));
                    let (x, y) = hit(157, 293);
                    assert_eq!(slider.hit(x, y, false), Some(50));
                }
                ui.paint(t0 + c.timeout(), false);
                assert!(ui.popup.content.is_none());
                assert_eq!(ui.popup.cadence, 0);
            }
        }
    }
    #[test]
    fn tray_activation_reaches_the_loop_once() {
        // The Shell can send to WndProc without returning a queued MSG.
        // Use our own hidden HWND and no real taskbar or desktop input.
        let mut ui = Ui::new().unwrap();
        for posted in [false, true] {
            for (v4, events, expected) in [
                (true, &[WM_LBUTTONDOWN, WM_LBUTTONUP, NIN_SELECT][..], 1),
                (true, &[WM_RBUTTONDOWN, WM_RBUTTONUP, WM_CONTEXTMENU][..], 1),
                (true, &[NIN_SELECT + 1][..], 1),
                (false, &[WM_LBUTTONDOWN, WM_LBUTTONUP][..], 1),
                (false, &[WM_RBUTTONDOWN, WM_RBUTTONUP][..], 1),
                (true, &[WM_MOUSEMOVE, NIN_POPUPOPEN, NIN_POPUPCLOSE][..], 0),
            ] {
                ui.v4 = v4;
                let mut n = 0;
                for event in events {
                    let lp = (event | if v4 { ID << 16 } else { 0 }) as LPARAM;
                    let wp = if v4 { 0x00f001f0 } else { ID as usize };
                    unsafe {
                        let mut m = MSG::default();
                        if posted {
                            assert_ne!(PostMessageW(ui.host, TRAY, wp, lp), 0);
                            assert_ne!(PeekMessageW(&mut m, ui.host, TRAY, TRAY, PM_REMOVE), 0);
                            DispatchMessageW(&m);
                        } else {
                            SendMessageW(ui.host, TRAY, wp, lp);
                        }
                        while PeekMessageW(&mut m, ui.host, TRAY_OPEN, TRAY_OPEN, PM_REMOVE) != 0 {
                            assert_eq!((m.wParam, m.lParam), (wp, lp));
                            n += usize::from(ui.gesture(m.lParam as u32 & 0xffff));
                        }
                    }
                }
                assert_eq!(n, expected, "posted={posted}, v4={v4}, events={events:?}");
            }
        }
    }

    #[test]
    #[ignore = "time the native animation loop without making the window visible"]
    fn measure_hidden_animation() {
        use std::time::{Duration, Instant};
        let mut ui = Ui::new().unwrap();
        ui.offscreen = true;
        ui.primary = true;
        ui.timer(WAKE_TIMER, 500);
        for (kind, title, appearance) in [
            (
                Kind::Tower,
                "Станция Макс",
                Appearance::Station(StationColor::Navy),
            ),
            (
                Kind::Mini,
                "Станция Мини 2",
                Appearance::Station(StationColor::Burgundy),
            ),
            (Kind::Max, "AirPods Max", Appearance::SpaceGray),
            (Kind::Phones, "Vault White", Appearance::Vault),
        ] {
            let c = Card {
                panel: Panel::Device(kind),
                title: title.into(),
                line: "Подключены".into(),
                power: None,
                level: Some((42, false)),
                connect: false,
                ok: true,
                appearance,
            };
            let start = Instant::now();
            ui.show(c);
            let dpi = ui.popup.dpi;
            let mut frames = Vec::new();
            let mut msg = MSG::default();
            while ui.popup.content.is_some() && start.elapsed() < Duration::from_secs(8) {
                assert!(unsafe { GetMessageW(&mut msg, ui.host, WM_TIMER, WM_TIMER) } > 0);
                if msg.wParam == FRAME_TIMER {
                    let n = ui.frames;
                    ui.paint(os::clock(), false);
                    if ui.frames > n && (360..=5250).contains(&ui.popup.rendered) {
                        frames.push((start.elapsed().as_micros(), ui.popup.rendered));
                    }
                }
            }
            assert_eq!(unsafe { IsWindowVisible(ui.screen) }, 0);
            assert!(ui.popup.content.is_none() && ui.popup.cadence == 0);
            let mut diffs: Vec<_> = frames.windows(2).map(|x| x[1].0 - x[0].0).collect();
            diffs.sort_unstable();
            let n = diffs.len();
            let distinct = frames.windows(2).filter(|w| w[1].1 > w[0].1).count();
            let elapsed = (frames[n].0 - frames[0].0) as f64 / 1_000_000.;
            println!("{title}, dpi={dpi}, updates/s={:.2}, distinct poses/s={:.2}, p50={}us p95={}us, end={}ms",n as f64/elapsed,distinct as f64/elapsed,diffs[n/2],diffs[n*95/100],start.elapsed().as_millis());
            assert!(n > 0);
        }
    }
    #[test]
    fn capsule_is_centered_in_work_area_and_times_out_without_stealing_focus() {
        let mut ui = Ui::new().unwrap();
        ui.offscreen = true;
        let mut v = Card::status("Vault White", "");
        v.panel = Panel::Island(Kind::Phones);
        v.appearance = Appearance::Vault;
        v.level = Some((57, false));
        for (left, top, width, height, dpi) in [
            (0, 32, 1920, 1048, 96),
            (-1440, -610, 1440, 1080, 144),
            (-320, 39, 320, 190, 288),
        ] {
            ui.hide();
            ui.show(v.clone());
            let start = ui.popup.start;
            ui.popup.area = Some((
                RECT {
                    left,
                    top,
                    right: left + width,
                    bottom: top + height,
                },
                dpi,
            ));
            for elapsed in [55, 280, 579, 1300, 1530, 1700] {
                ui.paint(start + elapsed, true);
                let mut r = RECT::default();
                assert_ne!(unsafe { GetWindowRect(ui.screen, &mut r) }, 0);
                assert_eq!(r.top, top);
                assert!(r.left >= left && r.right <= left + width && r.bottom <= top + height);
                assert!((r.left + r.right - 2 * left - width).abs() <= 1);
                assert_eq!(unsafe { IsWindowVisible(ui.screen) }, 0);
                assert!(ui.popup.overlay.is_none() && ui.popup.volume_icon.is_none());
            }
            ui.paint(start + v.timeout(), true);
            assert!(ui.popup.content.is_none() && ui.popup.cadence == 0);
        }
    }
    #[test]
    fn easing() {
        let mut last = 0;
        for t in 0..=350 {
            let (v, a) = super::motion(t, 3000);
            assert!((-0.00001..1.04).contains(&v));
            assert!(a >= last);
            last = a;
        }
        assert_eq!(super::motion(500, 500), (1., 255));
        assert_eq!(super::motion(800, 0).1, 0)
    }
}
