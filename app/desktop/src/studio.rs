//! Browser-only adapter. No imports, filesystem access or JS evaluation.
//! All pointers identify buffers owned by this single-threaded WASM instance.
#![allow(dead_code)]
#[macro_use]
extern crate alloc;
use std::cell::RefCell;

mod kind;
mod mesh;
mod model_file;
mod models;
mod devices {
    pub use crate::kind::Kind;
}

use model_file::{Issue, Model, FILE_LIMIT as LIMIT};
const EDGE: usize = 216;
struct Studio {
    input: [u8; LIMIT],
    model: Option<Model>,
    pixels: Vec<u32>,
    gallery: mesh::Buffers,
    device: Vec<u32>,
}
thread_local! {
    static STUDIO:RefCell<Studio>=RefCell::new(Studio{
        input:[0;LIMIT], model:None, pixels:vec![0;EDGE*EDGE],
        gallery:mesh::Buffers::default(), device:Vec::new(),
    });
}

#[no_mangle]
pub extern "C" fn input() -> *mut u8 {
    STUDIO.with_borrow_mut(|s| s.input.as_mut_ptr())
}

// Zero means valid. Errors carry a 1-based line and a small language-independent id.
#[no_mangle]
pub extern "C" fn parse(bytes: usize) -> u32 {
    STUDIO.with_borrow_mut(|s| {
        s.model = None;
        let Some(buffer) = s.input.get(..bytes) else {
            return Issue::Size as u32;
        };
        match Model::decode(buffer) {
            Ok(model) => {
                s.model = Some(model);
                0
            }
            Err((line, issue)) => ((line as u32) << 8) | (issue as u32),
        }
    })
}
#[no_mangle]
pub extern "C" fn frame(color: u32, time_ms: u32, background: u32) -> *const u32 {
    STUDIO.with_borrow_mut(|s| {
        let Some(model) = &s.model else {
            return std::ptr::null();
        };
        if color as usize >= model.finishes.len() {
            return std::ptr::null();
        }
        mesh::community::frame(
            &mut s.pixels,
            EDGE,
            model.look(color as u8),
            time_ms.min(5400) as f32 / 1000.,
            0xff000000 | (background & 0xffffff),
        );
        rgba(&mut s.pixels)
    })
}

// Show the built-in headset without replacing the editable model in the parser.
#[no_mangle]
pub extern "C" fn vault_frame(time_ms: u32, background: u32) -> *const u32 {
    STUDIO.with_borrow_mut(|s| {
        s.pixels.fill(0xff000000 | (background & 0xffffff));
        mesh::render_in(
            &mut s.pixels,
            EDGE,
            (0, 0, EDGE),
            kind::Kind::Phones,
            models::Appearance::Vault,
            time_ms.min(5400) as f32 / 1000.,
        );
        rgba(&mut s.pixels)
    })
}

// One opaque RGBA square, valid until the next device_frame call. The caller
// supplies an additional turn in signed milliradians and an RGB background.
#[no_mangle]
pub extern "C" fn device_frame(
    id: u32,
    time_ms: u32,
    background: u32,
    edge: usize,
    yaw_mrad: i32,
) -> *const u32 {
    use kind::Kind;
    use models::{Appearance, StationColor};
    if time_ms > 6000
        || background > 0xffffff
        || !(96..=432).contains(&edge)
        || !(-6284..=6284).contains(&yaw_mrad)
    {
        return std::ptr::null();
    }
    let (kind, look) = match id {
        0 => (Kind::Max, Appearance::SpaceGray),
        1 => (Kind::Buds, Appearance::Neutral),
        2 => (Kind::Phones, Appearance::Vault),
        3 => (Kind::Mini, Appearance::Station(StationColor::White)),
        4 => (Kind::Tower, Appearance::Station(StationColor::Navy)),
        _ => return std::ptr::null(),
    };
    render_device(
        kind,
        look,
        background,
        edge,
        (yaw_mrad, 0),
        mesh::WebView::Gallery(time_ms),
    )
}

// Catalogue IDs follow mesh::pack::Family. Keep device_frame's five legacy
// slots independent of this order. A static view (ms = -1) starts at the
// product's menu pose. Both camera offsets are signed milliradians.
#[no_mangle]
pub extern "C" fn base_frame(
    id: u32,
    color: u32,
    background: u32,
    edge: usize,
    yaw: i32,
    tilt: i32,
    ms: i32,
) -> *const u32 {
    use kind::Kind::*;
    use models::{Appearance::*, BeatsStyle::*, FifineColor, StationColor::*};
    if background > 0xffffff
        || !(96..=500).contains(&edge)
        || !(-6284..=6284).contains(&yaw)
        || !(-1100..=1100).contains(&tilt)
        || !(-1..=6000).contains(&ms)
    {
        return std::ptr::null();
    }
    let (kind, look) = match (id, color) {
        (0, 0) => (Max, SpaceGray),
        (0, 1) => (Max, Silver),
        (0, 2) => (Max, SkyBlue),
        (0, 3) => (Max, Pink),
        (0, 4) => (Max, Green),
        (0, 5) => (Max, Midnight),
        (0, 6) => (Max, Blue),
        (0, 7) => (Max, Purple),
        (1, 0) => (Buds, Neutral),
        (2, 0) => (Buds, LongStem),
        (3, 0) => (Buds, OpenFit),
        (4, 0) => (Phones, Beats(Headband)),
        (5, 0) => (Buds, Beats(Wire)),
        (6, 0) => (Buds, Beats(Hook)),
        (7, 0) => (Buds, Beats(Sport)),
        (8, 0) => (Buds, Beats(InEar)),
        (9, 0) => (Buds, Beats(Wing)),
        (10, 0) => (Mini, Station(White)),
        (10, 1) => (Mini, Station(Navy)),
        (10, 2) => (Mini, Station(Graphite)),
        (10, 3) => (Mini, Station(Burgundy)),
        (11, 0) => (Tower, Station(Navy)),
        (11, 1) => (Tower, Station(White)),
        (11, 2) => (Tower, Station(Graphite)),
        (11, 3) => (Tower, Station(Burgundy)),
        (12, 0) => (Phones, Vault),
        (13, 0) => (Speaker, Fifine(FifineColor::Black)),
        (13, 1) => (Speaker, Fifine(FifineColor::White)),
        (14, 0) => (Speaker, Neutral),
        _ => return std::ptr::null(),
    };
    render_device(
        kind,
        look,
        background,
        edge,
        (yaw, tilt),
        mesh::WebView::Catalogue(ms),
    )
}

fn render_device(
    kind: kind::Kind,
    look: models::Appearance,
    background: u32,
    edge: usize,
    (yaw, tilt): (i32, i32),
    view: mesh::WebView,
) -> *const u32 {
    STUDIO.with_borrow_mut(|s| {
        s.device.clear();
        s.device.resize(edge * edge, 0xff000000 | background);
        s.gallery.render(
            &mut s.device,
            edge,
            kind,
            look,
            view,
            (yaw as f32 / 1000., tilt as f32 / 1000.),
        );
        rgba(&mut s.device)
    })
}

// A literal view for inspecting any user model. Use x1000 radians.
// The same surfaces, camera and antialiasing are used by the native popup.
#[no_mangle]
pub extern "C" fn model_frame(
    color: u32,
    background: u32,
    edge: usize,
    turn: i32,
    tilt: i32,
) -> *const u32 {
    if !(16..=768).contains(&edge)
        || !(-6284..=6284).contains(&turn)
        || !(-1100..=1100).contains(&tilt)
    {
        return std::ptr::null();
    }
    STUDIO.with_borrow_mut(|s| {
        let Some(m) = &s.model else {
            return std::ptr::null();
        };
        if color as usize >= m.finishes.len() {
            return std::ptr::null();
        }
        s.device.resize(edge * edge, 0);
        s.device.fill(0xff000000 | background);
        mesh::detail::still(
            &mut s.device,
            edge,
            m.look(color as u8),
            turn as f32 / 1000.,
            tilt as f32 / 1000.,
        );
        rgba(&mut s.device)
    })
}

fn rgba(pixels: &mut [u32]) -> *const u32 {
    for p in pixels.iter_mut() {
        *p = (*p & 0xff00ff00) | ((*p >> 16) & 255) | ((*p & 255) << 16);
    }
    pixels.as_ptr()
}
