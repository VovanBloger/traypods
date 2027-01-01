//! One transient, non-activating layered card. Its DIB is allocated only
//! for a frame. The app holds no full-size image between notifications.
use crate::placement::{Frame, DEVICE_H, DEVICE_W};
use crate::{art, battery::Charge, devices::Kind, models::Appearance, os::wide};
use alloc::string::String;
use core::ptr::null_mut;
use windows_sys::{
    core::w,
    Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*},
};

#[path = "island.rs"]
pub(crate) mod island;
#[path = "product.rs"]
mod product;
pub(crate) use product::Backdrop;

const VOLUME_ICON: i32 = 44;
// Both the title and the interactive track start after the device column.
const VOLUME_LEFT: i32 = 68;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Panel {
    Device(Kind),
    Volume(Kind),
    Island(Kind),
    Key,
    Status,
}
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Card {
    pub panel: Panel,
    pub appearance: crate::models::Appearance,
    pub title: String,
    pub line: String,
    pub power: Option<Charge>,
    pub level: Option<(u8, bool)>,
    pub ok: bool,
    pub connect: bool,
}
impl Panel {
    pub fn volume(&self) -> bool {
        matches!(self, Self::Volume(_) | Self::Island(_))
    }
}
impl Card {
    pub fn status(title: &str, desc: &str) -> Self {
        Self {
            panel: Panel::Status,
            appearance: Default::default(),
            title: title.into(),
            line: desc.into(),
            power: None,
            level: None,
            ok: false,
            connect: false,
        }
    }
    pub fn size(&self) -> (i32, i32) {
        match self.panel {
            Panel::Device(_) => (DEVICE_W, DEVICE_H),
            Panel::Volume(_) => (296, 82),
            Panel::Island(_) => island::SIZE,
            Panel::Key => (326, 116),
            Panel::Status => (326, 94),
        }
    }
    pub fn slider(&self) -> Option<(i32, i32, i32)> {
        self.level?;
        match self.panel {
            Panel::Device(_) if !self.connect => Some((55, 259, 293)),
            Panel::Island(_) => island::track(1.),
            Panel::Volume(_) => Some((VOLUME_LEFT, 248, 56)),
            _ => None,
        }
    }
    pub fn connect_hit(&self, x: i32, y: i32) -> bool {
        self.connect
            && matches!(self.panel, Panel::Device(_))
            && (52..=278).contains(&x)
            && (274..=312).contains(&y)
    }
    pub fn close_hit(&self, x: i32, y: i32) -> bool {
        matches!(self.panel, Panel::Device(_)) && (x - 283).abs() <= 17 && (y - 46).abs() <= 17
    }
    pub fn hit(&self, x: i32, y: i32, drag: bool) -> Option<u8> {
        Self::on_track(self.slider()?, x, y, drag)
    }
    pub(crate) fn on_track((a, b, c): (i32, i32, i32), x: i32, y: i32, drag: bool) -> Option<u8> {
        (drag || ((x >= a - 5 && x <= b + 5) && (y - c).abs() < 13))
            .then(|| (((x - a).clamp(0, b - a) * 100 + (b - a) / 2) / (b - a)) as u8)
    }
    pub fn timeout(&self) -> u64 {
        match self.panel {
            Panel::Key => 18000,
            Panel::Device(_) => 6100,
            Panel::Status => 2550,
            Panel::Volume(_) => 1350,
            Panel::Island(_) => 1750,
        }
    }
}
pub struct Canvas {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    data: *mut u32,
    pub width: i32,
    pub height: i32,
    dpi: u32,
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            if !self.bmp.is_null() {
                DeleteObject(self.bmp);
            }
            DeleteDC(self.dc);
        }
    }
}
fn px(n: i32, dpi: u32) -> i32 {
    (n * dpi as i32 + 48) / 96
}
/// Native popup menus do not own their item bitmaps. Keep them alive until
/// the root menu and every submenu have been destroyed.
pub struct Glyph(pub HBITMAP);
/// Draw one native 32-bit premultiplied device icon without a colour key.
/// The caller owns both DCs. Unselect the glyph before its owner drops it.
pub(crate) unsafe fn draw_glyph(
    dc: HDC,
    source: HDC,
    bmp: HBITMAP,
    x: i32,
    y: i32,
    edge: i32,
    opacity: u8,
) -> bool {
    if source.is_null() || bmp.is_null() {
        return false;
    }
    let mut b = BITMAP::default();
    if GetObjectW(
        bmp,
        core::mem::size_of::<BITMAP>() as i32,
        (&mut b as *mut BITMAP).cast(),
    ) == 0
    {
        return false;
    }
    let old = SelectObject(source, bmp);
    if old.is_null() {
        return false;
    }
    let ok = GdiAlphaBlend(
        dc,
        x,
        y,
        edge,
        edge,
        source,
        0,
        0,
        b.bmWidth,
        b.bmHeight,
        BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: opacity,
            AlphaFormat: AC_SRC_ALPHA as u8,
        },
    );
    SelectObject(source, old);
    ok != 0
}
impl Drop for Glyph {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.0);
        }
    }
}
impl Canvas {
    /// Overlay a mint dot on the actual system-size tray icon. The normal
    /// icon has no extra bitmap or timer. CreateIconIndirect copies both DIBs.
    pub(crate) fn update_icon(icon: HICON, n: i32) -> Option<HICON> {
        if !(16..=128).contains(&n) {
            return None;
        }
        let mut c = Self::new(n, n, 96)?;
        c.pixels().fill(0);
        unsafe {
            if DrawIconEx(c.dc, 0, 0, icon, n, n, 0, null_mut(), DI_NORMAL) == 0 {
                return None;
            }
            GdiFlush();
        }
        let radius = n as f32 * 0.154;
        let rim = n as f32 * 0.055;
        let center = n as f32 - radius - rim;
        for (i, pixel) in c.pixels().iter_mut().enumerate() {
            let x = (i as i32 % n) as f32 + 0.5 - center;
            let y = (i as i32 / n) as f32 + 0.5 - center;
            let dist = art::sqrt(x * x + y * y);
            for (r, color) in [(radius + rim, 0xff232033u32), (radius, 0xff48f2b2u32)] {
                let a = ((r + 0.5 - dist).clamp(0.0, 1.0) * 255.0) as u32;
                if a == 0 {
                    continue;
                }
                let mut next = 0;
                for shift in [0, 8, 16, 24] {
                    let from = (*pixel >> shift) & 255;
                    let to = (color >> shift) & 255;
                    next |= ((from * (255 - a) + to * a + 127) / 255) << shift;
                }
                *pixel = next;
            }
        }
        unsafe {
            SelectObject(c.dc, c.old);
            let mask = Glyph(CreateBitmap(n, n, 1, 1, core::ptr::null()));
            if mask.0.is_null() {
                return None;
            }
            let result = CreateIconIndirect(&ICONINFO {
                fIcon: 1,
                hbmMask: mask.0,
                hbmColor: c.bmp,
                ..Default::default()
            });
            (!result.is_null()).then_some(result)
        }
    }

    #[cfg(test)]
    pub(crate) fn sample_dc(width: i32, height: i32, paint: impl FnOnce(HDC)) -> Vec<u32> {
        let mut c = Self::new(width, height, 96).unwrap();
        paint(c.dc);
        unsafe {
            GdiFlush();
        }
        c.pixels().to_vec()
    }
    pub fn glyph(kind: Kind, dpi: u32, appearance: Appearance, dark: bool) -> Option<Glyph> {
        Self::make_glyph(kind, dpi, appearance, 22, Some(dark))
    }
    #[cfg(feature = "airpods-controls")]
    pub(crate) fn listening_glyph(dpi: u32, ink: u32, mode: crate::noise::Mode) -> Option<Glyph> {
        let mut canvas = Self::new(22, 22, dpi)?;
        let n = canvas.width as usize;
        art::listening(canvas.pixels(), n, ink, mode);
        Some(Glyph(core::mem::replace(&mut canvas.bmp, null_mut())))
    }
    fn make_glyph(
        kind: Kind,
        dpi: u32,
        appearance: Appearance,
        edge: i32,
        menu: Option<bool>,
    ) -> Option<Glyph> {
        let mut c = Self::new(edge, edge, dpi)?;
        let size = c.width as usize;
        if let Some(dark) = menu {
            crate::mesh::menu_glyph(c.pixels(), size, kind, appearance);
            // Adjust the exposure inside each pixel; the alpha/silhouette stays
            // untouched. Work in premultiplied space, including translucent edges.
            for p in c.pixels() {
                let a = *p >> 24;
                if a == 0 {
                    continue;
                }
                let color = |v: u32| {
                    let v = (v & 255).min(a);
                    if dark {
                        v.max((v * 3 / 2 + a / 10).min((v * 3 / 5 + a * 3 / 10).min(a)))
                    } else {
                        v - v * (a - v) / (a * 2)
                    }
                };
                *p = (a << 24) | (color(*p >> 16) << 16) | (color(*p >> 8) << 8) | color(*p);
            }
        } else {
            crate::mesh::glyph(c.pixels(), size, kind, appearance);
        }
        let bmp = core::mem::replace(&mut c.bmp, null_mut());
        Some(Glyph(bmp))
    }
    fn new(w: i32, h: i32, dpi: u32) -> Option<Self> {
        let (width, height) = (px(w, dpi), px(h, dpi));
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = 40;
        info.bmiHeader.biWidth = width;
        info.bmiHeader.biHeight = -height;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;
        let mut raw = null_mut();
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return None;
            }
            let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut raw, null_mut(), 0);
            if bmp.is_null() || raw.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bmp);
            Some(Self {
                dc,
                bmp,
                old,
                data: raw.cast(),
                width,
                height,
                dpi,
            })
        }
    }
    fn pixels(&mut self) -> &mut [u32] {
        unsafe { core::slice::from_raw_parts_mut(self.data, (self.width * self.height) as usize) }
    }
    fn text(
        &self,
        s: &str,
        l: i32,
        y: i32,
        w: i32,
        h: i32,
        size: i32,
        bold: bool,
        rgb: u32,
        flags: u32,
    ) {
        self.label(
            s,
            l,
            y,
            w,
            h,
            size,
            if bold { 600 } else { 400 },
            rgb,
            flags,
        );
    }
    // At compact sizes GDI snaps stems and Cyrillic diagonals to whole
    // pixels. Cache a 3x coverage mask in the face, not in each 3D frame.
    fn heading(&mut self, s: &str, l: i32, y: i32, w: i32, h: i32, size: i32, rgb: u32) {
        let dpi = self.dpi;
        if (48..129).contains(&dpi) {
            if let Some(mut mask) = Self::new(w, h, 3 * dpi) {
                mask.pixels().fill(0);
                mask.label(s, 0, 0, w, h, size, 700, 0xffffff, DT_CENTER);
                unsafe {
                    GdiFlush();
                }
                let pitch = mask.width as usize;
                let (mw, mh) = (pitch / 3, mask.height as usize / 3);
                let mw = mw.min(self.width.saturating_sub(px(l, dpi)) as usize);
                let mh = mh.min(self.height.saturating_sub(px(y, dpi)) as usize);
                let src = mask.pixels();
                let line = self.width as usize;
                let pixels = self.pixels();
                for row in 0..mh {
                    let start = (row + px(y, dpi) as usize) * line + px(l, dpi) as usize;
                    for col in 0..mw {
                        let i = (row * pitch + col) * 3;
                        let mut value = 0;
                        for k in 0..3 {
                            let p = i + k * pitch;
                            value += (src[p] & 255) + (src[p + 1] & 255) + (src[p + 2] & 255);
                        }
                        let bg = &mut pixels[start + col];
                        *bg = 0xff000000 | art::mix(*bg, rgb, value as f32 / (9. * 255.));
                    }
                }
                return;
            }
        }
        self.label(s, l, y, w, h, size, 700, rgb, DT_CENTER);
    }
    fn label(
        &self,
        s: &str,
        l: i32,
        y: i32,
        w: i32,
        h: i32,
        size: i32,
        weight: i32,
        rgb: u32,
        flags: u32,
    ) {
        let p = |n| px(n, self.dpi);
        let mut rc = RECT {
            left: p(l),
            top: p(y),
            right: p(l + w),
            bottom: p(y + h),
        };
        let t = wide(s);
        unsafe {
            let font = CreateFontW(
                -p(size),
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
                ANTIALIASED_QUALITY as u32,
                0,
                if weight == 600 {
                    w!("Segoe UI Semibold")
                } else {
                    w!("Segoe UI")
                },
            );
            let old = SelectObject(self.dc, font);
            SetBkMode(self.dc, TRANSPARENT as i32);
            SetTextColor(
                self.dc,
                ((rgb & 255) << 16) | (rgb & 0xff00) | ((rgb >> 16) & 255),
            );
            DrawTextW(
                self.dc,
                t.as_ptr(),
                -1,
                &mut rc,
                flags | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS,
            );
            SelectObject(self.dc, old);
            DeleteObject(font);
        }
    }
    pub fn volume_icon(view: &Card, dpi: u32) -> Option<Glyph> {
        let Panel::Volume(kind) = view.panel else {
            return None;
        };
        Self::make_glyph(kind, dpi, view.appearance, VOLUME_ICON, None)
    }
    #[cfg(test)]
    pub fn draw(view: &Card, dpi: u32, ms: u64, colors: &crate::theme::Palette) -> Option<Self> {
        let icon = Self::volume_icon(view, dpi.clamp(96, 336));
        Self::draw_frame(
            view,
            dpi,
            ms,
            colors,
            icon.as_ref(),
            &mut Backdrop::default(),
        )
    }
    pub fn draw_frame(
        view: &Card,
        dpi: u32,
        ms: u64,
        colors: &crate::theme::Palette,
        icon: Option<&Glyph>,
        backdrop: &mut Backdrop,
    ) -> Option<Self> {
        if let Panel::Device(kind) = view.panel {
            return product::draw(view, kind, dpi, ms, colors, backdrop);
        }
        if let Panel::Island(kind) = view.panel {
            return island::draw(
                view,
                kind,
                dpi,
                ms,
                backdrop
                    .open
                    .unwrap_or_else(|| island::opening(ms, u64::MAX)),
                &mut backdrop.mesh,
            );
        }
        let (w, h) = view.size();
        let mut c = Self::new(w, h, dpi.clamp(96, 336))?;
        let aa = 96. / c.dpi as f32;
        let width = c.width as usize;
        let r = 22.;
        let slider = view.slider();
        for (row, chunk) in c.pixels().chunks_mut(width).enumerate() {
            let y = (row as f32 + 0.5) * aa;
            for (col, pixel) in chunk.iter_mut().enumerate() {
                let x = (col as f32 + 0.5) * aa;
                let v = art::surface(x, y, w as f32, h as f32, r, aa, colors);
                if v >> 24 != 255 {
                    *pixel = v;
                    continue;
                }
                let mut rgb = v & 0xffffff;
                if let (Some((a, b, track)), Some((level, muted))) = (slider, view.level) {
                    let sy = y - track as f32;
                    if sy.abs() < 14. {
                        let x0 = a as f32;
                        let len = (b - a) as f32;
                        let fraction = level as f32 * 0.01;
                        art::pill(&mut rgb, x - x0, sy + 2.9, len, 5.8, 2.9, colors.track, aa);
                        if fraction > 0. {
                            art::pill(
                                &mut rgb,
                                x - x0,
                                sy + 2.9,
                                (len * fraction).max(5.8),
                                5.8,
                                2.9,
                                if muted { colors.muted } else { colors.accent },
                                aa,
                            )
                        }
                        let thumb = x - x0 - len * fraction;
                        art::pill(
                            &mut rgb,
                            thumb + 7.5,
                            sy + 7.,
                            15.,
                            15.,
                            7.5,
                            colors.thumb_shadow,
                            aa,
                        );
                        art::pill(&mut rgb, thumb + 6.5, sy + 6.5, 13., 13., 6.5, 0xffffff, aa);
                    }
                }
                *pixel = rgb | 0xff000000;
            }
        }
        match view.panel {
            Panel::Device(_) | Panel::Island(_) => unreachable!(),
            Panel::Volume(_) => {
                if let Some(g) = icon {
                    unsafe {
                        let source = CreateCompatibleDC(c.dc);
                        if !source.is_null() {
                            let edge = px(VOLUME_ICON, c.dpi);
                            draw_glyph(
                                c.dc,
                                source,
                                g.0,
                                px(13, c.dpi),
                                (c.height - edge) / 2,
                                edge,
                                255,
                            );
                            DeleteDC(source);
                        }
                    }
                }
                let muted = view.level.is_some_and(|(_, muted)| muted);
                let title_y = 12;
                c.text(
                    &view.title,
                    VOLUME_LEFT,
                    title_y,
                    w - VOLUME_LEFT - 20 - if muted { 80 } else { 0 },
                    25,
                    14,
                    true,
                    colors.ink,
                    DT_LEFT,
                );
                if muted {
                    c.text(
                        tr!(Muted),
                        w - 100,
                        title_y,
                        80,
                        25,
                        13,
                        false,
                        colors.secondary,
                        DT_RIGHT,
                    );
                }
            }
            Panel::Key | Panel::Status => {
                c.text(
                    &view.title,
                    17,
                    12,
                    w - 34,
                    31,
                    18,
                    true,
                    colors.ink,
                    DT_CENTER,
                );
                c.text(
                    &view.line,
                    12,
                    45,
                    w - 24,
                    26,
                    14,
                    false,
                    colors.accent,
                    DT_CENTER,
                );
                if view.panel == Panel::Key {
                    c.text(
                        tr!(ShortcutHelp),
                        16,
                        76,
                        w - 32,
                        21,
                        12,
                        false,
                        colors.secondary,
                        DT_CENTER,
                    );
                }
            }
        }
        if let (Some((_, b, y)), Some((level, _))) = (slider, view.level) {
            c.text(
                &format!("{level}"),
                b + 8,
                y - 12,
                26,
                24,
                13,
                true,
                colors.ink,
                DT_CENTER,
            )
        }
        unsafe {
            GdiFlush();
        }
        for pixel in c.pixels() {
            if *pixel != 0 && *pixel >> 24 == 0 {
                *pixel |= 0xff000000
            }
        }
        Some(c)
    }
    pub fn present(&self, h: HWND, frame: &Frame) -> bool {
        let transform = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: frame.opacity,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            UpdateLayeredWindow(
                h,
                null_mut(),
                &frame.pos,
                &frame.size,
                self.dc,
                &frame.src,
                0,
                &transform,
                ULW_ALPHA,
            ) != 0
        }
    }
}
#[cfg(test)]
#[path = "design_tests.rs"]
mod design_tests;
#[cfg(test)]
#[path = "language_card_tests.rs"]
mod languages;
#[cfg(test)]
#[path = "preview.rs"]
mod preview;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mode_is_transient_and_visible_only_on_the_connected_max() {
        use crate::noise::Mode;
        let mut card = Card::status("AirPods Max", "Подключены");
        card.panel = Panel::Device(Kind::Max);
        card.appearance = crate::models::Appearance::SpaceGray;
        card.ok = true;
        let mut cache = Backdrop::default();
        for (dpi, palette) in [
            (64, &crate::theme::DARK),
            (80, &crate::theme::LIGHT),
            (96, &crate::theme::DARK),
            (144, &crate::theme::LIGHT),
        ] {
            for (kind, connect, power, level, eligible) in [
                (
                    Kind::Max,
                    false,
                    Some(Charge::Estimate(100, None)),
                    Some((42, false)),
                    true,
                ),
                (Kind::Max, false, None, Some((33, true)), true),
                (Kind::Max, false, None, None, true),
                (Kind::Max, false, Some(Charge::System(93)), None, true),
                (Kind::Max, true, Some(Charge::System(97)), None, false),
                (Kind::Phones, false, Some(Charge::System(80)), None, false),
                (
                    Kind::Max,
                    false,
                    Some(Charge::Estimate(90, Some(40))),
                    None,
                    false,
                ),
            ] {
                card.panel = Panel::Device(kind);
                card.connect = connect;
                card.power = power;
                card.level = level;
                let mut base = Canvas::draw(&card, dpi, 5410, palette).unwrap();
                for mode in [
                    Some(Mode::Cancel),
                    Some(Mode::Transparent),
                    Some(Mode::Off),
                    None,
                ] {
                    cache.mode = mode;
                    let mut frame =
                        Canvas::draw_frame(&card, dpi, 5410, palette, None, &mut cache).unwrap();
                    let w = frame.width as usize;
                    let split = w * (245 * dpi / 96) as usize;
                    assert_eq!(base.pixels() != frame.pixels(), eligible && mode.is_some());
                    assert!(base.pixels()[..split] == frame.pixels()[..split]);
                }
            }
        }
    }
    #[test]
    fn reused_backdrop_tracks_intro_theme_scale_charge_and_level() {
        use crate::{
            battery::Charge,
            theme::{DARK, LIGHT},
        };
        let mut cache = Backdrop::default();
        let mut c = Card::status("Проверка", "Обнаружены рядом");
        c.panel = Panel::Device(Kind::Mini);
        c.power = Some(Charge::Estimate(90, Some(65)));
        for (i, ms) in [
            32, 190, 578, 580, 660, 1300, 20, 2100, 2200, 2300, 2800, 3100, 3210, 3900, 4900,
        ]
        .into_iter()
        .enumerate()
        {
            match i {
                7 => c.level = Some((42, false)),
                8 => c.level = Some((42, true)),
                9 => c.power = Some(Charge::System(1)),
                10 => {
                    c.title = "Другая подпись".into();
                    c.level = None;
                    c.connect = true;
                }
                11 => c.panel = Panel::Device(Kind::Max),
                _ => {}
            }
            let dpi = if i < 13 { 64 } else { 96 };
            let palette = if i < 12 { &DARK } else { &LIGHT };
            let mut fresh = Canvas::draw(&c, dpi, ms, palette).unwrap();
            let mut reused = Canvas::draw_frame(&c, dpi, ms, palette, None, &mut cache).unwrap();
            assert!(
                fresh.pixels() == reused.pixels(),
                "stale pixels at frame {i}"
            );
        }
    }
    #[test]
    fn nearby_action_and_slider_are_disjoint() {
        let mut c = Card::status("AirPods Max", "Обнаружены рядом");
        c.panel = Panel::Device(Kind::Max);
        assert!(!c.connect_hit(180, 342));
        c.connect = true;
        assert!(c.connect_hit(180, 293));
        assert!(!c.connect_hit(180, 324));
        assert!(!c.connect_hit(340, 44));
        assert!(c.hit(200, 343, false).is_none());
        assert_eq!(c.size(), (DEVICE_W, DEVICE_H));
        assert!(c.close_hit(290, 37));
        assert!(!c.close_hit(165, 332));
        assert_eq!(c.timeout(), 6100);
    }
    #[test]
    fn menu_images_use_real_pixel_dimensions() {
        use windows_sys::Win32::Graphics::Gdi::*;
        for dpi in [96, 144, 192] {
            for k in [
                Kind::Max,
                Kind::Buds,
                Kind::Phones,
                Kind::Mini,
                Kind::Tower,
                Kind::Speaker,
            ] {
                let g = Canvas::glyph(k, dpi, Appearance::Vault, true).unwrap();
                let mut b = BITMAP::default();
                assert!(
                    unsafe {
                        GetObjectW(
                            g.0,
                            core::mem::size_of::<BITMAP>() as i32,
                            (&mut b as *mut BITMAP).cast(),
                        )
                    } > 0
                );
                assert_eq!(b.bmWidth, px(22, dpi));
                assert_eq!(b.bmHeight, b.bmWidth);
                assert_eq!(b.bmBitsPixel, 32);
                let pixels = unsafe {
                    core::slice::from_raw_parts(
                        b.bmBits as *const u32,
                        (b.bmWidth * b.bmHeight) as usize,
                    )
                };
                assert!(pixels.iter().any(|&v| v >> 24 > 100));
            }
        }
    }
    #[test]
    fn slider_boundaries() {
        let mut c = Card::status("test", "ok");
        c.panel = Panel::Device(Kind::Phones);
        assert_eq!(c.hit(120, 343, false), None);
        c.level = Some((50, false));
        assert_eq!(c.hit(55, 293, false), Some(0));
        assert_eq!(c.hit(259, 293, false), Some(100));
        assert_eq!(c.hit(345, 343, true), Some(100));
        assert_eq!(c.hit(10, 10, false), None);
    }
    #[test]
    fn volume_icon_uses_the_active_finish_and_leaves_the_slider_alone() {
        use crate::{
            models::Appearance,
            theme::{DARK, LIGHT},
        };
        let mut c = Card::status("Станция Макс", "");
        c.panel = Panel::Volume(Kind::Tower);
        c.level = Some((70, false));
        assert_eq!(c.size(), (296, 82));
        assert_eq!(c.hit(44, 56, false), None);
        assert_eq!(c.hit(68, 56, false), Some(0));
        assert_eq!(c.hit(158, 56, false), Some(50));
        assert_eq!(c.hit(248, 56, false), Some(100));
        assert_eq!(c.hit(30, 56, true), Some(0));
        assert_eq!(c.hit(281, 56, true), Some(100));
        assert_eq!(c.hit(24, 22, false), None);
        for palette in [&LIGHT, &DARK] {
            let mut last: Option<Vec<u32>> = None;
            for color in crate::models::StationColor::ALL {
                c.appearance = Appearance::Station(color);
                let image = Canvas::draw(&c, 96, 300, palette)
                    .unwrap()
                    .pixels()
                    .to_vec();
                if let Some(ref previous) = last {
                    let changed: Vec<_> = image
                        .iter()
                        .zip(previous)
                        .enumerate()
                        .filter(|(_, (a, b))| a != b)
                        .collect();
                    assert!(changed.len() > 260);
                    assert!(changed.iter().all(
                        |(i, _)| (13..57).contains(&(i % 296)) && (19..63).contains(&(i / 296))
                    ));
                }
                last = Some(image);
            }
        }
    }
    #[test]
    fn mute_keeps_the_device_and_the_level_and_sets_a_separate_label() {
        let mut view = Card::status("Vault White", "");
        view.appearance = Appearance::Vault;
        view.panel = Panel::Volume(Kind::Phones);
        for dpi in [96, 120, 144, 192] {
            for theme in [&crate::theme::DARK, &crate::theme::LIGHT] {
                let mut render = |muted| {
                    view.level = Some((70, muted));
                    Canvas::draw(&view, dpi, 0, theme)
                        .unwrap()
                        .pixels()
                        .to_vec()
                };
                let regular = render(false);
                let quiet = render(true);
                let w = px(296, dpi) as usize;
                let mut label = 0;
                let mut track = 0;
                for (index, (a, b)) in regular.iter().zip(quiet.iter()).enumerate() {
                    if a != b {
                        let x = (index % w) as i32;
                        let y = (index / w) as i32;
                        if y < px(36, dpi) {
                            assert!((px(196, dpi)..px(277, dpi)).contains(&x));
                            label += 1;
                        } else {
                            assert!((px(67, dpi)..px(195, dpi)).contains(&x));
                            track += 1;
                        }
                    }
                }
                assert!(label > 80 && track > 250);
            }
        }
    }
    #[test]
    fn rendered_controls_follow_the_palette_without_changing_the_device() {
        use crate::theme::{DARK, LIGHT};
        let mut v = Card::status("AirPods Max", "Обнаружены рядом");
        v.panel = Panel::Device(Kind::Max);
        v.appearance = crate::models::Appearance::SpaceGray;
        v.power = Some(Charge::Estimate(90, None));
        v.connect = true;
        let draw = |view: &Card, p: &crate::theme::Palette| {
            let mut c = Canvas::draw(view, 96, 5410, p).unwrap();
            c.pixels().to_vec()
        };
        let light = draw(&v, &LIGHT);
        let dark = draw(&v, &DARK);
        assert_eq!(light.len(), dark.len());
        for (bitmap, p) in [(&light, &LIGHT), (&dark, &DARK)] {
            assert_eq!(bitmap[0], 0);
            assert_eq!(bitmap[293 * 330 + 75], p.accent | 0xff000000);
            assert_eq!(
                bitmap[46 * 330 + 291],
                if p == &DARK { 0xff2c2c2f } else { 0xffededf0 }
            );
        }
        // Verify every sample, including edges blended against each theme.
        // The nearby layout reserves room for a button, hence the 152px box.
        let edge = 152;
        for (bitmap, background) in [(&light, 0xfffbfbfb), (&dark, 0xff1c1c1e)] {
            let mut reference = vec![background; edge * edge];
            crate::mesh::render_in(
                &mut reference,
                edge,
                (0, 0, edge),
                Kind::Max,
                v.appearance,
                5410.0 * 0.001,
            );
            let coverage = reference.iter().filter(|&&p| p != background).count();
            assert!(
                coverage * 216 * 216 > 8000 * edge * edge,
                "empty or undersized model"
            );
            for (row, line) in reference.chunks_exact(edge).enumerate() {
                let offset = (85 + row) * 330 + 89;
                assert_eq!(
                    line,
                    &bitmap[offset..offset + edge],
                    "material changed on row {row}"
                );
            }
        }
        v.connect = false;
        v.level = Some((50, false));
        for p in [&LIGHT, &DARK] {
            v.panel = Panel::Device(Kind::Max);
            let rest = draw(&v, p);
            let mut cache = Backdrop::default();
            cache.slider = true;
            let mut canvas = Canvas::draw_frame(&v, 96, 5410, p, None, &mut cache).unwrap();
            let image = canvas.pixels();
            assert_ne!(rest[293 * 330 + 110], image[293 * 330 + 110]);
            assert_eq!(image[293 * 330 + 110], 0xff000000 | p.accent);
            assert_eq!(image[293 * 330 + 232], 0xff000000 | p.track);
            v.panel = Panel::Volume(Kind::Max);
            let image = draw(&v, p);
            assert_eq!(image[56 * 296 + 90], 0xff000000 | p.accent);
            assert_eq!(image[56 * 296 + 226], 0xff000000 | p.track);
        }
    }
    #[test]
    #[ignore]
    fn render() {
        let base = std::path::PathBuf::from(
            std::env::var_os("TRAYPODS_PREVIEW").expect("output directory"),
        );
        for (slug, title, panel, power) in [
            (
                "max",
                "AirPods Max",
                Panel::Device(Kind::Max),
                Some(Charge::Estimate(80, None)),
            ),
            (
                "buds",
                "AirPods Pro",
                Panel::Device(Kind::Buds),
                Some(Charge::Estimate(70, Some(80))),
            ),
            (
                "nearby",
                "AirPods Max",
                Panel::Device(Kind::Max),
                Some(Charge::Estimate(90, None)),
            ),
            ("vault", "Vault White", Panel::Device(Kind::Phones), None),
            ("mini", "Станция Мини 2", Panel::Device(Kind::Mini), None),
            ("tower", "Станция Макс", Panel::Device(Kind::Tower), None),
            ("generic", "Динамики", Panel::Device(Kind::Speaker), None),
            ("osd", "AirPods Max", Panel::Volume(Kind::Max), None),
            (
                "osd-muted",
                "Vault White",
                Panel::Volume(Kind::Phones),
                None,
            ),
            (
                "osd-vault",
                "Vault White",
                Panel::Volume(Kind::Phones),
                None,
            ),
            (
                "osd-mini",
                "Станция Мини 2",
                Panel::Volume(Kind::Mini),
                None,
            ),
            (
                "osd-tower",
                "Станция Макс",
                Panel::Volume(Kind::Tower),
                None,
            ),
            ("osd-buds", "AirPods Pro", Panel::Volume(Kind::Buds), None),
            ("island", "Станция Мини 2", Panel::Island(Kind::Mini), None),
            (
                "island-airpods",
                "AirPods Max",
                Panel::Island(Kind::Max),
                None,
            ),
            ("hotkey", "Vault White", Panel::Key, None),
        ] {
            let view = Card {
                appearance: if matches!(
                    panel,
                    Panel::Device(Kind::Max) | Panel::Volume(Kind::Max) | Panel::Island(Kind::Max)
                ) {
                    crate::models::Appearance::SpaceGray
                } else if matches!(slug, "vault" | "osd-vault" | "osd-muted") {
                    crate::models::Appearance::Vault
                } else {
                    Default::default()
                },
                panel,
                title: title.into(),
                line: if slug == "nearby" {
                    "Обнаружены рядом"
                } else if slug == "hotkey" {
                    "Нажмите сочетание клавиш"
                } else if matches!(slug, "mini" | "tower") {
                    "Подключена"
                } else {
                    "Подключены"
                }
                .into(),
                level: if slug.starts_with("osd") {
                    Some((70, slug == "osd-muted"))
                } else {
                    (slug != "nearby")
                        .then_some((if slug.starts_with("island") { 58 } else { 42 }, false))
                },
                power,
                ok: true,
                connect: slug == "nearby",
            };
            for (suffix, colors) in [("", &crate::theme::LIGHT), ("-dark", &crate::theme::DARK)] {
                for dpi in [64, 80, 96, 144] {
                    let mut cache = Backdrop::default();
                    for (extra, mode) in [
                        ("", None),
                        ("-anc", Some(crate::noise::Mode::Cancel)),
                        ("-off", Some(crate::noise::Mode::Off)),
                        ("-ambient", Some(crate::noise::Mode::Transparent)),
                    ] {
                        if mode.is_some() && slug != "max" {
                            continue;
                        }
                        cache.mode = mode;
                        let mut canvas = if mode.is_some() {
                            Canvas::draw_frame(&view, dpi, 5410, colors, None, &mut cache).unwrap()
                        } else {
                            Canvas::draw(
                                &view,
                                dpi,
                                if slug.starts_with("island") {
                                    690
                                } else {
                                    5410
                                },
                                colors,
                            )
                            .unwrap()
                        };
                        let (w, h) = (canvas.width, canvas.height);
                        assert!(canvas.pixels().iter().any(|&x| x != 0));
                        let mut raw = b"BM".to_vec();
                        raw.extend((54 + w * h * 4).to_le_bytes());
                        raw.extend([0; 4]);
                        raw.extend(54i32.to_le_bytes());
                        for x in [40, w, -h, 0x200001, 0, w * h * 4, 0, 0, 0, 0] {
                            raw.extend(x.to_le_bytes())
                        }
                        for &c in canvas.pixels().iter() {
                            raw.extend(c.to_le_bytes())
                        }
                        std::fs::write(base.join(format!("{slug}{extra}{suffix}-{dpi}.bmp")), raw)
                            .unwrap()
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "menu_icons.rs"]
mod menu_icons;
