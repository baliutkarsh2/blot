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
    // A program that ends right after this may take the event with it.
    if kind != .leftMouseDragged && kind != .mouseMoved { usleep(80_000) }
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
    func draggingSession(_ s: NSDraggingSession, endedAt p: NSPoint, operation: NSDragOperation) { dragging = false; print("drag ended with \(operation.rawValue)"); fflush(stdout) }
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

/// Takes any file that is dropped on it, the way an ordinary program does.
class Target: NSView {
    override func draggingEntered(_ d: NSDraggingInfo) -> NSDragOperation { .copy }
    override func draggingUpdated(_ d: NSDraggingInfo) -> NSDragOperation { .copy }
    override func performDragOperation(_ d: NSDraggingInfo) -> Bool {
        let got = d.draggingPasteboard.readObjects(forClasses: [NSURL.self]) as? [URL] ?? []
        print("got \(got.map { $0.lastPathComponent }.joined(separator: " "))"); fflush(stdout); return true
    }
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

/// Looks for dark ink in part of a picture of the screen, above the Dock. The
/// wallpaper and the test windows are light, so whatever is dark there is Blot.
func find(_ path: String, _ part: CGRect) {
    guard let r = NSBitmapImageRep(data: (try? Data(contentsOf: URL(fileURLWithPath: path))) ?? Data()) else { print("no picture"); return }
    let k = CGFloat(r.pixelsWide) / NSScreen.screens[0].frame.width
    let s = NSScreen.screens[0], floor = s.frame.height - s.visibleFrame.minY, roof = s.frame.height - s.visibleFrame.maxY
    var (x0, y0, x1, y1, n) = (Int.max, Int.max, -1, -1, 0)
    for y in Int(max(part.minY, roof) * k)..<Int(min(part.maxY, floor) * k) {
        for x in Int(max(part.minX, 0) * k)..<Int(min(part.maxX, s.frame.width) * k) {
            guard let c = r.colorAt(x: x, y: y) else { continue }
            if c.redComponent < 0.2 && c.greenComponent < 0.2 && c.blueComponent < 0.5 && c.blueComponent > c.redComponent + 0.06 {
                n += 1; x0 = min(x0, x); x1 = max(x1, x); y0 = min(y0, y); y1 = max(y1, y)
            }
        }
    }
    if n < 200 { print("no ink"); return }
    let p = { (v: Int) in Int(CGFloat(v) / k) }
    print(p((x0 + x1) / 2), p((y0 + y1) / 2), " from", p(x0), p(y0), "to", p(x1), p(y1), "sharp", k)
}

switch args.first {
case "screens":
    for s in NSScreen.screens { print(s.frame, s.visibleFrame, s.backingScaleFactor) }
case "second":
    // Left, top, width and height, the way everything else here counts.
    if NSScreen.screens.count > 1 {
        let f = NSScreen.screens[1].frame
        print(Int(f.minX), Int(NSScreen.screens[0].frame.height - f.maxY), Int(f.width), Int(f.height))
    }
case "inked":
    // Whether there is dark ink around a point of a picture that is so many points wide.
    guard let r = NSBitmapImageRep(data: (try? Data(contentsOf: URL(fileURLWithPath: args[1]))) ?? Data()) else { print("no picture"); break }
    let k = CGFloat(r.pixelsWide) / num(4)
    var n = 0
    for y in max(0, Int((num(3) - 40) * k))..<min(r.pixelsHigh, Int((num(3) + 40) * k)) {
        for x in max(0, Int((num(2) - 40) * k))..<min(r.pixelsWide, Int((num(2) + 40) * k)) {
            if let c = r.colorAt(x: x, y: y), c.redComponent < 0.2, c.greenComponent < 0.2, c.blueComponent > c.redComponent + 0.06 { n += 1 }
        }
    }
    print(Int(CGFloat(n) / k / k))
case "windows":
    let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    for w in all where args.count < 2 || w[kCGWindowOwnerName as String] as? String == args[1] {
        let b = w[kCGWindowBounds as String] as! [String: CGFloat]
        print(w[kCGWindowNumber as String]!, w[kCGWindowLayer as String]!, Int(b["X"]!), Int(b["Y"]!), Int(b["Width"]!), Int(b["Height"]!), w[kCGWindowOwnerName as String] ?? "?")
    }
case "find": find(args[1], CGRect(origin: point(2), size: CGSize(width: num(4), height: num(5))))
case "window": show(box(1), title: args[5])
case "full": show(box(1), title: "Film", full: true)
case "source": show(box(2), title: "Files", view: Source(URL(fileURLWithPath: args[1]), box(2)))
case "target": let t = Target(frame: box(1)); t.registerForDraggedTypes([.fileURL]); show(box(1), title: "Plain", view: t)
case "move": glide(.mouseMoved, to: point(1), over: 0.3)
case "down": mouse(.leftMouseDown, point(1))
case "drag": glide(.leftMouseDragged, to: point(1), over: Double(num(3)))
case "up": mouse(.leftMouseUp, point(1))
case "throw":
    // All in one go, let go the moment it is there.
    glide(.mouseMoved, to: point(1), over: 0.2); usleep(150_000)
    mouse(.leftMouseDown, point(1)); usleep(100_000)
    glide(.leftMouseDragged, to: point(3), over: Double(num(5))); usleep(UInt32(num(6) * 1_000_000))
    mouse(.leftMouseUp, point(3))
case "click":
    glide(.mouseMoved, to: point(1), over: 0.3); usleep(150_000)
    mouse(.leftMouseDown, point(1)); usleep(70_000); mouse(.leftMouseUp, point(1))
case "right":
    glide(.mouseMoved, to: point(1), over: 0.3); usleep(150_000)
    mouse(.rightMouseDown, point(1), .right); usleep(70_000); mouse(.rightMouseUp, point(1), .right)
case "wheel":
    for _ in 0..<abs(Int(num(1))) {
        CGEvent(scrollWheelEvent2Source: nil, units: .line, wheelCount: 1, wheel1: num(1) < 0 ? -3 : 3, wheel2: 0, wheel3: 0)?.post(tap: .cghidEventTap)
        usleep(40_000)
    }
case "drags": print(NSPasteboard(name: .drag).changeCount)
case "button":
    print(CGEventSource.buttonState(.combinedSessionState, button: .left) ? "the button is down" : "the button is up")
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
