//! Internal COM lifetime helpers. The caller of invoke! must know the exact
//! interface, vtable slot and ABI of the method. A raw pointer keeps Object
//! local to its creating thread, which must outlive its apartment.
pub type Raw = *mut core::ffi::c_void;
pub struct Object(pub Raw);
macro_rules! invoke {
 ($obj:expr,$n:expr,$($ty:ty => $arg:expr),* $(,)?) => {{
    let this=$obj.0;
    let func:unsafe extern "system" fn($crate::com::Raw,$($ty),*)->i32=core::mem::transmute(*(*(this as *const *const $crate::com::Raw)).add($n));
    func(this,$($arg),*)
 }}
}
pub(crate) use invoke;
impl Object {
    // On success the call that produced p returned one owned reference.
    pub fn owned(hr: i32, p: Raw) -> Option<Self> {
        (hr >= 0 && !p.is_null()).then(|| Self(p))
    }
}
impl Drop for Object {
    fn drop(&mut self) {
        unsafe {
            let release: unsafe extern "system" fn(Raw) -> u32 =
                core::mem::transmute(*(*(self.0 as *const *const Raw)).add(2));
            release(self.0);
        }
    }
}
