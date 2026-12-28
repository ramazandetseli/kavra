//! The city: every project is a house, and it grows with the work that is done there. Only facts are kept here; how a house looks is up to the page.
//! The logs forget after some weeks, a house does not. mac/Sources/Town.swift does the same, and shared/town.txt keeps the two equal.
use crate::doctor::Doctor;
use crate::{Session, Tool};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct House {
    pub name: String,
    /// When the first question was asked there, and what it was.
    pub born: i64,
    pub first: String,
    pub last: i64,
    /// For each day the jobs that were finished, and the tokens.
    pub days: BTreeMap<NaiveDate, (u64, u64)>,
    /// The newest chat, to go on with: tool, id, folder, log.
    pub chat: (String, String, String, String),
}

/// What the page is told about a house.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Told {
    pub key: String,
    pub name: String,
    pub born: i64,
    pub first: String,
    pub last: i64,
    pub days: u64,
    pub jobs: u64,
    pub tokens: u64,
    /// Jobs of today.
    pub today: u64,
    /// "work" while the AI works there, "wait" while it waits for the person.
    pub live: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Town {
    /// By the folder of the project. The one without a folder is the person's own house: work outside of any project belongs there.
    pub houses: BTreeMap<String, House>,
    #[serde(skip)]
    known: HashMap<String, Option<String>>,
}

fn inside(path: &str, folder: &str) -> bool {
    path == folder || path.strip_prefix(folder).is_some_and(|rest| rest.starts_with(['/', '\\']))
}

fn name(path: &str) -> &str {
    path.rsplit(['/', '\\']).find(|part| !part.is_empty()).unwrap_or("")
}

impl Town {
    /// Which house a folder belongs to: the one of its repository, or its own. Nothing for folders that are thrown away.
    pub fn key(&mut self, cwd: &str, home: &str, ignored: &str) -> Option<String> {
        if let Some(known) = self.known.get(cwd) {
            return known.clone();
        }
        let found = self.find(cwd, home, ignored);
        self.known.insert(cwd.into(), found.clone());
        found
    }

    fn find(&self, cwd: &str, home: &str, ignored: &str) -> Option<String> {
        let path = cwd.split("/.claude/worktrees/").next().and_then(|path| path.split("\\.claude\\worktrees\\").next()).unwrap_or(cwd).trim_end_matches(['/', '\\']);
        if path.is_empty() || !ignored.is_empty() && inside(path, ignored) || ["/tmp", "/private/tmp", "/private/var/folders", "/var/folders"].iter().any(|place| inside(path, place)) {
            return None;
        }
        // The home folder itself, what lies above it, and the desktop are no projects. The Claude app works in rooms of its own.
        if inside(home, path) || inside(path, "/sessions") || ["Desktop", "Documents", "Downloads"].iter().any(|part| Path::new(home).join(part) == Path::new(path)) {
            return Some(String::new());
        }
        if let Some(root) = Path::new(path).ancestors().take_while(|folder| !inside(home, &folder.to_string_lossy())).find(|folder| folder.join(".git").exists()) {
            return Some(root.to_string_lossy().into_owned());
        }
        // A folder that is gone may have belonged to a house that is known.
        let old = self.houses.keys().filter(|key| !key.is_empty() && !Path::new(path).exists() && inside(path, key)).max_by_key(|key| key.len());
        Some(old.cloned().unwrap_or(path.into()))
    }

    /// Takes over what the logs say. A day that is known only grows. Says which houses are new.
    pub fn gather(&mut self, doctor: &Doctor, home: &str, ignored: &str) -> Vec<String> {
        let mut new = Vec::new();
        let mut sums: BTreeMap<(String, NaiveDate), (u64, u64)> = BTreeMap::new();
        let mut chats: Vec<_> = doctor.chats.values().filter(|chat| !chat.cwd.is_empty() && chat.born > 0).collect();
        // A folder comes before what lies in it.
        chats.sort_by(|a, b| (a.cwd.len(), &a.cwd, &a.id).cmp(&(b.cwd.len(), &b.cwd, &b.id)));
        for chat in chats {
            let Some(key) = self.key(&chat.cwd, home, ignored) else { continue };
            if !key.is_empty() && !self.houses.contains_key(&key) {
                new.push(key.clone());
            }
            let house = self.houses.entry(key.clone()).or_default();
            house.name = name(&key).into();
            if house.born == 0 || chat.born < house.born {
                (house.born, house.first) = (chat.born, chat.title.clone());
            }
            if chat.at > house.last || chat.at == house.last && chat.id > house.chat.1 {
                house.last = chat.at;
                house.chat = (chat.tool.title().to_lowercase(), chat.id.clone(), chat.cwd.clone(), chat.path.clone());
            }
            for (day, jobs, tokens) in chat.work() {
                let sum = sums.entry((key.clone(), day)).or_default();
                *sum = (sum.0 + jobs, sum.1 + tokens);
            }
        }
        for ((key, day), sum) in sums {
            let old = self.houses.entry(key).or_default().days.entry(day).or_default();
            *old = (old.0.max(sum.0), old.1.max(sum.1));
        }
        self.houses.entry(String::new()).or_default();
        new
    }

    pub fn told(&mut self, sessions: &[Session], asking: &[String], now: i64, today: NaiveDate, home: &str, ignored: &str) -> Vec<Told> {
        let busy: Vec<String> = sessions.iter().filter(|session| !session.done && now - session.at < 180).filter_map(|session| self.key(&session.cwd, home, ignored)).collect();
        self.houses
            .iter()
            .map(|(key, house)| Told {
                key: key.clone(),
                name: house.name.clone(),
                born: house.born,
                first: house.first.clone(),
                last: house.last,
                days: house.days.values().filter(|day| **day != (0, 0)).count() as u64,
                jobs: house.days.values().map(|day| day.0).sum(),
                tokens: house.days.values().map(|day| day.1).sum(),
                today: house.days.get(&today).map_or(0, |day| day.0),
                live: if !key.is_empty() && asking.contains(&house.name) { "wait" } else if busy.contains(key) { "work" } else { "" }.into(),
            })
            .collect()
    }
}

/// The words that go on with a chat. The log may be gone, then a new one begins in the same folder.
pub fn onward(tool: &str, id: &str, there: bool) -> Vec<String> {
    let plain = |id: &str| !id.is_empty() && !id.starts_with('-') && id.chars().all(|letter| letter.is_ascii_alphanumeric() || letter == '-');
    if tool == Tool::Codex.title().to_lowercase() {
        // The name of its log ends with the number of the chat.
        let stem = name(id).trim_end_matches(".jsonl");
        let number: String = stem.chars().skip(stem.chars().count().saturating_sub(36)).collect();
        return if there && number.len() == 36 && plain(&number) { vec!["resume".into(), number] } else { Vec::new() };
    }
    if there && plain(id) { vec!["--resume".into(), id.into()] } else { Vec::new() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logs::Reader;
    use chrono::{Local, TimeZone};

    #[test]
    fn as_on_the_mac() {
        let home = std::env::temp_dir().join(format!("kavra-town-{}", std::process::id()));
        let shared = concat!(env!("CARGO_MANIFEST_DIR"), "/../../shared/");
        let files: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(format!("{shared}town.json")).unwrap()).unwrap();
        for (name, rows) in files.as_object().unwrap() {
            let path = home.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, rows.as_array().unwrap().iter().map(|row| format!("{row}\n")).collect::<String>()).unwrap();
        }
        let now = Local.timestamp_opt(1_798_038_000, 0).unwrap();
        let mut reader = Reader::new(home.clone(), "");
        let sessions = reader.read(now).sessions;
        let mut town = Town::default();
        // An older day that the logs no longer know, and one where they know less.
        let old = |day| NaiveDate::from_ymd_opt(2026, 12, day).unwrap();
        town.houses.insert("/w/shop".into(), House { days: BTreeMap::from([(old(1), (7, 7000)), (old(23), (1, 999_999))]), ..House::default() });
        let mut new = town.gather(&reader.doctor, "/w", "/w/junk");
        new.sort();
        let again = town.gather(&reader.doctor, "/w", "/w/junk");
        let all = town.told(&sessions, &["blog".into()], now.timestamp(), now.date_naive(), "/w", "/w/junk").iter()
            .map(|house| format!("{}|{}|{}|{}|{}|{}|{}|{}|{}|{}", house.key, house.name, house.born, house.first, house.last, house.days, house.jobs, house.tokens, house.today, house.live))
            .collect::<Vec<_>>().join("\n");
        let _ = std::fs::remove_dir_all(home);
        let all = format!("{}\n{}\n{all}", new.join(","), again.len());
        if std::env::var_os("KAVRA_WRITE").is_some() {
            std::fs::write(format!("{shared}town.txt"), &all).unwrap();
        }
        assert_eq!(all, std::fs::read_to_string(format!("{shared}town.txt")).unwrap().replace("\r\n", "\n"));
        let text = serde_json::to_string(&town).unwrap();
        assert_eq!(serde_json::from_str::<Town>(&text).unwrap().houses, town.houses);
    }

    #[test]
    fn goes_on() {
        assert_eq!(onward("claude", "0a-1", true), ["--resume", "0a-1"]);
        assert!(onward("claude", "0a-1", false).is_empty());
        assert!(onward("claude", "x & calc", true).is_empty() && onward("claude", "--help", true).is_empty());
        assert_eq!(onward("codex", "C:\\u\\rollout-2026-12-23T10-00-00-01234567-89ab-cdef-0123-456789abcdef.jsonl", true), ["resume", "01234567-89ab-cdef-0123-456789abcdef"]);
        assert!(onward("codex", "C:\\u\\odd.jsonl", true).is_empty());
    }
}
