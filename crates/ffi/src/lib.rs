use std::collections::{HashMap, HashSet};
use std::ffi::{c_char, CStr};
use std::fs;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::ptr;

use cadthumb_core::renderer::{BackgroundStyle, RenderOptions};
use cadthumb_core::{color_key_for_format, default_color_for_format};

#[repr(C)]
pub struct CadThumbImage {
    pub pixels: *mut u8,
    pub len: usize,
    pub width: u32,
    pub height: u32,
}

struct UserConfig {
    background: BackgroundStyle,
    colors: HashMap<String, [u8; 3]>,
    disabled: HashSet<String>,
}

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            background: BackgroundStyle::LightGradient,
            colors: HashMap::new(),
            disabled: HashSet::new(),
        }
    }
}

fn parse_hex_rgb(s: &str) -> Option<[u8; 3]> {
    let hex = s.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    Some([
        u8::from_str_radix(&hex[0..2], 16).ok()?,
        u8::from_str_radix(&hex[2..4], 16).ok()?,
        u8::from_str_radix(&hex[4..6], 16).ok()?,
    ])
}

fn parse_bg(s: &str) -> BackgroundStyle {
    match s.trim().to_ascii_lowercase().as_str() {
        "white" => BackgroundStyle::White,
        "dark" => BackgroundStyle::Dark,
        "transparent" => BackgroundStyle::Transparent,
        "light" | "gradient" => BackgroundStyle::LightGradient,
        other => parse_hex_rgb(other)
            .map(BackgroundStyle::Custom)
            .unwrap_or(BackgroundStyle::LightGradient),
    }
}

fn load_user_config() -> UserConfig {
    let mut cfg = UserConfig::default();
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return cfg;
    };
    let candidates = [
        home.join("Library")
            .join("Application Support")
            .join("CADThumb")
            .join("config.ini"),
        home.join(".config").join("cadthumb").join("config.ini"),
    ];
    let Some(text) = candidates.iter().find_map(|p| fs::read_to_string(p).ok()) else {
        return cfg;
    };
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') || line.starts_with('[')
        {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim();
        if key == "background" {
            cfg.background = parse_bg(val);
        } else if key == "disabled" {
            for item in val.split(',') {
                let ext = item.trim().trim_start_matches('.').to_ascii_lowercase();
                if !ext.is_empty() {
                    cfg.disabled.insert(ext);
                }
            }
        } else if let Some(ext) = key.strip_prefix("color.") {
            if let Some(rgb) = parse_hex_rgb(val) {
                cfg.colors.insert(ext.trim_start_matches('.').to_string(), rgb);
            }
        }
    }
    cfg
}

/// Renders a thumbnail for the UTF-8 file path into an RGBA8888 buffer.
/// Returns 0 on success, non-zero on failure.
#[no_mangle]
pub unsafe extern "C" fn cadthumb_render_file(
    path: *const c_char,
    size: u32,
    out_image: *mut CadThumbImage,
) -> i32 {
    if path.is_null() || out_image.is_null() {
        return -1;
    }
    (*out_image) = CadThumbImage {
        pixels: ptr::null_mut(),
        len: 0,
        width: 0,
        height: 0,
    };

    let result = catch_unwind(AssertUnwindSafe(|| -> Result<CadThumbImage, ()> {
        let path_str = CStr::from_ptr(path).to_str().map_err(|_| ())?;
        let file_path = Path::new(path_str);
        let clamped = size.clamp(16, 1024);
        let cfg = load_user_config();
        let ext_key = file_path
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.to_ascii_lowercase());
        if let Some(ref k) = ext_key {
            let linked = if k == "gco" { "gcode" } else { k.as_str() };
            if cfg.disabled.contains(k) || cfg.disabled.contains(linked) {
                return Err(());
            }
        }

        let img = cadthumb_core::render_thumbnail_from_path_with_resolver(
            file_path,
            clamped,
            |fmt| {
                let model_color = ext_key
                    .as_deref()
                    .and_then(|k| cfg.colors.get(k).copied())
                    .or_else(|| cfg.colors.get(color_key_for_format(fmt)).copied())
                    .unwrap_or_else(|| default_color_for_format(fmt));
                RenderOptions {
                    model_color,
                    background: cfg.background,
                }
            },
        )
        .map_err(|_| ())?;

        let mut boxed = img.pixels.into_boxed_slice();
        let len = boxed.len();
        let ptr = boxed.as_mut_ptr();
        std::mem::forget(boxed);

        Ok(CadThumbImage {
            pixels: ptr,
            len,
            width: img.width,
            height: img.height,
        })
    }));

    match result {
        Ok(Ok(img)) => {
            *out_image = img;
            0
        }
        _ => -2,
    }
}

/// Releases the RGBA pixel buffer allocated by `cadthumb_render_file`.
#[no_mangle]
pub unsafe extern "C" fn cadthumb_free_image(image: CadThumbImage) {
    if !image.pixels.is_null() && image.len > 0 {
        let slice_ptr = ptr::slice_from_raw_parts_mut(image.pixels, image.len);
        let _ = Box::from_raw(slice_ptr);
    }
}

/// Renders the sample CAD bracket mesh to PNG bytes for live UI preview.
#[no_mangle]
pub unsafe extern "C" fn cadthumb_render_preview_png(
    size: u32,
    r: u8,
    g: u8,
    b: u8,
    bg_style: u32,
    bg_r: u8,
    bg_g: u8,
    bg_b: u8,
    out_png: *mut *mut u8,
    out_len: *mut usize,
) -> i32 {
    if out_png.is_null() || out_len.is_null() {
        return -1;
    }
    *out_png = ptr::null_mut();
    *out_len = 0;

    let res = catch_unwind(AssertUnwindSafe(|| {
        cadthumb_core::render_preview_png(size, [r, g, b], bg_style, [bg_r, bg_g, bg_b])
    }));
    match res {
        Ok(bytes) if !bytes.is_empty() => {
            let mut boxed = bytes.into_boxed_slice();
            let len = boxed.len();
            let ptr = boxed.as_mut_ptr();
            std::mem::forget(boxed);
            *out_png = ptr;
            *out_len = len;
            0
        }
        _ => -2,
    }
}

/// Releases a byte buffer allocated by `cadthumb_render_preview_png`.
#[no_mangle]
pub unsafe extern "C" fn cadthumb_free_bytes(ptr: *mut u8, len: usize) {
    if !ptr.is_null() && len > 0 {
        let slice_ptr = ptr::slice_from_raw_parts_mut(ptr, len);
        let _ = Box::from_raw(slice_ptr);
    }
}
