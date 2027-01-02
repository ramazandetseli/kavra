// The hands for across.mjs. Takes one order in each line.
import AppKit
func spot() -> CGPoint { CGEvent(source: nil)!.location }
let screen = CGDisplayBounds(CGMainDisplayID()), board = NSPasteboard.general
var held = false
func post(_ type: CGEventType, _ to: CGPoint, _ x: Int = 0, _ y: Int = 0) {
    let event = CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: to, mouseButton: .left)!
    event.setIntegerValueField(.mouseEventDeltaX, value: Int64(x)); event.setIntegerValueField(.mouseEventDeltaY, value: Int64(y)); event.setIntegerValueField(.mouseEventClickState, value: 1)
    event.post(tap: .cghidEventTap)
}
while let line = readLine() {
    let word = line.split(separator: " ").map(String.init), number = word.map { Int($0) ?? 0 }
    var said = ""
    switch word[0] {
    case "where": let now = spot(); said = "\(Int(now.x)) \(Int(now.y))"
    case "size": said = "\(Int(screen.width)) \(Int(screen.height))"
    case "set": CGWarpMouseCursorPosition(CGPoint(x: number[1], y: number[2])); CGAssociateMouseAndMouseCursorPosition(1); usleep(50_000)
    case "push":
        let now = spot(), to = CGPoint(x: min(max(now.x + CGFloat(number[1]), 0), screen.width - 1), y: min(max(now.y + CGFloat(number[2]), 0), screen.height - 1))
        post(held ? .leftMouseDragged : .mouseMoved, to, number[1], number[2])
    case "mouse": held = number[1] == 1; post(held ? .leftMouseDown : .leftMouseUp, spot())
    case "wheel": CGEvent(scrollWheelEvent2Source: nil, units: .line, wheelCount: 1, wheel1: Int32(number[1]), wheel2: 0, wheel3: 0)?.post(tap: .cghidEventTap)
    case "key":
        let event = CGEvent(keyboardEventSource: nil, virtualKey: UInt16(number[1]), keyDown: number[2] == 1)!
        let marks: [Int: UInt64] = [55: 0x100008, 56: 0x20002, 60: 0x20004, 59: 0x40001]
        event.flags = CGEventFlags(rawValue: number[2] == 1 ? marks[number[1]] ?? 0 : 0)
        if marks[number[1]] != nil { event.type = .flagsChanged }
        event.post(tap: .cghidEventTap)
    case "asleep": var all = [CGDirectDisplayID](repeating: 0, count: 8), count: UInt32 = 0; CGGetActiveDisplayList(8, &all, &count); said = "\(CGDisplayIsAsleep(CGMainDisplayID()) != 0), active screens: \(count)"
    case "down": said = "\(CGEventSource.keyState(.combinedSessionState, key: UInt16(number[1])))"
    case "front": said = NSWorkspace.shared.frontmostApplication?.localizedName ?? ""
    case "text": said = board.string(forType: .string) ?? "none"
    case "copy": board.clearContents(); board.setString(word.dropFirst().joined(separator: " "), forType: .string)
    case "picture": let data = board.data(forType: .png), map = data.flatMap { NSBitmapImageRep(data: $0) }; said = map.map { "\($0.pixelsWide)x\($0.pixelsHigh) \(Int(($0.colorAt(x: 5, y: 5)?.greenComponent ?? 0) * 255)) \(board.data(forType: .tiff)?.count ?? 0)" } ?? "none"
    case "paint":
        let map = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: number[1], pixelsHigh: number[2], bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
        board.clearContents(); board.setData(map.tiffRepresentation!, forType: .tiff)
    case "file": board.clearContents(); board.writeObjects([NSURL(fileURLWithPath: word[1])])
    case "secret": board.clearContents(); board.setString("hunter2", forType: .string); board.setData(Data(), forType: NSPasteboard.PasteboardType("org.nspasteboard.ConcealedType"))
    default: said = "what?"
    }
    print(said.replacingOccurrences(of: "\n", with: "\\n") + " <"); fflush(stdout)
}
