//! The token doctor: says when a chat has grown too big, and takes a note of it over to a new one. The numbers come from kavra_core::doctor.
use crate::config::{folder, note};
use crate::words::l;
use crate::{lock, news, shell, watch, KAVRA};
use kavra_core::doctor::{Line, BIG, STEP};
use kavra_core::logs::Reader;
use kavra_core::Tool;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

const NEW_WINDOW: u32 = 0x0000_0010;

/// The settings window has asked something.
static ASKED: AtomicBool = AtomicBool::new(false);
/// Up to which size the person does not want to hear about a chat.
static HUSHED: LazyLock<Mutex<HashMap<String, u64>>> = LazyLock::new(Mutex::default);

/// A chat that should make room for a new one.
#[derive(Clone, Debug, PartialEq)]
pub struct Big {
    pub line: Line,
    /// Claude Code can take the note over. With other tools it goes to the clipboard.
    pub fresh: bool,
    place: (Tool, String, String),
}

/// What the thread that reads the logs keeps for the doctor.
#[derive(Default)]
pub struct Watch {
    told: HashMap<String, u64>,
    since: Option<i64>,
}

fn level(context: u64) -> u64 {
    context.saturating_sub(BIG) / STEP + 1
}

impl Watch {
    pub fn look(&mut self, reader: &Reader, now: chrono::DateTime<chrono::Local>) -> Option<Big> {
        if self.since.is_none() {
            tidy(&folder().join("notes"));
        }
        let since = *self.since.get_or_insert(now.timestamp());
        if ASKED.swap(false, Relaxed) {
            self.answer(reader, now);
        }
        if !lock(&KAVRA.settings).grown {
            return None;
        }
        let (line, done) = reader.swollen(now.timestamp())?;
        let level = level(line.context);
        // Only when the AI is done, once for each size, and not about what was there before Kavra opened.
        if done && line.at >= since && self.told.get(&line.key).is_none_or(|told| *told < level) {
            self.told.insert(line.key.clone(), level);
            *lock(&KAVRA.notice) = Some(l(format!("The chat in {} has grown big. Click for a fresh one", line.name), format!("{} sohbeti şişti. Yenisi için tıkla", line.name)));
        }
        if lock(&HUSHED).get(&line.key).is_some_and(|hushed| *hushed >= level) {
            return None;
        }
        let place = reader.doctor.place(&line.key)?;
        let fresh = place.0 == Tool::Claude && Path::new(&place.2).is_dir() && shell::on_path("claude").is_some();
        Some(Big { line, fresh, place })
    }

    /// The settings window is a program of its own. It leaves its wish in a file, and finds the report in another one.
    fn answer(&self, reader: &Reader, now: chrono::DateTime<chrono::Local>) {
        let wish = folder().join("doctor-wish.json");
        let asked: Value = std::fs::read(&wish).ok().and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or(Value::Null);
        let _ = std::fs::remove_file(&wish);
        for (name, fresh) in [("fresh", true), ("copy", false)] {
            // Only a chat that Kavra has found itself. The window cannot name a file or a folder.
            if let Some(place) = asked[name].as_str().and_then(|key| reader.doctor.place(key)) {
                carry(place, fresh);
            }
        }
        let (today, week) = reader.look(now);
        let told = json!({ "today": today, "week": week, "claude": shell::on_path("claude").is_some(), "at": now.timestamp_millis() });
        let new = folder().join("doctor.new");
        if std::fs::write(&new, told.to_string()).is_ok() {
            let _ = std::fs::rename(new, folder().join("doctor.json"));
        }
    }
}

pub fn ask() {
    ASKED.store(true, Relaxed);
    watch::read_now();
}

impl Big {
    pub fn carry(self, fresh: bool) {
        self.hush();
        carry(self.place, fresh);
    }

    pub fn hush(&self) {
        lock(&HUSHED).insert(self.line.key.clone(), level(self.line.context));
        watch::read_now();
    }
}

fn say(text: impl Into<String>) {
    *lock(&KAVRA.notice) = Some(text.into());
    news();
}

fn carry((tool, log, cwd): (Tool, String, String), fresh: bool) {
    std::thread::spawn(move || {
        let Some(text) = kavra_core::handoff::notes(Path::new(&log), tool, &cwd, crate::words::turkish()) else {
            return say(l("There is nothing in this chat to take over", "Bu sohbette taşınacak bir şey yok"));
        };
        if fresh && tool == Tool::Claude {
            match open(&text, &cwd) {
                Ok(()) => return say(l("A new chat opens with the notes", "Yeni sohbet notlarla açılıyor")),
                Err(trouble) => note(&format!("new chat: {trouble}")),
            }
        }
        let copied = arboard::Clipboard::new().and_then(|mut board| board.set_text(text)).is_ok();
        say(if copied { l("The notes are copied. Paste them into a new chat", "Notlar kopyalandı. Yeni sohbete yapıştır") } else { l("The clipboard was busy. Try again", "Pano meşguldü. Yeniden dene") });
    });
}

/// Opens Claude Code in the project. The note lies in a folder of its own, and that is all it may read besides the project.
fn open(text: &str, cwd: &str) -> std::io::Result<()> {
    let missing = || std::io::Error::from(std::io::ErrorKind::NotFound);
    let claude = shell::on_path("claude").ok_or_else(missing)?;
    if !Path::new(cwd).is_dir() {
        return Err(missing());
    }
    let notes = folder().join("notes");
    tidy(&notes);
    let place: PathBuf = notes.join(chrono::Local::now().format("%Y%m%d-%H%M%S%3f").to_string());
    std::fs::create_dir_all(&place)?;
    let file = place.join("notes.md");
    std::fs::write(&file, text)?;
    let words = l("Read the notes of my last chat first:", "Önce son sohbetimin notlarını oku:");
    let then = l("Then say in two sentences where we stopped, and wait for me. Change nothing yet.", "Sonra nerede kaldığımızı iki cümleyle söyle ve beni bekle. Henüz bir şey değiştirme.");
    // Rust quotes every word by itself, for a .cmd file too. The words stand before --add-dir, which takes all that follows.
    Command::new(claude).arg(format!("{words} {} {then}", file.display())).arg("--add-dir").arg(&place).current_dir(cwd).env_remove("KAVRA_JOB").env(shell::STRICT.0, shell::STRICT.1).creation_flags(NEW_WINDOW).spawn().map(drop)
}

/// Notes are thrown away after a day.
fn tidy(notes: &Path) {
    for old in std::fs::read_dir(notes).into_iter().flatten().flatten() {
        let aged = old.metadata().and_then(|about| about.modified()).is_ok_and(|time| time.elapsed().is_ok_and(|age| age > Duration::from_secs(86400)));
        if aged {
            let _ = std::fs::remove_dir_all(old.path());
        }
    }
}
