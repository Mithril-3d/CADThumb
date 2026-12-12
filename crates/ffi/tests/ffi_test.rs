use std::ffi::CString;
use std::fs;

use cadthumb_ffi::{
    cadthumb_free_bytes, cadthumb_free_image, cadthumb_render_file, cadthumb_render_preview_png,
    CadThumbImage,
};

#[test]
fn ffi_renders_preview_png_cleanly() {
    let mut ptr: *mut u8 = std::ptr::null_mut();
    let mut len: usize = 0;
    let rc = unsafe {
        cadthumb_render_preview_png(128, 46, 168, 128, 0, 240, 244, 248, &mut ptr, &mut len)
    };
    assert_eq!(rc, 0);
    assert!(!ptr.is_null());
    assert!(len > 64);
    let sig = unsafe { std::slice::from_raw_parts(ptr, 8) };
    assert_eq!(sig, b"\x89PNG\r\n\x1a\n");
    unsafe { cadthumb_free_bytes(ptr, len) };
}

#[test]
fn ffi_renders_stl_and_frees_cleanly() {
    let dir = std::env::temp_dir().join("cadthumb_ffi_test");
    let _ = fs::create_dir_all(&dir);
    let stl_path = dir.join("tri.stl");
    let ascii_stl = "\
solid tri
  facet normal 0 0 1
    outer loop
      vertex 0 0 0
      vertex 10 0 0
      vertex 0 10 0
    endloop
  endfacet
endsolid tri
";
    fs::write(&stl_path, ascii_stl).expect("write temp stl");

    let c_path = CString::new(stl_path.to_str().unwrap()).unwrap();
    let mut out = CadThumbImage {
        pixels: std::ptr::null_mut(),
        len: 0,
        width: 0,
        height: 0,
    };

    let rc = unsafe { cadthumb_render_file(c_path.as_ptr(), 128, &mut out) };
    assert_eq!(rc, 0, "cadthumb_render_file should succeed");
    assert!(!out.pixels.is_null());
    assert_eq!(out.width, 128);
    assert_eq!(out.height, 128);
    assert_eq!(out.len, 128 * 128 * 4);

    unsafe { cadthumb_free_image(out) };
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ffi_handles_null_and_missing_files_safely() {
    let mut out = CadThumbImage {
        pixels: std::ptr::null_mut(),
        len: 0,
        width: 0,
        height: 0,
    };
    let rc_null = unsafe { cadthumb_render_file(std::ptr::null(), 128, &mut out) };
    assert_ne!(rc_null, 0);

    let missing = CString::new("/nonexistent/cadthumb_missing_file.stl").unwrap();
    let rc_missing = unsafe { cadthumb_render_file(missing.as_ptr(), 128, &mut out) };
    assert_ne!(rc_missing, 0);
    assert!(out.pixels.is_null());
}
