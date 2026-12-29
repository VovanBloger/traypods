use core::{
    alloc::{GlobalAlloc, Layout},
    ptr::null_mut,
};
use windows_sys::Win32::System::{Memory::*, Threading::ExitProcess};
struct Heap;
// HeapAlloc guarantees 16-byte alignment on Windows x64. Store the
// allocation base immediately before blocks requiring stronger alignment.
unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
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
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        let p = if l.align() > 16 {
            p.cast::<*mut u8>().sub(1).read()
        } else {
            p
        };
        HeapFree(GetProcessHeap(), 0, p.cast());
    }
}
#[global_allocator]
static HEAP: Heap = Heap;
// GNU x64 still emits SEH tables for precompiled allocation routines.
// With panic=abort there is no Rust unwinding. Decline any foreign
// exception and let Windows continue looking for its normal handler.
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
pub extern "C" fn main(_argc: i32, _argv: *const *const u8) -> i32 {
    super::run()
}
