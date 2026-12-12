use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use cadthumb_core::renderer::{BackgroundStyle, RenderOptions};
use cadthumb_core::{color_key_for_format, default_color_for_format};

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

fn config_path() -> Option<PathBuf> {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return Some(PathBuf::from(xdg).join("cadthumb").join("config.ini"));
        }
    }
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join(".config").join("cadthumb").join("config.ini"))
}

fn load_user_config() -> UserConfig {
    let mut cfg = UserConfig::default();
    let Some(path) = config_path() else {
        return cfg;
    };
    let Ok(text) = fs::read_to_string(path) else {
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

fn save_png(path: &Path, img: &cadthumb_core::mesh::RgbaImage) -> Result<(), String> {
    let file = File::create(path).map_err(|e| format!("Failed to create output PNG: {e}"))?;
    let w = BufWriter::new(file);
    let mut encoder = png::Encoder::new(w, img.width, img.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|e| format!("Failed to write PNG header: {e}"))?;
    writer
        .write_image_data(&img.pixels)
        .map_err(|e| format!("Failed to write PNG data: {e}"))?;
    Ok(())
}

fn print_usage() {
    eprintln!(
        "CADThumb Thumbnailer v{}\n\
         Usage: cadthumb-thumbnailer [-s <size>] [--bg <style>] [--color <#RRGGBB>] <input> <output.png>\n\
         \n\
         Options:\n\
           -s, --size <px>       Output thumbnail size in pixels (default: 256, max: 1024)\n\
           --bg <style>          Background: light | white | dark | transparent | #RRGGBB\n\
           --color <#RRGGBB>     Override model color\n\
           -V, --version         Print version\n\
           -h, --help            Print help",
        env!("CARGO_PKG_VERSION")
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        print_usage();
        std::process::exit(2);
    }

    let mut size: u32 = 256;
    let mut bg_override: Option<BackgroundStyle> = None;
    let mut color_override: Option<[u8; 3]> = None;
    let mut positional: Vec<String> = Vec::new();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print_usage();
                return;
            }
            "-V" | "--version" => {
                println!("cadthumb-thumbnailer {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "-s" | "--size" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| s.parse::<u32>().ok()) {
                    size = v.clamp(16, 1024);
                } else {
                    eprintln!("Invalid value for --size");
                    std::process::exit(2);
                }
            }
            "--bg" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    bg_override = Some(parse_bg(v));
                } else {
                    eprintln!("Missing value for --bg");
                    std::process::exit(2);
                }
            }
            "--color" => {
                i += 1;
                if let Some(v) = args.get(i).and_then(|s| parse_hex_rgb(s)) {
                    color_override = Some(v);
                } else {
                    eprintln!("Invalid hex color for --color (expected #RRGGBB)");
                    std::process::exit(2);
                }
            }
            other => positional.push(other.to_string()),
        }
        i += 1;
    }

    if positional.len() < 2 {
        print_usage();
        std::process::exit(2);
    }

    let input = PathBuf::from(&positional[0]);
    let output = PathBuf::from(&positional[1]);
    let cfg = load_user_config();
    let ext_key = input
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase());

    if let Some(ref k) = ext_key {
        let linked = if k == "gco" { "gcode" } else { k.as_str() };
        if cfg.disabled.contains(k) || cfg.disabled.contains(linked) {
            std::process::exit(1);
        }
    }

    let res = cadthumb_core::render_thumbnail_from_path_with_resolver(&input, size, |fmt| {
        let model_color = color_override
            .or_else(|| ext_key.as_deref().and_then(|k| cfg.colors.get(k).copied()))
            .or_else(|| cfg.colors.get(color_key_for_format(fmt)).copied())
            .unwrap_or_else(|| default_color_for_format(fmt));
        RenderOptions {
            model_color,
            background: bg_override.unwrap_or(cfg.background),
        }
    });

    match res {
        Ok(img) => {
            if let Err(e) = save_png(&output, &img) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        Err(e) => {
            eprintln!("CADThumb render failed: {e}");
            std::process::exit(1);
        }
    }
}
