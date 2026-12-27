//! The AI tools that came later: where each keeps its numbers, and how to read them.
//! Every file is read only after it has changed, and only what is new in it where the file allows that.
use crate::logs::{beside, count, modified, seconds, walk, when, words, Mark, Reader};
use crate::{store::Base, Session, Spend, Tokens, Tool};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// Tools that write one line for each answer.
pub const LINES: [(Tool, &str); 5] = [
    (Tool::Qwen, ".qwen/projects"),
    (Tool::Kimi, ".kimi/sessions"),
    (Tool::Kimi, ".kimi-code/sessions"),
    (Tool::OpenClaw, ".openclaw/agents"),
    (Tool::Pi, ".pi/agent/sessions"),
];

/// Extensions that keep a folder for each task, in every editor that is made from VS Code.
const TASKS: [(Tool, &str); 3] = [(Tool::Kilo, "kilocode.kilo-code"), (Tool::Cline, "saoudrizwan.claude-dev"), (Tool::Roo, "rooveterinaryinc.roo-cline")];
const EDITORS: [&str; 8] = ["Code", "Code - Insiders", "VSCodium", "Cursor", "Windsurf", "Antigravity", "Antigravity IDE", "Trae"];

/// AI tools that write no tokens on the computer: their name, and their folder in the home folder.
pub const SILENT: [(&str, &str); 19] = [
    ("Windsurf", ".codeium/windsurf"), ("Trae", ".trae"), ("Kiro", ".kiro"), ("Zed", ""), ("Warp", ".warp"), ("Amp", ".local/share/amp"), ("Continue", ".continue"), ("Augment", ".augment"), ("Junie", ".junie"),
    ("Grok", ".grok"), ("Crush", ".local/share/crush"), ("Aider", ".aider"), ("ChatGPT", ""), ("Perplexity", ""), ("Jan", ""), ("GPT4All", ""), ("Msty", ""), ("Cherry Studio", ""), ("DeepSeek", ""),
];

/// Where programs keep their things, on Windows, on the Mac and elsewhere.
fn shelves(home: &Path) -> [PathBuf; 4] {
    ["AppData/Roaming", "AppData/Local", "Library/Application Support", ".config"].map(|part| home.join(part))
}

/// The folders whose changes mean new tokens.
pub fn places(home: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = LINES.iter().map(|(_, part)| home.join(part)).collect();
    all.extend([".local/share/kilo", ".factory/sessions", ".hermes", ".lmstudio/server-logs", ".cline/data/sessions", ".local/share/goose/sessions"].map(|part| home.join(part)));
    all.extend(tasks(home).into_iter().map(|(_, folder)| folder));
    all.extend(shelves(home).into_iter().flat_map(|shelf| [shelf.join("Ollama"), shelf.join("Block/goose/data/sessions")]));
    all.retain(|place| place.is_dir());
    all
}

fn tasks(home: &Path) -> Vec<(Tool, PathBuf)> {
    let mut all = Vec::new();
    for shelf in shelves(home) {
        for editor in EDITORS {
            let store = shelf.join(editor).join("User/globalStorage");
            if store.is_dir() {
                all.extend(TASKS.iter().map(|(tool, name)| (*tool, store.join(name).join("tasks"))).filter(|(_, folder)| folder.is_dir()));
            }
        }
    }
    all
}

impl Reader {
    pub(crate) fn agents(&mut self, since: i64) {
        for (tool, root) in LINES {
            let mut files = Vec::new();
            walk(&self.home.join(root), since, 0, &mut files);
            for (path, changed) in files.into_iter().filter(|(path, _)| path.extension().is_some_and(|end| end == "jsonl")) {
                self.scan(&path, tool, changed);
            }
        }
        if self.tasks.0.is_none_or(|time| time.elapsed() > Duration::from_secs(300)) {
            self.tasks = (Some(Instant::now()), tasks(&self.home));
        }
        for (tool, folder) in self.tasks.1.clone() {
            for task in folder.read_dir().into_iter().flatten().flatten() {
                let path = task.path().join("ui_messages.json");
                self.whole(&path, since, |reader, root| reader.task(tool, &path, root));
            }
        }
        for folder in self.home.join(".cline/data/sessions").read_dir().into_iter().flatten().flatten() {
            let name = folder.file_name().to_string_lossy().into_owned();
            let path = folder.path().join(format!("{name}.messages.json"));
            self.whole(&path, since, |reader, root| reader.cline(&path, &name, root));
        }
        let mut droids = Vec::new();
        walk(&self.home.join(".factory/sessions"), since, 0, &mut droids);
        for (path, changed) in droids.into_iter().filter(|(path, _)| path.to_string_lossy().ends_with(".settings.json")) {
            self.whole(&path, since, |reader, root| {
                let raw = &root["tokenUsage"];
                let tokens = Tokens { input: count(&raw["inputTokens"]) + count(&raw["cacheCreationTokens"]), output: count(&raw["outputTokens"]) + count(&raw["thinkingTokens"]), cached: count(&raw["cacheReadTokens"]) };
                let born = path.metadata().and_then(|about| about.created()).map_or(seconds(changed), seconds);
                reader.gauge(Tool::Droid, &path.to_string_lossy(), born, seconds(changed), tokens);
            });
        }
        self.kilo(since);
        self.goose(since);
        self.hermes(since);
        self.ollama(since);
        self.lmstudio(since);
    }

    /// A small JSON file that is written anew each time. It is read when it has changed.
    fn whole(&mut self, path: &Path, since: i64, take: impl FnOnce(&mut Reader, &Value)) {
        let Some(changed) = modified(path).filter(|time| seconds(*time) >= since) else { return };
        if self.opened.get(path) == Some(&changed) || path.metadata().map_or(0, |about| about.len()) > 48 << 20 {
            return;
        }
        // Half written: the next look finds it whole.
        let Some(root) = std::fs::read(path).ok().and_then(|data| serde_json::from_slice::<Value>(&data).ok()) else { return };
        self.opened.insert(path.into(), changed);
        take(self, &root);
    }

    fn base(&mut self, path: &Path, since: i64) -> Option<(Base, SystemTime)> {
        let changed = modified(path).max(modified(&beside(path)))?;
        if seconds(changed) < since || self.opened.get(path) == Some(&changed) {
            return None;
        }
        Base::open(path).map(|base| (base, changed))
    }

    /// For tools that keep only a sum for the whole session. What was there at the first look belongs to the day the session began, everything after it to the day it is seen.
    fn gauge(&mut self, tool: Tool, key: &str, born: i64, now: i64, sum: Tokens) {
        let old = self.sums.insert(key.into(), sum);
        let less = |a: u64, b: u64| a.saturating_sub(b);
        let (at, more) = match old {
            None => (born, sum),
            Some(old) => (now, Tokens { input: less(sum.input, old.input), output: less(sum.output, old.output), cached: less(sum.cached, old.cached) }),
        };
        if more != Tokens::default() {
            self.record(format!("{tool:?}:{key}:{}:{}", sum.fresh(), sum.cached), tool, at, more);
        }
    }

    /// The task files of Kilo Code, Cline and Roo Code.
    fn task(&mut self, tool: Tool, path: &Path, root: &Value) {
        let key = path.to_string_lossy().into_owned();
        let id = path.parent().and_then(Path::file_name).unwrap_or_default().to_string_lossy().into_owned();
        let mut session = Session::new(tool, &id);
        for (place, row) in root.as_array().into_iter().flatten().enumerate() {
            let at = (count(&row["ts"]) / 1000) as i64;
            let text = row["text"].as_str().unwrap_or("");
            session.at = session.at.max(at);
            match row["say"].as_str().or(row["ask"].as_str()).unwrap_or("") {
                "api_req_started" => {
                    session.done = false;
                    let Ok(raw) = serde_json::from_str::<Value>(text) else { continue };
                    let (cached, kept) = (count(&raw["cacheReads"]), count(&raw["cacheWrites"]));
                    // Kilo and Roo count what comes from the cache as input too, Cline does not.
                    let input = if tool == Tool::Cline { count(&raw["tokensIn"]) + kept } else { count(&raw["tokensIn"]).saturating_sub(cached) };
                    let tokens = Tokens { input, output: count(&raw["tokensOut"]), cached };
                    if tokens != Tokens::default() {
                        self.record(format!("task:{key}:{at}:{place}"), tool, at, tokens);
                    }
                }
                "text" if place == 0 => session.begin(text, at),
                "user_feedback" => session.begin(text, at),
                "completion_result" => session.done = true,
                _ => {}
            }
        }
        self.sessions.insert(key, session);
    }

    fn cline(&mut self, path: &Path, id: &str, root: &Value) {
        let mut session = Session::new(Tool::Cline, id);
        for (place, row) in root["messages"].as_array().into_iter().flatten().enumerate() {
            let at = (count(&row["ts"]) / 1000) as i64;
            session.at = session.at.max(at);
            if row["role"] == "user" {
                let text = words(&row["content"]);
                if !text.is_empty() {
                    session.begin(&text, at);
                }
            }
            let raw = &row["metrics"];
            if raw.is_object() {
                let cached = count(&raw["cacheReadTokens"]);
                let tokens = Tokens { input: count(&raw["inputTokens"]).saturating_sub(cached), output: count(&raw["outputTokens"]), cached };
                self.record(format!("cline:{id}:{place}"), Tool::Cline, at, tokens);
            }
        }
        self.sessions.insert(path.to_string_lossy().into_owned(), session);
    }

    /// One line of Qwen, Kimi, OpenClaw or Pi.
    pub(crate) fn line(&mut self, row: &Value, path: &Path, tool: Tool, mark: &mut Mark) {
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let folder = path.parent().and_then(Path::file_name).unwrap_or_default().to_string_lossy().into_owned();
        let kind = row["type"].as_str().unwrap_or("");
        let message = &row["message"];
        let mut at = when(&row["timestamp"]);
        mark.count += 1;
        let mut key = format!("{tool:?}:{}:{}", path.display(), mark.count);
        let mut spent = Tokens::default();
        match tool {
            Tool::Qwen => {
                let raw = &row["usageMetadata"];
                if kind == "assistant" && raw.is_object() {
                    let (all, cached) = (count(&raw["promptTokenCount"]), count(&raw["cachedContentTokenCount"]));
                    let (said, thought, total) = (count(&raw["candidatesTokenCount"]), count(&raw["thoughtsTokenCount"]), count(&raw["totalTokenCount"]));
                    // Some providers count the thoughts inside the answer already. Their total shows it.
                    let inside = total == all + said || total == 0 && said > 0;
                    spent = Tokens { input: all.saturating_sub(cached), output: if inside { said } else { said + thought }, cached };
                }
            }
            Tool::Kimi => {
                let (raw, input, read, made) = if kind == "usage.record" && row["usageScope"] == "turn" {
                    at = (count(&row["time"]) / 1000) as i64;
                    (&row["usage"], "inputOther", "inputCacheRead", "inputCacheCreation")
                } else if message["type"] == "StatusUpdate" {
                    at = row["timestamp"].as_f64().unwrap_or(0.0) as i64;
                    if let Some(id) = message["payload"]["message_id"].as_str() {
                        key = format!("kimi:{id}");
                    }
                    (&message["payload"]["token_usage"], "input_other", "input_cache_read", "input_cache_creation")
                } else {
                    (&Value::Null, "", "", "")
                };
                if raw.is_object() {
                    spent = Tokens { input: count(&raw[input]) + count(&raw[made]), output: count(&raw["output"]), cached: count(&raw[read]) };
                }
            }
            _ => {
                let raw = &message["usage"];
                if kind == "message" && message["role"] == "assistant" && raw.is_object() {
                    if at == 0 {
                        at = (count(&message["timestamp"]) / 1000) as i64;
                    }
                    if let Some(id) = row["id"].as_str() {
                        key = format!("{tool:?}:{name}:{id}");
                    }
                    spent = Tokens { input: count(&raw["input"]) + count(&raw["cacheWrite"]), output: count(&raw["output"]), cached: count(&raw["cacheRead"]) };
                }
            }
        }
        if at == 0 {
            at = mark.modified.map_or(0, seconds);
        }
        if spent != Tokens::default() {
            self.record(key, tool, at, spent);
        }
        if tool == Tool::Kimi {
            let session = self.session(path, tool, &folder);
            session.at = session.at.max(at);
            return;
        }
        let session = self.session(path, tool, &name);
        if let Some(cwd) = row["cwd"].as_str().filter(|_| session.cwd.is_empty()) {
            session.cwd = cwd.into();
        }
        if kind == "user" || message["role"] == "user" {
            let text = if message["parts"].is_array() { words(&message["parts"]) } else { words(&message["content"]) };
            if !text.is_empty() {
                session.begin(&text, at);
            }
        } else if spent != Tokens::default() {
            session.at = session.at.max(at);
        }
    }

    /// Kilo's own program keeps the same book as OpenCode.
    fn kilo(&mut self, since: i64) {
        let path = self.home.join(".local/share/kilo/kilo.db");
        let Some((base, changed)) = self.base(&path, since) else { return };
        let Some((spends, sessions)) = crate::opencode::pages(&base, since, Tool::Kilo) else { return };
        self.opened.insert(path, changed);
        self.take(Tool::Kilo, spends);
        for session in sessions {
            self.sessions.insert(format!("kilo:{}", session.id), session);
        }
    }

    fn goose(&mut self, since: i64) {
        let roots = shelves(&self.home).map(|shelf| shelf.join("Block/goose/data/sessions/sessions.db"));
        for path in roots.into_iter().chain([self.home.join(".local/share/goose/sessions/sessions.db"), self.home.join("Library/Application Support/goose/sessions/sessions.db")]) {
            let Some((base, changed)) = self.base(&path, since) else { continue };
            self.opened.insert(path, changed);
            let mut found = Vec::new();
            if let Ok(mut ask) = base.link().prepare("SELECT id, created_timestamp, COALESCE(input_tokens, 0), COALESCE(output_tokens, 0) FROM usage_ledger WHERE created_timestamp >= ? AND COALESCE(cost_source, '') <> 'carried_forward'") {
                let rows = ask.query_map([since], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?, row.get::<_, i64>(2)?, row.get::<_, i64>(3)?)));
                found = rows.map(|rows| rows.flatten().collect()).unwrap_or_default();
            }
            let spends = found.into_iter().map(|(id, at, input, output)| Spend { key: format!("goose:{id}"), at, tokens: Tokens { input: input.max(0) as u64, output: output.max(0) as u64, cached: 0 } });
            self.take(Tool::Goose, spends.collect());
        }
    }

    fn hermes(&mut self, since: i64) {
        let path = self.home.join(".hermes/state.db");
        let Some((base, changed)) = self.base(&path, since) else { return };
        self.opened.insert(path, changed);
        let mut found: Vec<(String, f64, [i64; 4])> = Vec::new();
        if let Ok(mut ask) = base.link().prepare("SELECT CAST(id AS TEXT), started_at, COALESCE(input_tokens, 0), COALESCE(output_tokens, 0), COALESCE(cache_read_tokens, 0), COALESCE(cache_write_tokens, 0) FROM sessions WHERE started_at >= ?") {
            // A session can go on for days, so older ones are asked for as well.
            let rows = ask.query_map([since - 14 * 86_400], |row| Ok((row.get(0)?, row.get(1)?, [row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?])));
            found = rows.map(|rows| rows.flatten().collect()).unwrap_or_default();
        }
        for (id, born, sum) in found {
            let [input, output, cached, made] = sum.map(|part| part.max(0) as u64);
            self.gauge(Tool::Hermes, &format!("hermes:{id}"), born as i64, seconds(changed), Tokens { input: input + made, output, cached });
        }
    }

    /// Ollama's app keeps the words of a chat and no count, so four letters are taken for one token. Tools that use Ollama count for themselves.
    fn ollama(&mut self, since: i64) {
        for path in shelves(&self.home).map(|shelf| shelf.join("Ollama/db.sqlite")) {
            let Some((base, changed)) = self.base(&path, since) else { continue };
            self.opened.insert(path, changed);
            let mut found: Vec<(i64, String, i64, i64)> = Vec::new();
            let wanted = "SELECT id, role, LENGTH(content) + LENGTH(thinking), CAST(strftime('%s', created_at) AS INTEGER) FROM messages WHERE CAST(strftime('%s', created_at) AS INTEGER) >= ?";
            if let Ok(mut ask) = base.link().prepare(wanted) {
                let rows = ask.query_map([since], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)));
                found = rows.map(|rows| rows.flatten().collect()).unwrap_or_default();
            }
            let spends = found.into_iter().map(|(id, role, letters, at)| {
                let tokens = letters.max(0) as u64 / 4;
                Spend { key: format!("ollama:{id}"), at, tokens: if role == "assistant" { Tokens { output: tokens, ..Tokens::default() } } else { Tokens { input: tokens, ..Tokens::default() } } }
            });
            self.take(Tool::Ollama, spends.collect());
        }
    }

    fn lmstudio(&mut self, since: i64) {
        let mut files = Vec::new();
        for month in self.home.join(".lmstudio/server-logs").read_dir().into_iter().flatten().flatten() {
            files.extend(month.path().read_dir().into_iter().flatten().flatten().map(|file| file.path()).filter(|path| path.extension().is_some_and(|end| end == "log")));
        }
        for path in files {
            let Some(changed) = modified(&path).filter(|time| seconds(*time) >= since) else { continue };
            let mut mark = self.marks.remove(&path).unwrap_or_default();
            if mark.modified != Some(changed) {
                mark.modified = Some(changed);
                self.answers(&path, seconds(changed), &mut mark);
            }
            self.marks.insert(path, mark);
        }
    }

    /// Finds each "usage": { … } in the new part of a log. Nothing else of the log is kept.
    fn answers(&mut self, path: &Path, at: i64, mark: &mut Mark) {
        use std::io::{Read, Seek, SeekFrom};
        let Ok(mut file) = std::fs::File::open(path) else { return };
        if file.metadata().map_or(0, |about| about.len()) < mark.offset {
            *mark = Mark { modified: mark.modified, ..Mark::default() };
        }
        if file.seek(SeekFrom::Start(mark.offset)).is_err() {
            return;
        }
        let mut chunk = vec![0; 1 << 18];
        while let Ok(size) = file.read(&mut chunk) {
            if size == 0 {
                break;
            }
            mark.offset += size as u64;
            mark.rest.extend_from_slice(&chunk[..size]);
            let text = String::from_utf8_lossy(&mark.rest).into_owned();
            let mut from = 0;
            let mut open = None;
            while let Some(start) = text[from..].find("\"usage\"").map(|start| from + start) {
                from = start + 7;
                let after = text[from..].trim_start_matches([' ', ':', '\r', '\n', '\t']);
                if !after.starts_with('{') {
                    if after.is_empty() {
                        open = Some(start);
                    }
                    continue;
                }
                match serde_json::Deserializer::from_str(after).into_iter::<Value>().next() {
                    Some(Ok(raw)) => {
                        let first = |names: [&str; 2]| names.iter().map(|name| count(&raw[*name])).max().unwrap_or(0);
                        let tokens = Tokens { input: first(["prompt_tokens", "input_tokens"]), output: first(["completion_tokens", "output_tokens"]), cached: 0 };
                        mark.count += 1;
                        if tokens != Tokens::default() {
                            self.record(format!("lmstudio:{}:{}", path.display(), mark.count), Tool::LmStudio, at, tokens);
                        }
                    }
                    Some(Err(trouble)) if trouble.is_eof() && text.len() - start < 4096 => {
                        open = Some(start);
                        break;
                    }
                    _ => {}
                }
            }
            // Only what may still be the beginning of one stays for the next look.
            let keep = open.unwrap_or(text.len().saturating_sub(16).max(from));
            mark.rest = text.as_bytes()[keep..].to_vec();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Local;
    use serde_json::json;

    fn write(home: &Path, name: &str, text: String) -> PathBuf {
        let path = home.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        path
    }

    fn base(home: &Path, name: &str, orders: &str) {
        let path = write(home, name, String::new());
        rusqlite::Connection::open(path).unwrap().execute_batch(orders).unwrap();
    }

    #[test]
    fn every_tool_is_found() {
        let home = std::env::temp_dir().join(format!("kavra-agents-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let now = Local::now();
        let (at, day) = (now.timestamp(), now.to_rfc3339());
        let lines = |rows: Vec<Value>| rows.iter().map(|row| row.to_string() + "\n").collect::<String>();
        let ask = |used: Value| json!({"type": "say", "say": "api_req_started", "ts": at * 1000, "text": used.to_string()});
        let task = |used: Value| json!([{"type": "say", "say": "text", "ts": at * 1000, "text": "Fix it"}, ask(used), {"type": "ask", "ask": "completion_result", "ts": at * 1000}]).to_string();
        let store = "AppData/Roaming/Code/User/globalStorage";
        let used = json!({"tokensIn": 1000, "tokensOut": 50, "cacheReads": 600, "cacheWrites": 100});
        let first = write(&home, &format!("{store}/kilocode.kilo-code/tasks/a/ui_messages.json"), task(used.clone()));
        write(&home, &format!("{store}/saoudrizwan.claude-dev/tasks/a/ui_messages.json"), task(used.clone()));
        write(&home, "Library/Application Support/Cursor/User/globalStorage/rooveterinaryinc.roo-cline/tasks/a/ui_messages.json", task(used));
        write(&home, ".cline/data/sessions/b/b.messages.json", json!({"messages": [{"role": "user", "ts": at * 1000, "content": [{"type": "text", "text": "Hello"}]}, {"role": "assistant", "ts": at * 1000, "metrics": {"inputTokens": 30, "outputTokens": 3, "cacheReadTokens": 10}}]}).to_string());
        write(&home, ".qwen/projects/x/chats/q.jsonl", lines(vec![json!({"type": "user", "timestamp": day, "cwd": "/x", "message": {"role": "user", "parts": [{"text": "Write a test"}]}}), json!({"type": "assistant", "timestamp": day, "usageMetadata": {"promptTokenCount": 100, "cachedContentTokenCount": 40, "candidatesTokenCount": 20, "thoughtsTokenCount": 5, "totalTokenCount": 120}})]));
        let kimi = |output: u64| json!({"timestamp": at as f64, "message": {"type": "StatusUpdate", "payload": {"message_id": "m1", "token_usage": {"input_other": 7, "output": output, "input_cache_read": 9, "input_cache_creation": 1}}}});
        write(&home, ".kimi/sessions/g/s/wire.jsonl", lines(vec![kimi(1), kimi(2)]));
        write(&home, ".kimi-code/sessions/w/s/agents/a/wire.jsonl", lines(vec![json!({"type": "usage.record", "usageScope": "turn", "time": at * 1000, "usage": {"inputOther": 10, "output": 10}}), json!({"type": "usage.record", "usageScope": "session", "time": at * 1000, "usage": {"inputOther": 999, "output": 999}})]));
        let pi = |id: &str| json!({"type": "message", "id": id, "timestamp": day, "message": {"role": "assistant", "usage": {"input": 11, "output": 4, "cacheRead": 5, "cacheWrite": 1}}});
        write(&home, ".pi/agent/sessions/x/p.jsonl", lines(vec![json!({"type": "session", "id": "p", "cwd": "/y"}), pi("1"), pi("2")]));
        write(&home, ".openclaw/agents/main/sessions/c.jsonl", lines(vec![pi("1")]));
        let droid = write(&home, ".factory/sessions/d.settings.json", json!({"tokenUsage": {"inputTokens": 5, "outputTokens": 5, "cacheReadTokens": 1}}).to_string());
        base(&home, ".local/share/kilo/kilo.db", &format!("CREATE TABLE session (id TEXT, parent_id TEXT, directory TEXT); CREATE TABLE message (id TEXT, session_id TEXT, time_created INTEGER, data TEXT); CREATE TABLE part (id TEXT, message_id TEXT, data TEXT);
            INSERT INTO session VALUES ('s', NULL, '/z'); INSERT INTO message VALUES ('u', 's', {0}, '{{\"role\":\"user\"}}'), ('m', 's', {0}, '{{\"role\":\"assistant\",\"finish\":\"stop\",\"tokens\":{{\"input\":100,\"output\":10,\"reasoning\":1,\"cache\":{{\"read\":3,\"write\":2}}}}}}'); INSERT INTO part VALUES ('p', 'u', '{{\"type\":\"text\",\"text\":\"Use the free model\"}}');", at * 1000));
        base(&home, "AppData/Roaming/Block/goose/data/sessions/sessions.db", &format!("CREATE TABLE usage_ledger (id INTEGER, session_id TEXT, created_timestamp INTEGER, input_tokens INTEGER, output_tokens INTEGER, cost_source TEXT); INSERT INTO usage_ledger VALUES (1, 's', {at}, 70, 7, NULL), (2, 's', {at}, 900, 9, 'carried_forward');"));
        base(&home, ".hermes/state.db", &format!("CREATE TABLE sessions (id TEXT, started_at REAL, input_tokens INTEGER, output_tokens INTEGER, cache_read_tokens INTEGER, cache_write_tokens INTEGER); INSERT INTO sessions VALUES ('h', {at}.5, 40, 4, 0, 0);"));
        base(&home, "AppData/Local/Ollama/db.sqlite", &format!("CREATE TABLE messages (id INTEGER, role TEXT, content TEXT, thinking TEXT, created_at TIMESTAMP); INSERT INTO messages VALUES (1, 'user', 'abcdefgh', '', '{0}'), (2, 'assistant', 'abcdefghijkl', 'abcd', '{0}');", now.format("%Y-%m-%d %H:%M:%S.123456789%:z")));
        let log = write(&home, ".lmstudio/server-logs/2026-12/2026-12-27.1.log", "[2026][INFO] {\n \"id\": \"x\",\n \"usage\": {\n \"prompt_tokens\": 8,\n \"completion_tokens\": 2,\n \"total_tokens\": 10\n }\n}\n[2026] {\"usage\": {\"prompt_tokens\": 1".into());
        std::fs::create_dir_all(home.join(".kiro")).unwrap();

        let mut reader = Reader::new(home.clone(), "/none");
        reader.apps = vec!["chatgpt".into()];
        let shot = reader.read(now);
        let spent = |shot: &crate::Snapshot, tool: Tool| shot.rows.iter().find(|row| row.title == tool.title()).map(|row| row.today.fresh());
        for (tool, wanted) in [(Tool::Kilo, 450 + 113), (Tool::Cline, 1150 + 23), (Tool::Roo, 450), (Tool::Qwen, 80), (Tool::Kimi, 10 + 20), (Tool::Pi, 32), (Tool::OpenClaw, 16), (Tool::Droid, 10), (Tool::Goose, 77), (Tool::Hermes, 44), (Tool::Ollama, 6), (Tool::LmStudio, 10)] {
            assert_eq!(spent(&shot, tool), Some(wanted), "{tool:?}");
        }
        assert_eq!(shot.others, ["Kiro", "ChatGPT"]);
        assert!(reader.sessions.values().any(|work| work.tool == Tool::Kilo && work.cwd == "/z" && work.prompt == "Use the free model" && work.done));
        assert_eq!(spent(&reader.read(now), Tool::Kimi), Some(30), "nothing is counted twice");

        // Later the tools go on, and only what is new is added.
        use std::io::Write;
        std::thread::sleep(Duration::from_millis(30));
        std::fs::OpenOptions::new().append(true).open(log).unwrap().write_all(b"5, \"completion_tokens\": 5}}\n").unwrap();
        std::fs::write(droid, json!({"tokenUsage": {"inputTokens": 25, "outputTokens": 5, "cacheReadTokens": 1}}).to_string()).unwrap();
        std::fs::write(first, task(json!({"tokensIn": 2000, "tokensOut": 50}))).unwrap();
        let shot = reader.read(Local::now());
        assert_eq!((spent(&shot, Tool::LmStudio), spent(&shot, Tool::Droid), spent(&shot, Tool::Kilo)), (Some(30), Some(30), Some(2050 + 113)));
        std::fs::remove_dir_all(home).unwrap();
    }
}
