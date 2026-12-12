# Changelog

All notable changes to **CADThumb** are documented in this file.

## [2.3.2] - 2026-12-12

- **macOS GUI**: Marked `.stl` as **OS default wins** with a locked toggle and a clear note in all 6 languages explaining that macOS's built-in Quick Look preview takes priority over third-party extensions.
- **Setup GUI**: Display the full 3-digit version badge (e.g. `v2.3.2`) instead of a hardcoded minor version.
- **Setup GUI**: Simplified the bottom status bar on macOS and Linux (omitting the Windows-specific handler backup message).

## [2.3.1] - 2026-12-12

- **macOS**: Fixed `.3mf`, `.sc`, `.fcstd`, and `.f3d` UTI definitions so Finder no longer treats them as ZIP archives; added major slicer UTIs (Bambu Studio, OrcaSlicer, PrusaSlicer) and mirrored `config.ini` into the App Sandbox container.
- **Linux**: Fixed MIME definitions for `.3mf`, `.sc`, `.fcstd`, and `.f3d` to prevent `application/zip` / `text/plain` overrides, and added `disabled` extension support for `.deb` installations.
- **Docs**: Documented macOS `.stl` native Quick Look priority and updated `README_macOS.txt` / READMEs.

## [2.3.0] - 2026-12-12

- **Unified Modern GUI**: Brought the WebView settings GUI (live 3D preview, per-extension colors, background styles, extension toggles, 6 languages, dark mode) to **macOS** (`WKWebView`) and **Linux** (WebKitGTK `cadthumb-setup`).
- **macOS**: Added `README_macOS.txt` inside the release ZIP with terminal-free first-launch instructions.
- **Linux**: Registered `CADThumb` in the application menu (`cadthumb.desktop`) for both `.deb` and `.tar.gz` packages.

## [2.2.2] - 2026-12-12

- **Setup GUI**: Highlighted the hybrid mode note in bold red for `.3mf`, `.gcode`, and `.bgcode`.

## [2.2.1] - 2026-12-12

- **macOS**: Auto-detected OS language with English fallback.
- **Docs**: Added v2.2 setup UI screenshot and refreshed README badges.

## [2.2.0] - 2026-12-12

- **Cross-Platform**: Added **Linux** XDG thumbnailer (`cadthumb-thumbnailer`, `.deb` and `.tar.gz`) and **macOS** Quick Look extension (`CADThumb.app` + `QuickLookExtension.appex`).
- **CI**: Added automated 3-OS build & release workflow via GitHub Actions.

## [2.1.0] - 2026-12-11

- **Setup GUI**: Modernized the Windows setup UI with WebView2 live 3D preview, per-extension color pickers, background styles (including transparent), and linked `.gco` to `.gcode`.

## [2.0.0] - 2026-12-11

- **Initial Release**: Native Rust 3D & CAD thumbnail provider for Windows (`cadthumb-core`, `cadthumb-shell`, `cadthumb-setup`) supporting 22 formats with no .NET runtime and no background daemon.
