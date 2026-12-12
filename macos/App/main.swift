import AppKit
import Foundation
import WebKit

private struct FormatSpec {
    let ext: String
    let cat: String
    let embedded: Bool
    let hybrid: Bool
    let recommended: Bool
    let defaultColor: String
}

private let FORMATS: [FormatSpec] = [
    FormatSpec(ext: ".stl",    cat: "mesh",   embedded: false, hybrid: false, recommended: true,  defaultColor: "#3A94CC"),
    FormatSpec(ext: ".3mf",    cat: "mesh",   embedded: false, hybrid: true,  recommended: true,  defaultColor: "#4A86E8"),
    FormatSpec(ext: ".step",   cat: "cad",    embedded: false, hybrid: false, recommended: true,  defaultColor: "#2EA880"),
    FormatSpec(ext: ".stp",    cat: "cad",    embedded: false, hybrid: false, recommended: true,  defaultColor: "#2EA880"),
    FormatSpec(ext: ".sc",     cat: "cad",    embedded: true,  hybrid: false, recommended: true,  defaultColor: "#3A94CC"),
    FormatSpec(ext: ".gcode",  cat: "slicer", embedded: false, hybrid: true,  recommended: true,  defaultColor: "#D96E3E"),
    FormatSpec(ext: ".bgcode", cat: "slicer", embedded: false, hybrid: true,  recommended: true,  defaultColor: "#D96E3E"),
    FormatSpec(ext: ".obj",    cat: "mesh",   embedded: false, hybrid: false, recommended: true,  defaultColor: "#E07A38"),
    FormatSpec(ext: ".ply",    cat: "mesh",   embedded: false, hybrid: false, recommended: true,  defaultColor: "#9C66CC"),
    FormatSpec(ext: ".amf",    cat: "mesh",   embedded: false, hybrid: false, recommended: true,  defaultColor: "#3EA6B8"),
    FormatSpec(ext: ".off",    cat: "mesh",   embedded: false, hybrid: false, recommended: true,  defaultColor: "#78909C"),
    FormatSpec(ext: ".glb",    cat: "mesh",   embedded: false, hybrid: false, recommended: true,  defaultColor: "#5E9CD3"),
    FormatSpec(ext: ".gltf",   cat: "mesh",   embedded: false, hybrid: false, recommended: true,  defaultColor: "#5E9CD3"),
    FormatSpec(ext: ".vrm",    cat: "mesh",   embedded: false, hybrid: false, recommended: true,  defaultColor: "#C268A8"),
    FormatSpec(ext: ".fcstd",  cat: "cad",    embedded: true,  hybrid: false, recommended: true,  defaultColor: "#3A94CC"),
    FormatSpec(ext: ".f3d",    cat: "cad",    embedded: true,  hybrid: false, recommended: true,  defaultColor: "#3A94CC"),
    FormatSpec(ext: ".blend",  cat: "mesh",   embedded: true,  hybrid: false, recommended: true,  defaultColor: "#3A94CC"),
    FormatSpec(ext: ".dxf",    cat: "cad",    embedded: false, hybrid: false, recommended: true,  defaultColor: "#3482C4"),
    FormatSpec(ext: ".sldprt", cat: "cad",    embedded: true,  hybrid: false, recommended: false, defaultColor: "#3A94CC"),
    FormatSpec(ext: ".sldasm", cat: "cad",    embedded: true,  hybrid: false, recommended: false, defaultColor: "#3A94CC"),
    FormatSpec(ext: ".slddrw", cat: "cad",    embedded: true,  hybrid: false, recommended: false, defaultColor: "#3A94CC"),
]

// Formats whose Finder thumbnails are always produced by Apple's built-in Quick Look
// (system previews take priority over third-party extensions on macOS).
private let MACOS_NATIVE_EXTS: Set<String> = [".stl"]

private func detectLangCode() -> String {
    let raw = (Locale.preferredLanguages.first ?? "en").lowercased()
    if raw.hasPrefix("ja") { return "ja" }
    if raw.hasPrefix("zh") { return "zh" }
    if raw.hasPrefix("ko") { return "ko" }
    if raw.hasPrefix("de") { return "de" }
    if raw.hasPrefix("fr") { return "fr" }
    return "en"
}

private func parseHex(_ hex: String) -> (UInt8, UInt8, UInt8)? {
    let s = hex.trimmingCharacters(in: .whitespacesAndNewlines).replacingOccurrences(of: "#", with: "")
    guard s.count == 6, let v = UInt32(s, radix: 16) else { return nil }
    return (UInt8((v >> 16) & 0xFF), UInt8((v >> 8) & 0xFF), UInt8(v & 0xFF))
}

private func jsonEscape(_ s: String) -> String {
    var out = "\""
    for ch in s {
        switch ch {
        case "\"": out += "\\\""
        case "\\": out += "\\\\"
        case "\n": out += "\\n"
        case "\r": out += "\\r"
        default: out.append(ch)
        }
    }
    out += "\""
    return out
}

private func configFileURL() -> URL {
    FileManager.default.homeDirectoryForCurrentUser
        .appendingPathComponent("Library/Application Support/CADThumb/config.ini")
}

private func sandboxedExtensionConfigURL() -> URL {
    FileManager.default.homeDirectoryForCurrentUser
        .appendingPathComponent("Library/Containers/io.github.mithril3d.CADThumb.QuickLookExtension/Data/Library/Application Support/CADThumb/config.ini")
}

private struct SavedConfig {
    var bgStyle: UInt32 = 0
    var bgColor: String = "#F0F4F8"
    var colors: [String: String] = [:]
    var disabled: Set<String> = []
    var hasConfig: Bool = false
}

private func loadConfig() -> SavedConfig {
    var cfg = SavedConfig()
    guard let text = try? String(contentsOf: configFileURL(), encoding: .utf8) else {
        return cfg
    }
    cfg.hasConfig = true
    for raw in text.split(whereSeparator: \.isNewline) {
        let line = raw.trimmingCharacters(in: .whitespaces)
        if line.isEmpty || line.hasPrefix("#") || line.hasPrefix(";") { continue }
        guard let eq = line.firstIndex(of: "=") else { continue }
        let key = line[..<eq].trimmingCharacters(in: .whitespaces).lowercased()
        let val = line[line.index(after: eq)...].trimmingCharacters(in: .whitespaces)
        if key == "background" {
            switch val.lowercased() {
            case "white": cfg.bgStyle = 1
            case "dark": cfg.bgStyle = 2
            case "transparent": cfg.bgStyle = 3
            case "light", "gradient": cfg.bgStyle = 0
            default:
                if parseHex(val) != nil {
                    cfg.bgStyle = 4
                    cfg.bgColor = val.hasPrefix("#") ? val.uppercased() : "#\(val.uppercased())"
                }
            }
        } else if key == "disabled" {
            for item in val.split(separator: ",") {
                let ext = item.trimmingCharacters(in: .whitespaces)
                    .trimmingCharacters(in: CharacterSet(charactersIn: "."))
                    .lowercased()
                if !ext.isEmpty { cfg.disabled.insert(ext) }
            }
        } else if key.hasPrefix("color.") {
            let ext = String(key.dropFirst("color.".count))
            if parseHex(val) != nil {
                cfg.colors[ext] = val.hasPrefix("#") ? val.uppercased() : "#\(val.uppercased())"
            }
        }
    }
    return cfg
}

private func refreshQuickLookCache() {
    DispatchQueue.global(qos: .utility).async {
        for args in [["-r"], ["-r", "cache"]] {
            let p = Process()
            p.executableURL = URL(fileURLWithPath: "/usr/bin/qlmanage")
            p.arguments = args
            p.standardOutput = Pipe()
            p.standardError = Pipe()
            try? p.run()
            p.waitUntilExit()
        }
    }
}

final class AppDelegate: NSObject, NSApplicationDelegate, WKScriptMessageHandler {
    private var window: NSWindow!
    private var webView: WKWebView!

    func applicationDidFinishLaunching(_ notification: Notification) {
        window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 920, height: 620),
            styleMask: [.titled, .closable, .miniaturizable, .resizable],
            backing: .buffered,
            defer: false
        )
        window.minSize = NSSize(width: 780, height: 520)
        window.title = "CADThumb"
        window.center()

        let contentController = WKUserContentController()
        let bridge = WKUserScript(
            source: "window.ipc = { postMessage: function(m) { window.webkit.messageHandlers.cadthumb.postMessage(m); } };",
            injectionTime: .atDocumentStart,
            forMainFrameOnly: true
        )
        contentController.addUserScript(bridge)
        contentController.add(self, name: "cadthumb")

        let webCfg = WKWebViewConfiguration()
        webCfg.userContentController = contentController

        webView = WKWebView(frame: window.contentView!.bounds, configuration: webCfg)
        webView.autoresizingMask = [.width, .height]
        window.contentView = webView

        if let htmlUrl = Bundle.main.url(forResource: "ui", withExtension: "html"),
           let html = try? String(contentsOf: htmlUrl, encoding: .utf8) {
            webView.loadHTMLString(html, baseURL: htmlUrl.deletingLastPathComponent())
        }

        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        true
    }

    private func evalJS(_ script: String) {
        DispatchQueue.main.async { [weak self] in
            self?.webView?.evaluateJavaScript(script, completionHandler: nil)
        }
    }

    private func buildHandlersJSON(disabled: Set<String>) -> String {
        let items = FORMATS.map { f -> String in
            let key = String(f.ext.dropFirst())
            let handler = MACOS_NATIVE_EXTS.contains(f.ext) ? "macOS" : (disabled.contains(key) ? "" : "CADThumb")
            return "{\"ext\":\(jsonEscape(f.ext)),\"handler\":\(jsonEscape(handler))}"
        }
        return "[\(items.joined(separator: ","))]"
    }

    private func buildInitJSON() -> String {
        let lang = detectLangCode()
        let cfg = loadConfig()
        let appVersion = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""

        var iconUrl = ""
        if let iconPath = Bundle.main.url(forResource: "CADThumb", withExtension: "png"),
           let data = try? Data(contentsOf: iconPath) {
            iconUrl = "data:image/png;base64,\(data.base64EncodedString())"
        }

        let items = FORMATS.map { f -> String in
            let key = String(f.ext.dropFirst())
            let osNative = MACOS_NATIVE_EXTS.contains(f.ext)
            let checked = osNative ? false : (cfg.hasConfig ? !cfg.disabled.contains(key) : f.recommended)
            let handler = osNative ? "macOS" : (checked ? "CADThumb" : "")
            let color = cfg.colors[key] ?? f.defaultColor
            return "{\"ext\":\(jsonEscape(f.ext)),\"cat\":\(jsonEscape(f.cat)),\"handler\":\(jsonEscape(handler)),\"checked\":\(checked ? "true" : "false"),\"embedded\":\(f.embedded ? "true" : "false"),\"hybrid\":\(f.hybrid ? "true" : "false"),\"recommended\":\(f.recommended ? "true" : "false"),\"color\":\(jsonEscape(color)),\"osOverride\":\(osNative ? "true" : "false")}"
        }

        return "{\"lang\":\(jsonEscape(lang)),\"bgStyle\":\(cfg.bgStyle),\"bgColor\":\(jsonEscape(cfg.bgColor)),\"iconDataUrl\":\(jsonEscape(iconUrl)),\"platform\":\"macos\",\"version\":\(jsonEscape(appVersion)),\"formats\":[\(items.joined(separator: ","))]}"
    }

    func userContentController(_ userContentController: WKUserContentController, didReceive message: WKScriptMessage) {
        guard let msg = message.body as? String else { return }

        if msg == "init" {
            evalJS("window.__onInit(\(buildInitJSON()));")
            return
        }

        if msg.hasPrefix("preview|") {
            let parts = msg.dropFirst("preview|".count).split(separator: "|").map(String.init)
            guard parts.count >= 3 else { return }
            let col = parseHex(parts[0]) ?? (58, 148, 204)
            let bgStyle = UInt32(parts[1]) ?? 0
            let bgCol = parseHex(parts[2]) ?? (240, 244, 248)

            var ptr: UnsafeMutablePointer<UInt8>? = nil
            var len: Int = 0
            let rc = cadthumb_render_preview_png(
                220, col.0, col.1, col.2, bgStyle, bgCol.0, bgCol.1, bgCol.2, &ptr, &len
            )
            if rc == 0, let p = ptr, len > 0 {
                let data = Data(bytes: p, count: len)
                cadthumb_free_bytes(p, len)
                let url = "data:image/png;base64,\(data.base64EncodedString())"
                evalJS("window.__onPreview(\(jsonEscape(url)));")
            }
            return
        }

        if msg.hasPrefix("apply|") {
            let rest = String(msg.dropFirst("apply|".count))
            let parts = rest.split(separator: "|", maxSplits: 2, omittingEmptySubsequences: false).map(String.init)
            guard parts.count == 3 else { return }
            let bgStyle = UInt32(parts[0]) ?? 0
            let bgColor = parts[1].uppercased()

            var disabled: Set<String> = []
            var colors: [String: String] = [:]
            for item in parts[2].split(separator: ",") {
                let kv = item.split(separator: ":").map(String.init)
                if kv.count == 3 {
                    let key = kv[0].trimmingCharacters(in: CharacterSet(charactersIn: ".")).lowercased()
                    if kv[1] != "1" {
                        disabled.insert(key)
                    }
                    if parseHex(kv[2]) != nil {
                        colors[key] = kv[2].uppercased()
                    }
                }
            }

            let bgStr: String
            switch bgStyle {
            case 1: bgStr = "white"
            case 2: bgStr = "dark"
            case 3: bgStr = "transparent"
            case 4: bgStr = bgColor
            default: bgStr = "light"
            }

            var ini = "# CADThumb configuration\nbackground = \(bgStr)\n"
            if !disabled.isEmpty {
                ini += "disabled = \(disabled.sorted().joined(separator: ","))\n"
            }
            for f in FORMATS {
                let key = String(f.ext.dropFirst())
                if let hex = colors[key] {
                    ini += "color.\(key) = \(hex)\n"
                    if key == "gcode" {
                        ini += "color.gco = \(hex)\n"
                    }
                }
            }

            let url = configFileURL()
            do {
                try FileManager.default.createDirectory(
                    at: url.deletingLastPathComponent(),
                    withIntermediateDirectories: true
                )
                try ini.write(to: url, atomically: true, encoding: .utf8)
                // Also mirror into the sandboxed Quick Look extension container so it reads custom colors/background
                let extUrl = sandboxedExtensionConfigURL()
                try? FileManager.default.createDirectory(
                    at: extUrl.deletingLastPathComponent(),
                    withIntermediateDirectories: true
                )
                try? ini.write(to: extUrl, atomically: true, encoding: .utf8)
                refreshQuickLookCache()
                evalJS("window.__onApplied({\"ok\":true,\"handlers\":\(buildHandlersJSON(disabled: disabled))});")
            } catch {
                evalJS("window.__onApplied({\"ok\":false,\"error\":\(jsonEscape(error.localizedDescription))});")
            }
            return
        }

        if msg == "uninstall" {
            try? FileManager.default.removeItem(at: configFileURL())
            try? FileManager.default.removeItem(at: sandboxedExtensionConfigURL())
            let allDisabled = Set(FORMATS.map { String($0.ext.dropFirst()) })
            if let url = URL(string: "x-apple.systempreferences:com.apple.ExtensionsPreferences") {
                NSWorkspace.shared.open(url)
            }
            evalJS("window.__onUninstalled({\"ok\":true,\"handlers\":\(buildHandlersJSON(disabled: allDisabled))});")
        }
    }
}

let app = NSApplication.shared
app.setActivationPolicy(.regular)
let delegate = AppDelegate()
app.delegate = delegate
app.run()
