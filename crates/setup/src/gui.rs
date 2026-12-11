use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr;

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateFontW, CreateSolidBrush, DeleteObject, DrawTextW, FillRect, FrameRect, GetStockObject,
    InvalidateRect, SetBkMode, SetTextColor, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS,
    COLOR_BTNFACE, DEFAULT_CHARSET, DEFAULT_GUI_FONT, DT_CENTER, DT_LEFT, DT_SINGLELINE,
    DT_VCENTER, FF_DONTCARE, HFONT, OUT_DEFAULT_PRECIS, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::DRAWITEMSTRUCT;
use windows_sys::Win32::UI::Controls::Dialogs::{
    ChooseColorW, CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    LoadCursorW, MessageBoxW, PostQuitMessage, RegisterClassW, SendMessageW, SetWindowTextW,
    ShowWindow, TranslateMessage, BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON,
    BS_OWNERDRAW, BS_PUSHBUTTON, CBS_DROPDOWNLIST, CBS_HASSTRINGS, CB_ADDSTRING, CB_GETCURSEL,
    CB_RESETCONTENT, CB_SETCURSEL, CBN_SELCHANGE, CW_USEDEFAULT, IDC_ARROW, MB_ICONERROR,
    MB_ICONINFORMATION, MB_OK, MSG, SW_HIDE, SW_SHOW, WM_COMMAND, WM_CREATE, WM_DESTROY,
    WM_DRAWITEM, WM_SETFONT, WNDCLASSW, WS_CAPTION, WS_CHILD, WS_MINIMIZEBOX, WS_SYSMENU,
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

struct RowControls {
    check: HWND,
    handler_lbl: HWND,
    color_btn: HWND,
    detected: DetectedHandler,
    color: [u8; 3],
}

struct UiState {
    lang: Lang,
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
    font_small_bold: HFONT,
}

thread_local! {
    static UI_STATE: RefCell<Option<UiState>> = const { RefCell::new(None) };
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

#[inline]
fn rgb_to_colorref(c: [u8; 3]) -> u32 {
    (c[0] as u32) | ((c[1] as u32) << 8) | ((c[2] as u32) << 16)
}

#[inline]
fn colorref_to_rgb(cr: u32) -> [u8; 3] {
    [(cr & 0xFF) as u8, ((cr >> 8) & 0xFF) as u8, ((cr >> 16) & 0xFF) as u8]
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
    let hinstance: HINSTANCE = unsafe { GetModuleHandleW(ptr::null()) };
    let class_name = to_wide("CADThumbSetupClass");

    let wc = WNDCLASSW {
        style: 0,
        lpfnWndProc: Some(wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: ptr::null_mut(),
        hCursor: unsafe { LoadCursorW(ptr::null_mut(), IDC_ARROW) },
        hbrBackground: (COLOR_BTNFACE + 1) as _,
        lpszMenuName: ptr::null(),
        lpszClassName: class_name.as_ptr(),
    };

    unsafe {
        RegisterClassW(&wc);
        let title = to_wide(s.window_title);
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            880,
            585,
            ptr::null_mut(),
            ptr::null_mut(),
            hinstance,
            ptr::null(),
        );
        if hwnd.is_null() {
            return;
        }
        ShowWindow(hwnd, SW_SHOW);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

unsafe fn create_font(height: i32, bold: bool, face: &str) -> HFONT {
    let mut lf_face = [0u16; 32];
    for (i, ch) in face.encode_utf16().take(31).enumerate() {
        lf_face[i] = ch;
    }
    let f = CreateFontW(
        height,
        0,
        0,
        0,
        if bold { 700 } else { 400 },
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
    cc.rgbResult = rgb_to_colorref(current);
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

unsafe fn apply_language(st: &mut UiState, lang: Lang) {
    st.lang = lang;
    let s = strings(lang);
    let face = lang.ui_font();
    let new_bold = create_font(-20, true, face);
    let new_reg = create_font(-14, false, face);
    let new_small_bold = create_font(-13, true, face);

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
    SetWindowTextW(st.btn_all, to_wide(s.select_all).as_ptr());
    SetWindowTextW(st.btn_unassigned, to_wide(s.select_unassigned).as_ptr());
    SetWindowTextW(st.btn_clr, to_wide(s.clear_all).as_ptr());
    SetWindowTextW(st.btn_apply, to_wide(s.apply_btn).as_ptr());
    SetWindowTextW(st.btn_uninstall, to_wide(s.uninstall_btn).as_ptr());
    SetWindowTextW(st.btn_close, to_wide(s.close_btn).as_ptr());

    set_font(st.hdr_lbl, new_bold);
    for &h in &st.col_headers {
        set_font(h, new_small_bold);
    }
    for &ctrl in &[
        st.desc_lbl,
        st.bg_lbl,
        st.bg_combo,
        st.bg_color_btn,
        st.note_lbl,
        st.status_lbl,
        st.lang_combo,
        st.btn_all,
        st.btn_unassigned,
        st.btn_clr,
        st.btn_apply,
        st.btn_uninstall,
        st.btn_close,
    ] {
        set_font(ctrl, new_reg);
    }

    for (row, fmt) in st.rows.iter().zip(FORMATS.iter()) {
        set_font(row.check, new_reg);
        set_font(row.handler_lbl, new_reg);
        set_font(row.color_btn, new_reg);
        refresh_row_visuals(row, fmt, lang);
    }

    if !st.font_bold.is_null() {
        DeleteObject(st.font_bold as _);
    }
    if !st.font_regular.is_null() {
        DeleteObject(st.font_regular as _);
    }
    if !st.font_small_bold.is_null() {
        DeleteObject(st.font_small_bold as _);
    }
    st.font_bold = new_bold;
    st.font_regular = new_reg;
    st.font_small_bold = new_small_bold;
    InvalidateRect(st.bg_color_btn, ptr::null(), 1);
}

unsafe fn draw_color_button(dis: &DRAWITEMSTRUCT, color: Option<[u8; 3]>, label: &str, font: HFONT) {
    let hdc = dis.hDC;
    let rc = dis.rcItem;

    // Background
    let bg_brush = CreateSolidBrush(0x00FFFFFF);
    let border_brush = CreateSolidBrush(0x00B8B8B8);
    let disabled_bg = CreateSolidBrush(0x00F0F0F0);

    if let Some(rgb) = color {
        FillRect(hdc, &rc, bg_brush);
        FrameRect(hdc, &rc, border_brush);

        // Swatch box on left
        let swatch = RECT {
            left: rc.left + 4,
            top: rc.top + 3,
            right: rc.left + 22,
            bottom: rc.bottom - 3,
        };
        let swatch_brush = CreateSolidBrush(rgb_to_colorref(rgb));
        FillRect(hdc, &swatch, swatch_brush);
        FrameRect(hdc, &swatch, border_brush);
        DeleteObject(swatch_brush as _);

        let mut text_rc = RECT {
            left: rc.left + 28,
            top: rc.top,
            right: rc.right - 4,
            bottom: rc.bottom,
        };
        SetBkMode(hdc, TRANSPARENT as i32);
        SetTextColor(hdc, 0x00222222);
        let prev = windows_sys::Win32::Graphics::Gdi::SelectObject(hdc, font as _);
        let mut w = to_wide(label);
        DrawTextW(
            hdc,
            w.as_mut_ptr(),
            -1,
            &mut text_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        windows_sys::Win32::Graphics::Gdi::SelectObject(hdc, prev);
    } else {
        FillRect(hdc, &rc, disabled_bg);
        let mut text_rc = rc;
        SetBkMode(hdc, TRANSPARENT as i32);
        SetTextColor(hdc, 0x00777777);
        let prev = windows_sys::Win32::Graphics::Gdi::SelectObject(hdc, font as _);
        let mut w = to_wide(label);
        DrawTextW(
            hdc,
            w.as_mut_ptr(),
            -1,
            &mut text_rc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        windows_sys::Win32::Graphics::Gdi::SelectObject(hdc, prev);
    }

    DeleteObject(bg_brush as _);
    DeleteObject(border_brush as _);
    DeleteObject(disabled_bg as _);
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
            let saved = registry::load_config();
            let hinst = GetModuleHandleW(ptr::null());
            let face = lang.ui_font();
            let font_bold = create_font(-20, true, face);
            let font_reg = create_font(-14, false, face);
            let font_small_bold = create_font(-13, true, face);

            let static_cls = to_wide("STATIC");
            let button_cls = to_wide("BUTTON");
            let combo_cls = to_wide("COMBOBOX");

            let hdr_lbl = CreateWindowExW(
                0,
                static_cls.as_ptr(),
                to_wide(s.header_title).as_ptr(),
                WS_CHILD | WS_VISIBLE,
                20,
                14,
                320,
                28,
                hwnd,
                ptr::null_mut(),
                hinst,
                ptr::null(),
            );
            set_font(hdr_lbl, font_bold);

            // Background style selector (top-middle)
            let bg_lbl = CreateWindowExW(
                0,
                static_cls.as_ptr(),
                to_wide(s.bg_label).as_ptr(),
                WS_CHILD | WS_VISIBLE,
                345,
                20,
                75,
                22,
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
                422,
                16,
                160,
                180,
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
                588,
                16,
                96,
                24,
                hwnd,
                ID_BTN_BG_COLOR as _,
                hinst,
                ptr::null(),
            );
            set_font(bg_color_btn, font_reg);
            ShowWindow(
                bg_color_btn,
                if saved.background_style == 4 { SW_SHOW } else { SW_HIDE },
            );

            // Language selector (top-right)
            let lang_combo = CreateWindowExW(
                0,
                combo_cls.as_ptr(),
                ptr::null(),
                WS_CHILD
                    | WS_VISIBLE
                    | WS_TABSTOP
                    | WS_VSCROLL
                    | (CBS_DROPDOWNLIST | CBS_HASSTRINGS) as u32,
                706,
                16,
                142,
                180,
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
                20,
                46,
                828,
                22,
                hwnd,
                ptr::null_mut(),
                hinst,
                ptr::null(),
            );
            set_font(desc_lbl, font_reg);

            // Column headers (2-column table: Left 11 rows, Right 11 rows)
            let mk_hdr = |text: &str, x: i32, w: i32| {
                let h = CreateWindowExW(
                    0,
                    static_cls.as_ptr(),
                    to_wide(text).as_ptr(),
                    WS_CHILD | WS_VISIBLE,
                    x,
                    76,
                    w,
                    20,
                    hwnd,
                    ptr::null_mut(),
                    hinst,
                    ptr::null(),
                );
                set_font(h, font_small_bold);
                h
            };
            let col_headers = [
                mk_hdr(s.col_ext, 24, 92),
                mk_hdr(s.col_handler, 120, 175),
                mk_hdr(s.col_color, 300, 110),
                mk_hdr(s.col_ext, 444, 92),
                mk_hdr(s.col_handler, 540, 175),
                mk_hdr(s.col_color, 720, 110),
            ];

            let rows_per_col = (FORMATS.len() + 1) / 2;
            let mut rows = Vec::with_capacity(FORMATS.len());
            for (idx, fmt) in FORMATS.iter().enumerate() {
                let col = idx / rows_per_col;
                let r = idx % rows_per_col;
                let base_x = 20 + (col as i32) * 420;
                let y = 100 + (r as i32) * 27;

                let detected = registry::detect_current_handler(fmt.ext);
                let key = fmt.ext.trim_start_matches('.');
                let color = saved
                    .colors
                    .get(key)
                    .copied()
                    .unwrap_or(fmt.default_color);

                let check = CreateWindowExW(
                    0,
                    button_cls.as_ptr(),
                    to_wide(fmt.ext).as_ptr(),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
                    base_x,
                    y + 2,
                    92,
                    20,
                    hwnd,
                    (ID_CHECK_BASE + idx) as _,
                    hinst,
                    ptr::null(),
                );
                set_font(check, font_reg);

                // Default check: ON if already CADThumb, or unassigned + recommended;
                // OFF if another app (F3D, Bambu Studio, etc.) already owns it.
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
                    base_x + 100,
                    y + 3,
                    174,
                    20,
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
                    base_x + 280,
                    y,
                    112,
                    23,
                    hwnd,
                    (ID_COLOR_BASE + idx) as _,
                    hinst,
                    ptr::null(),
                );
                set_font(color_btn, font_reg);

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

            let btn_y = 100 + (rows_per_col as i32) * 27 + 12;
            let mk_btn = |text: &str, x: i32, y: i32, w: i32, h: i32, id: usize, def: bool| {
                let style = WS_CHILD
                    | WS_VISIBLE
                    | WS_TABSTOP
                    | if def {
                        BS_DEFPUSHBUTTON as u32
                    } else {
                        BS_PUSHBUTTON as u32
                    };
                let b = CreateWindowExW(
                    0,
                    button_cls.as_ptr(),
                    to_wide(text).as_ptr(),
                    style,
                    x,
                    y,
                    w,
                    h,
                    hwnd,
                    id as _,
                    hinst,
                    ptr::null(),
                );
                set_font(b, font_reg);
                b
            };

            let btn_all = mk_btn(s.select_all, 20, btn_y, 130, 28, ID_BTN_ALL, false);
            let btn_unassigned =
                mk_btn(s.select_unassigned, 158, btn_y, 150, 28, ID_BTN_UNASSIGNED, false);
            let btn_clr = mk_btn(s.clear_all, 316, btn_y, 130, 28, ID_BTN_CLR, false);

            let note_lbl = CreateWindowExW(
                0,
                static_cls.as_ptr(),
                to_wide(s.note).as_ptr(),
                WS_CHILD | WS_VISIBLE,
                20,
                btn_y + 36,
                828,
                22,
                hwnd,
                ptr::null_mut(),
                hinst,
                ptr::null(),
            );
            set_font(note_lbl, font_reg);

            let status_lbl = CreateWindowExW(
                0,
                static_cls.as_ptr(),
                to_wide(s.status_ready).as_ptr(),
                WS_CHILD | WS_VISIBLE,
                20,
                btn_y + 62,
                828,
                22,
                hwnd,
                ptr::null_mut(),
                hinst,
                ptr::null(),
            );
            set_font(status_lbl, font_reg);

            let action_y = btn_y + 92;
            let btn_apply = mk_btn(s.apply_btn, 20, action_y, 200, 34, ID_BTN_APPLY, true);
            let btn_uninstall =
                mk_btn(s.uninstall_btn, 230, action_y, 180, 34, ID_BTN_UNINSTALL, false);
            let btn_close = mk_btn(s.close_btn, 738, action_y, 110, 34, ID_BTN_CLOSE, false);

            UI_STATE.with(|cell| {
                *cell.borrow_mut() = Some(UiState {
                    lang,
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
                    font_small_bold,
                });
            });
            0
        }
        WM_DRAWITEM => {
            let dis = &*(lparam as *const DRAWITEMSTRUCT);
            let id = dis.CtlID as usize;
            UI_STATE.with(|cell| {
                let borrow = cell.borrow();
                let Some(st) = borrow.as_ref() else {
                    return;
                };
                if id == ID_BTN_BG_COLOR {
                    let hex = format!(
                        "#{:02X}{:02X}{:02X}",
                        st.bg_color[0], st.bg_color[1], st.bg_color[2]
                    );
                    draw_color_button(dis, Some(st.bg_color), &hex, st.font_regular);
                } else if id >= ID_COLOR_BASE && id < ID_COLOR_BASE + st.rows.len() {
                    let idx = id - ID_COLOR_BASE;
                    let row = &st.rows[idx];
                    let fmt = &FORMATS[idx];
                    let checked = SendMessageW(row.check, BM_GETCHECK, 0, 0) as usize == BST_CHECKED;
                    if !checked {
                        draw_color_button(dis, None, "---", st.font_regular);
                    } else if fmt.color_mode == ColorMode::EmbeddedOnly {
                        draw_color_button(
                            dis,
                            None,
                            strings(st.lang).color_embedded,
                            st.font_regular,
                        );
                    } else {
                        let hex = format!(
                            "#{:02X}{:02X}{:02X}",
                            row.color[0], row.color[1], row.color[2]
                        );
                        draw_color_button(dis, Some(row.color), &hex, st.font_regular);
                    }
                }
            });
            1
        }
        WM_COMMAND => {
            let id = wparam & 0xFFFF;
            let code = (wparam >> 16) & 0xFFFF;
            UI_STATE.with(|cell| {
                let mut borrow = cell.borrow_mut();
                let Some(st) = borrow.as_mut() else {
                    return;
                };

                if id == ID_COMBO_LANG && code == CBN_SELCHANGE as usize {
                    let sel = SendMessageW(st.lang_combo, CB_GETCURSEL, 0, 0);
                    if sel >= 0 {
                        apply_language(st, Lang::from_index(sel as usize));
                    }
                    return;
                }
                if id == ID_COMBO_BG && code == CBN_SELCHANGE as usize {
                    let sel = SendMessageW(st.bg_combo, CB_GETCURSEL, 0, 0);
                    if sel >= 0 {
                        st.bg_style = sel as u32;
                        ShowWindow(
                            st.bg_color_btn,
                            if st.bg_style == 4 { SW_SHOW } else { SW_HIDE },
                        );
                        InvalidateRect(st.bg_color_btn, ptr::null(), 1);
                    }
                    return;
                }
                if id == ID_BTN_BG_COLOR {
                    if let Some(rgb) = pick_color(hwnd, st.bg_color, &mut st.custom_colors) {
                        st.bg_color = rgb;
                        InvalidateRect(st.bg_color_btn, ptr::null(), 1);
                    }
                    return;
                }
                if id >= ID_CHECK_BASE && id < ID_CHECK_BASE + st.rows.len() {
                    let idx = id - ID_CHECK_BASE;
                    refresh_row_visuals(&st.rows[idx], &FORMATS[idx], st.lang);
                    return;
                }
                if id >= ID_COLOR_BASE && id < ID_COLOR_BASE + st.rows.len() {
                    let idx = id - ID_COLOR_BASE;
                    let cur = st.rows[idx].color;
                    if let Some(rgb) = pick_color(hwnd, cur, &mut st.custom_colors) {
                        st.rows[idx].color = rgb;
                        InvalidateRect(st.rows[idx].color_btn, ptr::null(), 1);
                    }
                    return;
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
                            return;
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
                                // Re-detect handlers to reflect updated state immediately
                                for (row, fmt) in st.rows.iter_mut().zip(FORMATS.iter()) {
                                    row.detected = registry::detect_current_handler(fmt.ext);
                                    refresh_row_visuals(row, fmt, st.lang);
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
                            for (row, fmt) in st.rows.iter_mut().zip(FORMATS.iter()) {
                                row.detected = registry::detect_current_handler(fmt.ext);
                                SendMessageW(row.check, BM_SETCHECK, BST_UNCHECKED, 0);
                                refresh_row_visuals(row, fmt, st.lang);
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
            });
            0
        }
        WM_DESTROY => {
            UI_STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().take() {
                    if !st.font_regular.is_null() {
                        DeleteObject(st.font_regular as _);
                    }
                    if !st.font_bold.is_null() {
                        DeleteObject(st.font_bold as _);
                    }
                    if !st.font_small_bold.is_null() {
                        DeleteObject(st.font_small_bold as _);
                    }
                }
            });
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
