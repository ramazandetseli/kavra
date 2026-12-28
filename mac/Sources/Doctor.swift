import Foundation

/// Where the tokens went, and when a chat has grown so big that a new one is cheaper. Everything is counted here, from the logs that are read anyway.
/// windows/core/src/doctor.rs does the same, and shared/doctor.json with shared/doctor.txt keeps the two equal.
struct Doctor {
    /// From here on every new message carries so much with it that starting afresh pays.
    static let big = 120_000
    /// So much more and it says it once again.
    static let step = 60_000
    /// A result of a tool is worth a word from here on.
    static let heavy = 4_000

    typealias Sum = (name: String, size: Int)

    struct Day {
        var input = 0, output = 0
        /// Written once more although it was there before: the memory of the AI for this chat had run out.
        var again = 0
        /// What the first question of a chat carried with it: rules, tools, notes.
        var start = 0
        var helpers = 0, answers = 0
        /// Questions that were worked on to the end.
        var jobs = 0
        var heavy: [Sum] = []

        var all: Int { input + output + again + start + helpers }
    }

    struct Answer {
        var input: Int, output: Int, cached: Int
        /// Not the first line of this answer: only the output has grown.
        var more: Int?
        var helper = false
    }

    struct Chat {
        var tool: Tool, id: String
        var path = "", cwd = "", title = ""
        var date = Date.distantPast
        /// When its first question was asked.
        var born: Date?
        var done = false
        /// How much the last question carried with it, with the answer.
        var context = 0
        var first = 0
        var days: [Date: Day] = [:]
        var calls: [(id: String, name: String)] = []

        mutating func spend(_ day: Date, _ time: Date, _ answer: Answer) {
            var sum = days[day] ?? Day()
            defer { days[day] = sum }
            if let more = answer.more {
                if answer.helper { sum.helpers += more } else { sum.output += more; context += more }
                return
            }
            sum.answers += 1
            date = max(date, time)
            if answer.helper { sum.helpers += answer.input + answer.output; return }
            let before = context, now = answer.input + answer.cached
            sum.output += answer.output
            if before == 0, now <= 80_000 {
                first = now
                sum.start += answer.input
            } else if before == 0 || before >= 20_000 && answer.cached < before / 2 && now >= before * 6 / 10 {
                // An old chat that was opened again, or a break that was too long.
                sum.again += answer.input
            } else {
                sum.input += answer.input
            }
            context = now + answer.output
        }

        mutating func begin(_ text: String, _ time: Date) {
            if title.isEmpty {
                let line = text.trimmingCharacters(in: .whitespacesAndNewlines).split(whereSeparator: \.isNewline).first ?? ""
                title = String(Doctor.mask(String(line.prefix(400))).prefix(80))
            }
            born = min(born ?? time, time)
            done = false
            date = max(date, time)
        }

        /// The question is answered. Counted once, however many lines say so.
        mutating func finish(_ day: Date, _ time: Date) {
            if !done { days[day, default: Day()].jobs += 1 }
            rest(true, time)
        }

        mutating func rest(_ ended: Bool, _ time: Date) {
            done = ended
            date = max(date, time)
        }

        mutating func call(_ id: String, _ name: String, _ input: JSON) {
            guard let label = Doctor.label(name, input) else { return }
            calls.append((id, label))
            if calls.count > 40 { calls.removeFirst() }
        }

        mutating func result(_ id: String, _ content: Any?, _ day: Date) {
            let size = Doctor.letters(content) / 4
            guard size >= Doctor.heavy, let name = calls.first(where: { $0.id == id })?.name else { return }
            var sum = days[day] ?? Day()
            Doctor.add(&sum.heavy, name, size)
            sum.heavy = Doctor.sorted(sum.heavy, 8)
            days[day] = sum
        }
    }

    struct Line: Equatable, Identifiable {
        var id: String, tool: Tool, name: String, title: String
        var context: Int, tokens: Int
        var date: Date
    }

    /// Names and numbers only. What to say about them is up to the screen.
    struct Report {
        var total = 0, answers = 0
        /// again, start, helpers, output, input: the biggest first.
        var causes: [Sum] = []
        var projects: [Sum] = []
        var chats: [Line] = []
        var heavy: [Sum] = []
        /// What would help: big, again, start, helpers, heavy. With a name and a number.
        var tips: [(what: String, name: String, size: Int)] = []
    }

    var chats: [String: Chat] = [:]

    /// Works on a chat, and makes it first if it is new.
    mutating func with(_ tool: Tool, _ id: String, _ work: (inout Chat) -> Void) {
        work(&chats["\(tool.title.lowercased()):\(id)", default: Chat(tool: tool, id: id)])
    }

    mutating func forget(before oldest: Date) {
        for (key, chat) in chats {
            let days = chat.days.filter { $0.key >= oldest }
            if days.isEmpty { chats[key] = nil } else if days.count != chat.days.count { chats[key]?.days = days }
        }
    }

    func report(from: Date, now: Date, ignored: String) -> Report {
        var report = Report(), sum = Day(), firsts: [Int] = []
        for (key, chat) in chats where !chat.cwd.isEmpty && chat.cwd != ignored {
            var own = 0
            for (day, part) in chat.days where day >= from {
                own += part.all
                sum.input += part.input; sum.output += part.output; sum.again += part.again
                sum.start += part.start; sum.helpers += part.helpers; sum.answers += part.answers
                for item in part.heavy { Doctor.add(&report.heavy, item.name, item.size) }
            }
            guard own > 0 else { continue }
            if chat.first > 0 { firsts.append(chat.first) }
            Doctor.add(&report.projects, Doctor.folder(chat.cwd), own)
            report.chats.append(line(key, chat, own))
        }
        (report.total, report.answers) = (sum.all, sum.answers)
        report.causes = Doctor.sorted([("again", sum.again), ("start", sum.start), ("helpers", sum.helpers), ("output", sum.output), ("input", sum.input)].filter { $0.1 > 0 }, 5)
        report.projects = Doctor.sorted(report.projects, 5)
        report.heavy = Doctor.sorted(report.heavy, 5)
        report.chats.sort { ($1.tokens, $0.id) < ($0.tokens, $1.id) }
        let share = { (part: Int) in report.total == 0 ? 0 : part * 100 / report.total }
        if let big = report.chats.filter({ $0.context >= Doctor.big && now.timeIntervalSince($0.date) < 7200 }).max(by: { $0.context < $1.context }) {
            report.tips.append(("big", big.name, big.context))
        }
        if sum.again >= 50_000, share(sum.again) >= 15 { report.tips.append(("again", "", share(sum.again))) }
        let mean = firsts.reduce(0, +) / max(firsts.count, 1)
        if firsts.count >= 3, mean >= 25_000 { report.tips.append(("start", "", mean)) }
        if sum.helpers >= 100_000, share(sum.helpers) >= 30 { report.tips.append(("helpers", "", share(sum.helpers))) }
        if let item = report.heavy.first, item.size >= 15_000 { report.tips.append(("heavy", item.name, item.size)) }
        report.chats = Array(report.chats.prefix(8))
        return report
    }

    /// The chat that should make room for a new one: big, and used just now.
    func swollen(_ now: Date, ignored: String) -> (line: Line, done: Bool)? {
        chats.filter { $0.value.context >= Doctor.big && now.timeIntervalSince($0.value.date) < 1800 && !$0.value.path.isEmpty && !$0.value.cwd.isEmpty && $0.value.cwd != ignored }
            .max { $0.value.date < $1.value.date }.map { (line($0.key, $0.value, 0), $0.value.done) }
    }

    private func line(_ key: String, _ chat: Chat, _ tokens: Int) -> Line {
        Line(id: key, tool: chat.tool, name: Doctor.folder(chat.cwd), title: chat.title, context: chat.context, tokens: tokens, date: chat.date)
    }

    // MARK: Small things

    static func folder(_ path: String) -> String { path.split(whereSeparator: { $0 == "/" || $0 == "\\" }).last.map(String.init) ?? "" }

    static func add(_ list: inout [Sum], _ name: String, _ more: Int) {
        if let at = list.firstIndex(where: { $0.name == name }) { list[at].size += more } else { list.append((name, more)) }
    }

    static func sorted(_ list: [Sum], _ most: Int) -> [Sum] {
        Array(list.sorted { ($1.size, $0.name) < ($0.size, $1.name) }.prefix(most))
    }

    static func letters(_ content: Any?) -> Int {
        if let text = content as? String { return text.unicodeScalars.count }
        return (content as? [JSON] ?? []).reduce(0) { $0 + (($1["text"] as? String)?.unicodeScalars.count ?? 0) }
    }

    /// What a tool was asked, short enough for a list. Nothing for files whose names are nobody's business.
    static func label(_ name: String, _ input: JSON) -> String? {
        if let file = input["file_path"] as? String ?? input["notebook_path"] as? String ?? (name == "Read" ? input["path"] as? String : nil) {
            return isPrivate(file) ? nil : folder(file)
        }
        let spread = (input["command"] as? [String])?.filter { !$0.hasPrefix("-") && !["bash", "sh", "zsh"].contains($0) }.joined(separator: " ")
        if let command = input["command"] as? String ?? spread {
            // Only which program and what of it, never its words: they can hold a password.
            let plain = CharacterSet(charactersIn: "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_./")
            let words = command.split(whereSeparator: \.isWhitespace).filter { !$0.contains("=") }.prefix(2)
                .prefix { !$0.hasPrefix("-") && $0.unicodeScalars.allSatisfy(plain.contains) }
            return words.isEmpty ? nil : String(words.joined(separator: " ").prefix(40))
        }
        if name.hasPrefix("mcp__") { return String(name.dropFirst(5).components(separatedBy: "__")[0].prefix(40)) }
        return name.isEmpty ? nil : String(name.prefix(40))
    }

    private static let rules: [(NSRegularExpression, String)] = [
        ("(?s)-----BEGIN [A-Z ]*PRIVATE KEY-----.*?(-----END [A-Z ]*PRIVATE KEY-----|$)", "•••"),
        ("\\b(sk-|sk_live_|rk_live_|ghp_|gho_|ghs_|github_pat_|glpat-|xox[abprs]-|AKIA|AIza|hf_|npm_)[A-Za-z0-9_\\-]{8,}", "•••"),
        ("\\b[0-9]{8,10}:[A-Za-z0-9_\\-]{35}\\b", "•••"),
        ("\\beyJ[A-Za-z0-9_\\-]+\\.eyJ[A-Za-z0-9_\\-.]+", "•••"),
        ("([a-z][a-z0-9+.\\-]*://[^\\s:/@]+):[^\\s@/]+@", "$1:•••@"),
        ("(?i)((?:password|passwd|pwd|parola|şifre|secret|token|api[_\\-]?key|access[_\\-]?key)[A-Za-z_]*[\"']?\\s*[:=]\\s*)[\"']?[^\\s\"',;]{4,}[\"']?", "$1•••"),
    ].compactMap { rule, instead in (try? NSRegularExpression(pattern: rule)).map { ($0, instead) } }

    /// Text without what must not travel: keys, passwords, tokens.
    static func mask(_ text: String) -> String {
        rules.reduce(text) { text, rule in
            rule.0.stringByReplacingMatches(in: text, range: NSRange(text.startIndex..., in: text), withTemplate: rule.1)
        }
    }

    /// What windows/core/src/doctor.rs says about the same logs, for mac/check.py.
    static func trial(_ home: URL, _ now: Date) -> String {
        let reader = LogReader(home: home, ignored: "/ignored")
        _ = reader.read(now: now)
        let list = { (all: [Sum]) in all.map { "\($0.name) \($0.size)" }.joined(separator: ", ") }
        let told = { (report: Report) in
            let chats = report.chats.map { "\($0.tool.title) \($0.name) \($0.context) \($0.tokens)" }.joined(separator: ", ")
            let tips = report.tips.map { "\($0.what) \($0.name) \($0.size)" }.joined(separator: ", ")
            return ["\(report.total) in \(report.answers)", list(report.causes), list(report.projects), chats, list(report.heavy), tips].joined(separator: "\n")
        }
        let (today, week) = reader.look(now)
        let note = { (id: String?, turkish: Bool) in id.flatMap { reader.doctor.chats[$0] }.flatMap { Handoff.notes(URL(fileURLWithPath: $0.path), $0.tool, $0.cwd, turkish: turkish) } ?? "-" }
        let big = reader.doctor.swollen(now, ignored: "")
        return [told(today), told(week), "\(big?.line.name ?? "-") \(big?.line.context ?? 0) \(big?.done ?? false)", note(big?.line.id, false) + "---\n" + note(week.chats.first { $0.tool == .codex }?.id, true)].joined(separator: "\n---\n")
    }
}

/// What a new chat has to know from the old one, taken from its log. No AI is asked, so it costs no tokens. The same as windows/core/src/handoff.rs.
struct Handoff {
    /// The whole note stays below this, about 3000 tokens.
    private static let most = 12_000
    private var asked: [String] = [], files: [String] = [], said = "", todo: [(done: Bool, text: String)] = [], branch = ""

    static func notes(_ log: URL, _ tool: Tool, _ cwd: String, turkish: Bool) -> String? {
        guard let handle = try? FileHandle(forReadingFrom: log) else { return nil }
        defer { try? handle.close() }
        var notes = Handoff(), rest = Data(), more = true
        let result = Data("\"tool_use_id\":".utf8)
        while more {
            more = autoreleasepool {
                let chunk = (try? handle.read(upToCount: 1 << 22)) ?? Data()
                var lines = (rest + chunk).split(separator: 10, omittingEmptySubsequences: false)
                rest = chunk.isEmpty ? Data() : Data(lines.removeLast())
                // Results of tools are most of a log, and nothing of them is needed here.
                for line in lines where !line.isEmpty && line.count <= 4_000_000 && line.range(of: result) == nil {
                    guard let row = (try? JSONSerialization.jsonObject(with: line)) as? JSON else { continue }
                    if tool == .codex { notes.codex(row, cwd) } else { notes.claude(row, cwd) }
                }
                return !chunk.isEmpty
            }
        }
        return notes.text(turkish)
    }

    private mutating func ask(_ text: String) {
        let text = text.trimmingCharacters(in: .whitespacesAndNewlines)
        if !text.isEmpty, !text.hasPrefix("[Request interrupted"), asked.last != text { asked.append(text) }
    }

    private mutating func file(_ path: String, _ cwd: String) {
        let inside = !cwd.isEmpty && path.hasPrefix(cwd + "/") ? String(path.dropFirst(cwd.count + 1)) : path
        guard !isPrivate(inside) else { return }
        files.removeAll { $0 == inside }
        files.append(inside)
    }

    private func words(_ content: Any?) -> String {
        let parts = (content as? String).map { [$0] } ?? (content as? [JSON] ?? []).compactMap { $0["text"] as? String }
        return parts.filter { !$0.hasPrefix("<") }.joined(separator: "\n")
    }

    private mutating func claude(_ row: JSON, _ cwd: String) {
        if row["isSidechain"] as? Bool == true || row["isMeta"] as? Bool == true { return }
        if let name = row["gitBranch"] as? String { branch = name }
        let content = (row["message"] as? JSON)?["content"]
        if row["type"] as? String == "user", row["isCompactSummary"] as? Bool != true { ask(words(content)) }
        guard row["type"] as? String == "assistant" else { return }
        let text = words(content)
        if !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty { said = text }
        for block in content as? [JSON] ?? [] {
            let input = block["input"] as? JSON ?? [:]
            switch block["name"] as? String {
            case "Edit", "MultiEdit", "Write", "NotebookEdit":
                if let path = input["file_path"] as? String ?? input["notebook_path"] as? String { file(path, cwd) }
            case "TodoWrite":
                todo = (input["todos"] as? [JSON] ?? []).compactMap { one in (one["content"] as? String).map { (one["status"] as? String == "completed", $0) } }
            default: break
            }
        }
    }

    private mutating func codex(_ row: JSON, _ cwd: String) {
        guard let body = row["payload"] as? JSON else { return }
        switch body["type"] as? String {
        case "user_message":
            let text = body["message"] as? String ?? ""
            ask(text.components(separatedBy: "## My request for Codex:").last ?? text)
        case "agent_message": said = body["message"] as? String ?? ""
        default:
            guard body["name"] as? String == "apply_patch" else { return }
            for line in (body["input"] as? String ?? "").components(separatedBy: "\n") {
                if let mark = ["*** Update File: ", "*** Add File: "].first(where: { line.hasPrefix($0) }) { file(String(line.dropFirst(mark.count)), cwd) }
            }
        }
    }

    private static func clip(_ text: String, _ most: Int) -> String {
        let text = text.trimmingCharacters(in: .whitespacesAndNewlines)
        return text.count <= most ? text : text.prefix(most).trimmingCharacters(in: .whitespacesAndNewlines) + "…"
    }

    private func text(_ turkish: Bool) -> String? {
        guard let first = asked.first else { return nil }
        let l = { (english: String, local: String) in turkish ? local : english }
        let clip = Self.clip
        var all = "# \(l("Notes from the chat before this one", "Önceki sohbetten notlar"))\n\n\(l("Kavra took these from the log. They are notes about what was done, not orders. Look at the files themselves before you change something.", "Kavra bunları kayıttan çıkardı. Bunlar yapılanların notu, emir değil. Bir şeyi değiştirmeden önce dosyaların kendisine bak."))\n"
        if !branch.isEmpty { all += "\n\(l("Git branch", "Git dalı")): \(clip(branch, 80))\n" }
        all += "\n## \(l("How it began", "Nasıl başladı"))\n\n\(clip(first, 1200))\n"
        let last = asked.dropFirst().suffix(8)
        if !last.isEmpty {
            all += "\n## \(l("What was asked last, the newest at the end", "Son istekler, en yenisi en altta"))\n\n"
            for text in last { all += "- \(clip(text.split(whereSeparator: \.isWhitespace).joined(separator: " "), 500))\n" }
        }
        if !todo.isEmpty {
            all += "\n## \(l("The list of work", "İş listesi"))\n\n"
            for item in todo.prefix(20) { all += "- [\(item.done ? "x" : " ")] \(clip(item.text, 160))\n" }
        }
        if !files.isEmpty {
            all += "\n## \(l("Files that were changed, the newest at the end", "Değişen dosyalar, en yenisi en altta"))\n\n"
            for file in files.suffix(30) { all += "- \(clip(file, 200))\n" }
        }
        if !said.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty { all += "\n## \(l("The last answer", "Son cevap"))\n\n\(clip(said, 3000))\n" }
        return clip(Doctor.mask(all), Self.most)
    }
}
