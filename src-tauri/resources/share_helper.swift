
import AppKit

let args = Array(CommandLine.arguments.dropFirst())
let mode = args.first ?? ""
// опциональный якорь "x,y" сразу после режима — экранные координаты клика
var anchor: NSPoint? = nil
var rest = Array(args.dropFirst())
if let a = rest.first, a.contains(",") {
    let parts = a.split(separator: ",").compactMap { Double($0) }
    if parts.count == 2 { anchor = NSPoint(x: parts[0], y: parts[1]) }
    rest.removeFirst()
}
let paths = rest.map { URL(fileURLWithPath: $0) }

final class Delegate: NSObject, NSApplicationDelegate {
    let mode: String
    let paths: [URL]
    let anchor: NSPoint?
    init(mode: String, paths: [URL], anchor: NSPoint?) { self.mode = mode; self.paths = paths; self.anchor = anchor; super.init() }
    func applicationDidFinishLaunching(_ n: Notification) {
        if mode == "share" {
            let items: [NSURL] = paths.map { $0 as NSURL }
            let picker = NSSharingServicePicker(items: items)
            let pt = anchor ?? { let s = NSScreen.main?.frame ?? NSRect(x:0,y:0,width:800,height:600); return NSPoint(x: s.maxX - 120, y: s.maxY - 60) }()
            let win = NSWindow(contentRect: NSRect(x: pt.x, y: pt.y, width: 1, height: 1),
                               styleMask: [], backing: .buffered, defer: false)
            win.orderBack(nil)
            picker.show(relativeTo: NSRect(x: 0, y: 0, width: 1, height: 1), of: win.contentView!, preferredEdge: .minY)
        } else if mode == "openwith" {
            guard let p = paths.first else { exit(1) }
            let ws = NSWorkspace.shared
            // Все приложения, которые умеют открывать этот файл (как подменю Finder).
            let apps = ws.urlsForApplications(toOpen: p)
            let choice = presentChooser(file: p, apps: apps, anchor: anchor)
            guard let appURL = choice else { exit(0) }
            ws.open([p], withApplicationAt: appURL, configuration: NSWorkspace.OpenConfiguration())
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { NSApp.terminate(nil) }
        }
    }
}
let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let delegate = Delegate(mode: mode, paths: paths, anchor: anchor)
app.delegate = delegate  // anchor passed via init
app.run()

private func presentChooser(file: URL, apps: [URL], anchor: NSPoint?) -> URL? {
    let names = apps.map { $0.deletingPathExtension().lastPathComponent }
    // Дефолтное приложение показываем первым.
    var rows = [String]()
    var urls = [URL]()
    if let def = NSWorkspace.shared.urlForApplication(toOpen: file) {
        rows.append("(по умолчанию) \(def.deletingPathExtension().lastPathComponent)")
        urls.append(def)
    }
    for (i, a) in apps.enumerated() where !urls.contains(a) {
        rows.append(names[i]); urls.append(a)
    }
    let alert = NSAlert()
    alert.messageText = "Открыть «\(file.lastPathComponent)» в:"
    alert.addButton(withTitle: "Открыть")
    alert.addButton(withTitle: "Отмена")
    let scroll = NSScrollView(frame: NSRect(x: 0, y: 0, width: 260, height: 200))
    let list = NSTableView()
    let col = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("c"))
    list.addTableColumn(col); list.headerView = nil
    scroll.documentView = list
    alert.accessoryView = scroll
    // простой список: используем NSPopUpButton — надёжнее таблицы
    let popup = NSPopUpButton(frame: NSRect(x: 0, y: 0, width: 260, height: 26))
    popup.addItems(withTitles: rows)
    popup.selectItem(at: 0)
    alert.accessoryView = popup
    alert.window.initialFirstResponder = popup
    if let a = anchor, let screen = NSScreen.main?.frame {
        alert.window.setFrameTopLeftPoint(NSPoint(x: min(a.x + 20, screen.maxX - 340), y: min(a.y + 20, screen.maxY - 20)))
    }
    let resp = alert.runModal()
    guard resp == .alertFirstButtonReturn else { return nil }
    let idx = popup.indexOfSelectedItem
    guard idx >= 0, idx < urls.count else { return nil }
    return urls[idx]
}
