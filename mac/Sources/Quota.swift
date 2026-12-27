import Foundation

struct Left: Equatable, Codable {
    struct Window: Equatable, Codable {
        var left: Int
        var reset: Date?

        func now(_ date: Date) -> Int { reset.map { $0 < date } == true ? 100 : left }
    }

    var name: String
    var five: Window?
    var week: Window?

    func least(_ date: Date = Date()) -> Int? { [five, week].compactMap { $0?.now(date) }.min() }

    static func clock(_ date: Date, now: Date = Date()) -> String {
        let form = DateFormatter()
        form.locale = Locale(identifier: turkish ? "tr" : "en")
        form.dateFormat = Calendar.current.isDate(date, inSameDayAs: now) ? "HH:mm" : "d MMM HH:mm"
        return form.string(from: date)
    }

    func text(_ date: Date = Date(), renews: Bool = false) -> String {
        func part(_ title: String, _ window: Window) -> String {
            let time = renews ? window.reset.flatMap { $0 > date ? L(" (renews \(Self.clock($0, now: date)))", " (yenilenme \(Self.clock($0, now: date)))") : nil } : nil
            return title + percent(window.now(date)) + (time ?? "")
        }
        let parts = [five.map { part(L("5 hours ", "5 saat "), $0) }, week.map { part(L("week ", "hafta "), $0) }].compactMap { $0 }
        return name + ": " + parts.joined(separator: ", ")
    }
}

/// How much of the weekly limit each day took. Chats leave no tokens on this Mac, but they do lower the limit.
struct Share: Codable, Equatable {
    private var days: [Date: Int] = [:]
    private var used: Int?
    private var reset = Date.distantPast
    /// The five hour limit moves soonest, so it shows that a chat was counted.
    private var five: Left.Window?
    /// How much of the five hour limits went on each day.
    private var fives: [Date: Int]?
    /// How many tokens one percent of the five hour limit is, once this Mac has seen it.
    private var rate: Int?
    /// The day, the percent and the tokens where measuring that began.
    private var since: Since?

    private struct Since: Codable, Equatable {
        var day: Date, percent: Int, tokens: Int
    }

    /// Nobody outside Anthropic knows the real number. For Pro, people have measured about 44,000 tokens in five hours.
    private static let usual = 440

    static func load() -> Share { UserDefaults.standard.data(forKey: "share").flatMap { try? JSONDecoder().decode(Share.self, from: $0) } ?? Share() }
    func save() { UserDefaults.standard.set(try? JSONEncoder().encode(self), forKey: "share") }

    /// `counted` are the tokens of Claude Code on this Mac today. Where they alone moved the limit, they show what a percent is worth.
    private mutating func hours(_ left: Left, _ counted: Int, _ date: Date) {
        guard let window = left.five else { return }
        let today = Calendar.current.startOfDay(for: date), used = 100 - window.now(date), next = window.reset ?? .distantPast
        let more: Int
        if let five, let reset = five.reset {
            more = abs(next.timeIntervalSince(reset)) < 1800 ? max(0, used - (100 - five.left)) : used
        } else {
            // Seen for the first time: it is of today if these five hours began today.
            more = Calendar.current.isDate(next.addingTimeInterval(-5 * 3600), inSameDayAs: date) ? used : 0
        }
        let sum = (fives?[today] ?? 0) + more
        fives = [today: sum]
        guard let since, since.day == today, counted >= since.tokens else { return self.since = Since(day: today, percent: sum, tokens: counted) }
        guard sum >= since.percent + 5 else { return }
        // Chats in between only make it look smaller, so the largest is nearest to the truth.
        rate = max(rate ?? Self.usual, min(50_000, (counted - since.tokens) / (sum - since.percent)))
        self.since = Since(day: today, percent: sum, tokens: counted)
    }

    /// Claude's tokens of today with everything that leaves no count here, or nothing when the counted ones are more.
    func guess(_ counted: Int, _ date: Date = Date()) -> Int? {
        let tokens = (fives?[Calendar.current.startOfDay(for: date)] ?? 0) * (rate ?? Self.usual)
        return tokens > counted + counted / 10 ? tokens : nil
    }

    mutating func read(_ left: Left, counted: Int, at date: Date = Date()) {
        hours(left, counted, date)
        five = left.five
        guard let week = left.week else { return }
        let now = 100 - week.now(date), next = week.reset ?? .distantPast
        // The first reading says nothing about when that was used, and a new week starts from nothing.
        let more = used.map { abs(next.timeIntervalSince(reset)) < 7200 ? max(0, now - $0) : now } ?? 0
        let today = Calendar.current.startOfDay(for: date)
        days[today, default: 0] += more
        days = days.filter { today.timeIntervalSince($0.key) < 6.5 * 86_400 }
        used = now
        reset = next
    }

    func today(_ date: Date = Date()) -> Int { days[Calendar.current.startOfDay(for: date)] ?? 0 }

    /// The last seven days, today at the end.
    func week(_ date: Date = Date()) -> [Int] {
        let today = Calendar.current.startOfDay(for: date)
        return (0..<7).map { ago in Calendar.current.date(byAdding: .day, value: ago - 6, to: today).flatMap { days[$0] } ?? 0 }
    }

    /// How much of the five hour limit is gone now.
    func now(_ date: Date = Date()) -> Int { five.map { 100 - $0.now(date) } ?? 0 }

    /// "5 hour limit 58% used, weekly 31%, chats included"
    var text: String? { used.map { L("5 hour limit \(percent(now())) used, weekly \(percent($0)), chats included", "5 saatlik limit \(percent(now())), haftalık \(percent($0)) dolu, sohbetler dahil") } }
}

/// When a five hour limit will be full if it goes on like in the last hour. The same as in windows/core/src/limits.rs.
struct Forecast {
    private var seen: [(date: Date, used: Int)] = []
    private var reset = Date.distantPast

    mutating func read(_ five: Left.Window, at now: Date = Date()) {
        let used = 100 - five.now(now), next = five.reset ?? .distantPast
        if abs(next.timeIntervalSince(reset)) > 1800 || (seen.last?.used ?? 0) > used { seen = [] }
        reset = next
        seen.append((now, used))
        if seen.count > 2, seen[seen.count - 2].date.timeIntervalSince(seen[seen.count - 3].date) < 60 { seen.remove(at: seen.count - 2) }
        seen.removeAll { now.timeIntervalSince($0.date) > 3600 }
    }

    /// Only when it would be full before it renews.
    var full: Date? {
        guard let first = seen.first, let last = seen.last, last.used < 100, last.used >= first.used + 2, last.date.timeIntervalSince(first.date) >= 600 else { return nil }
        let date = last.date.addingTimeInterval(Double(100 - last.used) * last.date.timeIntervalSince(first.date) / Double(last.used - first.used))
        return date < reset ? date : nil
    }

    static func text(_ name: String, _ date: Date) -> String {
        L("At this pace \(name)'s limit is full at \(Left.clock(date))", "Bu hızla \(name) limiti \(Left.clock(date)) gibi dolar")
    }

    /// For the check: a percent each minute, then too slow, then new hours.
    static var trial: String {
        let start = Date(timeIntervalSince1970: 1_800_000_000)
        func window(_ used: Int, _ hours: Double = 5) -> Left.Window { Left.Window(left: 100 - used, reset: start.addingTimeInterval(hours * 3600)) }
        var fast = Forecast(), slow = Forecast()
        for minute in 0...20 { fast.read(window(10 + minute), at: start.addingTimeInterval(Double(minute) * 60)) }
        let first = fast.full.map { Int($0.timeIntervalSince(start) / 60) } ?? -1
        slow.read(window(10), at: start)
        slow.read(window(12), at: start.addingTimeInterval(3600))
        fast.read(window(2, 10), at: start.addingTimeInterval(1300))
        var share = Share()
        let noon = Calendar.current.startOfDay(for: Date()).addingTimeInterval(43_200)
        func left(_ used: Int, _ hours: Double) -> Left { Left(name: "Claude", five: Left.Window(left: 100 - used, reset: noon.addingTimeInterval(hours * 3600))) }
        share.read(left(20, 2), counted: 0, at: noon)
        let guess = share.guess(0, noon) ?? 0
        share.read(left(30, 2), counted: 30_000, at: noon.addingTimeInterval(3600))
        return "\(first) \(slow.full == nil) \(fast.full == nil) \(guess) \(share.guess(9000, noon) ?? 0) \(share.guess(100_000, noon) == nil)"
    }
}

func percent(_ value: Int) -> String { L("\(value)%", "%\(value)") }

struct Alarm: Codable, Equatable {
    var told: [String: Int] = [:]

    mutating func news(_ lefts: [Left], at date: Date = Date()) -> [String] {
        var news: [String] = []
        for left in lefts {
            for (key, title, window) in [("5", L("5 hour", "5 saatlik"), left.five), ("7", L("weekly", "haftalık"), left.week)] {
                guard let window else { continue }
                let now = window.now(date)
                let level = now <= 5 ? 2 : now <= 20 ? 1 : 0
                let old = told[left.name + key] ?? 0
                if level > old {
                    told[left.name + key] = level
                    let time = window.reset.flatMap { $0 > date ? L(" It renews: \(Left.clock($0, now: date))", " Yenilenme: \(Left.clock($0, now: date))") : nil } ?? ""
                    news.append(L("\(left.name): \(percent(now)) of the \(title) limit is left.", "\(left.name): \(title) limitinden \(percent(now)) kaldı.") + time)
                } else if old > 0, now >= 50 {
                    told[left.name + key] = nil
                    news.append(L("\(left.name): the \(title) limit is back, \(percent(now)).", "\(left.name): \(title) limitin yenilendi, \(percent(now))."))
                }
            }
        }
        return news
    }
}

extension Left {
    init?(usage text: String, now: Date = Date()) {
        func find(_ name: String) -> Window? {
            guard let row = text.range(of: name + "[^\\n]*", options: [.regularExpression, .caseInsensitive]),
                  let number = text[row].range(of: "\\d+(\\.\\d+)?\\s?%", options: .regularExpression),
                  let used = Double(text[row][number].filter { $0.isNumber || $0 == "." }) else { return nil }
            return Window(left: max(0, min(100, 100 - Int(used.rounded()))), reset: Self.reset(String(text[row]), now: now))
        }
        guard let session = find("Current session") else { return nil }
        self.init(name: "Claude", five: session, week: find("Current week"))
    }

    static func reset(_ text: String, now: Date) -> Date? {
        guard let match = text.range(of: "resets .*", options: [.regularExpression, .caseInsensitive]) else { return nil }
        var rest = String(text[match].dropFirst(7))
        var calendar = Calendar(identifier: .gregorian)
        if let zone = rest.range(of: "\\([^)]+\\)", options: .regularExpression) {
            guard let known = TimeZone(identifier: String(rest[zone].dropFirst().dropLast())) else { return nil }
            calendar.timeZone = known
            rest.removeSubrange(zone)
        }
        rest = rest.trimmingCharacters(in: .whitespaces)
        let form = DateFormatter()
        form.locale = Locale(identifier: "en_US_POSIX")
        form.calendar = calendar
        form.timeZone = calendar.timeZone
        let year = calendar.component(.year, from: now)
        for hour in ["ha", "h:mma"] {
            form.dateFormat = "MMM d, yyyy 'at' " + hour
            if let date = form.date(from: rest) { return date }
            form.dateFormat = "yyyy MMM d 'at' " + hour
            if let date = form.date(from: "\(year) " + rest) { return date > now.addingTimeInterval(-86400) ? date : calendar.date(byAdding: .year, value: 1, to: date) }
            form.dateFormat = "yyyy-M-d " + hour
            let day = calendar.dateComponents([.year, .month, .day], from: now)
            if let date = form.date(from: "\(day.year!)-\(day.month!)-\(day.day!) " + rest) { return date > now ? date : calendar.date(byAdding: .day, value: 1, to: date) }
        }
        return nil
    }

    init?(codex limits: JSON, at time: Date) {
        self.init(name: "Codex")
        for name in ["primary", "secondary"] {
            guard let row = limits[name] as? JSON, let used = (row["used_percent"] as? NSNumber)?.doubleValue else { continue }
            let reset = (row["resets_at"] as? NSNumber).map { Date(timeIntervalSince1970: $0.doubleValue) }
                ?? (row["resets_in_seconds"] as? NSNumber).map { time.addingTimeInterval($0.doubleValue) }
            let window = Window(left: max(0, min(100, 100 - Int(used.rounded(.up)))), reset: reset)
            if (row["window_minutes"] as? NSNumber)?.intValue ?? 0 > 1440 { week = window } else { five = window }
        }
        if five == nil, week == nil { return nil }
    }
}

enum Quota {
    static let flag = "--watch-antigravity-quota"
    static let id = "kavra-quota"
    private static let path = "/exa.language_server_pb.LanguageServerService/RetrieveUserQuotaSummary"

    struct Report: Codable {
        var date: Date
        var lefts: [Left]
        var trouble: String?
    }

    static func read(_ data: Data) -> [Left] {
        guard let root = try? JSONSerialization.jsonObject(with: data) else { return [] }
        var found: [String: Left] = [:]
        func visit(_ value: Any) {
            if let list = value as? [Any] { return list.forEach(visit) }
            guard let row = value as? JSON else { return }
            if let id = (row["bucketId"] ?? row["bucket_id"]) as? String, row["disabled"] as? Bool != true, let share = share(row) {
                let gemini = id.hasPrefix("gemini")
                let name = gemini ? "Gemini" : "Claude, GPT"
                var left = found[name] ?? Left(name: name)
                let window = Left.Window(left: Int((share * 100).rounded(.down)), reset: ((row["resetTime"] ?? row["reset_time"]) as? String).flatMap(time))
                if id.hasSuffix("5h") { left.five = window } else if id.hasSuffix("weekly") { left.week = window }
                found[name] = left
            }
            row.values.forEach(visit)
        }
        visit(root)
        return found.values.filter { $0.five != nil || $0.week != nil }.sorted { $0.name > $1.name }
    }

    private static func share(_ row: JSON) -> Double? {
        let inner = row["remaining"] as? JSON
        let raw = row["remainingFraction"] ?? inner?["remainingFraction"] ?? (inner?["case"] as? String == "remainingFraction" ? inner?["value"] : nil)
        guard let share = (raw as? NSNumber)?.doubleValue, (0...1).contains(share) else { return nil }
        return share
    }

    private static func time(_ text: String) -> Date? {
        let parser = ISO8601DateFormatter()
        if let date = parser.date(from: text) { return date }
        parser.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        return parser.date(from: text)
    }

    static func watch(to file: URL) {
        setvbuf(stdout, nil, _IONBF, 0)
        let given = ProcessInfo.processInfo.environment
        let place = (given["ANTIGRAVITY_LS_ADDRESS"] ?? "").replacingOccurrences(of: "http://", with: "")
        guard place.range(of: "^(127\\.0\\.0\\.1|localhost|\\[::1\\]):[0-9]{2,5}$", options: .regularExpression) != nil, let url = URL(string: "http://" + place + path) else {
            save(Report(date: Date(), lefts: [], trouble: "no address"), file)
            return print("Antigravity gave no local address")
        }
        let session = URLSession(configuration: .ephemeral)
        while getppid() != 1 {
            var request = URLRequest(url: url, timeoutInterval: 15)
            request.httpMethod = "POST"
            request.setValue("application/json", forHTTPHeaderField: "Content-Type")
            request.setValue("1", forHTTPHeaderField: "Connect-Protocol-Version")
            if let token = given["ANTIGRAVITY_CSRF_TOKEN"] { request.setValue(token, forHTTPHeaderField: "x-codeium-csrf-token") }
            request.httpBody = Data("{}".utf8)
            let done = DispatchSemaphore(value: 0)
            var report = Report(date: Date(), lefts: [], trouble: "no answer")
            session.dataTask(with: request) { data, response, _ in
                let code = (response as? HTTPURLResponse)?.statusCode ?? 0
                let lefts = code == 200 ? read(data ?? Data()) : []
                report = Report(date: Date(), lefts: lefts, trouble: lefts.isEmpty ? "answer \(code)" : nil)
                done.signal()
            }.resume()
            done.wait()
            if report.trouble == nil || load(file)?.lefts.isEmpty != false { save(report, file) }
            print(report.trouble ?? "ok")
            Thread.sleep(forTimeInterval: 60)
        }
    }

    static func load(_ file: URL) -> Report? {
        (try? Data(contentsOf: file)).flatMap { try? JSONDecoder().decode(Report.self, from: $0) }
    }

    private static func save(_ report: Report, _ file: URL) {
        try? FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        try? JSONEncoder().encode(report).write(to: file, options: .atomic)
    }

    static func switched(_ old: Data?, on: Bool) -> Data? {
        var root: JSON = [:]
        if let old, !old.isEmpty {
            guard let found = (try? JSONSerialization.jsonObject(with: old)) as? JSON else { return nil }
            root = found
        }
        guard root["sidecars"] == nil || root["sidecars"] is JSON else { return nil }
        var sidecars = root["sidecars"] as? JSON ?? [:]
        sidecars[id] = on ? ["enabled": true] as JSON : nil
        root["sidecars"] = sidecars.isEmpty ? nil : sidecars
        return try? JSONSerialization.data(withJSONObject: root, options: [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes])
    }

    static func connect(_ on: Bool, home: URL, binary: String, backup: URL) -> Bool {
        let files = FileManager.default
        guard files.fileExists(atPath: home.appendingPathComponent(".gemini/antigravity").path) else { return false }
        let config = home.appendingPathComponent(".gemini/config")
        let list = config.appendingPathComponent("config.json")
        let desk = config.appendingPathComponent("sidecars/" + id)
        if (try? files.destinationOfSymbolicLink(atPath: list.path)) != nil { return false }
        let old = try? Data(contentsOf: list)
        if old == nil, files.fileExists(atPath: list.path) { return false }
        guard let next = switched(old, on: on) else { return false }
        if let old, !files.fileExists(atPath: backup.path) {
            try? files.createDirectory(at: backup.deletingLastPathComponent(), withIntermediateDirectories: true)
            guard (try? old.write(to: backup)) != nil else { return false }
        }
        if on {
            let card: JSON = ["command": binary, "args": [flag], "restart_policy": "on-failure", "display_name": "Kavra quota",
                              "description": "Shows the remaining Antigravity quota in the Kavra notch. It reads only the percentages."]
            guard let data = try? JSONSerialization.data(withJSONObject: card, options: [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes]),
                  (try? files.createDirectory(at: desk, withIntermediateDirectories: true)) != nil,
                  (try? data.write(to: desk.appendingPathComponent("sidecar.json"), options: .atomic)) != nil else { return false }
        }
        if !on, old == nil { return true }
        guard (try? next.write(to: list, options: .atomic)) != nil else { return false }
        if !on { try? files.removeItem(at: desk) }
        return true
    }
}
