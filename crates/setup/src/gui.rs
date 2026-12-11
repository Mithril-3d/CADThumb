use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr;

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint,
    FillRect, GetStockObject, InvalidateRect, LineTo, MoveToEx, RoundRect, SelectObject,
    SetBkColor, SetBkMode, SetTextColor, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET,
    DEFAULT_GUI_FONT, DT_CENTER, DT_LEFT, DT_SINGLELINE, DT_VCENTER, FF_DONTCARE, HBRUSH, HDC,
    HFONT, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::Dialogs::{
    ChooseColorW, CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW,
};
use windows_sys::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_SELECTED};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GetMessageW, LoadCursorW, LoadImageW, MessageBoxW, PostQuitMessage, RegisterClassW,
    SendMessageW, SetWindowTextW, ShowWindow, TranslateMessage, BM_GETCHECK, BM_SETCHECK,
    BS_AUTOCHECKBOX, BS_OWNERDRAW, CBS_DROPDOWNLIST, CBS_HASSTRINGS, CB_ADDSTRING, CB_GETCURSEL,
    CB_RESETCONTENT, CB_SETCURSEL, CBN_SELCHANGE, CW_USEDEFAULT, ICON_BIG, ICON_SMALL, IDC_ARROW,
    IMAGE_ICON, LR_DEFAULTCOLOR, MB_ICONERROR, MB_ICONINFORMATION, MB_OK, MSG, SW_HIDE, SW_SHOW,
    WM_COMMAND, WM_CREATE, WM_CTLCOLORBTN, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DRAWITEM, WM_PAINT,
    WM_SETFONT, WM_SETICON, WNDCLASSW, WS_CAPTION, WS_CHILD, WS_MINIMIZEBOX, WS_SYSMENU,
    WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

use crate::i18n::{detect_lang, strings, ColorMode, Lang, ALL_LANGS, FORMATS};
use crate::registry::{self, DetectedHandler};

const ID_CHECK_BASE: usize = 1000;
const ID_COLOR_BASE: usize = 1100;
const ID_COMBO_LANG: usize = 1999;
const ID_COMBO_BG: usize = 2000;
const ID_BTN_BG_COLOR: usize = 2001;
const ID_BTN_ALL: usize = 2002;
const ID_BTN_UNASSIGNED: usize = 2003;
const ID_BTN_CLR: usize = 2004;
const ID_BTN_APPLY: usize = 2005;
const ID_BTN_UNINSTALL: usize = 2006;
const ID_BTN_CLOSE: usize = 2007;

const BST_UNCHECKED: usize = 0;
const BST_CHECKED: usize = 1;

// Logical (96-DPI) client dimensions
const LOGICAL_W: i32 = 888;
const LOGICAL_H: i32 = 576;
const CARD_X: i32 = 20;
const CARD_Y: i32 = 80;
const CARD_W: i32 = 848;
const CARD_H: i32 = 362;

#[derive(Clone, Copy)]
struct Theme {
    dark: bool,
    window_bg: u32,
    card_bg: u32,
    card_border: u32,
    divider: u32,
    text_primary: u32,
    text_secondary: u32,
    text_muted: u32,
    accent: u32,
    accent_pressed: u32,
    accent_text: u32,
    btn_bg: u32,
    btn_pressed: u32,
    btn_border: u32,
    swatch_disabled_bg: u32,
}

impl Theme {
    fn for_system() -> Self {
        if registry::is_system_dark_mode() {
            Self {
                dark: true,
                window_bg: rgb(0x20, 0x20, 0x20),
                card_bg: rgb(0x2B, 0x2B, 0x2B),
                card_border: rgb(0x3D, 0x3D, 0x3D),
                divider: rgb(0x38, 0x38, 0x38),
                text_primary: rgb(0xF3, 0xF3, 0xF3),
                text_secondary: rgb(0xB4, 0xB4, 0xB4),
                text_muted: rgb(0x80, 0x80, 0x80),
                accent: rgb(0x4C, 0xC2, 0xFF),
                accent_pressed: rgb(0x3F, 0xA9, 0xE0),
                accent_text: rgb(0x10, 0x10, 0x10),
                btn_bg: rgb(0x35, 0x35, 0x35),
                btn_pressed: rgb(0x2E, 0x2E, 0x2E),
                btn_border: rgb(0x4A, 0x4A, 0x4A),
                swatch_disabled_bg: rgb(0x25, 0x25, 0x25),
            }
        } else {
            Self {
                dark: false,
                window_bg: rgb(0xF3, 0xF3, 0xF3),
                card_bg: rgb(0xFF, 0xFF, 0xFF),
                card_border: rgb(0xE2, 0xE2, 0xE2),
                divider: rgb(0xEC, 0xEC, 0xEC),
                text_primary: rgb(0x1A, 0x1A, 0x1A),
                text_secondary: rgb(0x5A, 0x5A, 0x5A),
                text_muted: rgb(0x8A, 0x8A, 0x8A),
                accent: rgb(0x00, 0x67, 0xC0),
                accent_pressed: rgb(0x00, 0x54, 0x9E),
                accent_text: rgb(0xFF, 0xFF, 0xFF),
                btn_bg: rgb(0xFF, 0xFF, 0xFF),
                btn_pressed: rgb(0xF0, 0xF0, 0xF0),
                btn_border: rgb(0xD0, 0xD0, 0xD0),
                swatch_disabled_bg: rgb(0xF6, 0xF6, 0xF6),
            }
        }
    }
}

#[inline]
const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

#[inline]
fn rgb_arr(c: [u8; 3]) -> u32 {
    rgb(c[0], c[1], c[2])
}

#[inline]
fn colorref_to_rgb(cr: u32) -> [u8; 3] {
    [(cr & 0xFF) as u8, ((cr >> 8) & 0xFF) as u8, ((cr >> 16) & 0xFF) as u8]
}

#[inline]
fn sx(px: i32, dpi: u32) -> i32 {
    (px * dpi as i32 + 48) / 96
}

#[derive(Clone)]
struct RowControls {
    check: HWND,
    handler_lbl: HWND,
    color_btn: HWND,
    detected: DetectedHandler,
    color: [u8; 3],
}

#[derive(Clone)]
struct UiState {
    lang: Lang,
    dpi: u32,
    theme: Theme,
    brush_window: HBRUSH,
    brush_card: HBRUSH,
    hwnd: HWND,
    hdr_lbl: HWND,
    desc_lbl: HWND,
    col_headers: [HWND; 6],
    bg_lbl: HWND,
    bg_combo: HWND,
    bg_color_btn: HWND,
    bg_style: u32,
    bg_color: [u8; 3],
    note_lbl: HWND,
    status_lbl: HWND,
    lang_combo: HWND,
    btn_all: HWND,
    btn_unassigned: HWND,
    btn_clr: HWND,
    btn_apply: HWND,
    btn_uninstall: HWND,
    btn_close: HWND,
    rows: Vec<RowControls>,
    custom_colors: [u32; 16],
    font_regular: HFONT,
    font_bold: HFONT,
    font_small: HFONT,
    font_small_bold: HFONT,
}

thread_local! {
    static UI_STATE: RefCell<Option<UiState>> = const { RefCell::new(None) };
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn format_handler_name(h: &DetectedHandler, lang: Lang) -> String {
    match h {
        DetectedHandler::CadThumb => "CADThumb".to_string(),
        DetectedHandler::Other(name) => name.clone(),
        DetectedHandler::None => strings(lang).handler_none.to_string(),
    }
}

pub fn run_gui() {
    let lang = detect_lang();
    let s = strings(lang);
    let theme = Theme::for_system();
    let hinstance: HINSTANCE = unsafe { GetModuleHandleW(ptr::null()) };
    let class_name = to_wide("CADThumbSetupClass");

    let bg_brush = unsafe { CreateSolidBrush(theme.window_bg) };
    let icon_big = unsafe {
        LoadImageW(hinstance, 1 as *const u16, IMAGE_ICON, 32, 32, LR_DEFAULTCOLOR)
    };
    let icon_small = unsafe {
        LoadImageW(hinstance, 1 as *const u16, IMAGE_ICON, 16, 16, LR_DEFAULTCOLOR)
    };
    let wc = WNDCLASSW {
        style: 0,
        lpfnWndProc: Some(wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: icon_big,
        hCursor: unsafe { LoadCursorW(ptr::null_mut(), IDC_ARROW) },
        hbrBackground: bg_brush,
        lpszMenuName: ptr::null(),
        lpszClassName: class_name.as_ptr(),
    };

    unsafe {
        RegisterClassW(&wc);
        let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_VISIBLE;
        let title = to_wide(s.window_title);
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            LOGICAL_W,
            LOGICAL_H,
            ptr::null_mut(),
            ptr::null_mut(),
            hinstance,
            ptr::null(),
        );
        if hwnd.is_null() {
            DeleteObject(bg_brush as _);
            return;
        }

        // Apply exact DPI-scaled client area
        let dpi = GetDpiForWindow(hwnd).max(96);
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: sx(LOGICAL_W, dpi),
            bottom: sx(LOGICAL_H, dpi),
        };
        AdjustWindowRectEx(&mut rc, style, 0, 0);
        windows_sys::Win32::UI::WindowsAndMessaging::SetWindowPos(
            hwnd,
            ptr::null_mut(),
            0,
            0,
            rc.right - rc.left,
            rc.bottom - rc.top,
            0x0002 | 0x0004, // SWP_NOMOVE | SWP_NOZORDER
        );

        // Enable Windows 11 native dark title bar when system is in dark mode
        if theme.dark {
            let dark_val: i32 = 1;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                &dark_val as *const i32 as *const _,
                std::mem::size_of::<i32>() as u32,
            );
        }

        if !icon_big.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG as WPARAM, icon_big as LPARAM);
        }
        if !icon_small.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL as WPARAM, icon_small as LPARAM);
        }

        ShowWindow(hwnd, SW_SHOW);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        DeleteObject(bg_brush as _);
    }
}

unsafe fn create_font(logical_px: i32, dpi: u32, bold: bool, face: &str) -> HFONT {
    let mut lf_face = [0u16; 32];
    for (i, ch) in face.encode_utf16().take(31).enumerate() {
        lf_face[i] = ch;
    }
    let height = -sx(logical_px, dpi);
    let f = CreateFontW(
        height,
        0,
        0,
        0,
        if bold { 600 } else { 400 },
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        OUT_DEFAULT_PRECIS as u32,
        CLIP_DEFAULT_PRECIS as u32,
        CLEARTYPE_QUALITY as u32,
        FF_DONTCARE as u32,
        lf_face.as_ptr(),
    );
    if f.is_null() {
        GetStockObject(DEFAULT_GUI_FONT) as HFONT
    } else {
        f
    }
}

unsafe fn set_font(hwnd: HWND, font: HFONT) {
    SendMessageW(hwnd, WM_SETFONT, font as WPARAM, 1);
}

unsafe fn pick_color(owner: HWND, current: [u8; 3], custom: &mut [u32; 16]) -> Option<[u8; 3]> {
    let mut cc: CHOOSECOLORW = std::mem::zeroed();
    cc.lStructSize = std::mem::size_of::<CHOOSECOLORW>() as u32;
    cc.hwndOwner = owner;
    cc.rgbResult = rgb_arr(current);
    cc.lpCustColors = custom.as_mut_ptr();
    cc.Flags = CC_FULLOPEN | CC_RGBINIT;
    if ChooseColorW(&mut cc) != 0 {
        Some(colorref_to_rgb(cc.rgbResult))
    } else {
        None
    }
}

unsafe fn refresh_row_visuals(row: &RowControls, fmt: &crate::i18n::FormatItem, lang: Lang) {
    let checked = SendMessageW(row.check, BM_GETCHECK, 0, 0) as usize == BST_CHECKED;
    let can_pick = checked && fmt.color_mode == ColorMode::RenderColor;
    EnableWindow(row.color_btn, if can_pick { 1 } else { 0 });
    SetWindowTextW(
        row.handler_lbl,
        to_wide(&format_handler_name(&row.detected, lang)).as_ptr(),
    );
    InvalidateRect(row.color_btn, ptr::null(), 1);
}

unsafe fn populate_bg_combo(combo: HWND, lang: Lang, selected: u32) {
    SendMessageW(combo, CB_RESETCONTENT, 0, 0);
    for opt in strings(lang).bg_options {
        let w = to_wide(opt);
        SendMessageW(combo, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
    }
    SendMessageW(combo, CB_SETCURSEL, (selected as usize).min(4), 0);
}

unsafe fn apply_language_reentrant_safe(lang: Lang) {
    let dpi = UI_STATE
        .with(|c| c.borrow().as_ref().map(|s| s.dpi))
        .unwrap_or(96);
    let face = lang.ui_font();
    let new_bold = create_font(20, dpi, true, face);
    let new_reg = create_font(13, dpi, false, face);
    let new_small = create_font(12, dpi, false, face);
    let new_small_bold = create_font(12, dpi, true, face);

    let (snapshot, old_fonts) = UI_STATE.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let Some(st) = borrow.as_mut() else {
            return (None, None);
        };
        st.lang = lang;
        let old = (st.font_bold, st.font_regular, st.font_small, st.font_small_bold);
        st.font_bold = new_bold;
        st.font_regular = new_reg;
        st.font_small = new_small;
        st.font_small_bold = new_small_bold;
        (Some(st.clone()), Some(old))
    });

    let Some(st) = snapshot else {
        DeleteObject(new_bold as _);
        DeleteObject(new_reg as _);
        DeleteObject(new_small as _);
        DeleteObject(new_small_bold as _);
        return;
    };

    let s = strings(lang);
    SetWindowTextW(st.hwnd, to_wide(s.window_title).as_ptr());
    SetWindowTextW(st.hdr_lbl, to_wide(s.header_title).as_ptr());
    SetWindowTextW(st.desc_lbl, to_wide(s.header_desc).as_ptr());
    SetWindowTextW(st.col_headers[0], to_wide(s.col_ext).as_ptr());
    SetWindowTextW(st.col_headers[1], to_wide(s.col_handler).as_ptr());
    SetWindowTextW(st.col_headers[2], to_wide(s.col_color).as_ptr());
    SetWindowTextW(st.col_headers[3], to_wide(s.col_ext).as_ptr());
    SetWindowTextW(st.col_headers[4], to_wide(s.col_handler).as_ptr());
    SetWindowTextW(st.col_headers[5], to_wide(s.col_color).as_ptr());
    SetWindowTextW(st.bg_lbl, to_wide(s.bg_label).as_ptr());
    populate_bg_combo(st.bg_combo, lang, st.bg_style);
    SetWindowTextW(st.note_lbl, to_wide(s.note).as_ptr());
    SetWindowTextW(st.status_lbl, to_wide(s.status_ready).as_ptr());

    set_font(st.hdr_lbl, new_bold);
    set_font(st.desc_lbl, new_small);
    set_font(st.note_lbl, new_small);
    set_font(st.status_lbl, new_small);
    for &h in &st.col_headers {
        set_font(h, new_small_bold);
    }
    for &ctrl in &[st.bg_lbl, st.bg_combo, st.lang_combo] {
        set_font(ctrl, new_reg);
    }

    for (row, fmt) in st.rows.iter().zip(FORMATS.iter()) {
        set_font(row.check, new_reg);
        set_font(row.handler_lbl, new_reg);
        refresh_row_visuals(row, fmt, lang);
    }

    // Repaint owner-drawn modern buttons with new localized text
    for &b in &[
        st.btn_all,
        st.btn_unassigned,
        st.btn_clr,
        st.btn_apply,
        st.btn_uninstall,
        st.btn_close,
        st.bg_color_btn,
    ] {
        InvalidateRect(b, ptr::null(), 1);
    }

    if let Some((ob, or, os, osb)) = old_fonts {
        if !ob.is_null() { DeleteObject(ob as _); }
        if !or.is_null() { DeleteObject(or as _); }
        if !os.is_null() { DeleteObject(os as _); }
        if !osb.is_null() { DeleteObject(osb as _); }
    }
}

unsafe fn draw_rounded_box(
    hdc: HDC,
    rc: RECT,
    fill_color: u32,
    border_color: u32,
    radius: i32,
) {
    let pen = CreatePen(PS_SOLID as i32, 1, border_color);
    let brush = CreateSolidBrush(fill_color);
    let old_pen = SelectObject(hdc, pen as _);
    let old_brush = SelectObject(hdc, brush as _);
    RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, radius, radius);
    SelectObject(hdc, old_pen);
    SelectObject(hdc, old_brush);
    DeleteObject(pen as _);
    DeleteObject(brush as _);
}

unsafe fn draw_modern_button(
    dis: &DRAWITEMSTRUCT,
    label: &str,
    primary: bool,
    theme: Theme,
    font: HFONT,
    dpi: u32,
) {
    let hdc = dis.hDC;
    let rc = dis.rcItem;
    let pressed = (dis.itemState & ODS_SELECTED) != 0;

    let parent_brush = CreateSolidBrush(theme.window_bg);
    FillRect(hdc, &rc, parent_brush);
    DeleteObject(parent_brush as _);

    let (fill, border, text_color) = if primary {
        let f = if pressed { theme.accent_pressed } else { theme.accent };
        (f, f, theme.accent_text)
    } else {
        let f = if pressed { theme.btn_pressed } else { theme.btn_bg };
        (f, theme.btn_border, theme.text_primary)
    };

    draw_rounded_box(hdc, rc, fill, border, sx(6, dpi));

    let mut text_rc = rc;
    SetBkMode(hdc, TRANSPARENT as i32);
    SetTextColor(hdc, text_color);
    let prev = SelectObject(hdc, font as _);
    let mut w = to_wide(label);
    DrawTextW(
        hdc,
        w.as_mut_ptr(),
        -1,
        &mut text_rc,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
    SelectObject(hdc, prev);
}

unsafe fn draw_color_button(
    dis: &DRAWITEMSTRUCT,
    color: Option<[u8; 3]>,
    label: &str,
    on_card: bool,
    theme: Theme,
    font: HFONT,
    dpi: u32,
) {
    let hdc = dis.hDC;
    let rc = dis.rcItem;
    let pressed = (dis.itemState & ODS_SELECTED) != 0;

    let outer_bg = CreateSolidBrush(if on_card { theme.card_bg } else { theme.window_bg });
    FillRect(hdc, &rc, outer_bg);
    DeleteObject(outer_bg as _);

    if let Some(c) = color {
        let fill = if pressed { theme.btn_pressed } else { theme.btn_bg };
        draw_rounded_box(hdc, rc, fill, theme.btn_border, sx(5, dpi));

        let pad = sx(4, dpi);
        let sw_w = sx(18, dpi);
        let swatch = RECT {
            left: rc.left + pad,
            top: rc.top + pad,
            right: rc.left + pad + sw_w,
            bottom: rc.bottom - pad,
        };
        draw_rounded_box(hdc, swatch, rgb_arr(c), theme.card_border, sx(3, dpi));

        let mut text_rc = RECT {
            left: swatch.right + sx(6, dpi),
            top: rc.top,
            right: rc.right - sx(4, dpi),
            bottom: rc.bottom,
        };
        SetBkMode(hdc, TRANSPARENT as i32);
        SetTextColor(hdc, theme.text_primary);
        let prev = SelectObject(hdc, font as _);
        let mut w = to_wide(label);
        DrawTextW(
            hdc,
            w.as_mut_ptr(),
            -1,
            &mut text_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        SelectObject(hdc, prev);
    } else {
        draw_rounded_box(hdc, rc, theme.swatch_disabled_bg, theme.swatch_disabled_bg, sx(5, dpi));
        let mut text_rc = rc;
        SetBkMode(hdc, TRANSPARENT as i32);
        SetTextColor(hdc, theme.text_muted);
        let prev = SelectObject(hdc, font as _);
        let mut w = to_wide(label);
        DrawTextW(
            hdc,
            w.as_mut_ptr(),
            -1,
            &mut text_rc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        SelectObject(hdc, prev);
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let lang = detect_lang();
            let s = strings(lang);
            let theme = Theme::for_system();
            let dpi = GetDpiForWindow(hwnd).max(96);
            let saved = registry::load_config();
            let hinst = GetModuleHandleW(ptr::null());
            let face = lang.ui_font();

            let font_bold = create_font(20, dpi, true, face);
            let font_reg = create_font(13, dpi, false, face);
            let font_small = create_font(12, dpi, false, face);
            let font_small_bold = create_font(12, dpi, true, face);
            let brush_window = CreateSolidBrush(theme.window_bg);
            let brush_card = CreateSolidBrush(theme.card_bg);

            let static_cls = to_wide("STATIC");
            let button_cls = to_wide("BUTTON");
            let combo_cls = to_wide("COMBOBOX");

            let hdr_lbl = CreateWindowExW(
                0,
                static_cls.as_ptr(),
                to_wide(s.header_title).as_ptr(),
                WS_CHILD | WS_VISIBLE,
                sx(22, dpi),
                sx(14, dpi),
                sx(280, dpi),
                sx(28, dpi),
                hwnd,
                ptr::null_mut(),
                hinst,
                ptr::null(),
            );
            set_font(hdr_lbl, font_bold);

            let bg_lbl = CreateWindowExW(
                0,
                static_cls.as_ptr(),
                to_wide(s.bg_label).as_ptr(),
                WS_CHILD | WS_VISIBLE,
                sx(356, dpi),
                sx(20, dpi),
                sx(68, dpi),
                sx(20, dpi),
                hwnd,
                ptr::null_mut(),
                hinst,
                ptr::null(),
            );
            set_font(bg_lbl, font_reg);

            let bg_combo = CreateWindowExW(
                0,
                combo_cls.as_ptr(),
                ptr::null(),
                WS_CHILD
                    | WS_VISIBLE
                    | WS_TABSTOP
                    | WS_VSCROLL
                    | (CBS_DROPDOWNLIST | CBS_HASSTRINGS) as u32,
                sx(426, dpi),
                sx(16, dpi),
                sx(156, dpi),
                sx(180, dpi),
                hwnd,
                ID_COMBO_BG as _,
                hinst,
                ptr::null(),
            );
            set_font(bg_combo, font_reg);
            populate_bg_combo(bg_combo, lang, saved.background_style);

            let bg_color_btn = CreateWindowExW(
                0,
                button_cls.as_ptr(),
                ptr::null(),
                WS_CHILD | WS_TABSTOP | BS_OWNERDRAW as u32,
                sx(590, dpi),
                sx(16, dpi),
                sx(96, dpi),
                sx(24, dpi),
                hwnd,
                ID_BTN_BG_COLOR as _,
                hinst,
                ptr::null(),
            );
            ShowWindow(
                bg_color_btn,
                if saved.background_style == 4 { SW_SHOW } else { SW_HIDE },
            );

            let lang_combo = CreateWindowExW(
                0,
                combo_cls.as_ptr(),
                ptr::null(),
                WS_CHILD
                    | WS_VISIBLE
                    | WS_TABSTOP
                    | WS_VSCROLL
                    | (CBS_DROPDOWNLIST | CBS_HASSTRINGS) as u32,
                sx(726, dpi),
                sx(16, dpi),
                sx(142, dpi),
                sx(180, dpi),
                hwnd,
                ID_COMBO_LANG as _,
                hinst,
                ptr::null(),
            );
            set_font(lang_combo, font_reg);
            for l in ALL_LANGS {
                let w = to_wide(l.display_name());
                SendMessageW(lang_combo, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
            }
            SendMessageW(lang_combo, CB_SETCURSEL, lang.index(), 0);

            let desc_lbl = CreateWindowExW(
                0,
                static_cls.as_ptr(),
                to_wide(s.header_desc).as_ptr(),
                WS_CHILD | WS_VISIBLE,
                sx(22, dpi),
                sx(48, dpi),
                sx(844, dpi),
                sx(20, dpi),
                hwnd,
                ptr::null_mut(),
                hinst,
                ptr::null(),
            );
            set_font(desc_lbl, font_small);

            // Column headers inside card
            let mk_hdr = |text: &str, x: i32, w: i32| {
                let h = CreateWindowExW(
                    0,
                    static_cls.as_ptr(),
                    to_wide(text).as_ptr(),
                    WS_CHILD | WS_VISIBLE,
                    sx(x, dpi),
                    sx(CARD_Y + 12, dpi),
                    sx(w, dpi),
                    sx(18, dpi),
                    hwnd,
                    ptr::null_mut(),
                    hinst,
                    ptr::null(),
                );
                set_font(h, font_small_bold);
                h
            };
            let col_headers = [
                mk_hdr(s.col_ext, CARD_X + 18, 86),
                mk_hdr(s.col_handler, CARD_X + 114, 168),
                mk_hdr(s.col_color, CARD_X + 290, 108),
                mk_hdr(s.col_ext, CARD_X + 442, 86),
                mk_hdr(s.col_handler, CARD_X + 538, 168),
                mk_hdr(s.col_color, CARD_X + 714, 108),
            ];

            let rows_per_col = (FORMATS.len() + 1) / 2;
            let mut rows = Vec::with_capacity(FORMATS.len());
            for (idx, fmt) in FORMATS.iter().enumerate() {
                let col = idx / rows_per_col;
                let r = idx % rows_per_col;
                let base_x = CARD_X + 16 + (col as i32) * 424;
                let y = CARD_Y + 42 + (r as i32) * 28;

                let detected = registry::detect_current_handler(fmt.ext);
                let key = fmt.ext.trim_start_matches('.');
                let color = saved.colors.get(key).copied().unwrap_or(fmt.default_color);

                let check = CreateWindowExW(
                    0,
                    button_cls.as_ptr(),
                    to_wide(fmt.ext).as_ptr(),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
                    sx(base_x, dpi),
                    sx(y + 2, dpi),
                    sx(88, dpi),
                    sx(20, dpi),
                    hwnd,
                    (ID_CHECK_BASE + idx) as _,
                    hinst,
                    ptr::null(),
                );
                set_font(check, font_reg);

                let init_checked = match detected {
                    DetectedHandler::CadThumb => true,
                    DetectedHandler::None => fmt.recommended,
                    DetectedHandler::Other(_) => false,
                };
                if init_checked {
                    SendMessageW(check, BM_SETCHECK, BST_CHECKED, 0);
                }

                let handler_lbl = CreateWindowExW(
                    0,
                    static_cls.as_ptr(),
                    to_wide(&format_handler_name(&detected, lang)).as_ptr(),
                    WS_CHILD | WS_VISIBLE,
                    sx(base_x + 98, dpi),
                    sx(y + 3, dpi),
                    sx(170, dpi),
                    sx(20, dpi),
                    hwnd,
                    ptr::null_mut(),
                    hinst,
                    ptr::null(),
                );
                set_font(handler_lbl, font_reg);

                let color_btn = CreateWindowExW(
                    0,
                    button_cls.as_ptr(),
                    ptr::null(),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
                    sx(base_x + 274, dpi),
                    sx(y, dpi),
                    sx(112, dpi),
                    sx(24, dpi),
                    hwnd,
                    (ID_COLOR_BASE + idx) as _,
                    hinst,
                    ptr::null(),
                );

                let row_ctrl = RowControls {
                    check,
                    handler_lbl,
                    color_btn,
                    detected,
                    color,
                };
                refresh_row_visuals(&row_ctrl, fmt, lang);
                rows.push(row_ctrl);
            }

            let mk_owner_btn = |x: i32, y: i32, w: i32, h: i32, id: usize| {
                CreateWindowExW(
                    0,
                    button_cls.as_ptr(),
                    ptr::null(),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
                    sx(x, dpi),
                    sx(y, dpi),
                    sx(w, dpi),
                    sx(h, dpi),
                    hwnd,
                    id as _,
                    hinst,
                    ptr::null(),
                )
            };

            let util_y = CARD_Y + CARD_H + 14;
            let btn_all = mk_owner_btn(20, util_y, 120, 28, ID_BTN_ALL);
            let btn_unassigned = mk_owner_btn(148, util_y, 144, 28, ID_BTN_UNASSIGNED);
            let btn_clr = mk_owner_btn(300, util_y, 120, 28, ID_BTN_CLR);

            let note_lbl = CreateWindowExW(
                0,
                static_cls.as_ptr(),
                to_wide(s.note).as_ptr(),
                WS_CHILD | WS_VISIBLE,
                sx(22, dpi),
                sx(util_y + 38, dpi),
                sx(844, dpi),
                sx(18, dpi),
                hwnd,
                ptr::null_mut(),
                hinst,
                ptr::null(),
            );
            set_font(note_lbl, font_small);

            let status_lbl = CreateWindowExW(
                0,
                static_cls.as_ptr(),
                to_wide(s.status_ready).as_ptr(),
                WS_CHILD | WS_VISIBLE,
                sx(22, dpi),
                sx(util_y + 60, dpi),
                sx(420, dpi),
                sx(20, dpi),
                hwnd,
                ptr::null_mut(),
                hinst,
                ptr::null(),
            );
            set_font(status_lbl, font_small);

            let action_y = util_y + 58;
            let btn_apply = mk_owner_btn(468, action_y, 172, 34, ID_BTN_APPLY);
            let btn_uninstall = mk_owner_btn(648, action_y, 126, 34, ID_BTN_UNINSTALL);
            let btn_close = mk_owner_btn(782, action_y, 86, 34, ID_BTN_CLOSE);

            UI_STATE.with(|cell| {
                *cell.borrow_mut() = Some(UiState {
                    lang,
                    dpi,
                    theme,
                    brush_window,
                    brush_card,
                    hwnd,
                    hdr_lbl,
                    desc_lbl,
                    col_headers,
                    bg_lbl,
                    bg_combo,
                    bg_color_btn,
                    bg_style: saved.background_style,
                    bg_color: saved.background_color,
                    note_lbl,
                    status_lbl,
                    lang_combo,
                    btn_all,
                    btn_unassigned,
                    btn_clr,
                    btn_apply,
                    btn_uninstall,
                    btn_close,
                    rows,
                    custom_colors: [0x00FFFFFF; 16],
                    font_regular: font_reg,
                    font_bold,
                    font_small,
                    font_small_bold,
                });
            });
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            UI_STATE.with(|cell| {
                let Ok(borrow) = cell.try_borrow() else { return };
                let Some(st) = borrow.as_ref() else { return };
                let dpi = st.dpi;
                let t = st.theme;

                // Main rounded card surface
                let card_rc = RECT {
                    left: sx(CARD_X, dpi),
                    top: sx(CARD_Y, dpi),
                    right: sx(CARD_X + CARD_W, dpi),
                    bottom: sx(CARD_Y + CARD_H, dpi),
                };
                draw_rounded_box(hdc, card_rc, t.card_bg, t.card_border, sx(8, dpi));

                // Subtle 1px header underline & vertical column divider
                let pen = CreatePen(PS_SOLID as i32, 1, t.divider);
                let old = SelectObject(hdc, pen as _);
                let line_y = sx(CARD_Y + 36, dpi);
                MoveToEx(hdc, sx(CARD_X + 12, dpi), line_y, ptr::null_mut());
                LineTo(hdc, sx(CARD_X + CARD_W - 12, dpi), line_y);

                let mid_x = sx(CARD_X + CARD_W / 2, dpi);
                MoveToEx(hdc, mid_x, sx(CARD_Y + 12, dpi), ptr::null_mut());
                LineTo(hdc, mid_x, sx(CARD_Y + CARD_H - 12, dpi));

                SelectObject(hdc, old);
                DeleteObject(pen as _);
            });
            EndPaint(hwnd, &ps);
            0
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            let hdc = wparam as HDC;
            let ctrl = lparam as HWND;
            let mut result: LRESULT = 0;
            UI_STATE.with(|cell| {
                let Ok(borrow) = cell.try_borrow() else { return };
                let Some(st) = borrow.as_ref() else { return };
                let t = st.theme;

                let is_on_card = st.col_headers.contains(&ctrl)
                    || st.rows.iter().any(|r| r.check == ctrl || r.handler_lbl == ctrl);

                let text_col = if ctrl == st.desc_lbl || ctrl == st.note_lbl || ctrl == st.status_lbl
                {
                    t.text_secondary
                } else if st.col_headers.contains(&ctrl) {
                    t.text_secondary
                } else {
                    t.text_primary
                };
                SetTextColor(hdc, text_col);
                if is_on_card {
                    SetBkColor(hdc, t.card_bg);
                    result = st.brush_card as LRESULT;
                } else {
                    SetBkColor(hdc, t.window_bg);
                    result = st.brush_window as LRESULT;
                }
            });
            if result != 0 {
                result
            } else {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        WM_DRAWITEM => {
            let dis = &*(lparam as *const DRAWITEMSTRUCT);
            let id = dis.CtlID as usize;
            UI_STATE.with(|cell| {
                let Ok(borrow) = cell.try_borrow() else { return };
                let Some(st) = borrow.as_ref() else { return };
                let s = strings(st.lang);
                match id {
                    ID_BTN_BG_COLOR => {
                        let hex = format!(
                            "#{:02X}{:02X}{:02X}",
                            st.bg_color[0], st.bg_color[1], st.bg_color[2]
                        );
                        draw_color_button(
                            dis,
                            Some(st.bg_color),
                            &hex,
                            false,
                            st.theme,
                            st.font_regular,
                            st.dpi,
                        );
                    }
                    ID_BTN_ALL => draw_modern_button(
                        dis,
                        s.select_all,
                        false,
                        st.theme,
                        st.font_small,
                        st.dpi,
                    ),
                    ID_BTN_UNASSIGNED => draw_modern_button(
                        dis,
                        s.select_unassigned,
                        false,
                        st.theme,
                        st.font_small,
                        st.dpi,
                    ),
                    ID_BTN_CLR => draw_modern_button(
                        dis,
                        s.clear_all,
                        false,
                        st.theme,
                        st.font_small,
                        st.dpi,
                    ),
                    ID_BTN_APPLY => draw_modern_button(
                        dis,
                        s.apply_btn,
                        true,
                        st.theme,
                        st.font_small_bold,
                        st.dpi,
                    ),
                    ID_BTN_UNINSTALL => draw_modern_button(
                        dis,
                        s.uninstall_btn,
                        false,
                        st.theme,
                        st.font_small,
                        st.dpi,
                    ),
                    ID_BTN_CLOSE => draw_modern_button(
                        dis,
                        s.close_btn,
                        false,
                        st.theme,
                        st.font_small,
                        st.dpi,
                    ),
                    _ if id >= ID_COLOR_BASE && id < ID_COLOR_BASE + st.rows.len() => {
                        let idx = id - ID_COLOR_BASE;
                        let row = &st.rows[idx];
                        let fmt = &FORMATS[idx];
                        let checked =
                            SendMessageW(row.check, BM_GETCHECK, 0, 0) as usize == BST_CHECKED;
                        if !checked {
                            draw_color_button(
                                dis,
                                None,
                                "---",
                                true,
                                st.theme,
                                st.font_small,
                                st.dpi,
                            );
                        } else if fmt.color_mode == ColorMode::EmbeddedOnly {
                            draw_color_button(
                                dis,
                                None,
                                s.color_embedded,
                                true,
                                st.theme,
                                st.font_small,
                                st.dpi,
                            );
                        } else {
                            let hex = format!(
                                "#{:02X}{:02X}{:02X}",
                                row.color[0], row.color[1], row.color[2]
                            );
                            draw_color_button(
                                dis,
                                Some(row.color),
                                &hex,
                                true,
                                st.theme,
                                st.font_small,
                                st.dpi,
                            );
                        }
                    }
                    _ => {}
                }
            });
            1
        }
        WM_COMMAND => {
            let id = wparam & 0xFFFF;
            let code = (wparam >> 16) & 0xFFFF;

            let Some(st) = UI_STATE.with(|cell| cell.borrow().clone()) else {
                return 0;
            };

            if id == ID_COMBO_LANG && code == CBN_SELCHANGE as usize {
                let sel = SendMessageW(st.lang_combo, CB_GETCURSEL, 0, 0);
                if sel >= 0 {
                    apply_language_reentrant_safe(Lang::from_index(sel as usize));
                }
                return 0;
            }
            if id == ID_COMBO_BG && code == CBN_SELCHANGE as usize {
                let sel = SendMessageW(st.bg_combo, CB_GETCURSEL, 0, 0);
                if sel >= 0 {
                    let new_style = sel as u32;
                    UI_STATE.with(|cell| {
                        if let Some(s_mut) = cell.borrow_mut().as_mut() {
                            s_mut.bg_style = new_style;
                        }
                    });
                    ShowWindow(
                        st.bg_color_btn,
                        if new_style == 4 { SW_SHOW } else { SW_HIDE },
                    );
                    InvalidateRect(st.bg_color_btn, ptr::null(), 1);
                }
                return 0;
            }
            if id == ID_BTN_BG_COLOR {
                let mut custom = st.custom_colors;
                if let Some(rgb) = pick_color(hwnd, st.bg_color, &mut custom) {
                    UI_STATE.with(|cell| {
                        if let Some(s_mut) = cell.borrow_mut().as_mut() {
                            s_mut.bg_color = rgb;
                            s_mut.custom_colors = custom;
                        }
                    });
                    InvalidateRect(st.bg_color_btn, ptr::null(), 1);
                }
                return 0;
            }
            if id >= ID_CHECK_BASE && id < ID_CHECK_BASE + st.rows.len() {
                let idx = id - ID_CHECK_BASE;
                refresh_row_visuals(&st.rows[idx], &FORMATS[idx], st.lang);
                return 0;
            }
            if id >= ID_COLOR_BASE && id < ID_COLOR_BASE + st.rows.len() {
                let idx = id - ID_COLOR_BASE;
                let mut custom = st.custom_colors;
                if let Some(rgb) = pick_color(hwnd, st.rows[idx].color, &mut custom) {
                    UI_STATE.with(|cell| {
                        if let Some(s_mut) = cell.borrow_mut().as_mut() {
                            s_mut.rows[idx].color = rgb;
                            s_mut.custom_colors = custom;
                        }
                    });
                    InvalidateRect(st.rows[idx].color_btn, ptr::null(), 1);
                }
                return 0;
            }

            let s = strings(st.lang);
            match id {
                ID_BTN_ALL => {
                    for (row, fmt) in st.rows.iter().zip(FORMATS.iter()) {
                        SendMessageW(row.check, BM_SETCHECK, BST_CHECKED, 0);
                        refresh_row_visuals(row, fmt, st.lang);
                    }
                }
                ID_BTN_UNASSIGNED => {
                    for (row, fmt) in st.rows.iter().zip(FORMATS.iter()) {
                        let should_check = matches!(
                            row.detected,
                            DetectedHandler::CadThumb | DetectedHandler::None
                        ) && fmt.recommended;
                        SendMessageW(
                            row.check,
                            BM_SETCHECK,
                            if should_check { BST_CHECKED } else { BST_UNCHECKED },
                            0,
                        );
                        refresh_row_visuals(row, fmt, st.lang);
                    }
                }
                ID_BTN_CLR => {
                    for (row, fmt) in st.rows.iter().zip(FORMATS.iter()) {
                        SendMessageW(row.check, BM_SETCHECK, BST_UNCHECKED, 0);
                        refresh_row_visuals(row, fmt, st.lang);
                    }
                }
                ID_BTN_APPLY => {
                    let dll = registry::find_source_dll();
                    if dll.is_none() && !registry::has_embedded_dll() {
                        MessageBoxW(
                            hwnd,
                            to_wide(s.dll_missing).as_ptr(),
                            to_wide(s.err_title).as_ptr(),
                            MB_OK | MB_ICONERROR,
                        );
                        return 0;
                    }
                    let mut selected = Vec::new();
                    let mut colors = HashMap::new();
                    for (row, fmt) in st.rows.iter().zip(FORMATS.iter()) {
                        if SendMessageW(row.check, BM_GETCHECK, 0, 0) as usize == BST_CHECKED {
                            selected.push(fmt.ext);
                        }
                        if fmt.color_mode == ColorMode::RenderColor {
                            colors.insert(fmt.ext.trim_start_matches('.').to_string(), row.color);
                        }
                    }
                    match registry::apply_settings(
                        &selected,
                        dll.as_deref(),
                        st.bg_style,
                        st.bg_color,
                        &colors,
                    ) {
                        Ok(_) => {
                            let updated: Vec<DetectedHandler> = FORMATS
                                .iter()
                                .map(|f| registry::detect_current_handler(f.ext))
                                .collect();
                            UI_STATE.with(|cell| {
                                if let Some(s_mut) = cell.borrow_mut().as_mut() {
                                    for (row, det) in s_mut.rows.iter_mut().zip(updated.iter()) {
                                        row.detected = det.clone();
                                    }
                                }
                            });
                            for ((row, det), fmt) in
                                st.rows.iter().zip(updated.iter()).zip(FORMATS.iter())
                            {
                                let mut r = row.clone();
                                r.detected = det.clone();
                                refresh_row_visuals(&r, fmt, st.lang);
                            }
                            SetWindowTextW(st.status_lbl, to_wide(s.status_applied).as_ptr());
                            MessageBoxW(
                                hwnd,
                                to_wide(s.status_applied).as_ptr(),
                                to_wide(s.ok_title).as_ptr(),
                                MB_OK | MB_ICONINFORMATION,
                            );
                        }
                        Err(err) => {
                            MessageBoxW(
                                hwnd,
                                to_wide(&err).as_ptr(),
                                to_wide(s.err_title).as_ptr(),
                                MB_OK | MB_ICONERROR,
                            );
                        }
                    }
                }
                ID_BTN_UNINSTALL => match registry::uninstall() {
                    Ok(()) => {
                        let updated: Vec<DetectedHandler> = FORMATS
                            .iter()
                            .map(|f| registry::detect_current_handler(f.ext))
                            .collect();
                        UI_STATE.with(|cell| {
                            if let Some(s_mut) = cell.borrow_mut().as_mut() {
                                for (row, det) in s_mut.rows.iter_mut().zip(updated.iter()) {
                                    row.detected = det.clone();
                                }
                            }
                        });
                        for ((row, det), fmt) in
                            st.rows.iter().zip(updated.iter()).zip(FORMATS.iter())
                        {
                            let mut r = row.clone();
                            r.detected = det.clone();
                            SendMessageW(r.check, BM_SETCHECK, BST_UNCHECKED, 0);
                            refresh_row_visuals(&r, fmt, st.lang);
                        }
                        SetWindowTextW(st.status_lbl, to_wide(s.status_uninstalled).as_ptr());
                        MessageBoxW(
                            hwnd,
                            to_wide(s.status_uninstalled).as_ptr(),
                            to_wide(s.ok_title).as_ptr(),
                            MB_OK | MB_ICONINFORMATION,
                        );
                    }
                    Err(err) => {
                        MessageBoxW(
                            hwnd,
                            to_wide(&err).as_ptr(),
                            to_wide(s.err_title).as_ptr(),
                            MB_OK | MB_ICONERROR,
                        );
                    }
                },
                ID_BTN_CLOSE => {
                    DestroyWindow(hwnd);
                }
                _ => {}
            }
            0
        }
        WM_DESTROY => {
            UI_STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().take() {
                    if !st.brush_window.is_null() { DeleteObject(st.brush_window as _); }
                    if !st.brush_card.is_null() { DeleteObject(st.brush_card as _); }
                    if !st.font_regular.is_null() { DeleteObject(st.font_regular as _); }
                    if !st.font_bold.is_null() { DeleteObject(st.font_bold as _); }
                    if !st.font_small.is_null() { DeleteObject(st.font_small as _); }
                    if !st.font_small_bold.is_null() { DeleteObject(st.font_small_bold as _); }
                }
            });
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
