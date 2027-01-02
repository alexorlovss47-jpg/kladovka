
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
            // anchor приходит в экранных координатах «сверху-слева» (CSS px = points);
            // для Cocoa нужен «снизу-слева»
            func cocoaPoint(_ top: NSPoint) -> NSPoint {
                for s in NSScreen.screens where NSRect(x: s.frame.minX, y: NSScreen.screens[0].frame.maxY - s.frame.maxY - s.frame.height + NSScreen.screens[0].frame.maxY, width: s.frame.width, height: s.frame.height).contains(NSPoint(x: top.x, y: top.y)) {
                    // упрощённо: одиночный дисплей — главный экран
                }
                let primary = NSScreen.screens.first?.frame ?? NSRect(x:0,y:0,width:1440,height:900)
                return NSPoint(x: top.x, y: max(primary.minY + 40, primary.height - top.y))
            }
            let pt = anchor.map(cocoaPoint) ?? { let s = NSScreen.main?.frame ?? NSRect(x:0,y:0,width:800,height:600); return NSPoint(x: s.maxX - 120, y: s.maxY - 60) }()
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
    if let a = anchor, let primary = NSScreen.screens.first?.frame {
        alert.window.setFrameTopLeftPoint(NSPoint(x: min(a.x + 20, primary.maxX - 340), y: max(primary.minY + 20, primary.height - a.y - 200)))
    }
    let resp = alert.runModal()
    guard resp == .alertFirstButtonReturn else { return nil }
    let idx = popup.indexOfSelectedItem
    guard idx >= 0, idx < urls.count else { return nil }
    return urls[idx]
}
