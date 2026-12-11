#![allow(non_snake_case)]

mod bitmap;
mod com;
mod config;

use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::Ordering;

use windows_sys::core::{GUID, HRESULT};
use windows_sys::Win32::Foundation::{
    CLASS_E_CLASSNOTAVAILABLE, E_POINTER, S_FALSE, S_OK,
};

use crate::com::{ClassFactory, CLSID_THUMBNAIL_PROVIDER, OBJECT_COUNT};

#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(
    rclsid: *const GUID,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if ppv.is_null() || rclsid.is_null() || riid.is_null() {
        return E_POINTER;
    }
    *ppv = ptr::null_mut();
    let clsid = &*rclsid;
    if clsid.data1 != CLSID_THUMBNAIL_PROVIDER.data1
        || clsid.data2 != CLSID_THUMBNAIL_PROVIDER.data2
        || clsid.data3 != CLSID_THUMBNAIL_PROVIDER.data3
        || clsid.data4 != CLSID_THUMBNAIL_PROVIDER.data4
    {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let factory = ClassFactory::new_boxed();
    let vtbl = *(factory as *const *const *const c_void);
    let qi: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT =
        std::mem::transmute(*vtbl);
    let release: unsafe extern "system" fn(*mut c_void) -> u32 =
        std::mem::transmute(*vtbl.add(2));
    let hr = qi(factory as *mut c_void, riid, ppv);
    release(factory as *mut c_void);
    hr
}

#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    if OBJECT_COUNT.load(Ordering::SeqCst) == 0 {
        S_OK
    } else {
        S_FALSE
    }
}
