//! TrayPods accessory control. No hardware is opened by this crate.
//! The lab uses the same transfer, multiplexing and lifecycle logic as the library.
#![cfg_attr(not(test), no_std)]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg_attr(any(feature = "lab", feature = "native-transport"), macro_use)]
extern crate alloc;

#[cfg(feature = "engine")]
pub mod guard;
pub mod ipc;
#[cfg(feature = "engine")]
pub mod l2cap;
#[cfg(all(feature = "engine", any(feature = "lab", test)))]
pub mod lab;
pub mod order;
pub mod protocol;
#[cfg(feature = "engine")]
pub mod proxy;
#[cfg(feature = "engine")]
pub mod session;
#[cfg(feature = "engine")]
pub mod usbip;
#[cfg(feature = "engine")]
pub mod voice;
#[cfg(any(
    all(feature = "native-transport", not(test)),
    all(feature = "transport-mock", test)
))]
pub mod winusb;
pub type Result<T> = core::result::Result<T, &'static str>;
