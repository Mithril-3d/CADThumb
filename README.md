<p align="center">
  <img src="assets/CADThumb.png" width="96" height="96" alt="CADThumb icon" />
</p>

<h1 align="center">CADThumb</h1>

<p align="center">
  <strong>Fast, native Rust 3D &amp; CAD thumbnail provider for Windows, macOS, and Linux</strong><br/>
  No .NET runtime · No background daemon · Per-extension colors &amp; handler control
</p>

<p align="center">
  <a href="https://github.com/Mithril-3d/CADThumb/releases"><img src="https://img.shields.io/github/v/release/Mithril-3d/CADThumb?style=flat-square&logo=github&label=release&color=0067c0" alt="Release" /></a>
  <a href="https://github.com/Mithril-3d/CADThumb/actions/workflows/release.yml"><img src="https://img.shields.io/github/actions/workflow/status/Mithril-3d/CADThumb/release.yml?branch=main&style=flat-square&logo=githubactions&logoColor=white&label=build" alt="Build Status" /></a>
  <a href="https://github.com/Mithril-3d/CADThumb/releases"><img src="https://img.shields.io/github/downloads/Mithril-3d/CADThumb/total?style=flat-square&label=downloads&color=2ea880&cacheSeconds=3600" alt="Downloads" /></a><br/>
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-555555?style=flat-square" alt="Platform" />
  <img src="https://img.shields.io/badge/formats-22%203D%2FCAD-3a94cc?style=flat-square" alt="22 Formats" />
  <a href="LICENSE"><img src="https://img.shields.io/github/license/Mithril-3d/CADThumb?style=flat-square&label=license&color=333333&cacheSeconds=86400" alt="License" /></a>
</p>

<p align="center">
  English | <a href="README.ja.md">日本語</a> · <a href="CHANGELOG.md">Changelog</a>
</p>

<p align="center">
  <img src="assets/screenshot-ui.png" width="760" alt="CADThumb Setup UI" />
</p>

---

## Highlights

- **Zero runtime dependencies**: Written in pure Rust with static CRT linking — no .NET, no VC++ Redistributable, no OpenGL/DirectX setup required.
- **No background process / no tray icon**: Uses Windows' official `IThumbnailProvider` shell extension. Windows only loads `CADThumb.dll` on demand in an isolated surrogate process (`dllhost.exe`) when you open a folder, caches the image, and unloads it.
- **True Z-buffer + 2×2 SSAA rasterizer**: Renders full meshes without destructive triangle decimation — no holes or semi-transparent artifacts on dense STLs.
- **Solid STEP (B-Rep) tessellation**: Renders `ADVANCED_FACE` surfaces (planes with holes, cylinders, cones, spheres, tori, B-splines) and assembly transforms as solid 3D models, not just wireframes.
- **Unified modern GUI across Windows, macOS & Linux**: See which app currently handles each extension, toggle CADThumb per extension, preview 3D models live, pick custom model colors, and choose background styles (`Light Gradient`, `White`, `Dark`, `Transparent`, or `Custom`).
- **Safe upgrades & reversible uninstall**: Overwrite-installing a newer version preserves your colors, settings, and original handler backups without leaving stale entries behind. Uninstalling restores your previous handlers cleanly.
- **6-language UI**: English, 日本語, 中文 (简体), 한국어, Deutsch, Français (auto-detected with live switcher).

---

## Supported Formats (22 Extensions)

| Category | Extensions | Thumbnail Method |
| :--- | :--- | :--- |
| **3D Printing / Mesh** | `.stl`, `.obj`, `.ply`, `.amf`, `.off` | Direct 3D solid rendering |
| **3MF / Slicer** | `.3mf`, `.gcode`, `.gco`, `.bgcode` | Embedded thumbnail (PNG / JPEG / QOI), falls back to 3D mesh/toolpath |
| **glTF / VRM** | `.glb`, `.gltf`, `.vrm` | Direct glTF 2.0 3D rendering (with node transforms) |
| **CAD** | `.step`, `.stp`, `.dxf` | STEP AP242 / B-Rep solid tessellation; DXF 3DFACE & vector drawing |
| **CAD / CG Projects** | `.sc` (SolidCraft), `.fcstd` (FreeCAD), `.f3d` (Fusion 360), `.blend` (Blender) | Fast embedded preview extraction |
| **SOLIDWORKS** | `.sldprt`, `.sldasm`, `.slddrw` | OLE2 compound document preview extraction |

---

## Installation & How It Works

### Windows
1. Download **`CADThumb-Setup.exe`** (standalone all-in-one installer, ~3.4 MB) or **`CADThumb-Windows-x64.zip`** from [Releases](https://github.com/Mithril-3d/CADThumb/releases).
2. Run `CADThumb-Setup.exe`, choose extensions, model colors, and background style, then click **Apply (Install)**.
   - On first install or DLL updates, a UAC prompt appears once to register `CADThumb.dll` in `%ProgramFiles%\CADThumb` and `HKLM` (required for reliable thumbnail generation on Windows 11 24H2).
   - If you cancel UAC or have no Administrator rights, CADThumb automatically falls back to per-user registration (`%LOCALAPPDATA%\CADThumb` + `HKCU`).
   - Subsequent color, background, or extension changes do **not** require UAC.

### Linux (GNOME Files / Thunar / Nemo / Caja)
- **Debian / Ubuntu (`.deb`)**:
  ```bash
  sudo apt install ./cadthumb_*_amd64.deb
  ```
- **Any Linux distro (`.tar.gz`, no root required)**:
  ```bash
  tar -xzf CADThumb-Linux-x64.tar.gz
  cd CADThumb-Linux-x64
  ./install.sh
  ```
  Launch **CADThumb** from your app menu (or run `cadthumb-setup`) to customize extensions, model colors, and background style with the same modern GUI. To uninstall: `./uninstall.sh`.

### macOS (Finder Quick Look, macOS 12+ Universal arm64 / x86_64)
1. Download and unzip **`CADThumb-macOS-universal.zip`** from [Releases](https://github.com/Mithril-3d/CADThumb/releases), then drag **`CADThumb.app`** to `/Applications` (a bilingual `README_macOS.txt` is included inside the ZIP).
2. Double-click `CADThumb.app`. Because this open-source build is ad-hoc signed, if macOS blocks it on first launch (**no terminal required**): close the dialog, open **System Settings → Privacy & Security**, scroll down, and click **Open Anyway**.
3. Choose extensions, model colors, and background style in the CADThumb settings window, then click **Apply**. If thumbnails do not appear in Finder, enable **CADThumb Quick Look** in **System Settings → General → Login Items & Extensions → Quick Look**.
   *(Note: On macOS, built-in Apple Quick Look previews such as `.stl` take precedence over third-party extensions; formats like `.step`, `.3mf`, `.gcode`, and `.sc` are rendered by CADThumb.)*

### What happens behind the scenes (Windows)?
- On first install or when updating `CADThumb.dll`, `CADThumb-Setup.exe` elevates once via UAC (`--register-machine`) to deploy `CADThumb.dll` into `%ProgramFiles%\CADThumb\`, register its COM CLSID in `HKLM\SOFTWARE\Classes\CLSID` and `Shell Extensions\Approved`, and remove any conflicting `HKCU` CLSID key.
- If UAC is cancelled or unavailable, it automatically falls back to `%LOCALAPPDATA%\CADThumb\CADThumb.dll` + `HKCU\Software\Classes\CLSID` with AppContainer permissions.
- Per-extension handler toggles, colors, and background settings are stored in `HKCU` and never trigger UAC once the current DLL is registered (identical DLL bytes skip rewriting completely).
- **You can delete the downloaded `CADThumb-Setup.exe` (e.g. from your Desktop or Downloads) after applying** — thumbnails will keep working.
- To change colors or extensions later, run `%LOCALAPPDATA%\CADThumb\CADThumb-Setup.exe`.

### Upgrading & Uninstall
- **Upgrading**: Simply install or replace with the newer version on any OS — your colors, background settings, and original handler backups are preserved cleanly.
- **Windows Uninstall**: Open **Windows Settings → Apps → Installed apps → CADThumb → Uninstall** (or click **Uninstall** inside `CADThumb-Setup.exe`). If registered in `HKLM`, it elevates once (`--unregister-machine`) to remove `HKLM` entries and `%ProgramFiles%\CADThumb`, then removes `HKCU` entries and automatically restores previous handlers (such as `F3D` or `Bambu Studio`).
- **macOS Uninstall**: Click **Uninstall** in `CADThumb.app` to remove settings, then move `/Applications/CADThumb.app` to Trash (the bundled Quick Look extension is removed with it).
- **Linux Uninstall**: Run `sudo apt remove cadthumb` (`.deb`) or `./uninstall.sh` (`.tar.gz`).

---

## CLI Usage

```powershell
# Silent install (unassigned recommended formats only)
.\CADThumb-Setup.exe --install

# Uninstall and restore previous handlers
.\CADThumb-Setup.exe --uninstall

# Render any supported file directly to PNG for testing
# Syntax: --render <input> <output.png> [size] [#RRGGBB] [light|white|dark|transparent|#RRGGBB]
.\CADThumb-Setup.exe --render model.step preview.png 256 #2EA880 transparent
```

---

## Build from Source

Requirements: Windows x64 + Rust (`x86_64-pc-windows-msvc`)

```powershell
.\build.ps1
cargo test --release
```

Outputs are written to `dist\CADThumb-Setup.exe` and `dist\CADThumb-Windows-x64.zip`.

---

## License

[GNU General Public License v3.0 (GPL-3.0)](LICENSE)
