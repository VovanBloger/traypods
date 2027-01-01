#![cfg_attr(not(test), no_std)]
#![cfg_attr(not(test), no_main)]
#![cfg_attr(
    all(feature = "windows-setup", not(test)),
    windows_subsystem = "windows"
)]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(any(
    all(feature = "bench", feature = "windows-setup"),
    not(any(feature = "bench", feature = "windows-setup"))
))]
compile_error!("pick exactly one setup backend");
#[cfg(all(test, feature = "windows-setup"))]
compile_error!("never execute the system backend in a test");
#[cfg(not(all(windows, target_arch = "x86_64")))]
compile_error!("Windows x64 only");

#[macro_use]
extern crate alloc;
#[macro_use]
#[cfg_attr(all(feature = "bench", not(test)), allow(dead_code))]
mod i18n;
#[cfg(feature = "bench")]
mod bench;
#[cfg(any(test, feature = "windows-setup"))]
mod dialog_text;
mod digest;
#[cfg(all(test, feature = "bench", feature = "bundle"))]
mod disk_tests;
mod engine;
mod handoff;
mod pack;
#[cfg(any(test, feature = "windows-setup"))]
mod policy;
mod receipt;
#[cfg(not(test))]
#[path = "../../aap/src/runtime.rs"]
mod runtime;
#[cfg(feature = "windows-setup")]
mod system;
#[cfg(any(feature = "windows-setup", all(test, feature = "bundle")))]
mod trust;

#[cfg(all(feature = "bench", not(test)))]
fn run(arg: Option<&[u8]>) -> i32 {
    use windows_sys::Win32::{
        Storage::FileSystem::WriteFile,
        System::Console::{GetStdHandle, STD_OUTPUT_HANDLE},
    };
    if !matches!(arg, None | Some(b"--self-test")) {
        return 2;
    }
    let Some(data) = pack::Package::decode(pack::PACKED) else {
        return 3;
    };
    let Ok((automatic, retained, retried)) = bench::matrix(&data) else {
        return 4;
    };
    let summary=format!("PASS setup synthetic=true system_changes=0 real_payload={} files=7 raw={} compressed={} auto_rollback={automatic} uncertain_retained={retained} resumed_remove={retried} peak_rust_heap={}\n",
        cfg!(feature="bundle"),pack::LEN,pack::PACKED.len(),runtime::usage().1);
    unsafe {
        WriteFile(
            GetStdHandle(STD_OUTPUT_HANDLE),
            summary.as_ptr(),
            summary.len() as u32,
            &mut 0,
            core::ptr::null_mut(),
        );
    }
    0
}

#[cfg(all(feature = "windows-setup", not(test)))]
fn run(arg: Option<&[u8]>) -> i32 {
    let _ = runtime::usage();
    system::entry(arg)
}
#[cfg(any(test, feature = "windows-setup"))]
mod retire;
