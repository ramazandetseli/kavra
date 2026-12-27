import CoreServices
import Foundation

/// The AI tools that came later: where each keeps its numbers, and how to read them. The same as windows/core/src/agents.rs.
/// Every file is read only after it has changed, and only what is new in it where the file allows that.
enum Agents {
    static let lines: [(Tool, String)] = [
        (.qwen, ".qwen/projects"), (.kimi, ".kimi/sessions"), (.kimi, ".kimi-code/sessions"), (.openclaw, ".openclaw/agents"), (.pi, ".pi/agent/sessions"),
    ]
    /// Extensions that keep a folder for each task, in every editor that is made from VS Code.
    static let tasks: [(Tool, String)] = [(.kilo, "kilocode.kilo-code"), (.cline, "saoudrizwan.claude-dev"), (.roo, "rooveterinaryinc.roo-cline")]
    static let editors = ["Code", "Code - Insiders", "VSCodium", "Cursor", "Windsurf", "Antigravity", "Antigravity IDE", "Trae"]
    static let shelf = "Library/Application Support/"

    /// AI tools that write no tokens on this Mac: their name, and their folder in the home folder.
    static let silent: [(String, String)] = [
        ("Windsurf", ".codeium/windsurf"), ("Trae", ".trae"), ("Kiro", ".kiro"), ("Zed", ""), ("Warp", ".warp"), ("Amp", ".local/share/amp"), ("Continue", ".continue"), ("Augment", ".augment"), ("Junie", ".junie"),
        ("Grok", ".grok"), ("Crush", ".local/share/crush"), ("Aider", ".aider"), ("ChatGPT", ""), ("Perplexity", ""), ("Jan", ""), ("GPT4All", ""), ("Msty", ""), ("Cherry Studio", ""), ("DeepSeek", ""),
    ]

    static func installed(_ name: String, home: URL) -> Bool {
        ["/Applications/", home.path + "/Applications/"].contains { FileManager.default.fileExists(atPath: $0 + name + ".app") }
    }

    /// Everything whose change can mean new tokens.
    static func places(_ home: URL) -> [String] {
        ([".claude/projects", ".codex/sessions", ".gemini", ".copilot/session-state", ".local/share/opencode", ".local/share/kilo", ".local/share/goose", ".factory/sessions", ".hermes", ".lmstudio/server-logs", ".cline/data/sessions",
          LogReader.claudeApp, shelf + "Ollama", shelf + "goose", shelf + "Block/goose", shelf + "Kavra/cursor.jsonl"] + lines.map(\.1) + editors.map { shelf + $0 + "/User/globalStorage" })
            .map { home.appendingPathComponent($0).path }
    }

    /// For the check: the tokens of each tool in a home folder made for it.
    static func trial(_ home: String) -> String {
        let reader = LogReader(home: URL(fileURLWithPath: home), ignored: "")
        _ = reader.read()
        let shot = reader.read()
        let numbers = Tool.allCases.compactMap { tool in shot.today[tool].map { "\(tool.rawValue) \($0.fresh)" } }
        let work = shot.sessions.map { "\($0.tool.rawValue):\($0.prompt)" }.sorted()
        return numbers.joined(separator: ", ") + " | " + Forecast.trial + " | " + Clips.trial + " | " + Lid.trial + " | " + work.joined(separator: ", ")
    }
}

/// Hears from macOS that something was written in these folders, so nobody has to look every few seconds.
final class Watcher {
    private let heard: () -> Void
    private var stream: FSEventStreamRef?

    init(_ folders: [String], on queue: DispatchQueue, _ heard: @escaping () -> Void) {
        self.heard = heard
        var context = FSEventStreamContext(version: 0, info: Unmanaged.passUnretained(self).toOpaque(), retain: nil, release: nil, copyDescription: nil)
        let call: FSEventStreamCallback = { _, info, _, _, _, _ in
            guard let info else { return }
            Unmanaged<Watcher>.fromOpaque(info).takeUnretainedValue().heard()
        }
        stream = FSEventStreamCreate(nil, call, &context, folders as CFArray, FSEventStreamEventId(kFSEventStreamEventIdSinceNow), 0.8, FSEventStreamCreateFlags(kFSEventStreamCreateFlagNone))
        guard let stream else { return }
        FSEventStreamSetDispatchQueue(stream, queue)
        FSEventStreamStart(stream)
    }

    deinit {
        guard let stream else { return }
        FSEventStreamStop(stream)
        FSEventStreamInvalidate(stream)
        FSEventStreamRelease(stream)
    }
}

extension LogReader {
    func agents(since oldest: Date, now: Date) {
        for (tool, path) in Agents.lines {
            for file in logs(in: home.appendingPathComponent(path), since: oldest) where file.url.pathExtension == "jsonl" { scan(file.url, tool: tool, modified: file.modified) }
        }
        let files = FileManager.default
        func inside(_ folder: URL) -> [URL] { (try? files.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil)) ?? [] }
        if now.timeIntervalSince(shelves.date) > 300 {
            shelves = (Agents.editors.flatMap { editor in
                Agents.tasks.map { ($0.0, home.appendingPathComponent(Agents.shelf + editor + "/User/globalStorage/\($0.1)/tasks")) }
            }.filter { files.fileExists(atPath: $0.1.path) }, now)
        }
        for (tool, folder) in shelves.found {
            for task in inside(folder) { whole(task.appendingPathComponent("ui_messages.json"), since: oldest) { root, url in self.task(tool, url, root as? [JSON] ?? []) } }
        }
        for folder in inside(home.appendingPathComponent(".cline/data/sessions")) {
            let name = folder.lastPathComponent
            whole(folder.appendingPathComponent(name + ".messages.json"), since: oldest) { root, url in self.cline(url, name, (root as? JSON)?["messages"] as? [JSON] ?? []) }
        }
        for file in logs(in: home.appendingPathComponent(".factory/sessions"), since: oldest) where file.url.lastPathComponent.hasSuffix(".settings.json") {
            whole(file.url, since: oldest) { root, url in
                guard let raw = (root as? JSON)?["tokenUsage"] as? JSON else { return }
                let tokens = Tokens(input: self.int(raw["inputTokens"]) + self.int(raw["cacheCreationTokens"]), output: self.int(raw["outputTokens"]) + self.int(raw["thinkingTokens"]), cached: self.int(raw["cacheReadTokens"]))
                let born = (try? files.attributesOfItem(atPath: url.path)[.creationDate]) as? Date
                self.gauge(.droid, url.path, born: born ?? file.modified, now: file.modified, tokens)
            }
        }
        if let (base, _) = book(home.appendingPathComponent(".local/share/kilo/kilo.db"), since: oldest), let found = OpenCode.pages(base, since: oldest, tool: .kilo) {
            for spend in found.spends { record(spend.key, .kilo, spend.date, spend.tokens) }
            for session in found.sessions { sessions["kilo:" + session.id] = session }
        }
        for path in [".local/share/goose/sessions/sessions.db", Agents.shelf + "goose/sessions/sessions.db", Agents.shelf + "Block/goose/data/sessions/sessions.db"] {
            guard let (base, _) = book(home.appendingPathComponent(path), since: oldest) else { continue }
            _ = base.ask("SELECT id, created_timestamp, COALESCE(input_tokens, 0), COALESCE(output_tokens, 0) FROM usage_ledger WHERE created_timestamp >= ? AND COALESCE(cost_source, '') <> 'carried_forward'", Int64(oldest.timeIntervalSince1970)) { row in
                self.record("goose:\(row.number(0))", .goose, Date(timeIntervalSince1970: Double(row.number(1))), Tokens(input: max(0, Int(row.number(2))), output: max(0, Int(row.number(3)))))
            }
        }
        if let (base, changed) = book(home.appendingPathComponent(".hermes/state.db"), since: oldest) {
            // A session can go on for days, so older ones are asked for as well.
            _ = base.ask("SELECT CAST(id AS TEXT), CAST(started_at AS INTEGER), COALESCE(input_tokens, 0), COALESCE(output_tokens, 0), COALESCE(cache_read_tokens, 0), COALESCE(cache_write_tokens, 0) FROM sessions WHERE started_at >= ?", Int64(oldest.timeIntervalSince1970) - 14 * 86_400) { row in
                let part = { (at: Int32) in max(0, Int(row.number(at))) }
                self.gauge(.hermes, "hermes:" + row.text(0), born: Date(timeIntervalSince1970: Double(row.number(1))), now: changed, Tokens(input: part(2) + part(5), output: part(3), cached: part(4)))
            }
        }
        // Ollama's app keeps the words of a chat and no count, so four letters are taken for one token. Tools that use Ollama count for themselves.
        if let (base, _) = book(home.appendingPathComponent(Agents.shelf + "Ollama/db.sqlite"), since: oldest) {
            _ = base.ask("SELECT id, role, LENGTH(content) + LENGTH(thinking), CAST(strftime('%s', created_at) AS INTEGER) FROM messages WHERE CAST(strftime('%s', created_at) AS INTEGER) >= ?", Int64(oldest.timeIntervalSince1970)) { row in
                let tokens = max(0, Int(row.number(2))) / 4
                self.record("ollama:\(row.number(0))", .ollama, Date(timeIntervalSince1970: Double(row.number(3))), row.text(1) == "assistant" ? Tokens(output: tokens) : Tokens(input: tokens))
            }
        }
        for file in inside(home.appendingPathComponent(".lmstudio/server-logs")).flatMap(inside) where file.pathExtension == "log" {
            guard let changed = (try? files.attributesOfItem(atPath: file.path)[.modificationDate]) as? Date, changed >= oldest else { continue }
            answers(file, changed)
        }
    }

    /// A small JSON file that is written anew each time. It is read when it has changed.
    private func whole(_ url: URL, since: Date, _ take: (Any, URL) -> Void) {
        guard let about = try? FileManager.default.attributesOfItem(atPath: url.path), let changed = about[.modificationDate] as? Date, changed >= since,
              opened[url.path] != changed, (about[.size] as? NSNumber)?.intValue ?? 0 < 48 << 20,
              // Half written: the next look finds it whole.
              let data = try? Data(contentsOf: url), let root = try? JSONSerialization.jsonObject(with: data) else { return }
        opened[url.path] = changed
        take(root, url)
    }

    private func book(_ url: URL, since: Date) -> (Base, Date)? {
        let changed = ["", "-wal"].compactMap { (try? FileManager.default.attributesOfItem(atPath: url.path + $0)[.modificationDate]) as? Date }.max()
        guard let changed, changed >= since, opened[url.path] != changed, let base = Base(url) else { return nil }
        opened[url.path] = changed
        return (base, changed)
    }

    /// For tools that keep only a sum for the whole session. What was there at the first look belongs to the day the session began, everything after it to the day it is seen.
    private func gauge(_ tool: Tool, _ key: String, born: Date, now: Date, _ sum: Tokens) {
        let old = sums.updateValue(sum, forKey: key)
        let more = old.map { Tokens(input: max(0, sum.input - $0.input), output: max(0, sum.output - $0.output), cached: max(0, sum.cached - $0.cached)) } ?? sum
        if more != Tokens() { record("\(tool.rawValue):\(key):\(sum.fresh):\(sum.cached)", tool, old == nil ? born : now, more) }
    }

    private func moment(_ value: Any?) -> Date { Date(timeIntervalSince1970: ((value as? NSNumber)?.doubleValue ?? 0) / 1000) }

    /// The task files of Kilo Code, Cline and Roo Code.
    private func task(_ tool: Tool, _ url: URL, _ rows: [JSON]) {
        var session = Session(tool: tool, id: url.deletingLastPathComponent().lastPathComponent)
        for (place, row) in rows.enumerated() {
            let time = moment(row["ts"]), text = row["text"] as? String ?? ""
            session.date = max(session.date, time)
            switch (row["say"] ?? row["ask"]) as? String {
            case "api_req_started":
                session.done = false
                guard let raw = (try? JSONSerialization.jsonObject(with: Data(text.utf8))) as? JSON else { continue }
                let cached = int(raw["cacheReads"])
                // Kilo and Roo count what comes from the cache as input too, Cline does not.
                let input = tool == .cline ? int(raw["tokensIn"]) + int(raw["cacheWrites"]) : max(0, int(raw["tokensIn"]) - cached)
                let tokens = Tokens(input: input, output: int(raw["tokensOut"]), cached: cached)
                if tokens != Tokens() { record("task:\(url.path):\(Int(time.timeIntervalSince1970)):\(place)", tool, time, tokens) }
            case "text" where place == 0: session.begin(text, at: time)
            case "user_feedback": session.begin(text, at: time)
            case "completion_result": session.done = true
            default: break
            }
        }
        sessions[url.path] = session
    }

    private func cline(_ url: URL, _ id: String, _ rows: [JSON]) {
        var session = Session(tool: .cline, id: id)
        for (place, row) in rows.enumerated() {
            let time = moment(row["ts"])
            session.date = max(session.date, time)
            if row["role"] as? String == "user" {
                let text = plainText(row["content"])
                if !text.isEmpty { session.begin(text, at: time) }
            }
            guard let raw = row["metrics"] as? JSON else { continue }
            let cached = int(raw["cacheReadTokens"])
            record("cline:\(id):\(place)", .cline, time, Tokens(input: max(0, int(raw["inputTokens"]) - cached), output: int(raw["outputTokens"]), cached: cached))
        }
        sessions[url.path] = session
    }

    /// One line of Qwen, Kimi, OpenClaw or Pi.
    func line(_ row: JSON, url: URL, tool: Tool, cursor: inout Cursor) {
        let kind = row["type"] as? String ?? "", message = row["message"] as? JSON ?? [:]
        var time = date(row["timestamp"])
        cursor.count += 1
        var key = "\(tool.rawValue):\(url.path):\(cursor.count)"
        var spent = Tokens()
        switch tool {
        case .qwen:
            if kind == "assistant", let raw = row["usageMetadata"] as? JSON {
                let all = int(raw["promptTokenCount"]), cached = int(raw["cachedContentTokenCount"])
                let said = int(raw["candidatesTokenCount"]), thought = int(raw["thoughtsTokenCount"]), total = int(raw["totalTokenCount"])
                // Some providers count the thoughts inside the answer already. Their total shows it.
                let within = total == all + said || (total == 0 && said > 0)
                spent = Tokens(input: max(0, all - cached), output: within ? said : said + thought, cached: cached)
            }
        case .kimi:
            if kind == "usage.record", row["usageScope"] as? String == "turn", let raw = row["usage"] as? JSON {
                time = moment(row["time"])
                spent = Tokens(input: int(raw["inputOther"]) + int(raw["inputCacheCreation"]), output: int(raw["output"]), cached: int(raw["inputCacheRead"]))
            } else if message["type"] as? String == "StatusUpdate", let load = message["payload"] as? JSON, let raw = load["token_usage"] as? JSON {
                time = Date(timeIntervalSince1970: (row["timestamp"] as? NSNumber)?.doubleValue ?? 0)
                if let id = load["message_id"] as? String { key = "kimi:" + id }
                spent = Tokens(input: int(raw["input_other"]) + int(raw["input_cache_creation"]), output: int(raw["output"]), cached: int(raw["input_cache_read"]))
            }
        default:
            if kind == "message", message["role"] as? String == "assistant", let raw = message["usage"] as? JSON {
                if time == .distantPast { time = moment(message["timestamp"]) }
                if let id = row["id"] as? String { key = "\(tool.rawValue):\(url.deletingPathExtension().lastPathComponent):\(id)" }
                spent = Tokens(input: int(raw["input"]) + int(raw["cacheWrite"]), output: int(raw["output"]), cached: int(raw["cacheRead"]))
            }
        }
        if time.timeIntervalSince1970 <= 0 { time = cursor.modified }
        if spent != Tokens() { record(key, tool, time, spent) }

        let name = tool == .kimi ? url.deletingLastPathComponent().lastPathComponent : url.deletingPathExtension().lastPathComponent
        var session = sessions[url.path] ?? Session(tool: tool, id: name)
        defer { sessions[url.path] = session }
        if session.cwd.isEmpty { session.cwd = row["cwd"] as? String ?? "" }
        if tool != .kimi, kind == "user" || message["role"] as? String == "user" {
            let text = plainText(message["parts"] ?? message["content"])
            if !text.isEmpty { session.begin(text, at: time) }
        } else if spent != Tokens() {
            session.date = max(session.date, time)
        }
    }

    /// Finds each "usage": { … } in the new part of a log of LM Studio. Nothing else of the log is kept.
    private func answers(_ url: URL, _ changed: Date) {
        var cursor = cursors[url.path] ?? Cursor()
        guard cursor.modified != changed, let handle = try? FileHandle(forReadingFrom: url) else { return }
        defer {
            try? handle.close()
            cursors[url.path] = cursor
        }
        let size = (try? handle.seekToEnd()) ?? 0
        if size < cursor.offset { cursor = Cursor() }
        cursor.modified = changed
        try? handle.seek(toOffset: cursor.offset)
        let word = Data("\"usage\"".utf8), blank = Data(" :\r\n\t".utf8)
        while let chunk = try? handle.read(upToCount: 1 << 18), !chunk.isEmpty {
            cursor.offset += UInt64(chunk.count)
            let text = cursor.rest + chunk
            var from = text.startIndex, open: Data.Index?
            while let found = text.range(of: word, in: from..<text.endIndex) {
                from = found.upperBound
                guard let start = text[from...].firstIndex(where: { !blank.contains($0) }) else {
                    open = found.lowerBound
                    break
                }
                guard text[start] == UInt8(ascii: "{") else { continue }
                guard let end = Self.close(text, from: start) else {
                    if text.endIndex - start < 4096 { open = found.lowerBound }
                    break
                }
                cursor.count += 1
                guard let raw = (try? JSONSerialization.jsonObject(with: Data(text[start...end]))) as? JSON else { continue }
                let tokens = Tokens(input: max(int(raw["prompt_tokens"]), int(raw["input_tokens"])), output: max(int(raw["completion_tokens"]), int(raw["output_tokens"])))
                if tokens != Tokens() { record("lmstudio:\(url.path):\(cursor.count)", .lmstudio, changed, tokens) }
            }
            // Only what may still be the beginning of one stays for the next look.
            cursor.rest = Data(text[(open ?? max(from, text.endIndex - min(16, text.count)))...])
        }
    }

    /// The brace that closes this one. The numbers of an answer hold no text with braces in it.
    private static func close(_ text: Data, from: Data.Index) -> Data.Index? {
        var depth = 0
        for at in from..<min(text.endIndex, from + 4096) {
            if text[at] == UInt8(ascii: "{") { depth += 1 }
            if text[at] == UInt8(ascii: "}") {
                depth -= 1
                if depth == 0 { return at }
            }
        }
        return nil
    }
}
