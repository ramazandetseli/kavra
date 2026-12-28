//! Where the tokens went, and when a chat has grown so big that a new one is cheaper. Everything is counted here, on this computer, from the logs that are read anyway.
//! mac/Sources/Doctor.swift does the same, and shared/doctor.json with shared/doctor.txt keeps the two equal.
use crate::{private, Tool};
use chrono::NaiveDate;
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, VecDeque};

/// From here on every new message carries so much with it that starting afresh pays.
pub const BIG: u64 = 120_000;
/// So much more and it says it once again.
pub const STEP: u64 = 60_000;
/// A result of a tool is worth a word from here on.
const HEAVY: u64 = 4_000;

#[derive(Clone, Debug, Default, PartialEq)]
struct Day {
    input: u64,
    output: u64,
    /// Written once more although it was there before: the memory of the AI for this chat had run out.
    again: u64,
    /// What the first question of a chat carried with it: rules, tools, notes.
    start: u64,
    /// What helpers of the chat took.
    helpers: u64,
    answers: u64,
    /// Questions that were worked on to the end.
    jobs: u64,
    heavy: Vec<(String, u64)>,
}

impl Day {
    fn all(&self) -> u64 {
        self.input + self.output + self.again + self.start + self.helpers
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Chat {
    pub(crate) tool: Tool,
    pub(crate) id: String,
    pub(crate) path: String,
    pub(crate) cwd: String,
    pub(crate) title: String,
    pub(crate) at: i64,
    /// When its first question was asked.
    pub(crate) born: i64,
    done: bool,
    /// How much the last question carried with it, with the answer.
    context: u64,
    first: u64,
    days: BTreeMap<NaiveDate, Day>,
    calls: VecDeque<(String, String)>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Line {
    pub key: String,
    pub tool: String,
    pub name: String,
    pub title: String,
    pub context: u64,
    pub tokens: u64,
    pub at: i64,
}

/// Names and numbers only. What to say about them is up to the screen.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Report {
    pub total: u64,
    pub answers: u64,
    /// again, start, helpers, output, input: the biggest first.
    pub causes: Vec<(String, u64)>,
    pub projects: Vec<(String, u64)>,
    pub chats: Vec<Line>,
    pub heavy: Vec<(String, u64)>,
    /// What would help: big, again, start, helpers, heavy. With a name and a number.
    pub tips: Vec<(String, String, u64)>,
}

#[derive(Default)]
pub struct Doctor {
    pub(crate) chats: HashMap<String, Chat>,
}

pub(crate) struct Answer {
    pub input: u64,
    pub output: u64,
    pub cached: u64,
    /// Not the first line of this answer: only the output has grown.
    pub more: Option<u64>,
    pub helper: bool,
}

fn folder(path: &str) -> &str {
    path.rsplit(['/', '\\']).find(|part| !part.is_empty()).unwrap_or("")
}

/// Text without what must not travel: keys, passwords, tokens.
pub fn mask(text: &str) -> String {
    use regex_lite::Regex;
    use std::sync::LazyLock;
    static RULES: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
        [
            (r"(?s)-----BEGIN [A-Z ]*PRIVATE KEY-----.*?(-----END [A-Z ]*PRIVATE KEY-----|$)", "•••"),
            (r"\b(sk-|sk_live_|rk_live_|ghp_|gho_|ghs_|github_pat_|glpat-|xox[abprs]-|AKIA|AIza|hf_|npm_)[A-Za-z0-9_\-]{8,}", "•••"),
            (r"\b[0-9]{8,10}:[A-Za-z0-9_\-]{35}\b", "•••"),
            (r"\beyJ[A-Za-z0-9_\-]+\.eyJ[A-Za-z0-9_\-.]+", "•••"),
            (r"([a-z][a-z0-9+.\-]*://[^\s:/@]+):[^\s@/]+@", "$1:•••@"),
            (r#"(?i)((?:password|passwd|pwd|parola|şifre|secret|token|api[_\-]?key|access[_\-]?key)[A-Za-z_]*["']?\s*[:=]\s*)["']?[^\s"',;]{4,}["']?"#, "$1•••"),
        ]
        .into_iter()
        .map(|(rule, instead)| (Regex::new(rule).expect("a fixed rule"), instead))
        .collect()
    });
    RULES.iter().fold(text.to_string(), |text, (rule, instead)| rule.replace_all(&text, *instead).into_owned())
}

/// What a tool was asked, short enough for a list. Nothing for files whose names are nobody's business.
fn label(name: &str, input: &Value) -> Option<String> {
    if let Some(file) = input["file_path"].as_str().or(input["notebook_path"].as_str()).or(input["path"].as_str().filter(|_| name == "Read")) {
        return (!private(file)).then(|| folder(file).to_string());
    }
    let command = input["command"].as_str().map(String::from).or_else(|| input["command"].as_array().map(|all| all.iter().filter_map(Value::as_str).filter(|word| !word.starts_with('-') && !["bash", "sh", "zsh"].contains(word)).collect::<Vec<_>>().join(" ")));
    if let Some(command) = command {
        // Only which program and what of it, never its words: they can hold a password.
        let plain = |word: &&str| !word.starts_with('-') && word.chars().all(|letter| letter.is_ascii_alphanumeric() || "-_./".contains(letter));
        let words: Vec<&str> = command.split_whitespace().filter(|word| !word.contains('=')).take(2).take_while(plain).collect();
        return (!words.is_empty()).then(|| words.join(" ").chars().take(40).collect());
    }
    if let Some(rest) = name.strip_prefix("mcp__") {
        return rest.split("__").next().map(|server| server.chars().take(40).collect());
    }
    (!name.is_empty()).then(|| name.chars().take(40).collect())
}

fn letters(content: &Value) -> u64 {
    match content {
        Value::String(text) => text.chars().count() as u64,
        Value::Array(all) => all.iter().filter_map(|part| part["text"].as_str()).map(|text| text.chars().count() as u64).sum(),
        _ => 0,
    }
}

fn add(list: &mut Vec<(String, u64)>, name: &str, more: u64) {
    match list.iter_mut().find(|(known, _)| known == name) {
        Some((_, sum)) => *sum += more,
        None => list.push((name.into(), more)),
    }
}

fn sort(list: &mut Vec<(String, u64)>, most: usize) {
    list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    list.truncate(most);
}

impl Doctor {
    pub(crate) fn chat(&mut self, tool: Tool, id: &str) -> &mut Chat {
        let key = format!("{}:{id}", tool.title().to_lowercase());
        self.chats.entry(key).or_insert_with(|| Chat { tool, id: id.into(), path: String::new(), cwd: String::new(), title: String::new(), at: 0, born: 0, done: false, context: 0, first: 0, days: BTreeMap::new(), calls: VecDeque::new() })
    }

    /// Chats from before the oldest day are forgotten.
    pub(crate) fn forget(&mut self, oldest: NaiveDate) {
        self.chats.retain(|_, chat| {
            chat.days.retain(|day, _| *day >= oldest);
            !chat.days.is_empty()
        });
    }

    pub fn report(&self, from: NaiveDate, now: i64, ignored: &str) -> Report {
        let mut report = Report::default();
        let (mut sum, mut firsts) = (Day::default(), Vec::new());
        for (key, chat) in self.chats.iter().filter(|(_, chat)| !chat.cwd.is_empty() && chat.cwd != ignored) {
            let mut own = 0;
            for day in chat.days.range(from..).map(|(_, day)| day) {
                own += day.all();
                sum.input += day.input;
                sum.output += day.output;
                sum.again += day.again;
                sum.start += day.start;
                sum.helpers += day.helpers;
                sum.answers += day.answers;
                day.heavy.iter().for_each(|(name, size)| add(&mut report.heavy, name, *size));
            }
            if own == 0 {
                continue;
            }
            if chat.first > 0 {
                firsts.push(chat.first);
            }
            add(&mut report.projects, folder(&chat.cwd), own);
            report.chats.push(Line { key: key.clone(), tool: chat.tool.title().into(), name: folder(&chat.cwd).into(), title: chat.title.clone(), context: chat.context, tokens: own, at: chat.at });
        }
        (report.total, report.answers) = (sum.all(), sum.answers);
        report.causes = [("again", sum.again), ("start", sum.start), ("helpers", sum.helpers), ("output", sum.output), ("input", sum.input)].into_iter().filter(|(_, size)| *size > 0).map(|(name, size)| (name.into(), size)).collect();
        sort(&mut report.causes, 5);
        sort(&mut report.projects, 5);
        sort(&mut report.heavy, 5);
        report.chats.sort_by(|a, b| b.tokens.cmp(&a.tokens).then_with(|| a.key.cmp(&b.key)));
        let share = |part: u64| if report.total == 0 { 0 } else { part * 100 / report.total };
        let mut tips = Vec::new();
        if let Some(big) = report.chats.iter().filter(|chat| chat.context >= BIG && now - chat.at < 7200).max_by_key(|chat| chat.context) {
            tips.push(("big".into(), big.name.clone(), big.context));
        }
        if sum.again >= 50_000 && share(sum.again) >= 15 {
            tips.push(("again".into(), String::new(), share(sum.again)));
        }
        let mean = firsts.iter().sum::<u64>() / firsts.len().max(1) as u64;
        if firsts.len() >= 3 && mean >= 25_000 {
            tips.push(("start".into(), String::new(), mean));
        }
        if sum.helpers >= 100_000 && share(sum.helpers) >= 30 {
            tips.push(("helpers".into(), String::new(), share(sum.helpers)));
        }
        if let Some((name, size)) = report.heavy.first().filter(|(_, size)| *size >= 15_000) {
            tips.push(("heavy".into(), name.clone(), *size));
        }
        report.tips = tips;
        report.chats.truncate(8);
        report
    }

    /// The chat that should make room for a new one: big, and used just now.
    pub fn swollen(&self, now: i64, ignored: &str) -> Option<(Line, bool)> {
        let (key, chat) = self.chats.iter().filter(|(_, chat)| chat.context >= BIG && now - chat.at < 1800 && !chat.path.is_empty() && !chat.cwd.is_empty() && chat.cwd != ignored).max_by_key(|(_, chat)| chat.at)?;
        Some((Line { key: key.clone(), tool: chat.tool.title().into(), name: folder(&chat.cwd).into(), title: chat.title.clone(), context: chat.context, tokens: 0, at: chat.at }, chat.done))
    }

    /// The log of a chat, and the folder it works in.
    pub fn place(&self, key: &str) -> Option<(Tool, String, String)> {
        self.chats.get(key).filter(|chat| !chat.path.is_empty()).map(|chat| (chat.tool, chat.path.clone(), chat.cwd.clone()))
    }
}

impl Chat {
    pub(crate) fn spend(&mut self, day: NaiveDate, at: i64, answer: Answer) {
        let sum = self.days.entry(day).or_default();
        if let Some(more) = answer.more {
            if answer.helper {
                sum.helpers += more;
            } else {
                sum.output += more;
                self.context += more;
            }
            return;
        }
        sum.answers += 1;
        self.at = self.at.max(at);
        if answer.helper {
            sum.helpers += answer.input + answer.output;
            return;
        }
        let (before, now) = (self.context, answer.input + answer.cached);
        sum.output += answer.output;
        if before == 0 && now <= 80_000 {
            self.first = now;
            sum.start += answer.input;
        } else if before == 0 || before >= 20_000 && answer.cached < before / 2 && now >= before * 6 / 10 {
            // An old chat that was opened again, or a break that was too long.
            sum.again += answer.input;
        } else {
            sum.input += answer.input;
        }
        self.context = now + answer.output;
    }

    pub(crate) fn begin(&mut self, text: &str, at: i64) {
        if self.title.is_empty() {
            let line: String = text.trim().lines().next().unwrap_or("").chars().take(400).collect();
            self.title = mask(&line).chars().take(80).collect();
        }
        if self.born == 0 || at < self.born {
            self.born = at;
        }
        self.done = false;
        self.at = self.at.max(at);
    }

    /// The question is answered. Counted once, however many lines say so.
    pub(crate) fn finish(&mut self, day: NaiveDate, at: i64) {
        if !self.done {
            self.days.entry(day).or_default().jobs += 1;
        }
        self.rest(true, at);
    }

    /// For each day the finished jobs and the tokens.
    pub(crate) fn work(&self) -> impl Iterator<Item = (NaiveDate, u64, u64)> + '_ {
        self.days.iter().map(|(day, sum)| (*day, sum.jobs, sum.all()))
    }

    pub(crate) fn rest(&mut self, done: bool, at: i64) {
        self.done = done;
        self.at = self.at.max(at);
    }

    pub(crate) fn call(&mut self, id: &str, name: &str, input: &Value) {
        if let Some(label) = label(name, input) {
            self.calls.push_back((id.into(), label));
            if self.calls.len() > 40 {
                self.calls.pop_front();
            }
        }
    }

    pub(crate) fn result(&mut self, id: &str, content: &Value, day: NaiveDate) {
        let size = letters(content) / 4;
        if size < HEAVY {
            return;
        }
        if let Some((_, name)) = self.calls.iter().find(|(known, _)| known == id) {
            let heavy = &mut self.days.entry(day).or_default().heavy;
            add(heavy, name, size);
            sort(heavy, 8);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logs::Reader;
    use chrono::{Duration, Local, TimeZone};

    /// The same words come from the Mac, see Doctor.trial there.
    fn told(report: &Report) -> String {
        let list = |all: &[(String, u64)]| all.iter().map(|(name, size)| format!("{name} {size}")).collect::<Vec<_>>().join(", ");
        let chats = report.chats.iter().map(|chat| format!("{} {} {} {}", chat.tool, chat.name, chat.context, chat.tokens)).collect::<Vec<_>>().join(", ");
        let tips = report.tips.iter().map(|(what, name, size)| format!("{what} {name} {size}")).collect::<Vec<_>>().join(", ");
        format!("{} in {}\n{}\n{}\n{}\n{}\n{}", report.total, report.answers, list(&report.causes), list(&report.projects), chats, list(&report.heavy), tips)
    }

    #[test]
    fn as_on_the_mac() {
        let home = std::env::temp_dir().join(format!("kavra-doctor-{}", std::process::id()));
        let now = Local.from_local_datetime(&Local::now().date_naive().and_hms_opt(12, 0, 0).unwrap()).unwrap();
        let shared = concat!(env!("CARGO_MANIFEST_DIR"), "/../../shared/");
        let files: Value = serde_json::from_str(&std::fs::read_to_string(format!("{shared}doctor.json")).unwrap()).unwrap();
        for (name, rows) in files.as_object().unwrap() {
            let path = home.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            let text: String = rows.as_array().unwrap().iter().cloned().map(|mut row| {
                let ago: i64 = row["timestamp"].as_str().unwrap()[1..].parse().unwrap();
                row["timestamp"] = (now + Duration::seconds(ago)).to_rfc3339().into();
                format!("{row}\n")
            }).collect();
            std::fs::write(path, text).unwrap();
        }
        let mut reader = Reader::new(home.clone(), "/ignored");
        reader.read(now);
        let (today, week) = reader.look(now);
        let (big, done) = reader.swollen(now.timestamp()).unwrap();
        let (tool, log, cwd) = reader.doctor.place(&big.key).unwrap();
        let notes = crate::handoff::notes(std::path::Path::new(&log), tool, &cwd, false).unwrap();
        let (tool, log, cwd) = reader.doctor.place(&week.chats.iter().find(|chat| chat.tool == "Codex").unwrap().key).unwrap();
        let other = crate::handoff::notes(std::path::Path::new(&log), tool, &cwd, true).unwrap();
        let all = format!("{}\n---\n{}\n---\n{} {} {done}\n---\n{notes}---\n{other}", told(&today), told(&week), big.name, big.context);
        let _ = std::fs::remove_dir_all(home);
        if std::env::var_os("KAVRA_WRITE").is_some() {
            std::fs::write(format!("{shared}doctor.txt"), &all).unwrap();
        }
        assert_eq!(all, std::fs::read_to_string(format!("{shared}doctor.txt")).unwrap().replace("\r\n", "\n"));
    }

    #[test]
    fn hides() {
        for (raw, good) in [
            ("use ghp_0123456789abcdefghij now", "use ••• now"),
            ("API_KEY=abcd1234 next", "API_KEY=••• next"),
            ("postgres://ann:secretpw@host/db", "postgres://ann:•••@host/db"),
            ("şifre: karpuz99, tamam", "şifre: •••, tamam"),
            ("the tokens are fine and 12 token", "the tokens are fine and 12 token"),
        ] {
            assert_eq!(mask(raw), good);
        }
        assert_eq!(mask("a -----BEGIN RSA PRIVATE KEY-----\nxyz\n-----END RSA PRIVATE KEY----- b"), "a ••• b");
        assert_eq!(label("Bash", &serde_json::json!({ "command": "PASS=x mysql -pgeheim" })), Some("mysql".into()));
    }
}
