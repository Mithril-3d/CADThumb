use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr;
use std::sync::atomic::{AtomicU32, Ordering};

use cadthumb_core::mesh::MAX_INPUT_BYTES;
use windows_sys::core::{GUID, HRESULT};
use windows_sys::Win32::Foundation::{
    CLASS_E_NOAGGREGATION, E_FAIL, E_INVALIDARG, E_NOINTERFACE, E_POINTER, S_FALSE, S_OK,
};
use windows_sys::Win32::Graphics::Gdi::HBITMAP;
use windows_sys::Win32::UI::Shell::{WTSAT_ARGB, WTSAT_RGB};

use crate::bitmap::rgba_to_hbitmap;
use crate::config::load_render_options;

pub static OBJECT_COUNT: AtomicU32 = AtomicU32::new(0);

// Native Explorer3DPreview v2 CLSID: {7D3E8F4A-5C2B-4E19-9A61-3F8C2B1E4D90}
pub const CLSID_THUMBNAIL_PROVIDER: GUID = GUID {
    data1: 0x7D3E8F4A,
    data2: 0x5C2B,
    data3: 0x4E19,
    data4: [0x9A, 0x61, 0x3F, 0x8C, 0x2B, 0x1E, 0x4D, 0x90],
};

const IID_IUNKNOWN: GUID = GUID {
    data1: 0x00000000,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

const IID_ICLASSFACTORY: GUID = GUID {
    data1: 0x00000001,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

const IID_ITHUMBNAILPROVIDER: GUID = GUID {
    data1: 0xE357FCCD,
    data2: 0xA995,
    data3: 0x4576,
    data4: [0xB0, 0x1F, 0x23, 0x46, 0x30, 0x15, 0x4E, 0x96],
};

const IID_IINITIALIZEWITHSTREAM: GUID = GUID {
    data1: 0xB824B49D,
    data2: 0x22AC,
    data3: 0x4161,
    data4: [0xAC, 0x8A, 0x99, 0x16, 0xE8, 0xFA, 0x3F, 0x7F],
};

const IID_IINITIALIZEWITHFILE: GUID = GUID {
    data1: 0xB7D14566,
    data2: 0x0509,
    data3: 0x4CCE,
    data4: [0xA7, 0x1F, 0x0A, 0x55, 0x42, 0x33, 0xBD, 0x9B],
};

#[inline]
fn guid_eq(a: &GUID, b: &GUID) -> bool {
    a.data1 == b.data1 && a.data2 == b.data2 && a.data3 == b.data3 && a.data4 == b.data4
}

// Minimal COM IStream vtable for zero-overhead chunked reading
#[repr(C)]
struct IStreamVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    read: unsafe extern "system" fn(*mut c_void, *mut c_void, u32, *mut u32) -> HRESULT,
    write: unsafe extern "system" fn(*mut c_void, *const c_void, u32, *mut u32) -> HRESULT,
    seek: unsafe extern "system" fn(*mut c_void, i64, u32, *mut u64) -> HRESULT,
}

#[repr(C)]
struct ComIStream {
    vtbl: *const IStreamVtbl,
}

unsafe fn read_all_istream(stream: *mut c_void) -> Result<Vec<u8>, ()> {
    if stream.is_null() {
        return Err(());
    }
    let st = &*(stream as *const ComIStream);
    let vtbl = &*st.vtbl;

    // Seek to beginning (STREAM_SEEK_SET = 0)
    let mut new_pos = 0u64;
    let _ = (vtbl.seek)(stream, 0, 0, &mut new_pos);

    let mut data = Vec::with_capacity(64 * 1024);
    let mut chunk = vec![0u8; 64 * 1024];
    loop {
        let mut bytes_read = 0u32;
        let hr = (vtbl.read)(
            stream,
            chunk.as_mut_ptr() as *mut c_void,
            chunk.len() as u32,
            &mut bytes_read,
        );
        if hr < 0 {
            return Err(());
        }
        if bytes_read == 0 {
            break;
        }
        if data.len().saturating_add(bytes_read as usize) > MAX_INPUT_BYTES {
            return Err(());
        }
        data.extend_from_slice(&chunk[..bytes_read as usize]);
        if hr == S_FALSE {
            break;
        }
    }
    Ok(data)
}

// ============================================================================
// ThumbnailProvider COM Object (Multiple Inheritance via 3 vtable pointers)
// ============================================================================

#[repr(C)]
struct IThumbnailProviderVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    get_thumbnail: unsafe extern "system" fn(*mut c_void, u32, *mut HBITMAP, *mut i32) -> HRESULT,
}

#[repr(C)]
struct IInitializeWithStreamVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    initialize: unsafe extern "system" fn(*mut c_void, *mut c_void, u32) -> HRESULT,
}

#[repr(C)]
struct IInitializeWithFileVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    initialize: unsafe extern "system" fn(*mut c_void, *const u16, u32) -> HRESULT,
}

enum InputSource {
    None,
    Bytes(Vec<u8>),
    File(PathBuf),
}

#[repr(C)]
struct ThumbnailProvider {
    vtbl_thumb: *const IThumbnailProviderVtbl,
    vtbl_stream: *const IInitializeWithStreamVtbl,
    vtbl_file: *const IInitializeWithFileVtbl,
    ref_count: AtomicU32,
    source: InputSource,
}

static THUMB_VTBL: IThumbnailProviderVtbl = IThumbnailProviderVtbl {
    query_interface: thumb_qi,
    add_ref: thumb_add_ref,
    release: thumb_release,
    get_thumbnail: thumb_get_thumbnail,
};

static STREAM_VTBL: IInitializeWithStreamVtbl = IInitializeWithStreamVtbl {
    query_interface: stream_qi,
    add_ref: stream_add_ref,
    release: stream_release,
    initialize: stream_initialize,
};

static FILE_VTBL: IInitializeWithFileVtbl = IInitializeWithFileVtbl {
    query_interface: file_qi,
    add_ref: file_add_ref,
    release: file_release,
    initialize: file_initialize,
};

impl ThumbnailProvider {
    fn new_boxed() -> *mut Self {
        OBJECT_COUNT.fetch_add(1, Ordering::SeqCst);
        Box::into_raw(Box::new(Self {
            vtbl_thumb: &THUMB_VTBL,
            vtbl_stream: &STREAM_VTBL,
            vtbl_file: &FILE_VTBL,
            ref_count: AtomicU32::new(1),
            source: InputSource::None,
        }))
    }

    unsafe fn from_stream_ptr(p: *mut c_void) -> *mut Self {
        let offset = std::mem::offset_of!(Self, vtbl_stream);
        (p as *mut u8).sub(offset) as *mut Self
    }

    unsafe fn from_file_ptr(p: *mut c_void) -> *mut Self {
        let offset = std::mem::offset_of!(Self, vtbl_file);
        (p as *mut u8).sub(offset) as *mut Self
    }

    unsafe fn query_interface_impl(
        this: *mut Self,
        riid: *const GUID,
        ppv: *mut *mut c_void,
    ) -> HRESULT {
        if ppv.is_null() || riid.is_null() {
            return E_POINTER;
        }
        *ppv = ptr::null_mut();
        let iid = &*riid;
        if guid_eq(iid, &IID_IUNKNOWN) || guid_eq(iid, &IID_ITHUMBNAILPROVIDER) {
            *ppv = &mut (*this).vtbl_thumb as *mut _ as *mut c_void;
        } else if guid_eq(iid, &IID_IINITIALIZEWITHSTREAM) {
            *ppv = &mut (*this).vtbl_stream as *mut _ as *mut c_void;
        } else if guid_eq(iid, &IID_IINITIALIZEWITHFILE) {
            *ppv = &mut (*this).vtbl_file as *mut _ as *mut c_void;
        } else {
            return E_NOINTERFACE;
        }
        (*this).ref_count.fetch_add(1, Ordering::Relaxed);
        S_OK
    }

    unsafe fn add_ref_impl(this: *mut Self) -> u32 {
        (*this).ref_count.fetch_add(1, Ordering::Relaxed) + 1
    }

    unsafe fn release_impl(this: *mut Self) -> u32 {
        let prev = (*this).ref_count.fetch_sub(1, Ordering::Release);
        if prev == 1 {
            std::sync::atomic::fence(Ordering::Acquire);
            drop(Box::from_raw(this));
            OBJECT_COUNT.fetch_sub(1, Ordering::SeqCst);
        }
        prev - 1
    }
}

unsafe extern "system" fn thumb_qi(this: *mut c_void, riid: *const GUID, ppv: *mut *mut c_void) -> HRESULT {
    ThumbnailProvider::query_interface_impl(this as *mut ThumbnailProvider, riid, ppv)
}
unsafe extern "system" fn thumb_add_ref(this: *mut c_void) -> u32 {
    ThumbnailProvider::add_ref_impl(this as *mut ThumbnailProvider)
}
unsafe extern "system" fn thumb_release(this: *mut c_void) -> u32 {
    ThumbnailProvider::release_impl(this as *mut ThumbnailProvider)
}

unsafe extern "system" fn stream_qi(this: *mut c_void, riid: *const GUID, ppv: *mut *mut c_void) -> HRESULT {
    ThumbnailProvider::query_interface_impl(ThumbnailProvider::from_stream_ptr(this), riid, ppv)
}
unsafe extern "system" fn stream_add_ref(this: *mut c_void) -> u32 {
    ThumbnailProvider::add_ref_impl(ThumbnailProvider::from_stream_ptr(this))
}
unsafe extern "system" fn stream_release(this: *mut c_void) -> u32 {
    ThumbnailProvider::release_impl(ThumbnailProvider::from_stream_ptr(this))
}

unsafe extern "system" fn file_qi(this: *mut c_void, riid: *const GUID, ppv: *mut *mut c_void) -> HRESULT {
    ThumbnailProvider::query_interface_impl(ThumbnailProvider::from_file_ptr(this), riid, ppv)
}
unsafe extern "system" fn file_add_ref(this: *mut c_void) -> u32 {
    ThumbnailProvider::add_ref_impl(ThumbnailProvider::from_file_ptr(this))
}
unsafe extern "system" fn file_release(this: *mut c_void) -> u32 {
    ThumbnailProvider::release_impl(ThumbnailProvider::from_file_ptr(this))
}

unsafe extern "system" fn stream_initialize(
    this: *mut c_void,
    pstream: *mut c_void,
    _grf_mode: u32,
) -> HRESULT {
    if pstream.is_null() {
        return E_INVALIDARG;
    }
    let res = std::panic::catch_unwind(|| {
        let obj = &mut *ThumbnailProvider::from_stream_ptr(this);
        match read_all_istream(pstream) {
            Ok(bytes) => {
                obj.source = InputSource::Bytes(bytes);
                S_OK
            }
            Err(()) => E_FAIL,
        }
    });
    res.unwrap_or(E_FAIL)
}

unsafe extern "system" fn file_initialize(
    this: *mut c_void,
    psz_file_path: *const u16,
    _grf_mode: u32,
) -> HRESULT {
    if psz_file_path.is_null() {
        return E_INVALIDARG;
    }
    let res = std::panic::catch_unwind(|| {
        let mut len = 0usize;
        while *psz_file_path.add(len) != 0 && len < 32768 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(psz_file_path, len);
        let path = PathBuf::from(String::from_utf16_lossy(slice));
        let obj = &mut *ThumbnailProvider::from_file_ptr(this);
        obj.source = InputSource::File(path);
        S_OK
    });
    res.unwrap_or(E_FAIL)
}

unsafe extern "system" fn thumb_get_thumbnail(
    this: *mut c_void,
    cx: u32,
    phbmp: *mut HBITMAP,
    pdw_alpha: *mut i32,
) -> HRESULT {
    if phbmp.is_null() || pdw_alpha.is_null() {
        return E_POINTER;
    }
    *phbmp = ptr::null_mut();
    *pdw_alpha = WTSAT_RGB;

    let res = std::panic::catch_unwind(|| {
        let obj = &*(this as *const ThumbnailProvider);
        let size = cx.clamp(32, 1024);
        let img = match &obj.source {
            InputSource::Bytes(bytes) => {
                cadthumb_core::render_thumbnail_from_bytes_with_resolver(bytes, None, size, |fmt| {
                    load_render_options(fmt, None)
                })
            }
            InputSource::File(path) => {
                let ext = path.extension().and_then(|s| s.to_str());
                cadthumb_core::render_thumbnail_from_path_with_resolver(path, size, |fmt| {
                    load_render_options(fmt, ext)
                })
            }
            InputSource::None => return E_FAIL,
        };
        let Ok(rgba) = img else {
            return E_FAIL;
        };
        match rgba_to_hbitmap(&rgba) {
            Some((hbmp, has_alpha)) => {
                *phbmp = hbmp;
                *pdw_alpha = if has_alpha { WTSAT_ARGB } else { WTSAT_RGB };
                S_OK
            }
            None => E_FAIL,
        }
    });
    res.unwrap_or(E_FAIL)
}

// ============================================================================
// IClassFactory
// ============================================================================

#[repr(C)]
struct IClassFactoryVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    create_instance: unsafe extern "system" fn(
        *mut c_void,
        *mut c_void,
        *const GUID,
        *mut *mut c_void,
    ) -> HRESULT,
    lock_server: unsafe extern "system" fn(*mut c_void, i32) -> HRESULT,
}

#[repr(C)]
pub struct ClassFactory {
    vtbl: *const IClassFactoryVtbl,
    ref_count: AtomicU32,
}

static FACTORY_VTBL: IClassFactoryVtbl = IClassFactoryVtbl {
    query_interface: factory_qi,
    add_ref: factory_add_ref,
    release: factory_release,
    create_instance: factory_create_instance,
    lock_server: factory_lock_server,
};

impl ClassFactory {
    pub fn new_boxed() -> *mut Self {
        OBJECT_COUNT.fetch_add(1, Ordering::SeqCst);
        Box::into_raw(Box::new(Self {
            vtbl: &FACTORY_VTBL,
            ref_count: AtomicU32::new(1),
        }))
    }
}

unsafe extern "system" fn factory_qi(
    this: *mut c_void,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if ppv.is_null() || riid.is_null() {
        return E_POINTER;
    }
    *ppv = ptr::null_mut();
    let iid = &*riid;
    if guid_eq(iid, &IID_IUNKNOWN) || guid_eq(iid, &IID_ICLASSFACTORY) {
        *ppv = this;
        factory_add_ref(this);
        S_OK
    } else {
        E_NOINTERFACE
    }
}

unsafe extern "system" fn factory_add_ref(this: *mut c_void) -> u32 {
    (*(this as *mut ClassFactory))
        .ref_count
        .fetch_add(1, Ordering::Relaxed)
        + 1
}

unsafe extern "system" fn factory_release(this: *mut c_void) -> u32 {
    let f = this as *mut ClassFactory;
    let prev = (*f).ref_count.fetch_sub(1, Ordering::Release);
    if prev == 1 {
        std::sync::atomic::fence(Ordering::Acquire);
        drop(Box::from_raw(f));
        OBJECT_COUNT.fetch_sub(1, Ordering::SeqCst);
    }
    prev - 1
}

unsafe extern "system" fn factory_create_instance(
    _this: *mut c_void,
    punk_outer: *mut c_void,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if ppv.is_null() || riid.is_null() {
        return E_POINTER;
    }
    *ppv = ptr::null_mut();
    if !punk_outer.is_null() {
        return CLASS_E_NOAGGREGATION;
    }
    let provider = ThumbnailProvider::new_boxed();
    let hr = ThumbnailProvider::query_interface_impl(provider, riid, ppv);
    ThumbnailProvider::release_impl(provider);
    hr
}

unsafe extern "system" fn factory_lock_server(_this: *mut c_void, lock: i32) -> HRESULT {
    if lock != 0 {
        OBJECT_COUNT.fetch_add(1, Ordering::SeqCst);
    } else {
        OBJECT_COUNT.fetch_sub(1, Ordering::SeqCst);
    }
    S_OK
}
