use std::ffi::c_void;
use std::ptr;

use cadthumb_core::mesh::RgbaImage;
use windows_sys::Win32::Graphics::Gdi::{
    CreateDIBSection, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, RGBQUAD,
};

/// Converts an RGBA8888 image into a 32bpp top-down Windows DIB HBITMAP (premultiplied BGRA).
/// Returns `(HBITMAP, has_alpha)` so the COM provider can set `WTSAT_ARGB` or `WTSAT_RGB`.
pub fn rgba_to_hbitmap(img: &RgbaImage) -> Option<(HBITMAP, bool)> {
    if img.width == 0 || img.height == 0 {
        return None;
    }
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: img.width as i32,
            biHeight: -(img.height as i32), // Top-down DIB
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        bmiColors: [RGBQUAD {
            rgbBlue: 0,
            rgbGreen: 0,
            rgbRed: 0,
            rgbReserved: 0,
        }],
    };

    let mut bits: *mut c_void = ptr::null_mut();
    let hbmp = unsafe {
        CreateDIBSection(
            ptr::null_mut(),
            &bmi,
            DIB_RGB_COLORS,
            &mut bits,
            ptr::null_mut(),
            0,
        )
    };
    if hbmp.is_null() || bits.is_null() {
        return None;
    }

    let pixel_count = (img.width as usize) * (img.height as usize);
    let dst = unsafe { std::slice::from_raw_parts_mut(bits as *mut u8, pixel_count * 4) };
    let mut has_alpha = false;
    for (src_px, dst_px) in img.pixels.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
        let a = src_px[3];
        if a < 255 {
            has_alpha = true;
            let af = a as u16;
            // Premultiplied BGRA for Windows Explorer WTSAT_ARGB
            dst_px[0] = ((src_px[2] as u16 * af + 127) / 255) as u8;
            dst_px[1] = ((src_px[1] as u16 * af + 127) / 255) as u8;
            dst_px[2] = ((src_px[0] as u16 * af + 127) / 255) as u8;
            dst_px[3] = a;
        } else {
            dst_px[0] = src_px[2];
            dst_px[1] = src_px[1];
            dst_px[2] = src_px[0];
            dst_px[3] = 255;
        }
    }
    Some((hbmp, has_alpha))
}
