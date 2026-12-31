//! Isolated lab by default. The Windows service is a distinct build target.
#![cfg_attr(not(test), no_std)]
#![cfg_attr(not(test), no_main)]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(any(
    all(feature = "windows-service", feature = "bench"),
    not(any(feature = "windows-service", feature = "bench"))
))]
compile_error!("select exactly one of bench or windows-service");
#[cfg(all(test, feature = "windows-service"))]
compile_error!("system integration is build-only. Test the bench profile.");
#[cfg(not(all(windows, target_arch = "x86_64")))]
compile_error!("Win64 only");
#[macro_use]
extern crate alloc;
#[cfg(feature = "bench")]
mod bench;
#[cfg(feature = "setup-inventory")]
use traypods_aap_service::preparation;
mod contract;
mod controller;
#[cfg(any(test, feature = "windows-service"))]
mod identity;
mod lifecycle;
mod menu;
mod net;
mod os;
mod process;
mod pump;
mod recovery;
#[cfg(not(test))]
#[path = "../../aap/src/runtime.rs"]
mod runtime;
mod service;
mod supervisor;
mod switch;
#[cfg(feature = "windows-service")]
mod system;

type Result<T> = core::result::Result<T, &'static str>;
#[cfg(not(test))]
fn run(arg: Option<&[u8]>) -> i32 {
    let _ = runtime::usage();
    let outcome = match arg {
        Some(b"--pump") => pump::child(),
        #[cfg(feature = "bench")]
        None | Some(b"--self-test") => bench::suite(false),
        #[cfg(feature = "bench")]
        Some(b"--extended") => bench::suite(true),
        #[cfg(feature = "bench")]
        Some(b"--endurance") => bench::endurance(),
        #[cfg(feature = "bench")]
        Some(b"--fixture-loss") => bench::restart::before_loss(),
        #[cfg(feature = "bench")]
        Some(b"--menu-lab") => bench::menu_lab(),
        #[cfg(feature = "windows-service")]
        None => system::dispatch(),
        _ => return 2,
    };
    match outcome {
        Ok(()) => 0,
        Err(reason) => {
            #[cfg(feature = "bench")]
            os::print(&format!(
                "{} {} (win32 {})\n",
                if arg == Some(b"--pump") {
                    "worker exit"
                } else {
                    "FAIL"
                },
                reason,
                unsafe { windows_sys::Win32::Foundation::GetLastError() }
            ));
            #[cfg(feature = "windows-service")]
            let _ = reason;
            1
        }
    }
}
