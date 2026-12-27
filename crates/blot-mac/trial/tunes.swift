// Plays a music program and two fingers on a trackpad, for diary.sh. It makes
// noise and scrolls, so never run it on a Mac that somebody is using.
import AppKit

let args = Array(CommandLine.arguments.dropFirst())

/// Half a minute of a drum and nothing else.
func drum(_ path: String) {
    let rate = 44100, count = rate * 30
    var d = Data()
    func put<T: FixedWidthInteger>(_ n: T) { withUnsafeBytes(of: n.littleEndian) { d.append(contentsOf: $0) } }
    d.append(contentsOf: Array("RIFF".utf8)); put(UInt32(36 + count * 2)); d.append(contentsOf: Array("WAVEfmt ".utf8))
    put(UInt32(16)); put(UInt16(1)); put(UInt16(1)); put(UInt32(rate)); put(UInt32(rate * 2)); put(UInt16(2)); put(UInt16(16))
    d.append(contentsOf: Array("data".utf8)); put(UInt32(count * 2))
    for n in 0..<count {
        let t = Double(n) / Double(rate), b = t.truncatingRemainder(dividingBy: 0.5)
        put(Int16(9000 * sin(2 * .pi * 110 * t) * exp(-b * 9)))
    }
    try! d.write(to: URL(fileURLWithPath: path))
}

switch args.first {
case "drum": drum(args[1])
case "say":
    // The same way the real ones do it, with the song in it as well.
    let state = ["Player State": args[2], "Name": "A song", "Artist": "Somebody"]
    DistributedNotificationCenter.default().postNotificationName(.init(args[1]), object: "com.apple.Music.player", userInfo: state, deliverImmediately: false)
    RunLoop.current.run(until: Date() + 0.3)
case "play":
    let s = NSSound(contentsOfFile: args[1], byReference: true)!
    s.loops = true
    print("playing", s.play()); fflush(stdout)
    withExtendedLifetime(s) { NSApplication.shared.run() }
case "swipe":
    // One swipe of this many points, sideways and down, in ten steps.
    for n in 0...10 {
        let last = n == 10, x = last ? 0 : Int32(args[1])! / 10, y = last ? 0 : Int32(args[2])! / 10
        let e = CGEvent(scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 2, wheel1: y, wheel2: x, wheel3: 0)!
        e.setIntegerValueField(.scrollWheelEventIsContinuous, value: 1)
        e.setIntegerValueField(.scrollWheelEventScrollPhase, value: n == 0 ? 1 : last ? 4 : 2)
        e.post(tap: .cghidEventTap)
        usleep(12_000)
    }
    usleep(100_000)
default: print("what?")
}
