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

use model_file::{Issue, Model, LIMIT};
const EDGE: usize = 216;
struct Studio {
    input: [u8; LIMIT],
    model: Option<Model>,
    pixels: Vec<u32>,
}
thread_local! {
    static STUDIO:RefCell<Studio>=RefCell::new(Studio{
        input:[0;LIMIT], model:None, pixels:vec![0;EDGE*EDGE],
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
        let Ok(text) = std::str::from_utf8(buffer) else {
            return Issue::Text as u32;
        };
        match Model::parse(text) {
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

fn rgba(pixels: &mut [u32]) -> *const u32 {
    for p in pixels.iter_mut() {
        *p = (*p & 0xff00ff00) | ((*p >> 16) & 255) | ((*p & 255) << 16);
    }
    pixels.as_ptr()
}
