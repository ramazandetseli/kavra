import AppKit

/// The icons of apps and files. macOS gets them from another program, and when that one is slow, whoever asks has to wait, for seconds on a Mac that has just started.
/// So they are fetched on a thread of their own and drawn when they are there. Until then a sign stands in for them.
final class Icons: ObservableObject {
    static let shared = Icons()
    private var known: [String: NSImage] = [:]
    private var asked: Set<String> = []
    private let lock = NSLock()
    private let queue = DispatchQueue(label: "kavra.icons", qos: .userInitiated)

    /// Kavra's own, read from its file. The question windows of macOS would ask that other program for it, and stand still until it answers.
    static let own: NSImage = {
        let sign = NSImage(systemSymbolName: "circle.circle", accessibilityDescription: "Kavra") ?? NSImage()
        guard let file = Bundle.main.url(forResource: "Kavra", withExtension: "icns"), let source = CGImageSourceCreateWithURL(file as CFURL, nil) else { return sign }
        let all = (0..<CGImageSourceGetCount(source)).compactMap { CGImageSourceCreateImageAtIndex(source, $0, nil) }
        guard let image = all.filter({ $0.width >= 128 }).min(by: { $0.width < $1.width }) ?? all.last else { return sign }
        return NSImage(cgImage: image, size: NSSize(width: 64, height: 64))
    }()

    /// macOS shows questions of its own inside Kavra, with a warning sign and Kavra's icon in them. Fetched beforehand, they hold nothing up.
    /// Only for threads that may wait.
    static let ready: Void = autoreleasepool {
        for name in [NSImage.cautionName, NSImage.applicationIconName] {
            for size in [32, 64, 128] {
                var place = NSRect(x: 0, y: 0, width: size, height: size)
                _ = NSImage(named: name)?.cgImage(forProposedRect: &place, context: nil, hints: nil)
            }
        }
    }

    func icon(_ path: String) -> NSImage? {
        lock.lock()
        defer { lock.unlock() }
        if let found = known[path] { return found }
        if asked.insert(path).inserted { queue.async { self.fetch(path) } }
        return nil
    }

    /// For a picture that is drawn once: gives the icons a moment to come.
    func wait(for paths: [String]) {
        let end = Date().addingTimeInterval(1)
        while Date() < end, paths.contains(where: { icon($0) == nil }) { Thread.sleep(forTimeInterval: 0.02) }
    }

    private func fetch(_ path: String) {
        autoreleasepool {
            let icon = NSWorkspace.shared.icon(forFile: path)
            var place = NSRect(x: 0, y: 0, width: 128, height: 128)
            // As plain points of colour, so that drawing it later asks nobody again.
            guard let image = icon.cgImage(forProposedRect: &place, context: nil, hints: nil) else { return }
            lock.lock()
            known[path] = NSImage(cgImage: image, size: NSSize(width: 64, height: 64))
            lock.unlock()
            DispatchQueue.main.async { self.objectWillChange.send() }
        }
    }
}
