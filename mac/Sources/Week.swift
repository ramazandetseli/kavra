import AppKit
import SwiftUI

/// A week goes from Monday 00:00 to Sunday 23:59. windows/core/src/week.rs does the same.
enum Week {
    static func monday(_ date: Date) -> Date {
        let calendar = Calendar.current, day = calendar.startOfDay(for: date)
        return calendar.date(byAdding: .day, value: -((calendar.component(.weekday, from: day) + 5) % 7), to: day) ?? day
    }

    static func day(_ at: Int, of monday: Date) -> Date { Calendar.current.date(byAdding: .day, value: at, to: monday) ?? monday }

    /// Which day of the week that began on this Monday is today.
    static func today(in monday: Date, _ now: Date = Date()) -> Int? {
        Calendar.current.dateComponents([.day], from: monday, to: Calendar.current.startOfDay(for: now)).day.flatMap { (0..<7).contains($0) ? $0 : nil }
    }

    /// The Monday of the newest week that is over. Its last minute already counts.
    static func due(_ now: Date) -> Date {
        let monday = monday(now), time = Calendar.current.dateComponents([.hour, .minute], from: now)
        return today(in: monday, now) == 6 && time.hour == 23 && time.minute == 59 ? monday : day(-7, of: monday)
    }

    private static let form: DateFormatter = {
        let form = DateFormatter()
        form.locale = Locale(identifier: "en_US_POSIX")
        form.dateFormat = "yyyy-MM-dd"
        return form
    }()

    static func text(_ date: Date) -> String { form.string(from: date) }

    /// What is kept: the last week that was told, and the one whose cloud waits.
    static func kept(_ name: String) -> Date? { UserDefaults.standard.string(forKey: name).flatMap(form.date) }
    static func keep(_ name: String, _ date: Date?) { UserDefaults.standard.set(date.map(text), forKey: name) }

    /// For the check, the same as in week.rs.
    static func trial(_ home: URL) -> String {
        let now = Date(timeIntervalSince1970: 1_798_038_000), this = monday(now)
        let told = { (shot: Snapshot) in
            let tools = Tool.allCases.compactMap { tool in shot.spent[tool].map { "\(tool.title) \($0)" } }.joined(separator: ", ")
            return "\(text(shot.from)) \(shot.week) \(tools) \(Report(shot, now: now).projects)"
        }
        let at = { (day: Int, hour: Int, minute: Int) in Calendar.current.date(from: DateComponents(year: 2026, month: 12, day: day, hour: hour, minute: minute)) ?? now }
        let due = [at(27, 23, 58), at(27, 23, 59), at(28, 0, 0), at(30, 9, 0)].map { text(Week.due($0)) }.joined(separator: " ")
        return [told(LogReader(home: home, ignored: "").read(now: now)), told(LogReader.past(home, this, now: now)), told(LogReader.past(home, day(-7, of: this), now: now)), due].joined(separator: "\n")
    }
}

extension Store {
    /// The picture of the week by itself, when a week is over: Sunday at 23:59, or as soon as the Mac is awake again after that.
    /// It goes to Telegram if the phone is connected. If not, a cloud under the notch waits until somebody has opened it.
    func tendWeek(_ now: Date = Date()) {
        let week = Week.due(now)
        guard weeklyOn, let told = Week.kept("weekTold") else {
            // Switched off, or here for the first time: the weeks before are over and nobody is told about them.
            Week.keep("weekTold", week)
            return drift(nil)
        }
        if cloud != Week.kept("weekCloud") { drift(Week.kept("weekCloud")) }
        guard told < week, !weekBusy, now.timeIntervalSince(weekTried) > 300 else { return }
        (weekBusy, weekTried) = (true, now)
        let phone = remote.active
        look(at: week) { shot in
            let done = { (sent: Bool) in
                self.weekBusy = false
                guard sent || !phone else { return }
                Week.keep("weekTold", week)
                if !sent { self.drift(week) }
            }
            if shot.week.allSatisfy({ $0 == 0 }) { return done(true) }
            guard phone, let (data, text) = Tongue.toPhone({ self.card(shot).map { ($0, L("Your week, ", "Haftalık karnen, ") + Report(shot).span) } }) else { return done(false) }
            self.remote.send(report: data, text, done)
        }
    }

    private func drift(_ week: Date?) {
        if Week.kept("weekCloud") != week { Week.keep("weekCloud", week) }
        guard cloud != week else { return }
        cloud = week
        resize(size)
    }

    /// The logs are read anew for it, so every picture has the newest numbers.
    func look(at week: Date, _ then: @escaping (Snapshot) -> Void) {
        let home = FileManager.default.homeDirectoryForCurrentUser, ignored = folder.path
        DispatchQueue.global(qos: .utility).async {
            let shot = LogReader.past(home, week, ignored: ignored)
            DispatchQueue.main.async { then(shot) }
        }
    }

    func card(_ shot: Snapshot) -> Data? {
        let report = Report(shot)
        return report.total > 0 ? MainActor.assumeIsolated { ReportCard.png(report) } : nil
    }

    /// Writes the picture into Kavra's own folder. The one from before goes, so nobody looks at old numbers.
    func keep(card data: Data) -> URL? {
        let drops = folder.appendingPathComponent("drops"), files = FileManager.default
        let own = { (url: URL) in url.pathExtension == "png" && ["karne-", "my-week-"].contains { url.lastPathComponent.hasPrefix($0) } && url.deletingLastPathComponent().path == drops.path }
        for old in (try? files.contentsOfDirectory(at: drops, includingPropertiesForKeys: nil)) ?? [] where own(old) { try? files.removeItem(at: old) }
        shelf.removeAll(where: own)
        let form = DateFormatter()
        form.locale = Locale(identifier: "en_US_POSIX")
        form.dateFormat = "yyyy-MM-dd-HHmmss"
        let url = drops.appendingPathComponent((turkish ? "karne-" : "my-week-") + form.string(from: Date()) + ".png")
        try? files.createDirectory(at: drops, withIntermediateDirectories: true)
        return (try? data.write(to: url, options: .atomic)) == nil ? nil : url
    }

    /// A click on the cloud. It goes away only when the picture is there.
    func openCloud() {
        guard let week = cloud else { return }
        look(at: week) { shot in
            guard let url = self.card(shot).flatMap({ self.keep(card: $0) }), NSWorkspace.shared.open(url) else { return self.tell(L("I could not save the picture.", "Resmi kaydedemedim.")) }
            self.drift(nil)
        }
    }
}

/// Hangs under the closed notch until somebody opens it. It never takes the keyboard.
final class CloudWindow {
    private var panel: NSPanel?

    func place(_ store: Store, x: CGFloat, top: CGFloat) {
        guard store.cloud != nil, store.mode == .closed else { panel?.orderOut(nil); return }
        if panel == nil {
            let new = NSPanel(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
            new.isOpaque = false
            new.backgroundColor = .clear
            new.hasShadow = false
            new.level = .statusBar
            new.collectionBehavior = [.canJoinAllSpaces, .stationary, .ignoresCycle]
            new.contentView = CloudHost(rootView: CloudView(open: { [weak store] in store?.openCloud() }))
            panel = new
        }
        let size = CloudView.size
        panel?.setFrame(NSRect(x: (x - size.width / 2).rounded(), y: top - size.height, width: size.width, height: size.height), display: true)
        panel?.orderFrontRegardless()
    }
}

private final class CloudHost: NSHostingView<CloudView> {
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
}

struct CloudView: View {
    static let size = CGSize(width: 244, height: 116)
    var open: () -> Void
    @State private var over = false

    var body: some View {
        Button(action: open) {
            ZStack(alignment: .top) {
                Group {
                    puff(122, 9, 2.6)
                    puff(122, 19, 4.6)
                    Capsule().frame(width: 208, height: 54).offset(y: 30)
                    puff(84, 78, 19)
                    puff(128, 80, 23)
                    puff(170, 76, 17)
                }
                .foregroundStyle(Color(red: 0.945, green: 0.96, blue: 0.985))
                VStack(spacing: 2) {
                    Text(L("Your week is ready", "Haftalık karnen hazır")).font(.system(size: 13.5, weight: .semibold)).foregroundStyle(Color(red: 0.075, green: 0.09, blue: 0.133))
                    Text(L("Click to open it", "Açmak için tıkla")).font(.system(size: 11.5)).foregroundStyle(Color(red: 0.353, green: 0.388, blue: 0.45))
                }
                .offset(y: 42)
            }
            .frame(width: Self.size.width, height: Self.size.height, alignment: .top)
            .compositingGroup()
            .shadow(color: .black.opacity(0.28), radius: over ? 9 : 6, y: 3)
        }
        .buttonStyle(.plain)
        .onHover { over = $0 }
    }

    private func puff(_ x: CGFloat, _ y: CGFloat, _ round: CGFloat) -> some View {
        Circle().frame(width: round * 2, height: round * 2).position(x: x, y: y)
    }
}
