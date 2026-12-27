use crate::{store::Base, Session, Spend, Tokens, Tool};
use serde_json::Value;
use std::collections::HashMap;

/// The tokens and the work in the book of OpenCode, or of Kilo, which is built on it.
pub fn pages(base: &Base, since: i64, tool: Tool) -> Option<(Vec<Spend>, Vec<Session>)> {
    match newer(base, since, tool) {
        Some(found) if !found.0.is_empty() || !found.1.is_empty() => Some(found),
        found => older(base, since, tool).or(found),
    }
}

fn tokens(raw: &Value) -> Tokens {
    let count = |value: &Value| value.as_f64().unwrap_or(0.0).max(0.0) as u64;
    Tokens { input: count(&raw["input"]) + count(&raw["cache"]["write"]), output: count(&raw["output"]) + count(&raw["reasoning"]), cached: count(&raw["cache"]["read"]) }
}

/// The tables of earlier versions, where the role stands in the message and the words in its parts.
fn older(base: &Base, since: i64, tool: Tool) -> Option<(Vec<Spend>, Vec<Session>)> {
    let link = base.link();
    let start = since * 1000;
    let json = |text: String| serde_json::from_str::<Value>(&text).unwrap_or(Value::Null);
    let name = tool.title().to_lowercase();
    let mut spends = Vec::new();
    let mut sessions: HashMap<String, Session> = HashMap::new();
    let mut ask = link.prepare("SELECT m.id, m.session_id, m.time_created, CAST(m.data AS TEXT), COALESCE(s.directory, ''), s.parent_id IS NULL FROM message m LEFT JOIN session s ON s.id = m.session_id WHERE m.time_created >= ? ORDER BY m.time_created").ok()?;
    let mut said = link.prepare("SELECT CAST(data AS TEXT) FROM part WHERE message_id = ? ORDER BY id").ok();
    let mut rows = ask.query([start]).ok()?;
    while let Some(row) = rows.next().ok()? {
        let (Ok(id), Ok(talk), Ok(time)) = (row.get::<_, String>(0), row.get::<_, String>(1), row.get::<_, i64>(2)) else { continue };
        let data = json(row.get(3).unwrap_or_default());
        let at = time / 1000;
        if data["tokens"].is_object() {
            spends.push(Spend { key: format!("{name}:{id}"), at, tokens: tokens(&data["tokens"]) });
        }
        if !row.get::<_, bool>(5).unwrap_or(false) {
            continue;
        }
        let session = sessions.entry(talk.clone()).or_insert_with(|| Session::new(tool, &talk));
        session.cwd = row.get(4).unwrap_or_default();
        session.at = session.at.max(at);
        if data["role"] == "user" {
            let parts = said.as_mut().and_then(|ask| ask.query_map([&id], |row| row.get::<_, String>(0)).ok().map(|all| all.flatten().collect::<Vec<_>>())).unwrap_or_default();
            if let Some(text) = parts.into_iter().map(json).find(|part| part["type"] == "text").and_then(|part| part["text"].as_str().map(String::from)) {
                session.begin(&text, at);
            }
        } else {
            session.done = data["finish"] == "stop" || data["finish"].is_null() && !data["time"]["completed"].is_null();
        }
    }
    Some((spends, sessions.into_values().collect()))
}

fn newer(base: &Base, since: i64, tool: Tool) -> Option<(Vec<Spend>, Vec<Session>)> {
    let link = base.link();
    let start = since * 1000;
    let json = |text: String| serde_json::from_str::<Value>(&text).unwrap_or(Value::Null);
    let mut sessions: HashMap<String, Session> = HashMap::new();

    let mut ask = link
        .prepare(
            "SELECT m.session_id, m.type, m.time_created, CAST(m.data AS TEXT), s.directory FROM session_message m JOIN session_v2 s ON s.id = m.session_id
             WHERE m.time_created >= ? AND s.parent_id IS NULL AND m.type IN ('user', 'assistant', 'idle') ORDER BY m.time_created",
        )
        .ok()?;
    let mut rows = ask.query([start]).ok()?;
    while let Some(row) = rows.next().ok()? {
        let (Ok(id), Ok(kind), Ok(time)) = (row.get::<_, String>(0), row.get::<_, String>(1), row.get::<_, i64>(2)) else { continue };
        let session = sessions.entry(id.clone()).or_insert_with(|| Session::new(tool, &id));
        session.cwd = row.get(4).unwrap_or_default();
        let at = time / 1000;
        if kind == "user" {
            if let Some(text) = json(row.get(3).unwrap_or_default())["text"].as_str() {
                session.begin(text, at);
            }
        }
        if kind == "idle" {
            session.done = true;
        }
        session.at = session.at.max(at);
    }

    let mut spends = Vec::new();
    if let Ok(mut ask) = link.prepare("SELECT id, time_created, CAST(data AS TEXT) FROM session_message WHERE time_created >= ? AND type IN ('assistant', 'compaction')") {
        let mut rows = ask.query([start]).ok()?;
        while let Some(row) = rows.next().ok()? {
            let raw = json(row.get(2).unwrap_or_default());
            let raw = &raw["tokens"];
            if !raw.is_object() {
                continue;
            }
            spends.push(Spend {
                key: format!("{}:{}", tool.title().to_lowercase(), row.get::<_, String>(0).unwrap_or_default()),
                at: row.get::<_, i64>(1).unwrap_or(0) / 1000,
                tokens: tokens(raw),
            });
        }
    }
    Some((spends, sessions.into_values().collect()))
}
