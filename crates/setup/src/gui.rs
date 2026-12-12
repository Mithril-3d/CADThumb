use std::collections::HashMap;
use std::path::PathBuf;

use base64::Engine as _;
use cadthumb_core::mesh::{MeshData, Triangle, UpAxis, Vec3};
use cadthumb_core::renderer::{render_mesh_with_options, BackgroundStyle, RenderOptions};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::windows::WindowExtWindows;
use tao::window::WindowBuilder;
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    LoadImageW, SendMessageW, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR, WM_SETICON,
};
use wry::{WebContext, WebViewBuilder};

use crate::i18n::{detect_lang, ColorMode, Lang, FORMATS};
use crate::registry::{self, DetectedHandler};

const UI_HTML: &str = include_str!("ui.html");
const APP_ICON_PNG: &[u8] = include_bytes!("../../../assets/CADThumb.png");

enum UserEvent {
    EvalJs(String),
}

fn lang_code(lang: Lang) -> &'static str {
    match lang {
        Lang::Ja => "ja",
        Lang::En => "en",
        Lang::Zh => "zh",
        Lang::Ko => "ko",
        Lang::De => "de",
        Lang::Fr => "fr",
    }
}

fn format_category(ext: &str) -> &'static str {
    match ext {
        ".step" | ".stp" | ".sc" | ".fcstd" | ".f3d" | ".dxf" | ".sldprt" | ".sldasm"
        | ".slddrw" => "cad",
        ".gcode" | ".bgcode" => "slicer",
        _ => "mesh",
    }
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn hex_of(c: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    Some([
        u8::from_str_radix(&h[0..2], 16).ok()?,
        u8::from_str_radix(&h[2..4], 16).ok()?,
        u8::from_str_radix(&h[4..6], 16).ok()?,
    ])
}

fn handler_json(h: &DetectedHandler) -> String {
    match h {
        DetectedHandler::CadThumb => "\"CADThumb\"".to_string(),
        DetectedHandler::Other(n) => json_escape(n),
        DetectedHandler::None => "\"\"".to_string(),
    }
}

fn build_handlers_json() -> String {
    let items: Vec<String> = FORMATS
        .iter()
        .map(|f| {
            let h = registry::detect_current_handler(f.ext);
            format!("{{\"ext\":{},\"handler\":{}}}", json_escape(f.ext), handler_json(&h))
        })
        .collect();
    format!("[{}]", items.join(","))
}

fn build_init_json() -> String {
    let lang = lang_code(detect_lang());
    let saved = registry::load_config();
    let icon_b64 = base64::engine::general_purpose::STANDARD.encode(APP_ICON_PNG);
    let icon_url = format!("data:image/png;base64,{icon_b64}");

    let formats: Vec<String> = FORMATS
        .iter()
        .map(|f| {
            let det = registry::detect_current_handler(f.ext);
            let checked = match det {
                DetectedHandler::CadThumb => true,
                DetectedHandler::None => f.recommended,
                DetectedHandler::Other(_) => false,
            };
            let key = f.ext.trim_start_matches('.');
            let col = saved.colors.get(key).copied().unwrap_or(f.default_color);
            format!(
                "{{\"ext\":{},\"cat\":{},\"handler\":{},\"checked\":{},\"embedded\":{},\"hybrid\":{},\"recommended\":{},\"color\":{}}}",
                json_escape(f.ext),
                json_escape(format_category(f.ext)),
                handler_json(&det),
                checked,
                f.color_mode == ColorMode::EmbeddedOnly,
                f.color_mode == ColorMode::EmbeddedOrRender,
                f.recommended,
                json_escape(&hex_of(col)),
            )
        })
        .collect();

    format!(
        "{{\"lang\":{},\"bgStyle\":{},\"bgColor\":{},\"iconDataUrl\":{},\"formats\":[{}]}}",
        json_escape(lang),
        saved.background_style,
        json_escape(&hex_of(saved.background_color)),
        json_escape(&icon_url),
        formats.join(","),
    )
}

/// Builds a lightweight sample CAD bracket mesh (with cylindrical boss) for live 3D preview.
fn build_preview_sample_mesh() -> MeshData {
    let mut tris = Vec::new();
    let mut add_box = |x0: f32, x1: f32, y0: f32, y1: f32, z0: f32, z1: f32| {
        let p = [
            Vec3::new(x0, y0, z0), Vec3::new(x1, y0, z0), Vec3::new(x1, y1, z0), Vec3::new(x0, y1, z0),
            Vec3::new(x0, y0, z1), Vec3::new(x1, y0, z1), Vec3::new(x1, y1, z1), Vec3::new(x0, y1, z1),
        ];
        let faces = [
            (4, 5, 6, 7), (0, 3, 2, 1), (1, 2, 6, 5), (0, 4, 7, 3), (0, 1, 5, 4), (3, 7, 6, 2),
        ];
        for (a, b, c, d) in faces {
            if let Some(t) = Triangle::new(p[a], p[b], p[c]) { tris.push(t); }
            if let Some(t) = Triangle::new(p[a], p[c], p[d]) { tris.push(t); }
        }
    };
    add_box(0.0, 40.0, 0.0, 30.0, 0.0, 12.0);
    add_box(0.0, 12.0, 0.0, 30.0, 12.0, 34.0);

    // Cylindrical boss on front plate
    let segs = 28usize;
    let cx = 26.0f32;
    let cy = 15.0f32;
    let r = 8.5f32;
    let z0 = 12.0f32;
    let z1 = 23.0f32;
    let top_c = Vec3::new(cx, cy, z1);
    for i in 0..segs {
        let a0 = (i as f32 / segs as f32) * std::f32::consts::TAU;
        let a1 = ((i + 1) as f32 / segs as f32) * std::f32::consts::TAU;
        let p00 = Vec3::new(cx + r * a0.cos(), cy + r * a0.sin(), z0);
        let p10 = Vec3::new(cx + r * a1.cos(), cy + r * a1.sin(), z0);
        let p11 = Vec3::new(cx + r * a1.cos(), cy + r * a1.sin(), z1);
        let p01 = Vec3::new(cx + r * a0.cos(), cy + r * a0.sin(), z1);
        if let Some(t) = Triangle::new(p00, p10, p11) { tris.push(t); }
        if let Some(t) = Triangle::new(p00, p11, p01) { tris.push(t); }
        if let Some(t) = Triangle::new(top_c, p01, p11) { tris.push(t); }
    }

    MeshData::new(tris, Vec::new(), UpAxis::ZUp).unwrap()
}

fn render_preview_data_url(mesh: &MeshData, color: [u8; 3], bg_style: u32, bg_color: [u8; 3]) -> String {
    let background = match bg_style {
        1 => BackgroundStyle::White,
        2 => BackgroundStyle::Dark,
        3 => BackgroundStyle::Transparent,
        4 => BackgroundStyle::Custom(bg_color),
        _ => BackgroundStyle::LightGradient,
    };
    let img = render_mesh_with_options(
        mesh,
        220,
        &RenderOptions {
            model_color: color,
            background,
        },
    );
    let mut png_bytes = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut png_bytes, img.width, img.height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        if let Ok(mut w) = enc.write_header() {
            let _ = w.write_image_data(&img.pixels);
        }
    }
    let b64 = base64::engine::general_purpose::STANDARD.encode(&png_bytes);
    format!("data:image/png;base64,{b64}")
}

pub fn run_gui() {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("CADThumb")
        .with_inner_size(LogicalSize::new(920.0, 620.0))
        .with_min_inner_size(LogicalSize::new(780.0, 520.0))
        .build(&event_loop)
        .expect("Failed to create window");

    // Apply Windows 11 native dark title bar & embedded app icon
    unsafe {
        let hwnd = window.hwnd() as windows_sys::Win32::Foundation::HWND;
        if registry::is_system_dark_mode() {
            let dark: i32 = 1;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                &dark as *const i32 as *const _,
                std::mem::size_of::<i32>() as u32,
            );
        }
        let hinst = GetModuleHandleW(std::ptr::null());
        let big = LoadImageW(hinst, 1 as *const u16, IMAGE_ICON, 32, 32, LR_DEFAULTCOLOR);
        let small = LoadImageW(hinst, 1 as *const u16, IMAGE_ICON, 16, 16, LR_DEFAULTCOLOR);
        if !big.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG as _, big as _);
        }
        if !small.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL as _, small as _);
        }
    }

    let data_dir = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("CADThumb")
        .join("WebView2");
    let _ = std::fs::create_dir_all(&data_dir);
    let mut web_ctx = WebContext::new(Some(data_dir));

    let sample_mesh = build_preview_sample_mesh();

    let webview = WebViewBuilder::with_web_context(&mut web_ctx)
        .with_html(UI_HTML)
        .with_ipc_handler(move |req| {
            let msg = req.body();
            if msg == "init" {
                let json = build_init_json();
                let _ = proxy.send_event(UserEvent::EvalJs(format!("window.__onInit({json});")));
            } else if let Some(rest) = msg.strip_prefix("preview|") {
                let parts: Vec<&str> = rest.split('|').collect();
                if parts.len() >= 3 {
                    let col = parse_hex(parts[0]).unwrap_or([58, 148, 204]);
                    let bg_style = parts[1].parse::<u32>().unwrap_or(0);
                    let bg_col = parse_hex(parts[2]).unwrap_or([240, 244, 248]);
                    let url = render_preview_data_url(&sample_mesh, col, bg_style, bg_col);
                    let _ = proxy.send_event(UserEvent::EvalJs(format!(
                        "window.__onPreview({});",
                        json_escape(&url)
                    )));
                }
            } else if let Some(rest) = msg.strip_prefix("apply|") {
                let parts: Vec<&str> = rest.splitn(3, '|').collect();
                if parts.len() == 3 {
                    let bg_style = parts[0].parse::<u32>().unwrap_or(0);
                    let bg_col = parse_hex(parts[1]).unwrap_or([240, 244, 248]);
                    let mut selected_owned: Vec<String> = Vec::new();
                    let mut colors: HashMap<String, [u8; 3]> = HashMap::new();
                    for item in parts[2].split(',') {
                        let kv: Vec<&str> = item.split(':').collect();
                        if kv.len() == 3 {
                            if kv[1] == "1" {
                                selected_owned.push(kv[0].to_string());
                            }
                            if let Some(rgb) = parse_hex(kv[2]) {
                                colors.insert(kv[0].trim_start_matches('.').to_string(), rgb);
                            }
                        }
                    }
                    let selected_refs: Vec<&str> =
                        selected_owned.iter().map(|s| s.as_str()).collect();
                    let dll = registry::find_source_dll();
                    let res = if dll.is_none() && !registry::has_embedded_dll() {
                        Err("CADThumb.dll not found.".to_string())
                    } else {
                        registry::apply_settings(
                            &selected_refs,
                            dll.as_deref(),
                            bg_style,
                            bg_col,
                            &colors,
                        )
                    };
                    let js = match res {
                        Ok(_) => format!(
                            "window.__onApplied({{\"ok\":true,\"handlers\":{}}});",
                            build_handlers_json()
                        ),
                        Err(e) => format!(
                            "window.__onApplied({{\"ok\":false,\"error\":{}}});",
                            json_escape(&e)
                        ),
                    };
                    let _ = proxy.send_event(UserEvent::EvalJs(js));
                }
            } else if msg == "uninstall" {
                let js = match registry::uninstall() {
                    Ok(()) => format!(
                        "window.__onUninstalled({{\"ok\":true,\"handlers\":{}}});",
                        build_handlers_json()
                    ),
                    Err(e) => format!(
                        "window.__onUninstalled({{\"ok\":false,\"error\":{}}});",
                        json_escape(&e)
                    ),
                };
                let _ = proxy.send_event(UserEvent::EvalJs(js));
            }
        })
        .build(&window)
        .expect("Failed to initialize WebView2");

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *control_flow = ControlFlow::Exit,
            Event::UserEvent(UserEvent::EvalJs(script)) => {
                let _ = webview.evaluate_script(&script);
            }
            _ => {}
        }
    });
}
