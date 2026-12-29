//! Live tests are deliberately excluded from ordinary cargo test.
use super::*;
#[test]
#[ignore = "read only: match the Windows outputs to the product models"]
fn product_inventory() {
    let _rt = events::Runtime::start().unwrap();
    let app = App::start(Mode::Observe).unwrap();
    let mut matched = 0;
    for d in &app.list {
        if !d.auxiliary {
            println!(
                "model={:?} finish={:?} selected={} available={} BT={}",
                d.kind,
                app.appearance(d),
                app.current == d.id,
                d.active,
                d.bluetooth
            );
            matched += 1;
        }
    }
    assert!(matched > 0 && app.ui.popup.content.is_none() && app.pending.is_none());
}
pub(super) fn check_overlay(app: &App) {
    use windows_sys::Win32::Graphics::{Dwm::*, Gdi::*};
    let h = app.ui.screen;
    let mut bounds = RECT::default();
    let mut cloaked = 0u32;
    unsafe {
        DwmFlush();
        let hr = DwmGetWindowAttribute(
            h,
            DWMWA_CLOAKED as u32,
            (&mut cloaked as *mut u32).cast(),
            4,
        );
        let physical = GetWindowRect(h, &mut bounds);
        let mid = POINT {
            x: (bounds.left + bounds.right) / 2,
            y: (bounds.top + bounds.bottom) / 2,
        };
        let count = GetSystemMetrics(SM_CMONITORS);
        let on_main = MonitorFromWindow(h, MONITOR_DEFAULTTONULL)
            == MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
        let visible = IsWindowVisible(h) != 0;
        let front = WindowFromPoint(mid) == h;
        println!("verified overlay visible={visible} front={front} cloaked={cloaked} bounds={}x{} primary={on_main} displays={count} frame={}ms",bounds.right-bounds.left,bounds.bottom-bounds.top,app.ui.popup.rendered_ms());
        assert!(physical != 0 && hr >= 0 && cloaked == 0 && visible && front);
        let dpi = app.ui.popup.dpi as i32;
        assert_eq!(
            bounds.right - bounds.left,
            (crate::placement::DEVICE_W * dpi + 48) / 96
        );
        assert_eq!(
            bounds.bottom - bounds.top,
            (crate::placement::DEVICE_H * dpi + 48) / 96
        );
        assert_ne!(GetForegroundWindow(), h);
    }
}
