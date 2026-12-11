import AppKit

private struct Strings {
    let heading: String
    let body: String
    let openExt: String
    let openCfg: String
    let quit: String
}

private func detectStrings() -> Strings {
    let lang = (Locale.preferredLanguages.first ?? "en").lowercased()
    if lang.hasPrefix("ja") {
        return Strings(
            heading: "CADThumb Quick Look 拡張",
            body:
                "全 22 種類の 3D / CAD フォーマットを macOS Quick Look に登録しました：\n" +
                "STL, 3MF, STEP/STP, OBJ, PLY, AMF, OFF, G-code/BGCODE, glTF/GLB/VRM, DXF, SolidCraft (.sc), FreeCAD, Fusion 360, Blender, SOLIDWORKS。\n\n" +
                "サムネイルが表示されない場合は、「システム設定 → 一般 → ログイン項目と機能拡張 → クイックルック」で \"CADThumb Quick Look\" を有効にしてください。",
            openExt: "機能拡張の設定を開く",
            openCfg: "設定フォルダを開く",
            quit: "終了"
        )
    }
    if lang.hasPrefix("zh") {
        return Strings(
            heading: "CADThumb Quick Look 扩展",
            body:
                "已向 macOS Quick Look 注册 22 种 3D / CAD 格式：\n" +
                "STL, 3MF, STEP/STP, OBJ, PLY, AMF, OFF, G-code/BGCODE, glTF/GLB/VRM, DXF, SolidCraft (.sc), FreeCAD, Fusion 360, Blender, SOLIDWORKS。\n\n" +
                "如果未自动显示缩略图，请在「系统设置 → 通用 → 登录项与扩展 → 快速查看」中启用 \"CADThumb Quick Look\"。",
            openExt: "打开扩展设置",
            openCfg: "打开配置文件夹",
            quit: "退出"
        )
    }
    if lang.hasPrefix("ko") {
        return Strings(
            heading: "CADThumb Quick Look 확장 프로그램",
            body:
                "22종의 3D / CAD 형식이 macOS Quick Look에 등록되었습니다:\n" +
                "STL, 3MF, STEP/STP, OBJ, PLY, AMF, OFF, G-code/BGCODE, glTF/GLB/VRM, DXF, SolidCraft (.sc), FreeCAD, Fusion 360, Blender, SOLIDWORKS.\n\n" +
                "썸네일이 자동으로 표시되지 않으면 '시스템 설정 → 일반 → 로그인 항목 및 확장 프로그램 → 훑어보기'에서 \"CADThumb Quick Look\"을 활성화하세요.",
            openExt: "확장 설정 열기",
            openCfg: "설정 폴더 열기",
            quit: "종료"
        )
    }
    if lang.hasPrefix("de") {
        return Strings(
            heading: "CADThumb Quick Look-Erweiterung",
            body:
                "CADThumb ist für 22 3D- und CAD-Formate in macOS Quick Look registriert:\n" +
                "STL, 3MF, STEP/STP, OBJ, PLY, AMF, OFF, G-code/BGCODE, glTF/GLB/VRM, DXF, SolidCraft (.sc), FreeCAD, Fusion 360, Blender, SOLIDWORKS.\n\n" +
                "Aktivieren Sie \"CADThumb Quick Look\" unter Systemeinstellungen → Allgemein → Anmeldeobjekte & Erweiterungen → Übersicht, falls keine Vorschau erscheint.",
            openExt: "Erweiterungen öffnen",
            openCfg: "Konfigurationsordner",
            quit: "Beenden"
        )
    }
    if lang.hasPrefix("fr") {
        return Strings(
            heading: "Extension Quick Look CADThumb",
            body:
                "CADThumb est enregistré dans macOS Quick Look pour 22 formats 3D / CAO :\n" +
                "STL, 3MF, STEP/STP, OBJ, PLY, AMF, OFF, G-code/BGCODE, glTF/GLB/VRM, DXF, SolidCraft (.sc), FreeCAD, Fusion 360, Blender, SOLIDWORKS.\n\n" +
                "Activez « CADThumb Quick Look » dans Réglages Système → Général → Ouverture et extensions → Coup d’œil si les miniatures n’apparaissent pas.",
            openExt: "Ouvrir les extensions",
            openCfg: "Dossier de config",
            quit: "Quitter"
        )
    }
    return Strings(
        heading: "CADThumb Quick Look Extension",
        body:
            "CADThumb is registered with macOS Quick Look for 22 3D & CAD formats:\n" +
            "STL, 3MF, STEP/STP, OBJ, PLY, AMF, OFF, G-code/BGCODE, glTF/GLB/VRM, DXF, SolidCraft (.sc), FreeCAD, Fusion 360, Blender, and SOLIDWORKS.\n\n" +
            "Enable \"CADThumb Quick Look\" in System Settings → General → Login Items & Extensions → Quick Look if thumbnails do not appear automatically.",
        openExt: "Open Extensions Settings",
        openCfg: "Open Config Folder",
        quit: "Quit"
    )
}

final class AppDelegate: NSObject, NSApplicationDelegate {
    private var window: NSWindow!

    func applicationDidFinishLaunching(_ notification: Notification) {
        let ver = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "2.2.0"
        let s = detectStrings()

        window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 520, height: 280),
            styleMask: [.titled, .closable, .miniaturizable],
            backing: .buffered,
            defer: false
        )
        window.title = "CADThumb v\(ver)"
        window.center()

        let root = NSView(frame: window.contentView!.bounds)
        root.autoresizingMask = [.width, .height]

        let title = NSTextField(labelWithString: s.heading)
        title.font = NSFont.systemFont(ofSize: 16, weight: .semibold)
        title.frame = NSRect(x: 24, y: 224, width: 472, height: 26)
        root.addSubview(title)

        let desc = NSTextField(wrappingLabelWithString: s.body)
        desc.font = NSFont.systemFont(ofSize: 12.5)
        desc.textColor = .secondaryLabelColor
        desc.frame = NSRect(x: 24, y: 80, width: 472, height: 132)
        root.addSubview(desc)

        let extBtn = NSButton(title: s.openExt, target: self, action: #selector(openExtensions))
        extBtn.bezelStyle = .rounded
        extBtn.frame = NSRect(x: 24, y: 24, width: 204, height: 32)
        root.addSubview(extBtn)

        let cfgBtn = NSButton(title: s.openCfg, target: self, action: #selector(openConfigFolder))
        cfgBtn.bezelStyle = .rounded
        cfgBtn.frame = NSRect(x: 238, y: 24, width: 164, height: 32)
        root.addSubview(cfgBtn)

        let quitBtn = NSButton(title: s.quit, target: NSApp, action: #selector(NSApplication.terminate(_:)))
        quitBtn.bezelStyle = .rounded
        quitBtn.frame = NSRect(x: 412, y: 24, width: 84, height: 32)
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
