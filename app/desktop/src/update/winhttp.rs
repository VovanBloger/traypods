//! Bind the WinHTTP entry points only inside a request. A resident copy
//! that just plays audio does not need the HTTP stack or a proxy session.
use core::{ffi::c_void, ptr::null_mut};
use windows_sys::{
    core::{w, BOOL, PCWSTR},
    Win32::{
        Foundation::{FreeLibrary, HMODULE},
        Networking::WinHttp::*,
        System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32},
    },
};

type Raw = *mut c_void;
struct Library(HMODULE);
impl Drop for Library {
    fn drop(&mut self) {
        unsafe {
            FreeLibrary(self.0);
        }
    }
}

// Every signature is checked against windows-sys at compile time. The names
// and library are constants. Keep the module alive for all borrowed handles.
macro_rules! winhttp {
    ($($member:ident: $name:ident($($arg:ty),*) -> $ret:ty),* $(,)?) => {
        $(const _: unsafe extern "system" fn($($arg),*) -> $ret = $name;)*
        pub(super) struct Api {
            $(pub $member: unsafe extern "system" fn($($arg),*) -> $ret,)*
            _library: Library,
        }
        impl Api {
            pub(super) fn load() -> Option<Self> {
                unsafe {
                    let handle = LoadLibraryExW(w!("winhttp.dll"), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
                    if handle.is_null() {
                        return None;
                    }
                    let lib = Library(handle);
                    Some(Self {
                        $($member: core::mem::transmute::<
                            unsafe extern "system" fn() -> isize,
                            unsafe extern "system" fn($($arg),*) -> $ret,
                        >(GetProcAddress(handle, concat!(stringify!($name), "\0").as_ptr())?),)*
                        _library: lib,
                    })
                }
            }
        }
    };
}
winhttp! {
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
