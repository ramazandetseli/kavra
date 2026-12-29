import AppKit
import WebKit

/// The city: every project is a house, and it grows with the work that is done there. Only facts are kept here; how a house looks is up to the page.
/// The logs forget after some weeks, a house does not. windows/core/src/town.rs does the same, and shared/town.txt keeps the two equal.
struct Town: Codable {
    struct House: Codable, Equatable {
        struct Day: Codable, Equatable { var jobs = 0, tokens = 0 }

        struct Chat: Codable, Equatable { var tool = "", id = "", cwd = "", log = "" }

        var name = ""
        /// When the first question was asked there, and what it was.
        var born = 0, first = "", last = 0
        var days: [String: Day] = [:]
        /// The newest chat, to go on with.
        var chat = Chat()
    }

    /// What the page is told about a house.
    struct Told: Encodable {
        var key: String, name: String, born: Int, first: String, last: Int, days: Int, jobs: Int, tokens: Int
        /// Jobs of today.
        var today: Int
        /// "work" while the AI works there, "wait" while it waits for the person.
        var live: String
    }

    /// By the folder of the project. The one without a folder is the person's own house: work outside of any project belongs there.
    var houses: [String: House] = [:]
    private var known: [String: String?] = [:]

    private enum CodingKeys: String, CodingKey { case houses }

    private static func inside(_ path: String, _ folder: String) -> Bool { path == folder || path.hasPrefix(folder + "/") }

    /// Which house a folder belongs to: the one of its repository, or its own. Nothing for folders that are thrown away.
    mutating func key(_ cwd: String, _ home: String, _ ignored: String) -> String? {
        if let known = known[cwd] { return known }
        let found = find(cwd, home, ignored)
        known[cwd] = .some(found)
        return found
    }

    private func find(_ cwd: String, _ home: String, _ ignored: String) -> String? {
        var path = cwd.components(separatedBy: "/.claude/worktrees/")[0]
        while path.hasSuffix("/") { path.removeLast() }
        if path.isEmpty || !ignored.isEmpty && Self.inside(path, ignored) || ["/tmp", "/private/tmp", "/private/var/folders", "/var/folders"].contains(where: { Self.inside(path, $0) }) { return nil }
        // The home folder itself, what lies above it, and the desktop are no projects. The Claude app works in rooms of its own.
        let guarded = ["Desktop", "Documents", "Downloads"].map { home + "/" + $0 }
        if Self.inside(home, path) || Self.inside(path, "/sessions") || guarded.contains(path) { return "" }
        // macOS would ask for a permission if Kavra looked into these. The name of the folder has to do.
        if (guarded + [home + "/Library", "/Volumes"]).contains(where: { Self.inside(path, $0) }) { return path }
        let files = FileManager.default
        var folder = path
        while !folder.isEmpty, !Self.inside(home, folder) {
            if files.fileExists(atPath: folder + "/.git") { return folder }
            folder = folder.lastIndex(of: "/").map { String(folder[..<$0]) } ?? ""
        }
        // A folder that is gone may have belonged to a house that is known.
        if files.fileExists(atPath: path) { return path }
        return houses.keys.filter { !$0.isEmpty && Self.inside(path, $0) }.max { $0.count < $1.count } ?? path
    }

    /// Takes over what the logs say. A day that is known only grows. Says which houses are new.
    mutating func gather(_ doctor: Doctor, _ home: String, _ ignored: String) -> [String] {
        var new: [String] = [], sums: [String: [String: House.Day]] = [:]
        // A folder comes before what lies in it.
        let chats = doctor.chats.values.filter { !$0.cwd.isEmpty && $0.born != nil }.sorted { ($0.cwd.utf8.count, $0.cwd, $0.id) < ($1.cwd.utf8.count, $1.cwd, $1.id) }
        for chat in chats {
            guard let key = key(chat.cwd, home, ignored), let born = chat.born.map({ Int($0.timeIntervalSince1970) }) else { continue }
            if !key.isEmpty, houses[key] == nil { new.append(key) }
            var house = houses[key] ?? House()
            house.name = Doctor.folder(key)
            if house.born == 0 || born < house.born { (house.born, house.first) = (born, chat.title) }
            let last = Int(chat.date.timeIntervalSince1970)
            if last > house.last || last == house.last && chat.id > house.chat.id {
                house.last = last
                house.chat = House.Chat(tool: chat.tool.title.lowercased(), id: chat.id, cwd: chat.cwd, log: chat.path)
            }
            houses[key] = house
            for (day, sum) in chat.days {
                sums[key, default: [:]][Week.text(day), default: House.Day()].jobs += sum.jobs
                sums[key, default: [:]][Week.text(day), default: House.Day()].tokens += sum.all
            }
        }
        for (key, days) in sums {
            for (day, sum) in days {
                let old = houses[key]?.days[day] ?? House.Day()
                houses[key]?.days[day] = House.Day(jobs: max(old.jobs, sum.jobs), tokens: max(old.tokens, sum.tokens))
            }
        }
        if houses[""] == nil { houses[""] = House() }
        return new
    }

    mutating func told(_ sessions: [Session], _ asking: [String], _ now: Date, _ home: String, _ ignored: String) -> [Told] {
        let busy = Set(sessions.filter { !$0.done && now.timeIntervalSince($0.date) < 180 }.compactMap { key($0.cwd, home, ignored) }), today = Week.text(now)
        return houses.sorted { $0.key < $1.key }.map { key, house in
            let days = house.days.values.filter { $0 != House.Day() }
            return Told(key: key, name: house.name, born: house.born, first: house.first, last: house.last, days: days.count,
                        jobs: days.reduce(0) { $0 + $1.jobs }, tokens: days.reduce(0) { $0 + $1.tokens }, today: house.days[today]?.jobs ?? 0,
                        live: !key.isEmpty && asking.contains(house.name) ? "wait" : busy.contains(key) ? "work" : "")
        }
    }

    /// The words that go on with a chat. The log may be gone, then a new one begins in the same folder.
    static func onward(_ chat: House.Chat, there: Bool) -> [String] {
        let plain = { (id: String) in !id.isEmpty && !id.hasPrefix("-") && id.utf8.allSatisfy { $0 == 45 || (48...57).contains($0) || (65...90).contains($0) || (97...122).contains($0) } }
        guard there else { return [] }
        if chat.tool == "codex" {
            // The name of its log ends with the number of the chat.
            let name = Doctor.folder(chat.id), stem = name.hasSuffix(".jsonl") ? String(name.dropLast(6)) : name, number = String(stem.suffix(36))
            return number.count == 36 && plain(number) ? ["resume", number] : []
        }
        return plain(chat.id) ? ["--resume", chat.id] : []
    }

    /// A small file for Terminal that goes on with the chat. Without the tool the folder opens.
    static func command(_ chat: House.Chat, in place: String, there: Bool) -> String? {
        guard ["claude", "codex"].contains(chat.tool) else { return nil }
        let quote = { (word: String) in "'" + word.replacingOccurrences(of: "'", with: "'\\''") + "'" }
        let words = ([chat.tool] + onward(chat, there: there)).joined(separator: " ")
        return "#!/bin/zsh -il\ncd -- \(quote(place)) || exit 1\nclear\ncommand -v \(chat.tool) >/dev/null || { open .; exit }\nexec \(words)\n"
    }

    /// For the check, the same as in town.rs.
    static func trial(_ files: URL) -> String {
        let now = Date(timeIntervalSince1970: 1_798_038_000), reader = LogReader(home: files, ignored: "")
        let sessions = reader.read(now: now).sessions
        var town = Town()
        town.houses["/w/shop"] = House(days: ["2026-12-01": House.Day(jobs: 7, tokens: 7000), "2026-12-23": House.Day(jobs: 1, tokens: 999_999)])
        let new = town.gather(reader.doctor, "/w", "/w/junk").sorted(), again = town.gather(reader.doctor, "/w", "/w/junk")
        let all = town.told(sessions, ["blog"], now, "/w", "/w/junk").map { "\($0.key)|\($0.name)|\($0.born)|\($0.first)|\($0.last)|\($0.days)|\($0.jobs)|\($0.tokens)|\($0.today)|\($0.live)" }
        let ways = [House.Chat(tool: "claude", id: "0a-1"), House.Chat(tool: "claude", id: "x & calc"), House.Chat(tool: "claude", id: "--help"),
                    House.Chat(tool: "codex", id: "/u/rollout-2026-12-23T10-00-00-01234567-89ab-cdef-0123-456789abcdef.jsonl"), House.Chat(tool: "codex", id: "/u/odd.jsonl")].map { onward($0, there: true).joined(separator: " ") }
        return ([new.joined(separator: ","), "\(again.count)"] + all + ["---", ways.joined(separator: "|")]).joined(separator: "\n")
    }
}

/// Keeps the city up to date. Everything here runs on the queue of the logs.
final class TownKeeper {
    private let file: URL
    private let home = FileManager.default.homeDirectoryForCurrentUser
    private let ignored: String
    private var town: Town?
    /// The logs of the weeks before are in.
    private(set) var settled = false
    private var saved = Date.distantPast
    private var sessions: [Session] = []

    init(_ folder: URL) {
        file = folder.appendingPathComponent("city.json")
        ignored = folder.path
    }

    /// Says the name of a project that has just got a house. The weeks before are read once, on another queue, when the city is founded.
    func look(_ reader: LogReader, _ shot: Snapshot, _ queue: DispatchQueue, now: Date = Date()) -> String? {
        sessions = shot.sessions
        let first = town == nil
        if first {
            town = (try? Data(contentsOf: file)).flatMap { try? JSONDecoder().decode(Town.self, from: $0) }
            settled = town != nil
        }
        var next = town ?? Town()
        let before = next.houses, new = next.gather(reader.doctor, home.path, ignored)
        town = next
        if first, !settled {
            let since = Calendar.current.date(byAdding: .day, value: -60, to: Calendar.current.startOfDay(for: now)) ?? now
            DispatchQueue.global(qos: .utility).async { [home, ignored] in
                let past = LogReader.weeks(home, since: since, ignored: ignored)
                queue.async { [weak self] in
                    guard let self else { return }
                    _ = self.town?.gather(past, self.home.path, self.ignored)
                    self.settled = true
                    self.save()
                }
            }
        }
        guard settled else { return nil }
        // The logs are written all the time while an AI works. The file can wait a minute, everything in it can be counted again.
        if before != next.houses, !new.isEmpty || now.timeIntervalSince(saved) > 60 { save() }
        return new.compactMap { next.houses[$0] }.first { !$0.name.isEmpty && Int(now.timeIntervalSince1970) - $0.born < 3600 }?.name
    }

    private func save() {
        saved = Date()
        let form = JSONEncoder()
        form.outputFormatting = .sortedKeys
        guard let town, let data = try? form.encode(town) else { return }
        try? data.write(to: file, options: .atomic)
        try? FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: file.path)
    }

    func told(_ asking: [String]) -> [Town.Told] { town?.told(sessions, asking, Date(), home.path, ignored) ?? [] }

    func greeting(_ now: Date, _ turkish: Bool) -> Greet.Word { Greet.word(town ?? Town(), now, turkish: turkish) }

    func house(_ key: String) -> Town.House? { town?.houses[key] }
}

/// The window of the city. Its page is the one of Kavra for Windows, windows/ui/city.js, and it lives only as long as the window is open.
final class TownWindow: NSObject, NSWindowDelegate, WKScriptMessageHandlerWithReply, WKNavigationDelegate {
    private unowned let store: Store
    private var window: NSWindow?
    private var leaving: DispatchWorkItem?
    private(set) var page: WKWebView?

    init(_ store: Store) { self.store = store }

    /// One file out of the three, with no way out: the page may load nothing from anywhere.
    static func html(_ folder: URL?) -> String? {
        let read = { (name: String) in folder.flatMap { try? String(contentsOf: $0.appendingPathComponent(name), encoding: .utf8) } }
        guard let html = read("city.html"), let base = read("base.css"), let style = read("city.css"), let script = read("city.js") else { return nil }
        let rule = "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:\">"
        return html.replacingOccurrences(of: "<link rel=\"stylesheet\" href=\"base.css\">", with: rule + "<style>\(base)</style>")
            .replacingOccurrences(of: "<link rel=\"stylesheet\" href=\"city.css\">", with: "<style>\(style)</style>")
            .replacingOccurrences(of: "<script src=\"city.js\"></script>", with: "<script>\(script)</script>")
    }

    func show() {
        if let window { return Dock.show(window) }
        guard let html = Self.html(Bundle.main.resourceURL) else { return store.tell(L("The city is missing in this copy of Kavra.", "Bu Kavra kopyasında şehir eksik.")) }
        let setup = WKWebViewConfiguration()
        setup.websiteDataStore = .nonPersistent()
        setup.userContentController.addUserScript(WKUserScript(source: "window.kavraTongue = \"\(turkish ? "tr" : "en")\"", injectionTime: .atDocumentStart, forMainFrameOnly: true))
        setup.userContentController.addScriptMessageHandler(self, contentWorld: .page, name: "kavra")
        let room = NSScreen.main?.visibleFrame.size ?? CGSize(width: 1080, height: 720), size = CGSize(width: min(1080, room.width - 40), height: min(720, room.height - 60))
        let page = WKWebView(frame: CGRect(origin: .zero, size: size), configuration: setup)
        page.navigationDelegate = self
        page.underPageBackgroundColor = NSColor(red: 13 / 255, green: 16 / 255, blue: 23 / 255, alpha: 1)
        let window = NSWindow(contentRect: CGRect(origin: .zero, size: size), styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
        window.title = L("My city", "Şehrim")
        window.appearance = NSAppearance(named: .darkAqua)
        window.backgroundColor = page.underPageBackgroundColor
        window.titlebarAppearsTransparent = true
        window.contentView = page
        window.contentMinSize = CGSize(width: 640, height: 440)
        window.isReleasedWhenClosed = false
        window.collectionBehavior = [.moveToActiveSpace]
        window.delegate = self
        window.center()
        page.loadHTMLString(html, baseURL: nil)
        (self.window, self.page) = (window, page)
        Dock.show(window)
    }

    /// The city takes much memory. Whoever goes on to something else gets it back: the window closes by itself after a while.
    func windowDidResignKey(_ notification: Notification) {
        let work = DispatchWorkItem { [weak self] in self?.window?.close() }
        leaving?.cancel()
        leaving = work
        DispatchQueue.main.asyncAfter(deadline: .now() + (UserDefaults.standard.string(forKey: "cityWait").flatMap(Double.init) ?? 20), execute: work)
    }

    func windowDidBecomeKey(_ notification: Notification) { leaving?.cancel() }

    func windowWillClose(_ notification: Notification) {
        leaving?.cancel()
        page?.configuration.userContentController.removeAllScriptMessageHandlers()
        Dock.hide(window)
        window?.contentView = nil
        (window, page) = (nil, nil)
    }

    /// Only the page itself, no other address.
    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction, decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
        decisionHandler(action.request.url?.absoluteString == "about:blank" ? .allow : .cancel)
    }

    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage, replyHandler: @escaping (Any?, String?) -> Void) {
        guard message.frameInfo.isMainFrame, let body = message.body as? JSON else { return replyHandler(nil, "?") }
        let looks = store.folder.appendingPathComponent("city-look.json")
        switch body["name"] as? String {
        case "town":
            if let key = (body["wish"] as? JSON)?["open"] as? String { store.goOn(key) }
            let asking = store.asks.map(\.project), keeper = store.town, snow = store.winter
            store.queue.async {
                let about = Reply(houses: keeper.told(asking), settled: keeper.settled, snow: snow)
                let answer = (try? JSONEncoder().encode(about)).flatMap { try? JSONSerialization.jsonObject(with: $0) }
                DispatchQueue.main.async { replyHandler(answer, nil) }
            }
        case "town_looks":
            replyHandler((try? Data(contentsOf: looks)).flatMap { try? JSONSerialization.jsonObject(with: $0) } ?? NSNull(), nil)
        case "town_keep":
            guard let all = body["looks"] as? JSON, let data = try? JSONSerialization.data(withJSONObject: all), data.count < 2_000_000 else { return replyHandler(false, nil) }
            replyHandler((try? data.write(to: looks, options: .atomic)) != nil, nil)
        case "friends":
            store.friends.ask(body["wish"] as? JSON ?? [:]) { replyHandler($0, nil) }
        case "friends_copy":
            // Only the link of an invitation.
            let link = body["text"] as? String ?? "", good = link.hasPrefix("\(Relay.shared)/friend/#") && link.utf8.count < 200
            if good {
                NSPasteboard.general.clearContents()
                NSPasteboard.general.setString(link, forType: .string)
            }
            replyHandler(good, nil)
        case "town_web":
            // What the page in the browser shows stands behind the # of its address, and that part never leaves the browser.
            let data = body["data"] as? String ?? "", plain = (4..<2000).contains(data.utf8.count) && data.range(of: "^[A-Za-z0-9_-]+$", options: .regularExpression) != nil
            replyHandler(plain && URL(string: "\(Relay.shared)/city/#\(data)").map { NSWorkspace.shared.open($0) } == true, nil)
        case "town_picture":
            replyHandler(picture(body["data"] as? String ?? ""), nil)
        default: replyHandler(nil, "?")
        }
    }

    private struct Reply: Encodable { var houses: [Town.Told], settled: Bool, snow: Bool }

    /// The picture of the city, drawn by the page.
    private func picture(_ text: String) -> Bool {
        let head = "data:image/png;base64,"
        guard text.hasPrefix(head), let data = Data(base64Encoded: String(text.dropFirst(head.count))), data.starts(with: [0x89, 0x50, 0x4E, 0x47]), data.count < 30_000_000,
              let pictures = FileManager.default.urls(for: .picturesDirectory, in: .userDomainMask).first else { return false }
        let url = pictures.appendingPathComponent("Kavra \(L("city", "şehir")) \(Week.text(Date())).png")
        guard (try? data.write(to: url)) != nil else { return false }
        NSWorkspace.shared.open(url)
        return true
    }
}

extension Store {
    func showTown() {
        if mode == .home { change(.closed) }
        townWindow.show()
    }

    /// Goes on with the newest chat of a house. The page can only name a house of this city, no folder and no program.
    func goOn(_ key: String) {
        let notes = folder.appendingPathComponent("notes")
        queue.async { [weak self] in
            guard let self, !key.isEmpty, let house = self.town.house(key) else { return }
            let files = FileManager.default, place = house.chat.cwd.hasPrefix("/") ? house.chat.cwd : key
            let text = Town.command(house.chat, in: place, there: files.fileExists(atPath: house.chat.log))
            let command = text.flatMap { try? Carry.command($0, in: notes) }
            DispatchQueue.main.async {
                if let command, NSWorkspace.shared.open(command) { return }
                if !NSWorkspace.shared.open(URL(fileURLWithPath: key)) { self.tell(L("This folder is no longer there.", "Bu klasör artık yerinde yok.")) }
            }
        }
    }
}
