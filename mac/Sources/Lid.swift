import AppKit
import IOKit
import IOKit.pwr_mgt

/// A MacBook that the phone can still reach with its lid closed. macOS would send it to sleep, and nobody reaches a Mac that sleeps.
/// So for as long as it is wanted, Kavra asks macOS to stay awake with the lid closed, and locks the screen itself. It needs no password for that.
final class Lid {
    enum Choice: String, CaseIterable {
        case never, jobs, always
    }

    /// Below this the battery is worth more than a job.
    static let least = 30
    private static let mark = "lidHeld"
    private(set) var held = false
    private var watch: [NSObjectProtocol] = []

    /// Nothing on a Mac without a lid.
    static var closed: Bool? {
        let root = IOServiceGetMatchingService(kIOMainPortDefault, IOServiceMatching("IOPMrootDomain"))
        guard root != 0 else { return nil }
        defer { IOObjectRelease(root) }
        return IORegistryEntryCreateCFProperty(root, "AppleClamshellState" as CFString, kCFAllocatorDefault, 0)?.takeRetainedValue() as? Bool
    }

    /// Whether the Mac has to stay awake although the lid is closed.
    static func wanted(_ choice: Choice, allowed: Bool, work: Bool, battery: (percent: Int, charging: Bool)?, hot: Bool) -> Bool {
        guard allowed, !hot, battery.map({ $0.charging || $0.percent > least }) ?? true else { return false }
        return choice == .always || choice == .jobs && work
    }

    init() {
        // If the last Kavra died, its wish may still stand.
        if UserDefaults.standard.bool(forKey: Self.mark) { tell(false) }
        let space = NSWorkspace.shared.notificationCenter
        watch.append(space.addObserver(forName: NSWorkspace.screensDidSleepNotification, object: nil, queue: .main) { [weak self] _ in
            // Asleep it would ask for the password. Awake somebody could just open it.
            if self?.held == true, Self.closed == true { Self.lock() }
        })
        watch.append(NotificationCenter.default.addObserver(forName: NSApplication.willTerminateNotification, object: nil, queue: .main) { [weak self] _ in self?.hold(false) })
    }

    /// Asked again and again, because macOS forgets it when something about the power changes.
    func hold(_ on: Bool) {
        guard on || held else { return }
        let done = tell(on)
        let before = held
        held = on && done
        guard before, !on, Self.closed == true, !NSScreen.screens.contains(where: { CGDisplayIsBuiltin($0.number) == 0 }) else { return }
        // The lid was closed all the time, so now the Mac may do what it would have done then.
        DispatchQueue.global().async { _ = Desk.run("/usr/bin/pmset", ["sleepnow"]) }
    }

    @discardableResult private func tell(_ on: Bool) -> Bool {
        let line = IOPMFindPowerManagement(mach_port_t(MACH_PORT_NULL))
        guard line != 0 else { return false }
        defer { IOServiceClose(line) }
        var wish: [UInt64] = [on ? 1 : 0]
        let done = IOConnectCallScalarMethod(line, UInt32(kPMSetClamshellSleepState), &wish, 1, nil, nil) == kIOReturnSuccess
        if done { UserDefaults.standard.set(on, forKey: Self.mark) }
        return done
    }

    static func lock() {
        // What ⌃⌘Q does, but without a permission and also when the screen is dark already.
        if let place = dlopen("/System/Library/PrivateFrameworks/login.framework/Versions/Current/login", RTLD_LAZY), let found = dlsym(place, "SACLockScreenImmediate") {
            _ = unsafeBitCast(found, to: (@convention(c) () -> Int32).self)()
        } else {
            _ = Desk.run("/usr/bin/pmset", ["displaysleepnow"])
        }
    }

    /// For the check: the rule, and whether macOS takes the wish and gives it up again.
    static var trial: String {
        let rule = [
            wanted(.never, allowed: true, work: true, battery: nil, hot: false),
            wanted(.jobs, allowed: true, work: false, battery: (90, false), hot: false),
            wanted(.jobs, allowed: true, work: true, battery: (31, false), hot: false),
            wanted(.always, allowed: true, work: false, battery: (30, false), hot: false),
            wanted(.always, allowed: true, work: false, battery: (5, true), hot: false),
            wanted(.always, allowed: false, work: true, battery: nil, hot: false),
            wanted(.always, allowed: true, work: true, battery: nil, hot: true),
        ].map { $0 ? "1" : "0" }.joined()
        let lid = Lid()
        let taken = lid.tell(true), given = lid.tell(false)
        return "\(rule) taken \(taken) given \(given) lid \(closed.map { "\($0)" } ?? "none")"
    }
}

private extension NSScreen {
    var number: CGDirectDisplayID { deviceDescription[NSDeviceDescriptionKey("NSScreenNumber")] as? CGDirectDisplayID ?? 0 }
}
