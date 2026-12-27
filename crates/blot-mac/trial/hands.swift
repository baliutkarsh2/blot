// Small helpers for trying Blot out on a Mac that nobody else is using. They open
// windows, move the real pointer and read pictures, so never run them on yours.
import AppKit

let args = Array(CommandLine.arguments.dropFirst())
func num(_ i: Int) -> CGFloat { CGFloat(Double(args[i]) ?? 0) }
func point(_ i: Int) -> CGPoint { CGPoint(x: num(i), y: num(i + 1)) }

/// Everything here goes down from the top of the first screen.
func box(_ i: Int) -> NSRect {
    let tall = NSScreen.screens[0].frame.height
    return NSRect(x: num(i), y: tall - num(i + 1) - num(i + 3), width: num(i + 2), height: num(i + 3))
}

func mouse(_ kind: CGEventType, _ p: CGPoint, _ button: CGMouseButton = .left) {
    let e = CGEvent(mouseEventSource: CGEventSource(stateID: .hidSystemState), mouseType: kind, mouseCursorPosition: p, mouseButton: button)
    e?.setIntegerValueField(.mouseEventClickState, value: 1)
    e?.post(tap: .cghidEventTap)
}

func glide(_ kind: CGEventType, to: CGPoint, over seconds: Double) {
    let from = CGEvent(source: nil)?.location ?? to
    let steps = max(2, Int(seconds * 60))
    for n in 1...steps {
        let k = CGFloat(n) / CGFloat(steps)
        mouse(kind, CGPoint(x: from.x + (to.x - from.x) * k, y: from.y + (to.y - from.y) * k))
        usleep(16_000)
    }
}

class Source: NSView, NSDraggingSource {
    let file: URL
    init(_ file: URL, _ frame: NSRect) { self.file = file; super.init(frame: frame) }
    required init?(coder: NSCoder) { fatalError() }
    func draggingSession(_ s: NSDraggingSession, sourceOperationMaskFor c: NSDraggingContext) -> NSDragOperation { [.copy, .move, .generic, .link] }
    func draggingSession(_ s: NSDraggingSession, endedAt p: NSPoint, operation: NSDragOperation) { print("drag ended with \(operation.rawValue)"); fflush(stdout) }
    override func acceptsFirstMouse(for e: NSEvent?) -> Bool { true }
    override func mouseDown(with e: NSEvent) {}
    override func mouseDragged(with e: NSEvent) {
        guard !dragging else { return }
        dragging = true
        let item = NSDraggingItem(pasteboardWriter: file as NSURL)
        item.setDraggingFrame(NSRect(x: 20, y: 20, width: 48, height: 48), contents: NSWorkspace.shared.icon(forFile: file.path))
        beginDraggingSession(with: [item], event: e, source: self)
    }
    override func mouseUp(with e: NSEvent) { dragging = false }
    var dragging = false
    override func draw(_ r: NSRect) { NSColor.systemTeal.setFill(); r.fill() }
}

func show(_ frame: NSRect, title: String, view: NSView? = nil, full: Bool = false) {
    let app = NSApplication.shared
    app.setActivationPolicy(.regular)
    let w = NSWindow(contentRect: frame, styleMask: [.titled, .closable, .resizable], backing: .buffered, defer: false)
    w.setFrame(frame, display: true)
    w.title = title
    if let v = view { w.contentView = v }
    if full { w.collectionBehavior = [.fullScreenPrimary] }
    w.makeKeyAndOrderFront(nil)
    app.activate(ignoringOtherApps: true)
    if full { DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { w.toggleFullScreen(nil) } }
    withExtendedLifetime(w) { app.run() }
}

/// The part of a picture that is not see-through, and how see-through the rest is.
func ink(_ path: String) {
    guard let r = NSBitmapImageRep(data: (try? Data(contentsOf: URL(fileURLWithPath: path))) ?? Data()) else { print("no picture"); return }
    var (x0, y0, x1, y1, solid, clear) = (Int.max, Int.max, -1, -1, 0, 0)
    for y in 0..<r.pixelsHigh { for x in 0..<r.pixelsWide {
        let a = r.colorAt(x: x, y: y)?.alphaComponent ?? 0
        if a > 0.9 { solid += 1; x0 = min(x0, x); x1 = max(x1, x); y0 = min(y0, y); y1 = max(y1, y) }
        if a == 0 { clear += 1 }
    } }
    if x1 < 0 { print("empty"); return }
    print(x0, y0, x1, y1, r.pixelsWide, r.pixelsHigh, solid, clear)
}

switch args.first {
case "screens":
    for s in NSScreen.screens { print(s.frame, s.visibleFrame, s.backingScaleFactor) }
case "windows":
    let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    for w in all where args.count < 2 || w[kCGWindowOwnerName as String] as? String == args[1] {
        let b = w[kCGWindowBounds as String] as! [String: CGFloat]
        print(w[kCGWindowNumber as String]!, w[kCGWindowLayer as String]!, Int(b["X"]!), Int(b["Y"]!), Int(b["Width"]!), Int(b["Height"]!), w[kCGWindowOwnerName as String] ?? "?")
    }
case "ink": ink(args[1])
case "window": show(box(1), title: args[5])
case "full": show(box(1), title: "Film", full: true)
case "source": show(box(2), title: "Files", view: Source(URL(fileURLWithPath: args[1]), box(2)))
case "move": glide(.mouseMoved, to: point(1), over: 0.3)
case "down": mouse(.leftMouseDown, point(1))
case "drag": glide(.leftMouseDragged, to: point(1), over: Double(num(3)))
case "up": mouse(.leftMouseUp, point(1))
case "click":
    glide(.mouseMoved, to: point(1), over: 0.3); usleep(150_000)
    mouse(.leftMouseDown, point(1)); usleep(70_000); mouse(.leftMouseUp, point(1))
case "right":
    glide(.mouseMoved, to: point(1), over: 0.3); usleep(150_000)
    mouse(.rightMouseDown, point(1), .right); usleep(70_000); mouse(.rightMouseUp, point(1), .right)
case "session":
    print(CGSessionCopyCurrentDictionary() as? [String: Any] ?? [:])
case "mode":
    // Changes how many points fit on the screen for a while.
    let id = CGMainDisplayID(), was = CGDisplayCopyDisplayMode(id)!
    let all = CGDisplayCopyAllDisplayModes(id, nil) as! [CGDisplayMode]
    guard let other = all.first(where: { $0.width != was.width && $0.width >= 800 }) else { print("only one mode"); break }
    print("from \(was.width)x\(was.height) to \(other.width)x\(other.height)", CGDisplaySetDisplayMode(id, other, nil).rawValue); fflush(stdout)
    Thread.sleep(forTimeInterval: Double(num(1)))
    print("and back", CGDisplaySetDisplayMode(id, was, nil).rawValue)
default: print("what?")
}
