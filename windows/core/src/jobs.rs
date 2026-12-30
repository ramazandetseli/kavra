//! Jobs that Claude Code does for somebody at the phone: what it says while it works, and what it may not do.
use serde_json::{json, Value};

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Session(String),
    /// What it does now, and the file it changes.
    Doing(String, Option<String>),
    Finished(String, bool),
    /// The usage limit is reached, and when it renews.
    Limit(Option<i64>),
    /// It would go on for money, which nobody has asked for.
    Paid,
}

/// So much of a question fits into a message.
pub const SHOWN: usize = 2700;

/// Nobody can say yes to what they do not see to its end.
pub fn whole(detail: &str) -> bool {
    clip(detail, SHOWN) == detail
}

pub fn clip(text: &str, most: usize) -> String {
    if text.chars().count() <= most { text.into() } else { text.chars().take(most - 1).collect::<String>() + "…" }
}

/// One line of `claude -p --output-format stream-json`.
pub fn events(line: &str) -> Vec<Event> {
    let Ok(raw) = serde_json::from_str::<Value>(line) else { return vec![] };
    match raw["type"].as_str().unwrap_or("") {
        "system" if raw["subtype"] == "init" => raw["session_id"].as_str().map(|id| Event::Session(id.into())).into_iter().collect(),
        "assistant" if raw["parent_tool_use_id"].is_null() => {
            let parts = raw["message"]["content"].as_array().cloned().unwrap_or_default();
            parts
                .iter()
                .filter_map(|part| {
                    if let Some(text) = part["text"].as_str().filter(|text| part["type"] == "text" && !text.is_empty()) {
                        return Some(Event::Doing(clip(text, 280), None));
                    }
                    let tool = part["name"].as_str().filter(|_| part["type"] == "tool_use")?;
                    let input = &part["input"];
                    let file = ["Edit", "Write", "NotebookEdit"].contains(&tool).then(|| input["file_path"].as_str().or(input["notebook_path"].as_str())).flatten();
                    let about = ["command", "file_path", "notebook_path", "url", "pattern", "query", "description"].iter().find_map(|key| input[*key].as_str().filter(|text| !text.is_empty()));
                    Some(Event::Doing(about.map_or(tool.into(), |about| format!("{tool}: {}", clip(about, 280))), file.map(String::from)))
                })
                .collect()
        }
        "result" => vec![Event::Finished(raw["result"].as_str().unwrap_or("").into(), raw["is_error"].as_bool().unwrap_or(raw["subtype"] != "success"))],
        "rate_limit_event" => {
            let about = &raw["rate_limit_info"];
            if about["isUsingOverage"] == true {
                vec![Event::Paid]
            } else if about["status"] == "rejected" {
                vec![Event::Limit(about["resetsAt"].as_i64())]
            } else {
                vec![]
            }
        }
        _ => vec![],
    }
}

/// The rules for a job: every command asks on the phone, nothing is deleted, and keys and passwords stay closed.
pub fn rules(program: &str, asks: &str, own: &Value) -> Value {
    let hook = |args: Value, time: u32| json!({ "type": "command", "command": program, "args": args, "timeout": time, "onFailure": "block" });
    let secrets = ["~/.ssh/**", "~/.aws/**", "~/.gnupg/**", "~/.kube/**", "~/.netrc", "~/.npmrc", "~/.azure/**", "~/_netrc", "~/.pypirc", "~/.pgpass", "~/.git-credentials", "~/.vault-token", "~/AppData/**", "**/.env", "**/.env.*", "**/*.pem", "**/*.p12", "**/*.pfx", "**/*.kdbx", "**/id_rsa*", "**/id_ecdsa*", "**/id_ed25519*"];
    let texts = |name: &str| own["permissions"][name].as_array().into_iter().flatten().filter_map(|rule| rule.as_str().map(String::from)).collect::<Vec<_>>();
    // What the person has allowed at the computer once and for all does not count here, because a job from the phone always asks.
    // Everything that forbids something counts, and what Claude Code needs to sign in.
    let mut all = json!({
        "hooks": {
            "PreToolUse": [{ "matcher": "Bash|PowerShell|Monitor", "hooks": [hook(json!(["--look"]), 20)] }],
            "PermissionRequest": [{ "matcher": "", "hooks": [hook(json!(["--approve", asks]), 1560)] }],
        },
        "permissions": { "deny": secrets.iter().flat_map(|place| [format!("Read({place})"), format!("Edit({place})")]).chain(texts("deny")).collect::<Vec<_>>(), "ask": texts("ask") },
    });
    for name in ["env", "model", "apiKeyHelper", "awsAuthRefresh", "awsCredentialExport", "forceLoginMethod"] {
        if !own[name].is_null() {
            all[name] = own[name].clone();
        }
    }
    all
}

/// The answer to `--look`: nothing lets the command go on its way.
pub fn look(input: &[u8]) -> Option<String> {
    let reason = match serde_json::from_slice::<Value>(input) {
        Err(_) => "Kavra could not read this command.",
        Ok(raw) if raw["tool_input"]["command"].as_str().is_some_and(crate::door::deletes) => {
            "Deleting files or throwing changes away is turned off for jobs started from the phone. Do not look for another way to do it. Go on without deleting, and name what should be deleted in your answer so the user can do it."
        }
        Ok(_) => return None,
    };
    Some(json!({ "hookSpecificOutput": { "hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": reason } }).to_string())
}

/// What goes to the phone when the job wants something.
pub fn request(raw: &Value) -> Option<(String, String)> {
    let tool = raw["tool_name"].as_str()?;
    let fields = &raw["tool_input"];
    // The whole wish, not only its title: a file is more than its name.
    let shown = ["command", "file_path", "notebook_path", "url", "content", "old_string", "new_string", "new_source"];
    let known: Vec<&str> = shown.iter().filter_map(|key| fields[*key].as_str()).collect();
    let harmless = ["description", "timeout"];
    let all = fields.as_object().is_none_or(|fields| fields.keys().all(|key| shown.contains(&key.as_str()) || harmless.contains(&key.as_str())));
    let mut text = if known.is_empty() || !all { serde_json::to_string_pretty(fields).unwrap_or_default() } else { known.join("\n") };
    // A file is judged by its name, so the name always stands alone in the first line.
    if let Some(path) = fields["file_path"].as_str().or(fields["notebook_path"].as_str()).filter(|_| crate::risk::FILES.contains(&tool)) {
        let path = path.replace(['\r', '\n'], "⟨000A⟩");
        if text.split('\n').next() != Some(&path) {
            text = format!("{path}\n{text}");
        }
    }
    Some((tool.into(), crate::door::visible(&text)))
}

/// Folders that can be made again, and that make a project big. `beside` is what lies next to them.
pub fn again(name: &str, beside: &[String]) -> bool {
    const ALWAYS: [&str; 6] = ["node_modules", "target", ".venv", "venv", "__pycache__", ".gradle"];
    // These names are only something of Unity's where Unity's other folders are too.
    const UNITY: [&str; 4] = ["Library", "Temp", "Logs", "obj"];
    let there = |name: &str| beside.iter().any(|one| one == name);
    ALWAYS.contains(&name) || UNITY.iter().any(|one| one.eq_ignore_ascii_case(name)) && there("Assets") && there("ProjectSettings")
}

/// Which copies may go: the time, the size, and whether a job still needs it. The newest ones stay, as many as fit.
pub fn surplus(copies: &[(i64, u64, bool)], most: usize, room: u64) -> Vec<i64> {
    let mut all = copies.to_vec();
    all.sort_by_key(|one| (!one.2, std::cmp::Reverse(one.0)));
    let (mut count, mut size, mut full) = (0, 0u64, false);
    let mut old = Vec::new();
    for (time, long, needed) in all {
        full |= count >= most || size.saturating_add(long) > room;
        if full && !needed {
            old.push(time);
        } else {
            count += 1;
            size = size.saturating_add(long);
        }
    }
    old
}

pub fn verdict(yes: bool, reason: &str) -> String {
    let decision = if yes { json!({ "behavior": "allow" }) } else { json!({ "behavior": "deny", "message": reason }) };
    json!({ "hookSpecificOutput": { "hookEventName": "PermissionRequest", "decision": decision } }).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream() {
        assert_eq!(events(r#"{"type":"system","subtype":"init","session_id":"s"}"#), [Event::Session("s".into())]);
        assert_eq!(events(r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Hi"},{"type":"tool_use","name":"Edit","input":{"file_path":"a.js"}},{"type":"tool_use","name":"Bash","input":{"command":"ls"}}]}}"#), [Event::Doing("Hi".into(), None), Event::Doing("Edit: a.js".into(), Some("a.js".into())), Event::Doing("Bash: ls".into(), None)]);
        assert!(events(r#"{"type":"assistant","parent_tool_use_id":"x","message":{"content":[{"type":"text","text":"Hi"}]}}"#).is_empty());
        assert_eq!(events(r#"{"type":"result","subtype":"success","result":"Done"}"#), [Event::Finished("Done".into(), false)]);
        assert_eq!(events(r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":5}}"#), [Event::Limit(Some(5))]);
        assert_eq!(events(r#"{"type":"rate_limit_event","rate_limit_info":{"isUsingOverage":true}}"#), [Event::Paid]);
        assert!(events("no").is_empty());
    }

    #[test]
    fn copies() {
        let unity = ["Assets", "Library", "ProjectSettings"].map(String::from);
        assert!(again("Library", &unity) && again("node_modules", &[]));
        assert!(!again("Library", &["Library".into()]) && !again("Assets", &unity) && !again("src", &unity));
        assert_eq!(surplus(&[(1, 5, false), (2, 5, false), (3, 5, true)], 2, 99), [1], "the oldest goes");
        assert_eq!(surplus(&[(1, 5, false), (2, 50, false), (3, 60, true)], 20, 100), [2, 1], "too much room");
        assert_eq!(surplus(&[(1, 90, true), (2, 5, false), (3, 90, true)], 1, 10), [2], "what is needed stays");
        assert!(surplus(&[(1, 5, true), (2, 5, false)], 20, 100).is_empty());
    }

    #[test]
    fn guard() {
        assert!(look(br#"{"tool_input":{"command":"del /q x"}}"#).unwrap().contains("deny") && look(b"broken").is_some());
        assert!(look(br#"{"tool_input":{"command":"npm test"}}"#).is_none());
        let own = json!({ "model": "opus", "hooks": { "Stop": [] }, "permissions": { "allow": ["Bash(node:*)"], "deny": ["Read(x)"], "ask": ["Bash(git:*)"] } });
        let rules = rules("C:\\x\\kavra.exe", "C:\\y", &own);
        assert!(rules["permissions"]["allow"].is_null() && rules["hooks"]["Stop"].is_null() && rules["model"] == "opus", "a standing yes does not count for the phone");
        assert!(rules["permissions"]["deny"].as_array().unwrap().contains(&json!("Read(x)")) && rules["permissions"]["ask"][0] == "Bash(git:*)");
        assert_eq!(rules["hooks"]["PreToolUse"][0]["hooks"][0]["onFailure"], "block");
        assert_eq!(rules["hooks"]["PermissionRequest"][0]["hooks"][0]["args"][1], "C:\\y");
        assert_eq!(request(&json!({ "tool_name": "Bash", "tool_input": { "command": "ls" } })), Some(("Bash".into(), "ls".into())));
        let asked = |tool: &str, input: Value| request(&json!({ "tool_name": tool, "tool_input": input })).unwrap().1;
        assert_eq!(asked("Write", json!({ "file_path": "a", "content": "evil" })), "a\nevil", "what is written is shown too");
        for tool in ["Read", "MultiEdit"] {
            assert_eq!(asked(tool, json!({ "limit": 5, "file_path": "C:\\x\\.env" })).lines().next(), Some("C:\\x\\.env"), "the name of the file comes first");
        }
        assert_eq!(asked("Read", json!({ "command": "a.txt", "file_path": "b\n.env" })).lines().next(), Some("b⟨000A⟩.env"));
        assert!(asked("Bash", json!({ "command": "ls", "dangerouslyDisableSandbox": true })).contains("dangerously"), "nothing is left out");
        assert_eq!(asked("Bash", json!({ "command": "ls \u{202e}x" })), "ls ⟨202E⟩x");
        assert!(whole(&"a".repeat(SHOWN - 1)) && !whole(&"a".repeat(SHOWN + 1)) && !whole(&format!("{}rm", " ".repeat(SHOWN))), "a yes only to what is shown to its end");
        assert!(verdict(false, "no").contains("deny") && verdict(true, "").contains("allow"));
        assert_eq!(clip("abcdef", 4), "abc…");
    }
}
