#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod gui;
mod i18n;
#[cfg(windows)]
mod registry;
#[cfg(not(windows))]
#[path = "linux_backend.rs"]
mod registry;

use std::collections::HashMap;
use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;

use cadthumb_core::renderer::{BackgroundStyle, RenderOptions};

use crate::i18n::{ColorMode, FORMATS};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() >= 2 {
        match args[1].as_str() {
            "--install" => {
                let dll = registry::find_source_dll();
                if dll.is_none() && !registry::has_embedded_dll() {
                    eprintln!("CADThumb.dll not found next to setup binary.");
                    std::process::exit(1);
                }
                let exts: Vec<&str> = FORMATS
                    .iter()
                    .filter(|f| {
                        f.recommended
                            && !matches!(
                                registry::detect_current_handler(f.ext),
                                registry::DetectedHandler::Other(_)
                            )
                    })
                    .map(|f| f.ext)
                    .collect();
                let mut colors = HashMap::new();
                for f in FORMATS {
                    if f.color_mode != ColorMode::EmbeddedOnly {
                        colors.insert(f.ext.trim_start_matches('.').to_string(), f.default_color);
                    }
                }
                if let Err(e) =
                    registry::apply_settings(&exts, dll.as_deref(), 0, [240, 244, 248], &colors)
                {
                    eprintln!("Install failed: {e}");
                    std::process::exit(1);
                }
                return;
            }
            "--uninstall" => {
                if let Err(e) = registry::uninstall() {
                    eprintln!("Uninstall failed: {e}");
                    std::process::exit(1);
                }
                return;
            }
            #[cfg(windows)]
            "--register-machine" => {
                let src = args.get(2).map(PathBuf::from).or_else(registry::find_source_dll);
                if let Err(e) = registry::register_machine(src.as_deref()) {
                    eprintln!("Machine registration failed: {e}");
                    std::process::exit(1);
                }
                return;
            }
            #[cfg(windows)]
            "--unregister-machine" => {
                if let Err(e) = registry::unregister_machine() {
                    eprintln!("Machine unregistration failed: {e}");
                    std::process::exit(1);
                }
                return;
            }
            "--render" if args.len() >= 4 => {
                // Usage: CADThumb-Setup.exe --render <in> <out.png> [size] [#RRGGBB] [light|white|dark|transparent|#RRGGBB]
                let input = PathBuf::from(&args[2]);
                let output = PathBuf::from(&args[3]);
                let size: u32 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(256);
                let color_override = args.get(5).and_then(|s| parse_hex_rgb(s));
                let bg_override = args.get(6).map(|s| parse_bg(s));

                let res = cadthumb_core::render_thumbnail_from_path_with_resolver(
                    &input,
                    size,
                    |fmt| RenderOptions {
                        model_color: color_override
                            .unwrap_or_else(|| cadthumb_core::default_color_for_format(fmt)),
                        background: bg_override.unwrap_or(BackgroundStyle::LightGradient),
                    },
                );
                match res {
                    Ok(img) => {
                        if let Err(e) = save_png(&output, &img) {
                            eprintln!("Failed to save PNG: {e}");
                            std::process::exit(1);
                        }
                    }
                    Err(e) => {
                        eprintln!("Render failed: {e}");
                        std::process::exit(1);
                    }
                }
                return;
            }
            _ => {}
        }
    }

    gui::run_gui();
}

fn parse_hex_rgb(s: &str) -> Option<[u8; 3]> {
    let hex = s.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some([r, g, b])
}

fn parse_bg(s: &str) -> BackgroundStyle {
    match s.to_ascii_lowercase().as_str() {
        "white" => BackgroundStyle::White,
        "dark" => BackgroundStyle::Dark,
        "transparent" => BackgroundStyle::Transparent,
        "light" | "gradient" => BackgroundStyle::LightGradient,
        other => parse_hex_rgb(other)
            .map(BackgroundStyle::Custom)
            .unwrap_or(BackgroundStyle::LightGradient),
    }
}

fn save_png(path: &PathBuf, img: &cadthumb_core::mesh::RgbaImage) -> Result<(), String> {
    let file = File::create(path).map_err(|e| e.to_string())?;
    let w = BufWriter::new(file);
    let mut encoder = png::Encoder::new(w, img.width, img.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer
        .write_image_data(&img.pixels)
        .map_err(|e| e.to_string())?;
    Ok(())
}
