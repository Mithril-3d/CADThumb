use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr;

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW, RegOpenKeyExW,
    RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ,
    KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
use windows_sys::Win32::UI::Shell::{
    SHChangeNotify, ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHCNE_ASSOCCHANGED,
    SHELLEXECUTEINFOW, SHCNF_FLUSH,
};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

use crate::i18n::FORMATS;

pub const CLSID_STR: &str = "{7D3E8F4A-5C2B-4E19-9A61-3F8C2B1E4D90}";
const THUMBNAIL_IID: &str = "{E357FCCD-A995-4576-B01F-234630154E96}";
const CONFIG_ROOT: &str = r"Software\CADThumb";
const COLORS_ROOT: &str = r"Software\CADThumb\Colors";
const BACKUP_ROOT: &str = r"Software\CADThumb\Backup";
const UNINSTALL_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\CADThumb";
const APPROVED_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Shell Extensions\Approved";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DetectedHandler {
    CadThumb,
    Other(String),
    None,
}

#[derive(Debug, Clone)]
pub struct SavedConfig {
    pub background_style: u32, // 0=LightGradient, 1=White, 2=Dark, 3=Transparent, 4=Custom
    pub background_color: [u8; 3],
    pub colors: HashMap<String, [u8; 3]>,
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn install_dir() -> Result<PathBuf, String> {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .ok_or("LOCALAPPDATA environment variable is not set.")?;
    Ok(base.join("CADThumb"))
}

fn machine_install_dir() -> PathBuf {
    std::env::var_os("ProgramFiles")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"))
        .join("CADThumb")
}

/// Returns the active COM CLSID registration scope for Windows Explorer:
/// `"user"` if HKCU CLSID is present (takes precedence over HKLM),
/// `"machine"` if HKLM CLSID is present and points to an existing DLL,
/// otherwise `"none"`.
pub fn current_registration_scope() -> &'static str {
    let inproc_key = format!(r"Software\Classes\CLSID\{CLSID_STR}\InprocServer32");
    if reg_get_sz_root(HKEY_CURRENT_USER, &inproc_key, None).is_some() {
        return "user";
    }
    if let Some(dll) = reg_get_sz_root(HKEY_LOCAL_MACHINE, &inproc_key, None) {
        if Path::new(&dll).is_file() {
            return "machine";
        }
    }
    "none"
}

#[cfg(feature = "embed-dll")]
const EMBEDDED_DLL: &[u8] = include_bytes!(env!("CADTHUMB_DLL_PATH"));

pub fn has_embedded_dll() -> bool {
    cfg!(feature = "embed-dll")
}

pub fn find_source_dll() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    for name in ["CADThumb.dll", "cadthumb.dll"] {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn reg_get_sz_root(root: HKEY, subkey: &str, name: Option<&str>) -> Option<String> {
    let subkey_w = to_wide(subkey);
    let mut hkey: HKEY = ptr::null_mut();
    let status = unsafe { RegOpenKeyExW(root, subkey_w.as_ptr(), 0, KEY_READ, &mut hkey) };
    if status != ERROR_SUCCESS {
        return None;
    }
    let name_w = name.map(to_wide);
    let mut ty = 0u32;
    let mut size = 0u32;
    let status = unsafe {
        RegQueryValueExW(
            hkey,
            name_w.as_ref().map_or(ptr::null(), |v| v.as_ptr()),
            ptr::null_mut(),
            &mut ty,
            ptr::null_mut(),
            &mut size,
        )
    };
    if status != ERROR_SUCCESS || size == 0 {
        unsafe { RegCloseKey(hkey) };
        return None;
    }
    let mut buf = vec![0u16; (size as usize / 2) + 1];
    let status = unsafe {
        RegQueryValueExW(
            hkey,
            name_w.as_ref().map_or(ptr::null(), |v| v.as_ptr()),
            ptr::null_mut(),
            &mut ty,
            buf.as_mut_ptr() as *mut u8,
            &mut size,
        )
    };
    unsafe { RegCloseKey(hkey) };
    if status != ERROR_SUCCESS {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let s = String::from_utf16_lossy(&buf[..len]).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

fn reg_get_sz(subkey: &str, name: Option<&str>) -> Option<String> {
    reg_get_sz_root(HKEY_CURRENT_USER, subkey, name)
}

fn reg_get_dword(subkey: &str, name: &str) -> Option<u32> {
    let subkey_w = to_wide(subkey);
    let mut hkey: HKEY = ptr::null_mut();
    let status = unsafe {
        RegOpenKeyExW(HKEY_CURRENT_USER, subkey_w.as_ptr(), 0, KEY_READ, &mut hkey)
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let name_w = to_wide(name);
    let mut ty = 0u32;
    let mut val = 0u32;
    let mut size = 4u32;
    let status = unsafe {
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
    if status == ERROR_SUCCESS && ty == REG_DWORD {
        Some(val)
    } else {
        None
    }
}

fn reg_set_sz_root(root: HKEY, subkey: &str, name: Option<&str>, value: &str) -> Result<(), String> {
    let subkey_w = to_wide(subkey);
    let mut hkey: HKEY = ptr::null_mut();
    let status = unsafe {
        RegCreateKeyExW(
            root,
            subkey_w.as_ptr(),
            0,
            ptr::null_mut(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            ptr::null(),
            &mut hkey,
            ptr::null_mut(),
        )
    };
    if status != ERROR_SUCCESS {
        return Err(format!("RegCreateKeyExW failed for {subkey} (code {status})"));
    }
    let name_w = name.map(to_wide);
    let val_w = to_wide(value);
    let status = unsafe {
        RegSetValueExW(
            hkey,
            name_w.as_ref().map_or(ptr::null(), |v| v.as_ptr()),
            0,
            REG_SZ,
            val_w.as_ptr() as *const u8,
            (val_w.len() * 2) as u32,
        )
    };
    unsafe { RegCloseKey(hkey) };
    if status != ERROR_SUCCESS {
        return Err(format!("RegSetValueExW failed for {subkey} (code {status})"));
    }
    Ok(())
}

fn reg_set_sz(subkey: &str, name: Option<&str>, value: &str) -> Result<(), String> {
    reg_set_sz_root(HKEY_CURRENT_USER, subkey, name, value)
}

fn reg_set_dword_root(root: HKEY, subkey: &str, name: &str, value: u32) -> Result<(), String> {
    let subkey_w = to_wide(subkey);
    let mut hkey: HKEY = ptr::null_mut();
    let status = unsafe {
        RegCreateKeyExW(
            root,
            subkey_w.as_ptr(),
            0,
            ptr::null_mut(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            ptr::null(),
            &mut hkey,
            ptr::null_mut(),
        )
    };
    if status != ERROR_SUCCESS {
        return Err(format!("RegCreateKeyExW failed for {subkey} (code {status})"));
    }
    let name_w = to_wide(name);
    let status = unsafe {
        RegSetValueExW(
            hkey,
            name_w.as_ptr(),
            0,
            REG_DWORD,
            &value as *const u32 as *const u8,
            4,
        )
    };
    unsafe { RegCloseKey(hkey) };
    if status != ERROR_SUCCESS {
        return Err(format!("RegSetValueExW DWORD failed for {subkey} (code {status})"));
    }
    Ok(())
}

fn reg_set_dword(subkey: &str, name: &str, value: u32) -> Result<(), String> {
    reg_set_dword_root(HKEY_CURRENT_USER, subkey, name, value)
}

fn reg_delete_tree_root(root: HKEY, subkey: &str) -> u32 {
    let subkey_w = to_wide(subkey);
    unsafe { RegDeleteTreeW(root, subkey_w.as_ptr()) }
}

fn reg_delete_tree(subkey: &str) {
    let _ = reg_delete_tree_root(HKEY_CURRENT_USER, subkey);
}

fn reg_delete_value_root(root: HKEY, subkey: &str, value_name: &str) {
    let subkey_w = to_wide(subkey);
    let mut hkey: HKEY = ptr::null_mut();
    let status = unsafe { RegOpenKeyExW(root, subkey_w.as_ptr(), 0, KEY_WRITE, &mut hkey) };
    if status != ERROR_SUCCESS {
        return;
    }
    let name_w = to_wide(value_name);
    unsafe {
        RegDeleteValueW(hkey, name_w.as_ptr());
        RegCloseKey(hkey);
    }
}

#[inline]
pub fn pack_rgb(c: [u8; 3]) -> u32 {
    ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | (c[2] as u32)
}

#[inline]
pub fn unpack_rgb(v: u32) -> [u8; 3] {
    [((v >> 16) & 0xFF) as u8, ((v >> 8) & 0xFF) as u8, (v & 0xFF) as u8]
}

pub fn is_system_dark_mode() -> bool {
    reg_get_dword(
        r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
        "AppsUseLightTheme",
    ) == Some(0)
}

/// Detects the currently registered Windows thumbnail provider for `ext`,
/// matching Windows Explorer's actual precedence:
/// UserChoice ProgID -> HKCU <ext> -> HKCU ProgID -> HKLM <ext> -> HKLM ProgID -> SystemFileAssociations.
pub fn detect_current_handler(ext: &str) -> DetectedHandler {
    let ext_shell = format!(r"Software\Classes\{ext}\ShellEx\{THUMBNAIL_IID}");
    let sys_shell =
        format!(r"Software\Classes\SystemFileAssociations\{ext}\ShellEx\{THUMBNAIL_IID}");
    let uc_key =
        format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\{ext}\UserChoice");

    let lookup_progid_handler = |pid: &str| -> Option<String> {
        let p_shell = format!(r"Software\Classes\{pid}\ShellEx\{THUMBNAIL_IID}");
        reg_get_sz_root(HKEY_CURRENT_USER, &p_shell, None)
            .or_else(|| reg_get_sz_root(HKEY_LOCAL_MACHINE, &p_shell, None))
    };

    // 1. UserChoice ProgID (highest priority in Windows 10/11 Explorer)
    let mut clsid = reg_get_sz_root(HKEY_CURRENT_USER, &uc_key, Some("ProgId"))
        .and_then(|pid| lookup_progid_handler(&pid));

    // 2. HKCU \<ext>\ShellEx
    if clsid.is_none() {
        clsid = reg_get_sz_root(HKEY_CURRENT_USER, &ext_shell, None);
    }

    // 3. HKCU / HKLM ProgID from \<ext> default value
    if clsid.is_none() {
        let ext_key = format!(r"Software\Classes\{ext}");
        let prog_id = reg_get_sz_root(HKEY_CURRENT_USER, &ext_key, None)
            .or_else(|| reg_get_sz_root(HKEY_LOCAL_MACHINE, &ext_key, None));
        if let Some(pid) = prog_id {
            clsid = lookup_progid_handler(&pid);
        }
    }

    // 4. HKLM \<ext>\ShellEx
    if clsid.is_none() {
        clsid = reg_get_sz_root(HKEY_LOCAL_MACHINE, &ext_shell, None);
    }

    // 5. SystemFileAssociations
    if clsid.is_none() {
        clsid = reg_get_sz_root(HKEY_CURRENT_USER, &sys_shell, None)
            .or_else(|| reg_get_sz_root(HKEY_LOCAL_MACHINE, &sys_shell, None));
    }

    let Some(clsid) = clsid else {
        return DetectedHandler::None;
    };
    if clsid.eq_ignore_ascii_case(CLSID_STR) {
        return DetectedHandler::CadThumb;
    }

    DetectedHandler::Other(resolve_clsid_friendly_name(&clsid))
}

fn resolve_clsid_friendly_name(clsid: &str) -> String {
    let clsid_key = format!(r"Software\Classes\CLSID\{clsid}");
    let inproc_key = format!(r"{clsid_key}\InprocServer32");

    let display = reg_get_sz_root(HKEY_CURRENT_USER, &clsid_key, None)
        .or_else(|| reg_get_sz_root(HKEY_LOCAL_MACHINE, &clsid_key, None))
        .unwrap_or_default();
    let dll_path = reg_get_sz_root(HKEY_CURRENT_USER, &inproc_key, None)
        .or_else(|| reg_get_sz_root(HKEY_LOCAL_MACHINE, &inproc_key, None))
        .unwrap_or_default();

    let combined = format!("{display} {dll_path}").to_ascii_lowercase();
    if combined.contains("cadthumb") {
        return "CADThumb".to_string();
    }
    if combined.contains("bambu") {
        return "Bambu Studio".to_string();
    }
    if combined.contains("orca") {
        return "OrcaSlicer".to_string();
    }
    if combined.contains("prusa") {
        return "PrusaSlicer".to_string();
    }
    if combined.contains("f3d") {
        return "F3D".to_string();
    }
    if combined.contains("solidworks") || combined.contains("sldthumbnail") {
        return "SOLIDWORKS".to_string();
    }
    if combined.contains("powertoys") {
        return "PowerToys".to_string();
    }
    if combined.contains("cura") {
        return "Cura".to_string();
    }
    if combined.contains("blender") {
        return "Blender".to_string();
    }
    if combined.contains("freecad") {
        return "FreeCAD".to_string();
    }
    if combined.contains("fusion") || combined.contains("autodesk") {
        return "Fusion 360".to_string();
    }
    if combined.contains("explorer3dpreview") {
        return "Explorer3DPreview".to_string();
    }
    if combined.contains("microsoft") || combined.contains("windows\\system32") {
        return "Windows".to_string();
    }

    if !display.is_empty() {
        return display;
    }
    if !dll_path.is_empty() {
        if let Some(stem) = Path::new(&dll_path).file_stem().and_then(|s| s.to_str()) {
            return stem.to_string();
        }
    }
    clsid.to_string()
}

pub fn load_config() -> SavedConfig {
    let background_style = reg_get_dword(CONFIG_ROOT, "BackgroundStyle").unwrap_or(0);
    let background_color = reg_get_dword(CONFIG_ROOT, "BackgroundColor")
        .map(unpack_rgb)
        .unwrap_or([240, 244, 248]);
    let mut colors = HashMap::new();
    for fmt in FORMATS {
        let key = fmt.ext.trim_start_matches('.');
        if let Some(v) = reg_get_dword(COLORS_ROOT, key) {
            colors.insert(key.to_string(), unpack_rgb(v));
        }
    }
    SavedConfig {
        background_style,
        background_color,
        colors,
    }
}

pub fn save_appearance_config(
    background_style: u32,
    background_color: [u8; 3],
    colors: &HashMap<String, [u8; 3]>,
) -> Result<(), String> {
    reg_set_dword(CONFIG_ROOT, "BackgroundStyle", background_style)?;
    reg_set_dword(CONFIG_ROOT, "BackgroundColor", pack_rgb(background_color))?;
    for (k, &rgb) in colors {
        reg_set_dword(COLORS_ROOT, k, pack_rgb(rgb))?;
    }
    // Mirror colors to linked alias extensions (e.g. .gcode -> .gco)
    for fmt in FORMATS {
        let primary = fmt.ext.trim_start_matches('.');
        if let Some(&rgb) = colors.get(primary) {
            for alias in fmt.aliases {
                reg_set_dword(COLORS_ROOT, alias.trim_start_matches('.'), pack_rgb(rgb))?;
            }
        }
    }
    Ok(())
}

/// Applies the user's extension selections, model colors, and background style.
/// Checked extensions are registered to CADThumb (backing up previous handlers);
/// unchecked extensions that were previously owned by CADThumb are restored.
fn grant_appcontainer_read_exec(dir: &Path) {
    // Allow Windows Explorer's AppContainer-isolated thumbnail surrogate (dllhost.exe)
    // to load CADThumb.dll from %LOCALAPPDATA%\CADThumb without requiring Admin/Program Files.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let _ = Command::new("icacls")
        .arg(dir)
        .args(["/grant", "*S-1-15-2-1:(OI)(CI)(RX)", "/T", "/Q"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
}

fn find_prog_ids_for_ext(ext: &str) -> Vec<String> {
    let mut out = Vec::new();
    let ext_key = format!(r"Software\Classes\{ext}");
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        if let Some(pid) = reg_get_sz_root(root, &ext_key, None) {
            if !pid.is_empty() && !out.iter().any(|x: &String| x.eq_ignore_ascii_case(&pid)) {
                out.push(pid);
            }
        }
    }
    let uc_key = format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\{ext}\UserChoice");
    if let Some(pid) = reg_get_sz_root(HKEY_CURRENT_USER, &uc_key, Some("ProgId")) {
        if !pid.is_empty() && !out.iter().any(|x: &String| x.eq_ignore_ascii_case(&pid)) {
            out.push(pid);
        }
    }
    out
}

fn desired_dll_bytes(source_dll: Option<&Path>) -> Result<Vec<u8>, String> {
    if let Some(src) = source_dll {
        fs::read(src).map_err(|e| format!("Failed to read CADThumb.dll: {e}"))
    } else {
        #[cfg(feature = "embed-dll")]
        {
            Ok(EMBEDDED_DLL.to_vec())
        }
        #[cfg(not(feature = "embed-dll"))]
        {
            Err("CADThumb.dll was not found next to the setup executable.".to_string())
        }
    }
}

fn file_matches_bytes(path: &Path, expected: &[u8]) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if meta.len() != expected.len() as u64 {
        return false;
    }
    fs::read(path).map(|b| b == expected).unwrap_or(false)
}

/// Attempts to delete stale `CADThumb*.dll` files in `dir` other than `active_dll`.
/// Locked files are silently skipped and retried on future runs.
fn cleanup_stale_dlls(dir: &Path, active_dll: Option<&Path>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let name = entry.file_name();
        let lower = name.to_string_lossy().to_ascii_lowercase();
        if !lower.starts_with("cadthumb") || !lower.ends_with(".dll") {
            continue;
        }
        if let Some(active) = active_dll {
            if p.eq_ignore_ascii_case_path(active) {
                continue;
            }
        }
        let _ = fs::remove_file(&p);
    }
}

trait PathEqIgnoreCase {
    fn eq_ignore_ascii_case_path(&self, other: &Path) -> bool;
}

impl PathEqIgnoreCase for Path {
    fn eq_ignore_ascii_case_path(&self, other: &Path) -> bool {
        self.to_string_lossy()
            .eq_ignore_ascii_case(&other.to_string_lossy())
    }
}

/// Deploys `expected_dll` into `dir`, skipping rewrites if the currently registered or
/// canonical `CADThumb.dll` already matches byte-for-byte. Cleans up stale `CADThumb_*.dll`.
fn deploy_dll_to_dir(
    dir: &Path,
    current_registered: Option<&Path>,
    expected_dll: &[u8],
) -> Result<PathBuf, String> {
    fs::create_dir_all(dir).map_err(|e| format!("Failed to create install dir: {e}"))?;

    if let Some(cur) = current_registered {
        if cur.parent().map(|p| p.eq_ignore_ascii_case_path(dir)).unwrap_or(false)
            && file_matches_bytes(cur, expected_dll)
        {
            cleanup_stale_dlls(dir, Some(cur));
            return Ok(cur.to_path_buf());
        }
    }

    let mut target_dll = dir.join("CADThumb.dll");
    if !file_matches_bytes(&target_dll, expected_dll) {
        if fs::write(&target_dll, expected_dll).is_err() {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(1);
            target_dll = dir.join(format!("CADThumb_{stamp}.dll"));
            fs::write(&target_dll, expected_dll)
                .map_err(|e| format!("Failed to write CADThumb.dll: {e}"))?;
        }
    }
    cleanup_stale_dlls(dir, Some(&target_dll));
    Ok(target_dll)
}

fn is_machine_registration_up_to_date(expected_dll: &[u8]) -> bool {
    let inproc_key = format!(r"Software\Classes\CLSID\{CLSID_STR}\InprocServer32");
    let Some(dll_str) = reg_get_sz_root(HKEY_LOCAL_MACHINE, &inproc_key, None) else {
        return false;
    };
    let dll_path = PathBuf::from(&dll_str);
    let mdir = machine_install_dir();
    if !dll_path
        .parent()
        .map(|p| p.eq_ignore_ascii_case_path(&mdir))
        .unwrap_or(false)
    {
        return false;
    }
    if !file_matches_bytes(&dll_path, expected_dll) {
        return false;
    }
    reg_get_sz_root(HKEY_LOCAL_MACHINE, APPROVED_KEY, Some(CLSID_STR)).is_some()
}

fn run_elevated_self(params: &str) -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let verb_w = to_wide("runas");
    let file_w = to_wide(&exe.to_string_lossy());
    let params_w = to_wide(params);

    let mut sei: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    sei.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    sei.fMask = SEE_MASK_NOCLOSEPROCESS;
    sei.lpVerb = verb_w.as_ptr();
    sei.lpFile = file_w.as_ptr();
    sei.lpParameters = params_w.as_ptr();
    sei.nShow = SW_HIDE;

    let ok = unsafe { ShellExecuteExW(&mut sei) };
    if ok == 0 {
        return false;
    }
    if sei.hProcess.is_null() {
        return false;
    }
    unsafe {
        WaitForSingleObject(sei.hProcess, INFINITE);
        let mut exit_code: u32 = 1;
        GetExitCodeProcess(sei.hProcess, &mut exit_code);
        CloseHandle(sei.hProcess);
        exit_code == 0
    }
}

/// Registers `CADThumb.dll` in `%ProgramFiles%\CADThumb` and `HKLM\SOFTWARE\Classes\CLSID`
/// + `Shell Extensions\Approved` (requires Administrator privileges).
pub fn register_machine(source_dll: Option<&Path>) -> Result<(), String> {
    let expected = desired_dll_bytes(source_dll)?;
    let dir = machine_install_dir();
    let clsid_key = format!(r"Software\Classes\CLSID\{CLSID_STR}");
    let inproc_key = format!(r"{clsid_key}\InprocServer32");
    let cur_dll = reg_get_sz_root(HKEY_LOCAL_MACHINE, &inproc_key, None).map(PathBuf::from);
    let target_dll = deploy_dll_to_dir(&dir, cur_dll.as_deref(), &expected)?;

    let dll_str = target_dll.to_string_lossy();
    reg_set_sz_root(HKEY_LOCAL_MACHINE, &clsid_key, None, "CADThumb")?;
    reg_set_dword_root(HKEY_LOCAL_MACHINE, &clsid_key, "DisableProcessIsolation", 0)?;
    reg_set_sz_root(HKEY_LOCAL_MACHINE, &inproc_key, None, &dll_str)?;
    reg_set_sz_root(HKEY_LOCAL_MACHINE, &inproc_key, Some("ThreadingModel"), "Apartment")?;
    reg_set_sz_root(HKEY_LOCAL_MACHINE, APPROVED_KEY, Some(CLSID_STR), "CADThumb")?;
    Ok(())
}

/// Removes machine-wide CLSID, Shell Extensions\Approved entry, and `%ProgramFiles%\CADThumb`
/// (requires Administrator privileges).
pub fn unregister_machine() -> Result<(), String> {
    let clsid_key = format!(r"Software\Classes\CLSID\{CLSID_STR}");
    let st = reg_delete_tree_root(HKEY_LOCAL_MACHINE, &clsid_key);
    // ERROR_FILE_NOT_FOUND (2) is fine if already absent
    if st != ERROR_SUCCESS && st != 2 {
        return Err(format!("Failed to delete HKLM CLSID key (code {st})"));
    }
    reg_delete_value_root(HKEY_LOCAL_MACHINE, APPROVED_KEY, CLSID_STR);

    let dir = machine_install_dir();
    if dir.exists() {
        cleanup_stale_dlls(&dir, None);
        let _ = fs::remove_dir_all(&dir);
    }
    Ok(())
}

/// Attempts machine-wide HKLM registration (directly if elevated, otherwise via UAC).
/// If successful, removes any conflicting HKCU CLSID key and cleans up stale user DLLs.
fn ensure_machine_registration(source_dll: Option<&Path>, expected_dll: &[u8]) -> bool {
    let already_ok = is_machine_registration_up_to_date(expected_dll);
    let machine_ok = if already_ok {
        true
    } else if register_machine(source_dll).is_ok() {
        true
    } else {
        let params = match source_dll {
            Some(p) => format!("--register-machine \"{}\"", p.to_string_lossy()),
            None => "--register-machine".to_string(),
        };
        run_elevated_self(&params) && is_machine_registration_up_to_date(expected_dll)
    };

    if machine_ok {
        // Critical: remove HKCU CLSID so Windows Explorer resolves the HKLM + Program Files DLL
        // (avoids silent COM surrogate failure on Windows 11 24H2).
        reg_delete_tree(&format!(r"Software\Classes\CLSID\{CLSID_STR}"));
        if let Ok(user_dir) = install_dir() {
            cleanup_stale_dlls(&user_dir, None);
        }
    }
    machine_ok
}

/// Upgrades an existing user-scope (HKCU) registration to machine-wide (HKLM + Program Files).
pub fn upgrade_to_machine_registration(source_dll: Option<&Path>) -> Result<bool, String> {
    let expected = desired_dll_bytes(source_dll)?;
    let ok = ensure_machine_registration(source_dll, &expected);
    if ok {
        refresh_thumbnail_cache();
    }
    Ok(ok)
}

pub fn apply_settings(
    selected_exts: &[&str],
    source_dll: Option<&Path>,
    background_style: u32,
    background_color: [u8; 3],
    colors: &HashMap<String, [u8; 3]>,
) -> Result<usize, String> {
    save_appearance_config(background_style, background_color, colors)?;

    let expected_dll = desired_dll_bytes(source_dll)?;
    let dir = install_dir()?;
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create install dir: {e}"))?;

    // Prefer HKLM + %ProgramFiles%\CADThumb (elevates once if needed); fall back to HKCU if UAC is cancelled.
    let machine_ok = ensure_machine_registration(source_dll, &expected_dll);
    if !machine_ok {
        let clsid_key = format!(r"Software\Classes\CLSID\{CLSID_STR}");
        let inproc_key = format!(r"{clsid_key}\InprocServer32");
        let cur_dll = reg_get_sz(&inproc_key, None).map(PathBuf::from);
        let target_dll = deploy_dll_to_dir(&dir, cur_dll.as_deref(), &expected_dll)?;
        grant_appcontainer_read_exec(&dir);

        let dll_str = target_dll.to_string_lossy();
        reg_set_sz(&clsid_key, None, "CADThumb")?;
        reg_set_dword(&clsid_key, "DisableProcessIsolation", 0)?;
        reg_set_sz(&inproc_key, None, &dll_str)?;
        reg_set_sz(&inproc_key, Some("ThreadingModel"), "Apartment")?;
    }

    if let Ok(self_exe) = std::env::current_exe() {
        let installed_setup = dir.join("CADThumb-Setup.exe");
        if !self_exe.eq_ignore_ascii_case_path(&installed_setup) {
            if let Ok(bytes) = fs::read(&self_exe) {
                if !file_matches_bytes(&installed_setup, &bytes) {
                    let _ = fs::write(&installed_setup, bytes);
                }
            }
        }
    }

    // Build expanded (ext, is_selected) list including linked aliases (e.g. .gcode -> .gco)
    let mut targets: Vec<(&str, bool)> = Vec::new();
    for fmt in FORMATS {
        let is_selected = selected_exts.iter().any(|&s| s.eq_ignore_ascii_case(fmt.ext));
        targets.push((fmt.ext, is_selected));
        for &alias in fmt.aliases {
            targets.push((alias, is_selected));
        }
    }

    let mut enabled_count = 0usize;
    for &(ext, is_selected) in &targets {
        let safe = ext.trim_start_matches('.');
        let backup_key = format!(r"{BACKUP_ROOT}\{safe}");
        let ext_shell_key = format!(r"Software\Classes\{ext}\ShellEx\{THUMBNAIL_IID}");
        let sys_shell_key =
            format!(r"Software\Classes\SystemFileAssociations\{ext}\ShellEx\{THUMBNAIL_IID}");

        if is_selected {
            let existing = reg_get_sz(&ext_shell_key, None);
            if reg_get_sz(&backup_key, Some("Ext")).is_none() {
                let _ = reg_set_sz(&backup_key, Some("Ext"), ext);
                if let Some(prev) = existing {
                    if !prev.eq_ignore_ascii_case(CLSID_STR) {
                        let _ = reg_set_sz(&backup_key, Some("Previous"), &prev);
                    }
                }
            }
            reg_set_sz(&ext_shell_key, None, CLSID_STR)?;
            reg_set_sz(&sys_shell_key, None, CLSID_STR)?;

            // Handle ProgID-level ShellEx safely (including shared ProgIDs like Prusa.Slicer.1 for .stl + .3mf)
            for pid in find_prog_ids_for_ext(ext) {
                let pid_shell = format!(r"Software\Classes\{pid}\ShellEx\{THUMBNAIL_IID}");
                let hkcu_pid = reg_get_sz_root(HKEY_CURRENT_USER, &pid_shell, None);
                let hklm_pid = reg_get_sz_root(HKEY_LOCAL_MACHINE, &pid_shell, None);
                let cur_pid_handler = hkcu_pid.clone().or(hklm_pid.clone());
                if let Some(prev_pid) = cur_pid_handler {
                    if !prev_pid.eq_ignore_ascii_case(CLSID_STR) {
                        // Check if any UNSELECTED extension shares this ProgID; if so,
                        // preserve prev_pid on that unselected extension's own key before decoupling.
                        let mut shared_with_unselected = false;
                        for &(other_ext, other_selected) in &targets {
                            if other_ext.eq_ignore_ascii_case(ext) {
                                continue;
                            }
                            if !other_selected
                                && find_prog_ids_for_ext(other_ext)
                                    .iter()
                                    .any(|p| p.eq_ignore_ascii_case(&pid))
                            {
                                shared_with_unselected = true;
                                let other_shell = format!(
                                    r"Software\Classes\{other_ext}\ShellEx\{THUMBNAIL_IID}"
                                );
                                if reg_get_sz(&other_shell, None).is_none() {
                                    let _ = reg_set_sz(&other_shell, None, &prev_pid);
                                }
                            }
                        }

                        let pid_backup = format!(r"{BACKUP_ROOT}\{safe}_progid");
                        if reg_get_sz(&pid_backup, Some("ProgId")).is_none() {
                            let _ = reg_set_sz(&pid_backup, Some("ProgId"), &pid);
                            let _ = reg_set_sz(&pid_backup, Some("Previous"), &prev_pid);
                            let _ = reg_set_dword(
                                &pid_backup,
                                "Decoupled",
                                if shared_with_unselected && hkcu_pid.is_some() && hklm_pid.is_none() {
                                    1
                                } else {
                                    0
                                },
                            );
                        }

                        if shared_with_unselected && hkcu_pid.is_some() && hklm_pid.is_none() {
                            // Decouple shared HKCU ProgID so each extension uses its own <ext>\ShellEx
                            reg_delete_tree(&pid_shell);
                        } else {
                            let _ = reg_set_sz(&pid_shell, None, CLSID_STR);
                        }
                    }
                }
            }
            enabled_count += 1;
        } else {
            // Restore previous handler if this extension was owned by CADThumb
            if reg_get_sz(&ext_shell_key, None)
                .map(|v| v.eq_ignore_ascii_case(CLSID_STR))
                .unwrap_or(false)
            {
                if let Some(prev) = reg_get_sz(&backup_key, Some("Previous")) {
                    let _ = reg_set_sz(&ext_shell_key, None, &prev);
                } else {
                    reg_delete_tree(&ext_shell_key);
                }
            }
            if reg_get_sz(&sys_shell_key, None)
                .map(|v| v.eq_ignore_ascii_case(CLSID_STR))
                .unwrap_or(false)
            {
                reg_delete_tree(&sys_shell_key);
            }
            let pid_backup = format!(r"{BACKUP_ROOT}\{safe}_progid");
            if let Some(pid) = reg_get_sz(&pid_backup, Some("ProgId")) {
                // Only restore shared ProgID if NO currently selected extension also uses it;
                // otherwise keep the ProgID decoupled/owned and preserve prev on this ext's own key.
                let shared_with_selected = targets.iter().any(|&(other_ext, other_selected)| {
                    other_selected
                        && !other_ext.eq_ignore_ascii_case(ext)
                        && find_prog_ids_for_ext(other_ext)
                            .iter()
                            .any(|p| p.eq_ignore_ascii_case(&pid))
                });
                if shared_with_selected {
                    if let Some(prev) = reg_get_sz(&pid_backup, Some("Previous")) {
                        if reg_get_sz(&ext_shell_key, None).is_none() {
                            let _ = reg_set_sz(&ext_shell_key, None, &prev);
                        }
                    }
                } else {
                    let pid_shell = format!(r"Software\Classes\{pid}\ShellEx\{THUMBNAIL_IID}");
                    let decoupled = reg_get_dword(&pid_backup, "Decoupled").unwrap_or(0) == 1;
                    let owned_by_us = reg_get_sz(&pid_shell, None)
                        .map(|v| v.eq_ignore_ascii_case(CLSID_STR))
                        .unwrap_or(false);
                    if owned_by_us || decoupled {
                        if let Some(prev) = reg_get_sz(&pid_backup, Some("Previous")) {
                            let _ = reg_set_sz(&pid_shell, None, &prev);
                        } else {
                            reg_delete_tree(&pid_shell);
                        }
                    }
                }
            }
        }
    }

    let installed_setup = dir.join("CADThumb-Setup.exe");
    let uninstall_cmd = format!("\"{}\" --uninstall", installed_setup.to_string_lossy());
    let display_icon = format!("{},0", installed_setup.to_string_lossy());
    let _ = reg_set_sz(UNINSTALL_KEY, Some("DisplayName"), "CADThumb");
    let _ = reg_set_sz(UNINSTALL_KEY, Some("DisplayVersion"), env!("CARGO_PKG_VERSION"));
    let _ = reg_set_sz(UNINSTALL_KEY, Some("Publisher"), "CADThumb");
    let _ = reg_set_sz(UNINSTALL_KEY, Some("InstallLocation"), &dir.to_string_lossy());
    let _ = reg_set_sz(UNINSTALL_KEY, Some("DisplayIcon"), &display_icon);
    let _ = reg_set_sz(UNINSTALL_KEY, Some("UninstallString"), &uninstall_cmd);
    let _ = reg_set_dword(UNINSTALL_KEY, "NoModify", 1);
    let _ = reg_set_dword(UNINSTALL_KEY, "NoRepair", 1);

    refresh_thumbnail_cache();
    Ok(enabled_count)
}

pub fn uninstall() -> Result<(), String> {
    let clsid_key = format!(r"Software\Classes\CLSID\{CLSID_STR}");
    let has_hklm = reg_get_sz_root(HKEY_LOCAL_MACHINE, &clsid_key, None).is_some()
        || reg_get_sz_root(HKEY_LOCAL_MACHINE, APPROVED_KEY, Some(CLSID_STR)).is_some()
        || machine_install_dir().exists();
    if has_hklm && unregister_machine().is_err() {
        let _ = run_elevated_self("--unregister-machine");
    }

    let all_exts = FORMATS
        .iter()
        .flat_map(|f| std::iter::once(f.ext).chain(f.aliases.iter().copied()));
    for ext in all_exts {
        let safe = ext.trim_start_matches('.');
        let backup_key = format!(r"{BACKUP_ROOT}\{safe}");
        let ext_shell_key = format!(r"Software\Classes\{ext}\ShellEx\{THUMBNAIL_IID}");
        let sys_shell_key =
            format!(r"Software\Classes\SystemFileAssociations\{ext}\ShellEx\{THUMBNAIL_IID}");

        if reg_get_sz(&ext_shell_key, None)
            .map(|v| v.eq_ignore_ascii_case(CLSID_STR))
            .unwrap_or(false)
        {
            if let Some(prev) = reg_get_sz(&backup_key, Some("Previous")) {
                let _ = reg_set_sz(&ext_shell_key, None, &prev);
            } else {
                reg_delete_tree(&ext_shell_key);
            }
        }
        if reg_get_sz(&sys_shell_key, None)
            .map(|v| v.eq_ignore_ascii_case(CLSID_STR))
            .unwrap_or(false)
        {
            reg_delete_tree(&sys_shell_key);
        }
        let pid_backup = format!(r"{BACKUP_ROOT}\{safe}_progid");
        if let Some(pid) = reg_get_sz(&pid_backup, Some("ProgId")) {
            let pid_shell = format!(r"Software\Classes\{pid}\ShellEx\{THUMBNAIL_IID}");
            let decoupled = reg_get_dword(&pid_backup, "Decoupled").unwrap_or(0) == 1;
            let owned_by_us = reg_get_sz(&pid_shell, None)
                .map(|v| v.eq_ignore_ascii_case(CLSID_STR))
                .unwrap_or(false);
            if owned_by_us || decoupled {
                if let Some(prev) = reg_get_sz(&pid_backup, Some("Previous")) {
                    let _ = reg_set_sz(&pid_shell, None, &prev);
                } else {
                    reg_delete_tree(&pid_shell);
                }
            }
        }
    }

    reg_delete_tree(&clsid_key);
    reg_delete_tree(CONFIG_ROOT);
    reg_delete_tree(UNINSTALL_KEY);

    if let Ok(dir) = install_dir() {
        cleanup_stale_dlls(&dir, None);
        let _ = fs::remove_dir_all(&dir);
    }

    refresh_thumbnail_cache();
    Ok(())
}

pub fn notify_shell_change() {
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_FLUSH, ptr::null(), ptr::null());
    }
}

/// Safely refreshes Windows' thumbnail cache surrogate (dllhost.exe for Thumbnail Cache)
/// without killing Explorer, clears unlocked thumbcache_*.db files, and flushes shell associations.
pub fn refresh_thumbnail_cache() {
    notify_shell_change();
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // Terminate only the dedicated Thumbnail Cache COM surrogate (never explorer.exe)
    let _ = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Get-CimInstance Win32_Process -Filter \"Name='dllhost.exe'\" | Where-Object { $_.CommandLine -like '*{AB8902B4-09CA-4BB6-B78D-A8F59079A8D5}*' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let cache_dir = PathBuf::from(local).join(r"Microsoft\Windows\Explorer");
        if let Ok(entries) = fs::read_dir(&cache_dir) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let s = name.to_string_lossy().to_ascii_lowercase();
                if s.starts_with("thumbcache_") && s.ends_with(".db") {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
    }
    notify_shell_change();
}
