//! Bind the WinHTTP entry points only inside a request. A resident copy
//! that just plays audio does not need the HTTP stack or a proxy session.
use core::ffi::c_void;
use windows_sys::{
    core::{BOOL, PCWSTR},
    Win32::Networking::WinHttp::*,
};

type Raw = *mut c_void;
crate::system_api::bindings! {
    "winhttp.dll";
    open: WinHttpOpen(PCWSTR, u32, PCWSTR, PCWSTR, u32) -> Raw,
    close: WinHttpCloseHandle(Raw) -> BOOL,
    timeouts: WinHttpSetTimeouts(Raw, i32, i32, i32, i32) -> BOOL,
    connect: WinHttpConnect(Raw, PCWSTR, u16, u32) -> Raw,
    request: WinHttpOpenRequest(Raw, PCWSTR, PCWSTR, PCWSTR, PCWSTR, *const PCWSTR, u32) -> Raw,
    option: WinHttpSetOption(*const c_void, u32, *const c_void, u32) -> BOOL,
    send: WinHttpSendRequest(Raw, PCWSTR, u32, *const c_void, u32, u32, usize) -> BOOL,
    receive: WinHttpReceiveResponse(Raw, Raw) -> BOOL,
    query: WinHttpQueryHeaders(Raw, u32, PCWSTR, Raw, *mut u32, *mut u32) -> BOOL,
    read: WinHttpReadData(Raw, Raw, u32, *mut u32) -> BOOL,
}

#[cfg(test)]
mod tests {
    #[test]
    fn system_http_entry_points_exist_without_connecting() {
        for _ in 0..3 {
            assert!(super::Api::load().is_some());
        }
    }
}
