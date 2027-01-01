pub mod across;
pub mod agents;
pub mod air;
pub mod alive;
pub mod antigravity;
pub mod calendar;
pub mod choices;
pub mod dock;
pub mod doctor;
pub mod door;
pub mod glance;
pub mod greet;
pub mod handoff;
pub mod jobs;
pub mod limits;
pub mod live;
pub mod logs;
pub mod market;
pub mod opencode;
pub mod places;
pub mod queue;
pub mod release;
pub mod risk;
pub mod search;
pub mod season;
pub mod signs;
pub mod store;
pub mod town;
pub mod week;
pub mod wire;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tool {
    Claude,
    Codex,
    Antigravity,
    Cursor,
    OpenCode,
    Copilot,
    Gemini,
    Kilo,
    Cline,
    Roo,
    Qwen,
    Kimi,
    Goose,
    Droid,
    OpenClaw,
    Pi,
    Hermes,
    Ollama,
    LmStudio,
}

impl Tool {
    pub const ALL: [Tool; 19] = [
        Tool::Claude, Tool::Codex, Tool::Antigravity, Tool::Cursor, Tool::OpenCode, Tool::Copilot, Tool::Gemini, Tool::Kilo, Tool::Cline, Tool::Roo, Tool::Qwen, Tool::Kimi, Tool::Goose,
        Tool::Droid, Tool::OpenClaw, Tool::Pi, Tool::Hermes, Tool::Ollama, Tool::LmStudio,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Tool::Claude => "Claude",
            Tool::Codex => "Codex",
            Tool::Antigravity => "Antigravity",
            Tool::Cursor => "Cursor",
            Tool::OpenCode => "OpenCode",
            Tool::Copilot => "Copilot",
            Tool::Gemini => "Gemini",
            Tool::Kilo => "Kilo",
            Tool::Cline => "Cline",
            Tool::Roo => "Roo Code",
            Tool::Qwen => "Qwen",
            Tool::Kimi => "Kimi",
            Tool::Goose => "Goose",
            Tool::Droid => "Droid",
            Tool::OpenClaw => "OpenClaw",
            Tool::Pi => "Pi",
            Tool::Hermes => "Hermes",
            Tool::Ollama => "Ollama",
            Tool::LmStudio => "LM Studio",
        }
    }

    fn homes(self) -> &'static [&'static str] {
        match self {
            Tool::Claude => &[".claude/projects"],
            Tool::Codex => &[".codex/sessions"],
            Tool::Antigravity => &[".gemini/antigravity", ".gemini/antigravity-ide", ".gemini/antigravity-cli"],
            Tool::Cursor => &[".cursor"],
            Tool::OpenCode => &[".local/share/opencode/opencode.db"],
            Tool::Copilot => &[".copilot/session-state"],
            Tool::Gemini => &[".gemini/tmp"],
            Tool::Kilo => &[".local/share/kilo"],
            Tool::Cline => &[".cline/data"],
            Tool::Roo => &[],
            Tool::Qwen => &[".qwen"],
            Tool::Kimi => &[".kimi", ".kimi-code"],
            Tool::Goose => &[".local/share/goose", "AppData/Roaming/Block/goose"],
            Tool::Droid => &[".factory"],
            Tool::OpenClaw => &[".openclaw"],
            Tool::Pi => &[".pi/agent"],
            Tool::Hermes => &[".hermes/state.db"],
            Tool::Ollama => &[".ollama"],
            Tool::LmStudio => &[".lmstudio"],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Tokens {
    pub input: u64,
    pub output: u64,
    pub cached: u64,
}

impl Tokens {
    pub fn fresh(self) -> u64 {
        self.input + self.output
    }

    pub fn add(self, other: Tokens) -> Tokens {
        Tokens { input: self.input + other.input, output: self.output + other.output, cached: self.cached + other.cached }
    }
}

pub struct Spend {
    pub key: String,
    /// Seconds since 1970.
    pub at: i64,
    pub tokens: Tokens,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Session {
    pub tool: Tool,
    pub id: String,
    pub cwd: String,
    pub prompt: String,
    pub file: String,
    /// What was changed since the last request: the files, and the lines of the first few edits.
    pub files: Vec<String>,
    pub edits: Vec<(String, String)>,
    pub at: i64,
    pub done: bool,
}

impl Session {
    pub fn new(tool: Tool, id: &str) -> Session {
        Session { tool, id: id.into(), cwd: String::new(), prompt: String::new(), file: String::new(), files: Vec::new(), edits: Vec::new(), at: 0, done: false }
    }

    pub fn begin(&mut self, text: &str, at: i64) {
        self.prompt = text.trim().chars().take(400).collect();
        self.file.clear();
        self.files.clear();
        self.edits.clear();
        self.done = false;
        self.at = self.at.max(at);
    }

    pub fn touch(&mut self, file: &str, text: &str, at: i64) {
        let inside = file.strip_prefix(self.cwd.as_str()).filter(|_| !self.cwd.is_empty()).map(|rest| rest.trim_start_matches(['/', '\\'])).filter(|rest| !rest.is_empty()).unwrap_or(file).to_string();
        self.files.retain(|known| *known != inside);
        if self.edits.len() < 12 && !text.is_empty() && !private(&inside) {
            self.edits.push((inside.clone(), text.chars().take(1500).collect()));
        }
        self.files.push(inside);
        self.file = file.rsplit(['/', '\\']).next().unwrap_or(file).into();
        self.at = self.at.max(at);
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Row {
    pub tool: String,
    pub title: String,
    pub today: Tokens,
    pub week: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Snapshot {
    pub rows: Vec<Row>,
    /// The Monday this week began with.
    #[serde(skip)]
    pub from: chrono::NaiveDate,
    /// Monday first.
    pub days: [u64; 7],
    pub sessions: Vec<Session>,
    pub projects: usize,
    pub working: bool,
    /// The tokens of the last five minutes.
    pub now: u64,
    /// AI tools that are on this computer and write no tokens anywhere.
    pub others: Vec<String>,
}

/// Files whose lines are nobody's business, not even on the own screen.
pub fn private(path: &str) -> bool {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path).to_lowercase();
    name.starts_with(".env") || name.contains("secret") || name.contains("credential") || [".pem", ".key", ".p8", ".p12", ".pfx", ".keystore", ".jks"].iter().any(|end| name.ends_with(end))
}

/// What a tool replaced with what, line by line.
pub fn change(input: &serde_json::Value) -> String {
    let lines = |name: &str, sign: &str| input[name].as_str().unwrap_or("").lines().map(|line| format!("{sign} {line}\n")).collect::<String>();
    lines("old_string", "-") + &lines("new_string", "+")
}

/// A name that Windows takes and that cannot lead out of the folder.
pub fn clean(name: &str) -> String {
    let name: String = name.rsplit(['/', '\\']).next().unwrap_or("").chars().filter(|letter| !letter.is_control() && !"<>:\"|?*".contains(*letter)).take(120).collect();
    let name = name.trim_matches([' ', '.']).to_string();
    let stem = name.split('.').next().unwrap_or("").trim().to_uppercase();
    let taken = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str()) || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")));
    if name.is_empty() { "kavra".into() } else if taken { format!("_{name}") } else { name }
}

#[cfg(test)]
mod tests {
    #[test]
    fn names() {
        for (raw, good) in [("..\\..\\evil.exe", "evil.exe"), ("a:b?.txt", "ab.txt"), ("con.txt", "_con.txt"), ("..", "kavra"), ("ödev.pdf", "ödev.pdf")] {
            assert_eq!(super::clean(raw), good);
        }
    }
}
