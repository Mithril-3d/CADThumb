import AppKit

final class AppDelegate: NSObject, NSApplicationDelegate {
    private var window: NSWindow!

    func applicationDidFinishLaunching(_ notification: Notification) {
        let ver = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "2.2.0"

        window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 460, height: 270),
            styleMask: [.titled, .closable, .miniaturizable],
            backing: .buffered,
            defer: false
        )
        window.title = "CADThumb v\(ver)"
        window.center()

        let root = NSView(frame: window.contentView!.bounds)
        root.autoresizingMask = [.width, .height]

        let title = NSTextField(labelWithString: "CADThumb Quick Look Extension")
        title.font = NSFont.systemFont(ofSize: 16, weight: .semibold)
        title.frame = NSRect(x: 24, y: 214, width: 412, height: 26)
        root.addSubview(title)

        let desc = NSTextField(wrappingLabelWithString:
            "CADThumb is registered with macOS Quick Look for 22 3D & CAD formats:\n" +
            "STL, 3MF, STEP/STP, OBJ, PLY, AMF, OFF, G-code/BGCODE, glTF/GLB/VRM, DXF, SolidCraft (.sc), FreeCAD, Fusion 360, Blender, and SOLIDWORKS.\n\n" +
            "Enable \"CADThumb Quick Look\" in System Settings → General → Login Items & Extensions → Quick Look if thumbnails do not appear automatically."
        )
        desc.font = NSFont.systemFont(ofSize: 12.5)
        desc.textColor = .secondaryLabelColor
        desc.frame = NSRect(x: 24, y: 82, width: 412, height: 122)
        root.addSubview(desc)

        let extBtn = NSButton(title: "Open Extensions Settings", target: self, action: #selector(openExtensions))
        extBtn.bezelStyle = .rounded
        extBtn.frame = NSRect(x: 24, y: 24, width: 196, height: 32)
        root.addSubview(extBtn)

        let cfgBtn = NSButton(title: "Open Config Folder", target: self, action: #selector(openConfigFolder))
        cfgBtn.bezelStyle = .rounded
        cfgBtn.frame = NSRect(x: 230, y: 24, width: 146, height: 32)
        root.addSubview(cfgBtn)

        let quitBtn = NSButton(title: "Quit", target: NSApp, action: #selector(NSApplication.terminate(_:)))
        quitBtn.bezelStyle = .rounded
        quitBtn.frame = NSRect(x: 386, y: 24, width: 52, height: 32)
        root.addSubview(quitBtn)

        window.contentView = root
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
    }

    @objc private func openExtensions() {
        if let url = URL(string: "x-apple.systempreferences:com.apple.ExtensionsPreferences") {
            NSWorkspace.shared.open(url)
        }
    }

    @objc private func openConfigFolder() {
        let dir = FileManager.default.homeDirectoryForCurrentUser
            .appendingPathComponent("Library/Application Support/CADThumb", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let cfg = dir.appendingPathComponent("config.ini")
        if !FileManager.default.fileExists(atPath: cfg.path) {
            let sample = "# CADThumb configuration\n# background = light | white | dark | transparent | #RRGGBB\nbackground = light\n# color.stl = #3A94CC\n# color.step = #2EA880\n"
            try? sample.write(to: cfg, atomically: true, encoding: .utf8)
        }
        NSWorkspace.shared.open(dir)
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        true
    }
}

let app = NSApplication.shared
app.setActivationPolicy(.regular)
let delegate = AppDelegate()
app.delegate = delegate
app.run()
