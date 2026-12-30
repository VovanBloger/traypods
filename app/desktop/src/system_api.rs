//! Optional system components. Only resolve symbols declared in windows-sys.
use windows_sys::{
    core::{PCSTR, PCWSTR},
    Win32::{
        Foundation::{FreeLibrary, FARPROC, HMODULE},
        System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32},
    },
};
pub(crate) struct Library(HMODULE);
impl Library {
    pub(crate) unsafe fn open(name: PCWSTR) -> Option<Self> {
        let h = LoadLibraryExW(name, core::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if h.is_null() {
            None
        } else {
            Some(Self(h))
        }
    }
    pub(crate) unsafe fn proc(&self, name: PCSTR) -> FARPROC {
        GetProcAddress(self.0, name)
    }
}
impl Drop for Library {
    fn drop(&mut self) {
        unsafe {
            FreeLibrary(self.0);
        }
    }
}

// Every signature is checked against windows-sys at compile time. The names
// and library are constants. Keep the module alive for all borrowed handles.
macro_rules! bindings {
    ($library:literal; $($member:ident: $name:ident($($arg:ty),*) -> $ret:ty),* $(,)?) => {
        $(const _: unsafe extern "system" fn($($arg),*) -> $ret = $name;)*
        pub(super) struct Api {
            $(pub $member: unsafe extern "system" fn($($arg),*) -> $ret,)*
            _library: $crate::system_api::Library,
        }
        impl Api {
            pub(super) fn load() -> Option<Self> {
                unsafe {
                    let lib = $crate::system_api::Library::open(windows_sys::core::w!($library))?;
                    Some(Self {
                        $($member: core::mem::transmute::<
                            unsafe extern "system" fn() -> isize,
                            unsafe extern "system" fn($($arg),*) -> $ret,
                        >(lib.proc(concat!(stringify!($name), "\0").as_ptr())?),)*
                        _library: lib,
                    })
                }
            }
        }
    };
}

pub(crate) use bindings;
