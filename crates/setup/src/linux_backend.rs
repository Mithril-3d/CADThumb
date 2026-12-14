use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::i18n::FORMATS;

const MIME_XML: &str = include_str!("../../../linux/cadthumb-mime.xml");

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DetectedHandler {
    CadThumb,
    Other(String),
    None,
}

#[derive(Debug, Clone)]
pub struct SavedConfig {
    pub background_style: u32,
    pub background_color: [u8; 3],
    pub colors: HashMap<String, [u8; 3]>,
}

fn mimes_for_ext(ext: &str) -> &'static [&'static str] {
    match ext {
        ".stl" => &[
            "model/stl",
            "application/sla",
            "application/vnd.ms-pki.stl",
            "model/x.stl-binary",
            "model/x.stl-ascii",
        ],
        ".3mf" => &[
            "model/3mf",
            "application/vnd.ms-package.3dmanufacturing-3dmodel+xml",
        ],
        ".step" | ".stp" => &[
            "model/step",
            "model/step+xml",
            "application/step",
            "application/STEP",
        ],
        ".sc" => &["application/x-solidcraft"],
        ".gcode" | ".gco" => &["text/x-gcode", "application/x-gcode"],
        ".bgcode" => &["application/x-bgcode"],
        ".obj" => &["model/obj", "text/x-wavefront-obj"],
        ".ply" => &["application/x-ply", "model/ply"],
        ".amf" => &["application/x-amf", "model/amf"],
        ".off" => &["model/off", "application/x-off"],
        ".glb" => &["model/gltf-binary"],
        ".gltf" => &["model/gltf+json"],
        ".vrm" => &["model/vrm"],
        ".fcstd" => &["application/x-extension-fcstd", "application/x-freecad"],
        ".f3d" => &["application/x-fusion360"],
        ".blend" => &["application/x-blender"],
        ".dxf" => &["image/vnd.dxf", "application/dxf"],
        ".sldprt" => &["application/x-solidworks-part"],
        ".sldasm" => &["application/x-solidworks-assembly"],
        ".slddrw" => &["application/x-solidworks-drawing"],
        _ => &[],
    }
}

fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

fn xdg_data_home() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(".local/share"))
}

fn xdg_config_home() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(".config"))
}

fn config_ini_path() -> PathBuf {
    xdg_config_home().join("cadthumb/config.ini")
}

fn user_thumbnailer_path() -> PathBuf {
    xdg_data_home().join("thumbnailers/cadthumb.thumbnailer")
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

pub fn has_embedded_dll() -> bool {
    true
}

pub fn current_registration_scope() -> &'static str {
    ""
}

pub fn upgrade_to_machine_registration(_source_dll: Option<&Path>) -> Result<bool, String> {
    Ok(false)
}

pub fn find_source_dll() -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let cand = dir.join("cadthumb-thumbnailer");
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    for cand in [
        home_dir().join(".local/bin/cadthumb-thumbnailer"),
        PathBuf::from("/usr/bin/cadthumb-thumbnailer"),
        PathBuf::from("/usr/local/bin/cadthumb-thumbnailer"),
    ] {
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

fn thumbnailer_has_any_mime(path: &Path, mimes: &[&str]) -> bool {
    let Ok(text) = fs::read_to_string(path) else {
        return false;
    };
    for line in text.lines() {
        if let Some(rest) = line.trim().strip_prefix("MimeType=") {
            for item in rest.split(';') {
                let m = item.trim();
                if !m.is_empty() && mimes.iter().any(|&x| x.eq_ignore_ascii_case(m)) {
                    return true;
                }
            }
        }
    }
    false
}

pub fn detect_current_handler(ext: &str) -> DetectedHandler {
    let mimes = mimes_for_ext(ext);
    if mimes.is_empty() {
        return DetectedHandler::None;
    }

    let user_thumb = user_thumbnailer_path();
    let cfg_disabled = load_disabled_exts();
    let ext_key = ext.trim_start_matches('.').to_ascii_lowercase();
    let is_disabled = cfg_disabled.iter().any(|d| d == &ext_key);

    if !is_disabled && user_thumb.is_file() && thumbnailer_has_any_mime(&user_thumb, mimes) {
        return DetectedHandler::CadThumb;
    }

    let sys_thumb = Path::new("/usr/share/thumbnailers/cadthumb.thumbnailer");
    if !is_disabled && sys_thumb.is_file() && thumbnailer_has_any_mime(sys_thumb, mimes) {
        return DetectedHandler::CadThumb;
    }

    for dir in [
        xdg_data_home().join("thumbnailers"),
        PathBuf::from("/usr/share/thumbnailers"),
        PathBuf::from("/usr/local/share/thumbnailers"),
    ] {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().and_then(|s| s.to_str()) != Some("thumbnailer") {
                    continue;
                }
                let stem = p
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default()
                    .to_string();
                if stem.eq_ignore_ascii_case("cadthumb") {
                    continue;
                }
                if thumbnailer_has_any_mime(&p, mimes) {
                    return DetectedHandler::Other(stem);
                }
            }
        }
    }

    DetectedHandler::None
}

fn load_disabled_exts() -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(text) = fs::read_to_string(config_ini_path()) {
        for raw in text.lines() {
            let line = raw.trim();
            if let Some((k, v)) = line.split_once('=') {
                if k.trim().eq_ignore_ascii_case("disabled") {
                    for item in v.split(',') {
                        let e = item.trim().trim_start_matches('.').to_ascii_lowercase();
                        if !e.is_empty() {
                            out.push(e);
                        }
                    }
                }
            }
        }
    }
    out
}

pub fn load_config() -> SavedConfig {
    let mut background_style = 0u32;
    let mut background_color = [240u8, 244, 248];
    let mut colors = HashMap::new();

    if let Ok(text) = fs::read_to_string(config_ini_path()) {
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim();
            if key == "background" {
                match val.to_ascii_lowercase().as_str() {
                    "white" => background_style = 1,
                    "dark" => background_style = 2,
                    "transparent" => background_style = 3,
                    "light" | "gradient" => background_style = 0,
                    other => {
                        if let Some(rgb) = parse_hex_rgb(other) {
                            background_style = 4;
                            background_color = rgb;
                        }
                    }
                }
            } else if let Some(ext) = key.strip_prefix("color.") {
                if let Some(rgb) = parse_hex_rgb(val) {
                    colors.insert(ext.trim_start_matches('.').to_string(), rgb);
                }
            }
        }
    }

    SavedConfig {
        background_style,
        background_color,
        colors,
    }
}

pub fn apply_settings(
    selected_exts: &[&str],
    source_bin: Option<&Path>,
    background_style: u32,
    background_color: [u8; 3],
    colors: &HashMap<String, [u8; 3]>,
) -> Result<usize, String> {
    // 1. Save config.ini
    let cfg_path = config_ini_path();
    if let Some(parent) = cfg_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed to create config dir: {e}"))?;
    }
    let bg_str = match background_style {
        1 => "white".to_string(),
        2 => "dark".to_string(),
        3 => "transparent".to_string(),
        4 => format!(
            "#{:02X}{:02X}{:02X}",
            background_color[0], background_color[1], background_color[2]
        ),
        _ => "light".to_string(),
    };
    let mut disabled: Vec<&str> = Vec::new();
    for fmt in FORMATS {
        if !selected_exts.iter().any(|&s| s.eq_ignore_ascii_case(fmt.ext)) {
            disabled.push(fmt.ext.trim_start_matches('.'));
        }
    }
    let mut ini = format!("# CADThumb configuration\nbackground = {bg_str}\n");
    if !disabled.is_empty() {
        ini.push_str(&format!("disabled = {}\n", disabled.join(",")));
    }
    for fmt in FORMATS {
        let key = fmt.ext.trim_start_matches('.');
        if let Some(&rgb) = colors.get(key) {
            let hex = format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
            ini.push_str(&format!("color.{key} = {hex}\n"));
            for alias in fmt.aliases {
                let ak = alias.trim_start_matches('.');
                ini.push_str(&format!("color.{ak} = {hex}\n"));
            }
        }
    }
    fs::write(&cfg_path, ini).map_err(|e| format!("Failed to write config.ini: {e}"))?;

    // 2. Ensure cadthumb-thumbnailer binary is installed
    let bin_path = if let Some(src) = source_bin {
        if src.starts_with("/usr/") {
            src.to_path_buf()
        } else {
            let dst_dir = home_dir().join(".local/bin");
            fs::create_dir_all(&dst_dir).map_err(|e| format!("Failed to create ~/.local/bin: {e}"))?;
            let dst = dst_dir.join("cadthumb-thumbnailer");
            if src != dst {
                fs::copy(src, &dst)
                    .map_err(|e| format!("Failed to install cadthumb-thumbnailer: {e}"))?;
            }
            dst
        }
    } else {
        return Err("cadthumb-thumbnailer binary not found.".to_string());
    };

    // 3. Install MIME package & .thumbnailer for selected extensions
    let mime_dir = xdg_data_home().join("mime");
    let pkg_dir = mime_dir.join("packages");
    fs::create_dir_all(&pkg_dir).map_err(|e| format!("Failed to create mime dir: {e}"))?;
    fs::write(pkg_dir.join("cadthumb-mime.xml"), MIME_XML)
        .map_err(|e| format!("Failed to write MIME XML: {e}"))?;

    let mut mimes: Vec<&str> = Vec::new();
    for &ext in selected_exts {
        for &m in mimes_for_ext(ext) {
            if !mimes.iter().any(|x| x.eq_ignore_ascii_case(m)) {
                mimes.push(m);
            }
        }
    }

    let thumb_path = user_thumbnailer_path();
    if mimes.is_empty() {
        let _ = fs::remove_file(&thumb_path);
    } else {
        if let Some(parent) = thumb_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create thumbnailers dir: {e}"))?;
        }
        let bin_str = bin_path.to_string_lossy();
        let entry = format!(
            "[Thumbnailer Entry]\nTryExec={bin_str}\nExec={bin_str} -s %s %i %o\nMimeType={};\n",
            mimes.join(";")
        );
        fs::write(&thumb_path, entry)
            .map_err(|e| format!("Failed to write cadthumb.thumbnailer: {e}"))?;
    }

    let _ = Command::new("update-mime-database").arg(&mime_dir).output();
    let cache_fail = std::env::var_os("XDG_CACHE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(".cache"))
        .join("thumbnails/fail");
    let _ = fs::remove_dir_all(cache_fail);

    Ok(selected_exts.len())
}

pub fn uninstall() -> Result<(), String> {
    let _ = fs::remove_file(user_thumbnailer_path());
    let mime_dir = xdg_data_home().join("mime");
    let _ = fs::remove_file(mime_dir.join("packages/cadthumb-mime.xml"));
    let _ = fs::remove_file(config_ini_path());
    let _ = Command::new("update-mime-database").arg(&mime_dir).output();
    Ok(())
}
