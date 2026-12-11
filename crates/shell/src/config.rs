use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr;

use cadthumb_core::detect::FileFormat;
use cadthumb_core::renderer::{BackgroundStyle, RenderOptions};
use cadthumb_core::{color_key_for_format, default_color_for_format};
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD,
};

const CONFIG_KEY: &str = r"Software\CADThumb";
const COLORS_KEY: &str = r"Software\CADThumb\Colors";

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn read_dword(subkey: &str, value_name: &str) -> Option<u32> {
    let subkey_w = to_wide(subkey);
    let mut hkey: HKEY = ptr::null_mut();
    let st = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey_w.as_ptr(),
            0,
            KEY_READ,
            &mut hkey,
        )
    };
    if st != ERROR_SUCCESS {
        return None;
    }
    let name_w = to_wide(value_name);
    let mut ty = 0u32;
    let mut val = 0u32;
    let mut size = 4u32;
    let st = unsafe {
        RegQueryValueExW(
            hkey,
            name_w.as_ptr(),
            ptr::null_mut(),
            &mut ty,
            &mut val as *mut u32 as *mut u8,
            &mut size,
        )
    };
    unsafe { RegCloseKey(hkey) };
    if st == ERROR_SUCCESS && ty == REG_DWORD {
        Some(val)
    } else {
        None
    }
}

#[inline]
fn unpack_rgb(v: u32) -> [u8; 3] {
    [((v >> 16) & 0xFF) as u8, ((v >> 8) & 0xFF) as u8, (v & 0xFF) as u8]
}

/// Loads the user's configured model color (for this format/extension) and background style
/// from `HKCU\Software\CADThumb`.
pub fn load_render_options(format: FileFormat, ext_hint: Option<&str>) -> RenderOptions {
    // 1. Try exact extension key first (e.g. "stp", "gco"), then canonical format key ("step", "gcode")
    let model_color = ext_hint
        .map(|e| e.trim_start_matches('.').to_ascii_lowercase())
        .and_then(|k| read_dword(COLORS_KEY, &k))
        .or_else(|| read_dword(COLORS_KEY, color_key_for_format(format)))
        .map(unpack_rgb)
        .unwrap_or_else(|| default_color_for_format(format));

    // 2. Background mode: 0 = LightGradient, 1 = White, 2 = Dark, 3 = Transparent, 4 = Custom
    let background = match read_dword(CONFIG_KEY, "BackgroundStyle").unwrap_or(0) {
        1 => BackgroundStyle::White,
        2 => BackgroundStyle::Dark,
        3 => BackgroundStyle::Transparent,
        4 => {
            let rgb = read_dword(CONFIG_KEY, "BackgroundColor")
                .map(unpack_rgb)
                .unwrap_or([240, 244, 248]);
            BackgroundStyle::Custom(rgb)
        }
        _ => BackgroundStyle::LightGradient,
    };

    RenderOptions {
        model_color,
        background,
    }
}
