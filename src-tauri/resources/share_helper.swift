
import AppKit

let mode = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : ""
let paths = CommandLine.arguments.dropFirst(2).map { URL(fileURLWithPath: $0) }

final class Delegate: NSObject, NSApplicationDelegate {
    let mode: String
    let paths: [URL]
    init(mode: String, paths: [URL]) { self.mode = mode; self.paths = paths; super.init() }
    func applicationDidFinishLaunching(_ n: Notification) {
        if mode == "share" {
            let items: [NSURL] = paths.map { $0 as NSURL }
            let picker = NSSharingServicePicker(items: items)
            let win = NSWindow(contentRect: NSRect(x: 200, y: 200, width: 1, height: 1),
                               styleMask: [], backing: .buffered, defer: false)
            win.orderBack(nil)
            picker.show(relativeTo: NSRect(x: 0, y: 0, width: 1, height: 1), of: win.contentView!, preferredEdge: .minY)
        } else if mode == "openwith" {
            guard let p = paths.first else { exit(1) }
            let ws = NSWorkspace.shared
            // Все приложения, которые умеют открывать этот файл (как подменю Finder).
            let apps = ws.urlsForApplications(toOpen: p)
            let choice = presentChooser(file: p, apps: apps)
            guard let appURL = choice else { exit(0) }
            ws.open([p], withApplicationAt: appURL, configuration: NSWorkspace.OpenConfiguration())
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { NSApp.terminate(nil) }
        }
    }
}
let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let delegate = Delegate(mode: mode, paths: paths)
app.delegate = delegate
app.run()

private func presentChooser(file: URL, apps: [URL]) -> URL? {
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
    let resp = alert.runModal()
    guard resp == .alertFirstButtonReturn else { return nil }
    let idx = popup.indexOfSelectedItem
    guard idx >= 0, idx < urls.count else { return nil }
    return urls[idx]
}
