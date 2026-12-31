//! Windows x64 `no_std` heap + entry point for the isolated lab and service binaries.

use core::{
    alloc::{GlobalAlloc, Layout},
    ffi::{c_char, CStr},
    ptr::null_mut,
};
use windows_sys::Win32::System::{Memory::*, Threading::ExitProcess};

use core::sync::atomic::{AtomicUsize, Ordering};
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
pub fn usage() -> (usize, usize) {
    (LIVE.load(Ordering::Relaxed), PEAK.load(Ordering::Relaxed))
}
struct ProcessHeap;
#[global_allocator]
static HEAP: ProcessHeap = ProcessHeap;

unsafe impl GlobalAlloc for ProcessHeap {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let live = LIVE.fetch_add(l.size(), Ordering::Relaxed) + l.size();
        PEAK.fetch_max(live, Ordering::Relaxed);
        // SAFETY: allocation and original base pointer belong to the process heap.
        unsafe {
            let a = l.align();
            if a <= 16 {
                return HeapAlloc(GetProcessHeap(), 0, l.size()).cast();
            }
            let Some(n) = l.size().checked_add(a) else {
                return null_mut();
            };
            let base = HeapAlloc(GetProcessHeap(), 0, n).cast::<u8>();
            if base.is_null() {
                return base;
            }
            let aligned = base.add(a - (base as usize & (a - 1)));
            aligned.cast::<*mut u8>().sub(1).write(base);
            aligned
        }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Ordering::Relaxed);
        // SAFETY: paired with alloc, including the prefix for aligned blocks.
        unsafe {
            let p = if l.align() > 16 {
                p.cast::<*mut u8>().sub(1).read()
            } else {
                p
            };
            HeapFree(GetProcessHeap(), 0, p.cast());
        }
    }
}

#[cfg(all(target_arch = "x86_64", target_env = "gnu"))]
#[no_mangle]
pub extern "system" fn rust_eh_personality(_: usize, _: usize, _: usize, _: usize) -> i32 {
    1
}

#[panic_handler]
fn fail(_: &core::panic::PanicInfo) -> ! {
    unsafe { ExitProcess(70) }
}

#[no_mangle]
pub unsafe extern "C" fn main(argc: i32, argv: *const *const c_char) -> i32 {
    let arg = match argc {
        1 => None,
        2 => Some(unsafe { CStr::from_ptr(*argv.add(1)) }.to_bytes()),
        _ => return 2,
    };
    crate::run(arg)
}
