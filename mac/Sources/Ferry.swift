import AppKit
import Carbon
import IOKit.hidsystem
import IOKit.pwr_mgt

/// One mouse and one keyboard for two computers. The mouse leaves over the edge of the screen, and from then on everything that is pressed here
/// goes to the other computer. What both say to each other is in Across.swift.
final class Ferry: ObservableObject {
    static let shared = Ferry()

    /// The computer on the other side.
    struct Saved: Codable, Equatable {
        var key = Data()
        var name = ""
        var system = ""
        /// This one waits and the other one comes.
        var host = true
        var address = ""
        var side = "left"
        var on = true
        var copies = true
        var pages = true
        /// Command here is Ctrl there.
        var turned = true
    }

    /// Two computers that are about to meet.
    struct Pair: Codable, Equatable {
        var code: String
        var host: Bool
        var address: String?
        var until: TimeInterval
    }

    enum State: String { case off, waiting, looking, on }
    enum Place: String { case home, away, guest }

    @Published private(set) var saved: Saved?
    @Published private(set) var pair: Pair?
    @Published private(set) var state = State.off
    @Published private(set) var trouble = ""

    private struct Line {
        var out: Outbox
        var side: Across.Side
        var copies: Bool
        var pages: Bool
        var turned: Bool
    }

    /// The mark on everything that Kavra presses for the other computer.
    private static let ours: Int64 = 0x4B61_7673

    private let gate = NSRecursiveLock()
    // Behind the gate:
    private var line: Line?
    private var place = Place.home
    private var screens: [CGRect] = []
    private var spot = CGPoint.zero
    private var down: Set<Int> = []
    private var tab = false
    private var carries = false
    private var sent: Set<UInt16> = []
    private var sentButtons: Set<Int> = []
    private var held: Set<UInt16> = []
    private var heldButtons: Set<Int> = []
    private var clicks = (button: -1, count: 0, spot: CGPoint.zero, time: Date.distantPast)
    private var copy = 0
    private var turn = 0
    private var now: (saved: Saved?, pair: Pair?) = (nil, nil)
    private var wanted = false
    /// When the other computer said something last, and when this screen was last kept awake for it.
    private var heardAt = Date.distantPast
    private var wokeAt = Date.distantPast
    private var awake = IOPMAssertionID(0)

    private let bell = DispatchSemaphore(value: 0)
    private var tap: CFMachPort?
    private let source = CGEventSource(stateID: .hidSystemState)

    private func inside<T>(_ act: () -> T) -> T {
        gate.lock()
        defer { gate.unlock() }
        return act()
    }

    // MARK: what stays on the disk

    /// The check has its own folder.
    private static let folder = ProcessInfo.processInfo.environment["KAVRA_ACROSS"].map { URL(fileURLWithPath: $0) }
        ?? FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Library/Application Support/Kavra")
    private static var file: URL { folder.appendingPathComponent("across.json") }
    private static var trial: Bool { ProcessInfo.processInfo.environment["KAVRA_ACROSS"] != nil }

    private func keep(_ saved: Saved?) {
        inside { now.saved = saved }
        DispatchQueue.main.async { if self.saved != saved { self.saved = saved } }
        guard let saved, let data = try? JSONEncoder().encode(saved) else { return _ = try? FileManager.default.removeItem(at: Self.file) }
        try? FileManager.default.createDirectory(at: Self.folder, withIntermediateDirectories: true)
        // Only the person of this Mac may read the key.
        let new = Self.folder.appendingPathComponent("across.new")
        try? FileManager.default.removeItem(at: new)
        guard FileManager.default.createFile(atPath: new.path, contents: data, attributes: [.posixPermissions: 0o600]) else { return }
        _ = try? FileManager.default.replaceItemAt(Self.file, withItemAt: new)
    }

    private func set(_ pair: Pair?) {
        inside { now.pair = pair }
        DispatchQueue.main.async { self.pair = pair }
    }

    private func tell(_ state: State, _ trouble: String = "") {
        DispatchQueue.main.async {
            if self.state != state { self.state = state }
            if self.trouble != trouble { self.trouble = trouble }
        }
        pulse()
    }

    /// For the check script.
    private func pulse() {
        guard Self.trial else { return }
        let (on, place) = inside { (line != nil, self.place.rawValue) }
        try? JSONSerialization.data(withJSONObject: ["on": on, "where": place, "hands": Hands.allowed, "tap": tap != nil]).write(to: Self.folder.appendingPathComponent("across.state"))
    }

    // MARK: for the settings

    func showCode() { meet(Pair(code: Across.code(), host: true, address: nil, until: Date().timeIntervalSince1970 + 600)) }

    /// Says whether it can be a code.
    func type(_ code: String, address: String) -> Bool {
        guard let code = Across.tidy(code) else { return false }
        meet(Pair(code: code, host: false, address: address.trimmingCharacters(in: .whitespaces), until: Date().timeIntervalSince1970 + 600))
        return true
    }

    private func meet(_ pair: Pair?) {
        if pair != nil, !Hands.allowed { Hands.askPermission() }
        set(pair)
        changed()
    }

    func cancel() { meet(nil) }

    func forget() {
        keep(nil)
        cancel()
    }

    func change(_ act: (inout Saved) -> Void) {
        guard var next = inside({ now.saved }) else { return }
        act(&next)
        keep(next)
        inside {
            guard line != nil, let side = Across.Side(name: next.side) else { return }
            (line!.copies, line!.pages, line!.turned) = (next.copies, next.pages, next.turned && next.system != "mac")
            if line!.side != side {
                line!.side = side
                line!.out.say(.stands(side.other))
            }
        }
        changed()
    }

    private func changed() {
        inside { turn += 1 }
        bell.signal()
    }

    // MARK: the other computer

    func start() {
        let saved = (try? Data(contentsOf: Self.file)).flatMap { try? JSONDecoder().decode(Saved.self, from: $0) }.flatMap { $0.key.count == 32 ? $0 : nil }
        now.saved = saved
        self.saved = saved
        if Self.trial, let pair = (try? Data(contentsOf: Self.folder.appendingPathComponent("across.pair"))).flatMap({ try? JSONDecoder().decode(Pair.self, from: $0) }) { now.pair = pair }
        let thread = Thread { [self] in
            while true {
                autoreleasepool {
                    let (turn, now) = inside { (self.turn, self.now) }
                    let pair = now.pair.flatMap { $0.until > Date().timeIntervalSince1970 ? $0 : nil }, saved = now.saved.flatMap { $0.on ? $0 : nil }
                    if pair == nil, now.pair != nil { set(nil) }
                    guard pair != nil || saved != nil else {
                        tell(.off)
                        if inside({ self.turn == turn }) { bell.wait() }
                        return
                    }
                    if pair?.host ?? saved?.host ?? true { wait(turn, pair, saved) } else { visit(turn, pair, saved) }
                }
            }
        }
        thread.name = "kavra.ferry"
        thread.start()
    }

    private func over(_ turn: Int) -> Bool { inside { self.turn != turn } }

    private func keys(_ pair: Pair?, _ saved: Saved?) -> [Data] {
        let code = pair.flatMap { $0.until > Date().timeIntervalSince1970 ? Across.tidy($0.code) : nil }.map(Across.seed)
        return [code, saved?.key].compactMap { $0 }
    }

    /// This Mac waits until the other computer comes.
    private func wait(_ turn: Int, _ pair: Pair?, _ saved: Saved?) {
        let door = Darwin.socket(AF_INET, SOCK_STREAM, 0), ear = Darwin.socket(AF_INET, SOCK_DGRAM, 0)
        defer { [door, ear].forEach { Darwin.close($0) } }
        var yes: Int32 = 1, place = Across.place("0.0.0.0", Across.port)
        setsockopt(door, SOL_SOCKET, SO_REUSEADDR, &yes, 4)
        let bound = [door, ear].allSatisfy { handle in
            withUnsafePointer(to: &place) { $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { bind(handle, $0, socklen_t(MemoryLayout<sockaddr_in>.size)) } } == 0
        }
        guard bound, Darwin.listen(door, 4) == 0 else {
            tell(.waiting, "busy")
            _ = bell.wait(timeout: .now() + 5)
            return
        }
        tell(.waiting)
        while !over(turn) {
            let keys = keys(pair, saved)
            guard !keys.isEmpty else { return }
            var look = [pollfd(fd: door, events: Int16(POLLIN), revents: 0), pollfd(fd: ear, events: Int16(POLLIN), revents: 0)]
            guard poll(&look, 2, 400) > 0 else { continue }
            var from = sockaddr_in(), size = socklen_t(MemoryLayout<sockaddr_in>.size)
            if look[1].revents & Int16(POLLIN) != 0 {
                var bytes = [UInt8](repeating: 0, count: 64)
                let count = withUnsafeMutablePointer(to: &from) { $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { recvfrom(ear, &bytes, 64, 0, $0, &size) } }
                if count > 0, let answer = Across.answer(Data(bytes.prefix(count)), keys: keys) {
                    _ = withUnsafePointer(to: &from) { $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { sendto(ear, [UInt8](answer), answer.count, 0, $0, size) } }
                }
            }
            if look[0].revents & Int16(POLLIN) != 0 {
                size = socklen_t(MemoryLayout<sockaddr_in>.size)
                let handle = withUnsafeMutablePointer(to: &from) { $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { accept(door, $0, &size) } }
                guard handle >= 0 else { continue }
                if talk(Wired(handle), String(cString: inet_ntoa(from.sin_addr)), keys, host: true, coded: pair != nil, turn) {
                    tell(.waiting)
                    // The code is used up. From now on both know the lasting key.
                    if pair != nil { return }
                }
            }
        }
    }

    /// This Mac goes to the other computer.
    private func visit(_ turn: Int, _ pair: Pair?, _ saved: Saved?) {
        guard let key = keys(pair, saved).first else { return }
        tell(.looking)
        let known = pair?.address ?? saved?.address ?? ""
        var slow = 1
        while !over(turn), pair.map({ $0.until > Date().timeIntervalSince1970 }) ?? true {
            var found = known.isEmpty ? nil : Wired.to(known, port: Across.port).map { ($0, known) }
            if found == nil, let address = Across.find(key, for: 2) { found = Wired.to(address, port: Across.port).map { ($0, address) } }
            if let (wire, address) = found {
                if talk(wire, address, [key], host: false, coded: pair != nil, turn) { return }
                if pair != nil { tell(.looking, "code") }
            } else if slow > 2, pair != nil {
                tell(.looking, "nobody")
            }
            // The other one may be off for days.
            _ = bell.wait(timeout: .now() + .seconds(pair != nil ? 1 : min(slow, 10)))
            slow += 1
        }
    }

    /// The whole time with the other computer. Says whether they knew each other.
    private func talk(_ wire: Wired, _ address: String, _ keys: [Data], host: Bool, coded: Bool, _ turn: Int) -> Bool {
        guard let met = try? Across.meet(wire, keys: keys, host: host) else { wire.end(); return false }
        let coded = coded && met.which == 0, out = Outbox()
        var ear = met.ear
        let about = ["name": Foundation.Host.current().localizedName ?? "Mac", "system": "mac", "version": Updater.version]
        out.say(.hello((try? JSONSerialization.data(withJSONObject: about)).flatMap { String(data: $0, encoding: .utf8) } ?? "{}"))
        let done = DispatchSemaphore(value: 0)
        Thread.detachNewThread { out.speak(wire, met.mouth); done.signal() }
        func hear() throws -> Across.Word? {
            let size = try wire.read(4).enumerated().reduce(0) { $0 | Int($1.element) << (8 * $1.offset) }
            guard (17...Across.most).contains(size) else { throw Across.Trouble(why: "a bad size") }
            return Across.Word(try ear.open(wire.read(size)))
        }
        // The first word proves that the other one really has the key.
        guard case .hello(let text)? = try? hear() else {
            out.close()
            wire.end()
            done.wait()
            return false
        }
        let said = (try? JSONSerialization.jsonObject(with: Data(text.utf8))) as? [String: Any] ?? [:]
        func word(_ name: String) -> String { String((said[name] as? String ?? "").filter { !$0.isNewline }.prefix(60)) }
        var saved = inside { now.saved } ?? Saved()
        (saved.name, saved.system, saved.address, saved.host) = (word("name"), word("system"), address, host)
        if coded { (saved.key, saved.on) = (met.lasting, true) }
        keep(saved)
        if coded { set(nil) }
        inside {
            line = Line(out: out, side: Across.Side(name: saved.side) ?? .left, copies: saved.copies, pages: saved.pages, turned: saved.turned && saved.system != "mac")
            screens = Self.look()
            copy = NSPasteboard.general.changeCount
            heardAt = Date()
        }
        if host { out.say(.stands((Across.Side(name: saved.side) ?? .left).other)) }
        tell(.on)
        listen()
        Thread.detachNewThread { [weak self] in self?.copies(out) }
        var parcel = Across.Parcel(), looked = Date(), seen = turn
        while true {
            let word: Across.Word?
            do { word = try hear() } catch { break }
            inside { heardAt = Date() }
            if Date().timeIntervalSince(looked) > 1 {
                looked = Date()
                let all = Self.look()
                if !all.isEmpty { inside { screens = all } }
                if tap == nil, inside({ wanted }) { listen() }
                if Hands.allowed != (trouble != "hands") { tell(.on, Hands.allowed ? "" : "hands") }
            }
            // Switched off, forgotten, or about to meet another computer.
            if over(seen) {
                seen = inside { self.turn }
                let now = inside { self.now }
                if now.pair != nil || now.saved?.on != true || now.saved?.key != saved.key { break }
            }
            if let word { autoreleasepool { take(word, &parcel) } }
        }
        back(nil)
        inside {
            if place == .guest { place = .home; loosen() }
            line = nil
            down = []
        }
        quiet()
        out.close()
        wire.end()
        done.wait()
        pulse()
        return true
    }

    private static func look() -> [CGRect] {
        var all = [CGDirectDisplayID](repeating: 0, count: 16), count: UInt32 = 0
        CGGetActiveDisplayList(16, &all, &count)
        // A screen that sleeps is not active, but it is still there.
        if count == 0 { CGGetOnlineDisplayList(16, &all, &count) }
        return all.prefix(Int(count)).map(CGDisplayBounds)
    }

    /// What the other computer says.
    private func take(_ word: Across.Word, _ parcel: inout Across.Parcel) {
        gate.lock()
        defer { gate.unlock() }
        guard let line else { return }
        let guest = place == .guest
        if guest, word != .beat { wake() }
        switch word {
        case .enter(let at):
            // If both left at the same moment, both mice go home again.
            guard place != .away else { return back(nil) }
            place = .guest
            wake()
            spot = Across.enters(screens, line.side, at: at)
            go(spot, step: .zero)
            pulse()
        case .move(let x, let y) where guest:
            let to = CGPoint(x: spot.x + CGFloat(x), y: spot.y + CGFloat(y)), from = CGPoint(x: spot.x.rounded(.down), y: spot.y.rounded(.down))
            if heldButtons.isEmpty, let at = Across.crosses(screens, line.side, from: from, to: to) {
                place = .home
                loosen()
                line.out.say(.leave(at))
                return pulse()
            }
            spot = Across.stays(screens, from: from, to: to)
            go(spot, step: CGPoint(x: CGFloat(x), y: CGFloat(y)))
        case .button(let which, let down) where guest: press(Int(which), down)
        case .wheel(let x, let y) where guest:
            let event = CGEvent(scrollWheelEvent2Source: source, units: .pixel, wheelCount: 2, wheel1: Int32((y / 2).rounded()), wheel2: Int32((-x / 2).rounded()), wheel3: 0)
            event?.flags = flags
            post(event)
        case .key(let usage, let down) where guest: key(line.turned ? Across.turned(usage) : usage, down)
        case .leave(let at): back(at)
        case .release:
            back(0.5)
            if place == .guest { place = .home; loosen(); pulse() }
        case .page(let address):
            if line.pages, let url = Across.page(address) { DispatchQueue.main.async { NSWorkspace.shared.open(url) } }
        case .stands(let side):
            self.line!.side = side
            if var saved = now.saved, saved.side != side.name { saved.side = side.name; keep(saved) }
        default:
            if let done = parcel.take(word), line.copies { DispatchQueue.main.async { self.paste(done.data, picture: done.picture) } }
        }
    }

    /// What a program presses does not wake a screen, so macOS has to be told that somebody is here.
    private func wake() {
        guard Date().timeIntervalSince(wokeAt) > 15 || CGDisplayIsAsleep(CGMainDisplayID()) != 0 && Date().timeIntervalSince(wokeAt) > 1 else { return }
        wokeAt = Date()
        IOPMAssertionDeclareUserActivity("Kavra: the mouse of the other computer" as CFString, kIOPMUserActiveLocal, &awake)
    }

    /// The other one says something every second. If it does not, it sleeps or is gone, and nobody should have to wait for that.
    private var silent: Bool { Date().timeIntervalSince(heardAt) > 3 }

    // MARK: what Kavra presses for the other computer

    private func post(_ event: CGEvent?) {
        event?.setIntegerValueField(.eventSourceUserData, value: Self.ours)
        event?.post(tap: .cghidEventTap)
    }

    private func go(_ to: CGPoint, step: CGPoint) {
        let button = heldButtons.min()
        let event = CGEvent(mouseEventSource: source, mouseType: button == nil ? .mouseMoved : button == 0 ? .leftMouseDragged : button == 1 ? .rightMouseDragged : .otherMouseDragged, mouseCursorPosition: to, mouseButton: CGMouseButton(rawValue: UInt32(button ?? 0)) ?? .left)
        event?.setIntegerValueField(.mouseEventDeltaX, value: Int64(step.x.rounded()))
        event?.setIntegerValueField(.mouseEventDeltaY, value: Int64(step.y.rounded()))
        event?.flags = flags
        post(event)
    }

    private func press(_ which: Int, _ down: Bool) {
        guard down != heldButtons.contains(which) else { return }
        if down {
            heldButtons.insert(which)
            // macOS does not count the clicks of a program itself.
            let again = clicks.button == which && Date().timeIntervalSince(clicks.time) < NSEvent.doubleClickInterval && hypot(clicks.spot.x - spot.x, clicks.spot.y - spot.y) < 5
            clicks = (which, again ? clicks.count + 1 : 1, spot, Date())
        } else {
            heldButtons.remove(which)
        }
        let type: CGEventType = which == 0 ? (down ? .leftMouseDown : .leftMouseUp) : which == 1 ? (down ? .rightMouseDown : .rightMouseUp) : (down ? .otherMouseDown : .otherMouseUp)
        let event = CGEvent(mouseEventSource: source, mouseType: type, mouseCursorPosition: spot, mouseButton: CGMouseButton(rawValue: UInt32(which)) ?? .left)
        event?.setIntegerValueField(.mouseEventButtonNumber, value: Int64(which))
        event?.setIntegerValueField(.mouseEventClickState, value: Int64(max(1, clicks.count)))
        event?.flags = flags
        post(event)
    }

    /// Each of these keys: what it does, and which one of the two it is.
    private static let modifiers: [UInt16: (CGEventFlags, UInt64)] = [
        0xe0: (.maskControl, 0x1), 0xe1: (.maskShift, 0x2), 0xe2: (.maskAlternate, 0x20), 0xe3: (.maskCommand, 0x8), 0xe4: (.maskControl, 0x2000), 0xe5: (.maskShift, 0x4), 0xe6: (.maskAlternate, 0x40), 0xe7: (.maskCommand, 0x10),
    ]

    private var flags: CGEventFlags {
        held.compactMap { Self.modifiers[$0] }.reduce(into: caps ? .maskAlphaShift : []) { $0.formUnion($1.0); $0.formUnion(CGEventFlags(rawValue: $1.1)) }
    }

    private static let wide = KBGetLayoutType(Int16(LMGetKbdType())) == PhysicalKeyboardLayoutType(kKeyboardISO)

    private func key(_ usage: UInt16, _ down: Bool) {
        if usage == 0x39 {
            if down, !held.contains(usage) { caps.toggle() }
            if down { held.insert(usage) } else { held.remove(usage) }
            return
        }
        guard let code = Across.code(usage, wide: Self.wide) else { return }
        let again = down && held.contains(usage)
        if down { held.insert(usage) } else { held.remove(usage) }
        let event = CGEvent(keyboardEventSource: source, virtualKey: code, keyDown: down)
        var flags = flags
        if Self.modifiers[usage] != nil {
            event?.type = .flagsChanged
        } else {
            // Arrows and the block above them carry these marks on a real keyboard too.
            if (0x3a...0x45).contains(usage) || (0x49...0x52).contains(usage) { flags.insert(.maskSecondaryFn) }
            if (0x4f...0x52).contains(usage) || (0x53...0x63).contains(usage) { flags.insert(.maskNumericPad) }
            event?.setIntegerValueField(.keyboardEventAutorepeat, value: again ? 1 : 0)
        }
        event?.flags = flags
        post(event)
    }

    /// The light of the Caps Lock key, and what it does.
    private var caps: Bool {
        get { CGEventSource.flagsState(.hidSystemState).contains(.maskAlphaShift) }
        set {
            let service = IOServiceGetMatchingService(kIOMainPortDefault, IOServiceMatching(kIOHIDSystemClass))
            defer { IOObjectRelease(service) }
            var link: io_connect_t = 0
            guard IOServiceOpen(service, mach_task_self_, UInt32(kIOHIDParamConnectType), &link) == KERN_SUCCESS else { return }
            IOHIDSetModifierLockState(link, Int32(kIOHIDCapsLockState), newValue)
            IOServiceClose(link)
        }
    }

    /// Lets go of everything that the other computer holds here.
    private func loosen() {
        held.forEach { key($0, false) }
        heldButtons.forEach { press($0, false) }
    }

    // MARK: what the person does here

    /// The mouse goes to the other computer.
    private func leave(_ at: Float) {
        guard place == .home, !silent, let line, let far = screens.max(by: { $0.maxX < $1.maxX }) else { return }
        place = .away
        (sent, sentButtons) = ([], [])
        Self.hide(true)
        CGAssociateMouseAndMouseCursorPosition(0)
        // Where the arrow cannot be hidden, only a thin line of it is left at this edge.
        CGWarpMouseCursorPosition(CGPoint(x: far.maxX - 1, y: (far.minY + far.height * 0.4).rounded()))
        line.out.say(.enter(at))
        pulse()
    }

    /// The mouse comes back. `at` says where, if it came over the edge.
    private func back(_ at: Float?) {
        gate.lock()
        defer { gate.unlock() }
        guard place == .away else { return }
        place = .home
        CGWarpMouseCursorPosition(Across.enters(screens, line?.side ?? .left, at: at ?? 0.5))
        Self.hide(false)
        CGAssociateMouseAndMouseCursorPosition(1)
        if at == nil { line?.out.say(.release) }
        pulse()
    }

    /// macOS hides the arrow only for the app in front, unless an app says that it wants it from behind.
    private static func hide(_ on: Bool) {
        typealias Number = @convention(c) () -> Int32
        typealias Property = @convention(c) (Int32, Int32, CFString, CFTypeRef) -> Int32
        let all = UnsafeMutableRawPointer(bitPattern: -2)
        if let number = dlsym(all, "CGSMainConnectionID"), let property = dlsym(all, "CGSSetConnectionProperty") {
            let own = unsafeBitCast(number, to: Number.self)()
            _ = unsafeBitCast(property, to: Property.self)(own, own, "SetsCursorInBackground" as CFString, kCFBooleanTrue)
        }
        guard !on else { return _ = CGDisplayHideCursor(CGMainDisplayID()) }
        let seen = dlsym(all, "CGCursorIsVisible").map { unsafeBitCast($0, to: Number.self) }
        // macOS counts how often it was hidden, and now and then it loses count. An arrow that stays away would be the worst of all.
        for _ in 0..<5 {
            CGDisplayShowCursor(CGMainDisplayID())
            if seen.map({ $0() != 0 }) ?? true { break }
        }
    }

    /// Listens to the mouse and the keys while there is somebody on the other side.
    private func listen() {
        inside { wanted = true }
        guard tap == nil, Hands.allowed else { return pulse() }
        let kinds: [CGEventType] = [.mouseMoved, .leftMouseDown, .leftMouseUp, .leftMouseDragged, .rightMouseDown, .rightMouseUp, .rightMouseDragged, .otherMouseDown, .otherMouseUp, .otherMouseDragged, .scrollWheel, .keyDown, .keyUp, .flagsChanged]
        let mask = kinds.reduce(CGEventMask(0)) { $0 | 1 << CGEventMask($1.rawValue) }
        guard let tap = CGEvent.tapCreate(tap: .cghidEventTap, place: .headInsertEventTap, options: .defaultTap, eventsOfInterest: mask, callback: { _, type, event, info in
            Unmanaged<Ferry>.fromOpaque(info!).takeUnretainedValue().see(type, event) ? Unmanaged.passUnretained(event) : nil
        }, userInfo: Unmanaged.passUnretained(self).toOpaque()) else { return pulse() }
        self.tap = tap
        let thread = Thread {
            let feed = CFMachPortCreateRunLoopSource(nil, tap, 0)
            CFRunLoopAddSource(CFRunLoopGetCurrent(), feed, .commonModes)
            CGEvent.tapEnable(tap: tap, enable: true)
            CFRunLoopRun()
        }
        thread.qualityOfService = .userInteractive
        thread.name = "kavra.ferry.tap"
        thread.start()
        pulse()
    }

    private func quiet() {
        inside { wanted = false }
        guard let tap else { return }
        CGEvent.tapEnable(tap: tap, enable: false)
        // This also ends its thread, which has nothing else to wait for.
        CFMachPortInvalidate(tap)
        self.tap = nil
    }

    /// Everything that is moved or pressed here comes by. False keeps it from this Mac.
    private func see(_ type: CGEventType, _ event: CGEvent) -> Bool {
        if type == .tapDisabledByTimeout || type == .tapDisabledByUserInput {
            if let tap { CGEvent.tapEnable(tap: tap, enable: true) }
            return true
        }
        guard event.getIntegerValueField(.eventSourceUserData) != Self.ours else { return true }
        gate.lock()
        defer { gate.unlock() }
        guard let line else { return true }
        let step = CGPoint(x: event.getDoubleValueField(.mouseEventDeltaX), y: event.getDoubleValueField(.mouseEventDeltaY))
        let moves = [.mouseMoved, .leftMouseDragged, .rightMouseDragged, .otherMouseDragged].contains(type)
        let button: (which: Int, down: Bool)?
        switch type {
        case .leftMouseDown: button = (0, true)
        case .leftMouseUp: button = (0, false)
        case .rightMouseDown: button = (1, true)
        case .rightMouseUp: button = (1, false)
        case .otherMouseDown: button = (Int(event.getIntegerValueField(.mouseEventButtonNumber)), true)
        case .otherMouseUp: button = (Int(event.getIntegerValueField(.mouseEventButtonNumber)), false)
        default: button = nil
        }
        if place == .away, silent { back(nil) }
        if place == .away {
            if let button {
                if !button.down, down.remove(button.which) != nil { return true }
                // The button of a page that was carried over is let go there, where nobody has pressed it.
                if button.which < 5, button.down || sentButtons.contains(button.which) { line.out.say(.button(UInt8(button.which), button.down)) }
                if button.down { sentButtons.insert(button.which) } else { sentButtons.remove(button.which) }
            } else if moves {
                if step != .zero { line.out.say(.move(Float(step.x), Float(step.y))) }
            } else if type == .scrollWheel {
                let smooth = event.getIntegerValueField(.scrollWheelEventIsContinuous) != 0
                let y = smooth ? event.getDoubleValueField(.scrollWheelEventPointDeltaAxis1) * 2.4 : event.getDoubleValueField(.scrollWheelEventDeltaAxis1) * 120
                let x = smooth ? event.getDoubleValueField(.scrollWheelEventPointDeltaAxis2) * 2.4 : event.getDoubleValueField(.scrollWheelEventDeltaAxis2) * 120
                if x != 0 || y != 0 { line.out.say(.wheel(Float(-x), Float(y))) }
            } else {
                return stroke(event, type, line)
            }
            return false
        }
        if let button {
            if button.down { down.insert(button.which) } else { down.remove(button.which) }
            if button.which == 0 {
                tab = false
                if button.down, line.pages { touched(event.location) }
            }
            if place == .guest { takeBack(line) }
            return true
        }
        guard moves else { return true }
        if place == .guest {
            // A mouse that is only shaken by the table takes nothing away from anybody.
            guard abs(step.x) + abs(step.y) >= 4 else { return true }
            takeBack(line)
        }
        let from = event.location
        guard let at = Across.crosses(screens, line.side, from: CGPoint(x: from.x.rounded(.down), y: from.y.rounded(.down)), to: CGPoint(x: from.x + step.x, y: from.y + step.y)) else { return true }
        if down.isEmpty {
            leave(at)
            return false
        }
        if down == [0], tab, !carries {
            carries = true
            Thread.detachNewThread { [self] in
                carry(at)
                inside { carries = false }
            }
        }
        return true
    }

    /// A key while the mouse is away.
    private func stroke(_ event: CGEvent, _ type: CGEventType, _ line: Line) -> Bool {
        let code = UInt16(event.getIntegerValueField(.keyboardEventKeycode))
        guard let usage = Across.usage(code, wide: Self.wide) else { return true }
        if usage == 0x39 {
            // macOS only says that it has changed.
            line.out.say(.key(usage, true))
            line.out.say(.key(usage, false))
            return false
        }
        let down = type == .keyDown || type == .flagsChanged && event.flags.rawValue & (Self.modifiers[usage]?.1 ?? 0) != 0
        if down { sent.insert(usage) } else if sent.remove(usage) == nil { return true } // What was pressed before the mouse left is let go here.
        // Both Shift keys together always bring the mouse back.
        if sent.contains(0xe1), sent.contains(0xe5) {
            back(nil)
            return false
        }
        line.out.say(.key(usage, down))
        return false
    }

    /// Somebody took the mouse of this Mac, so it belongs to this Mac again.
    private func takeBack(_ line: Line) {
        place = .home
        loosen()
        line.out.say(.release)
        pulse()
    }

    // MARK: a page that is carried over

    private static let chromes = ["com.google.Chrome", "com.google.Chrome.canary", "com.microsoft.edgemac", "com.brave.Browser", "com.operasoftware.Opera", "com.vivaldi.Vivaldi", "org.chromium.Chromium", "company.thebrowser.Browser"]

    /// The left button went down. Was it on the tab of a browser? The keys must not wait for the answer, so somebody else asks.
    private func touched(_ spot: CGPoint) {
        guard let app = NSWorkspace.shared.frontmostApplication?.bundleIdentifier, app == "com.apple.Safari" || Self.chromes.contains(app) else { return }
        DispatchQueue.global(qos: .userInteractive).async { [self] in
            var part: AXUIElement?
            AXUIElementCopyElementAtPosition(AXUIElementCreateSystemWide(), Float(spot.x), Float(spot.y), &part)
            for _ in 0..<5 {
                guard let here = part else { return }
                func text(_ name: String) -> String { var value: CFTypeRef?; AXUIElementCopyAttributeValue(here, name as CFString, &value); return value as? String ?? "" }
                if text(kAXSubroleAttribute) == "AXTabButton" || text(kAXRoleAttribute) == kAXRadioButtonRole { return inside { if down.contains(0) { tab = true } } }
                var up: CFTypeRef?
                AXUIElementCopyAttributeValue(here, kAXParentAttribute as CFString, &up)
                part = up.map { $0 as! AXUIElement }
            }
        }
    }

    /// Asks the browser in front for the address of its page. macOS asks the person once whether Kavra may.
    private static func page() -> String? {
        guard let app = NSWorkspace.shared.frontmostApplication?.bundleIdentifier else { return nil }
        let script = app == "com.apple.Safari" ? "tell application id \"\(app)\" to get URL of front document" : chromes.contains(app) ? "tell application id \"\(app)\" to get URL of active tab of front window" : nil
        return script.flatMap { Desk.run("/usr/bin/osascript", ["-e", $0]) }?.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    /// The tab goes back to its place here, and the page opens there. Nothing is closed, because half a form would be lost.
    private func carry(_ at: Float) {
        guard let address = Self.page(), Across.page(address) != nil, inside({ down == [0] && place == .home }) else { return }
        for down in [true, false] { post(CGEvent(keyboardEventSource: source, virtualKey: 53, keyDown: down)) }
        usleep(60_000)
        post(CGEvent(mouseEventSource: source, mouseType: .leftMouseUp, mouseCursorPosition: CGEvent(source: nil)?.location ?? .zero, mouseButton: .left))
        usleep(40_000)
        inside {
            (down, tab) = ([], false)
            line?.out.say(.page(address))
            leave(at)
        }
    }

    // MARK: what was copied

    /// Looks whether something new was copied. Asking for the number of the last copy costs next to nothing.
    private func copies(_ out: Outbox) {
        while inside({ line?.out === out }) {
            usleep(300_000)
            let board = NSPasteboard.general
            guard inside({ board.changeCount != copy && line?.out === out }) else { continue }
            // An app often puts several things there, one after the other.
            usleep(120_000)
            let (fresh, now) = inside {
                let now = board.changeCount
                defer { copy = now }
                return (now != copy, now)
            }
            guard fresh, inside({ line?.copies == true }) else { continue }
            autoreleasepool {
                guard let (data, picture) = Self.copied(board), !data.isEmpty, data.count <= Across.room, board.changeCount == now else { return }
                out.copied(data, picture: picture)
            }
        }
    }

    /// A text, a picture, or a file that is a picture.
    private static func copied(_ board: NSPasteboard) -> (Data, Bool)? {
        let types = board.types ?? []
        // Password managers mark what they copy.
        guard !types.isEmpty, !types.contains(where: { $0.rawValue.hasPrefix("org.nspasteboard.") && $0.rawValue != "org.nspasteboard.source" || $0.rawValue == "com.agilebits.onepassword" }) else { return nil }
        if types.contains(.fileURL) {
            guard let files = board.readObjects(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]) as? [URL], files.count == 1, let file = files.first,
                  Choices.pictures.contains(file.pathExtension.lowercased()), let data = try? Data(contentsOf: file) else { return nil }
            return file.pathExtension.lowercased() == "png" ? (data, true) : png(data).map { ($0, true) }
        }
        if let text = board.string(forType: .string), !text.isEmpty { return (Data(text.utf8), false) }
        if let data = board.data(forType: .png) { return (data, true) }
        return board.data(forType: .tiff).flatMap(png).map { ($0, true) }
    }

    private static func png(_ data: Data) -> Data? { NSBitmapImageRep(data: data)?.representation(using: .png, properties: [:]) }

    private func paste(_ data: Data, picture: Bool) {
        let board = NSPasteboard.general
        if picture {
            // Some older apps only take this one.
            guard let old = NSBitmapImageRep(data: data)?.tiffRepresentation else { return }
            // Behind the gate, so that nobody takes this for something that the person has copied.
            inside {
                board.declareTypes([.png, .tiff], owner: nil)
                board.setData(data, forType: .png)
                board.setData(old, forType: .tiff)
                copy = board.changeCount
            }
        } else if let text = String(data: data, encoding: .utf8) {
            inside {
                board.clearContents()
                board.setString(text, forType: .string)
                copy = board.changeCount
            }
        }
    }
}
