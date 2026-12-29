//! The city on this computer: gathers the houses from the logs and answers the city's window. What a house is stands in kavra_core::town.
use crate::config::{folder, home, note};
use crate::words::l;
use crate::{lock, shell, watch, KAVRA};
use chrono::{DateTime, Datelike, Local, NaiveDate};
use kavra_core::doctor::Doctor;
use kavra_core::logs::Reader;
use kavra_core::town::{onward, Town};
use kavra_core::Session;
use serde_json::{json, Value};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const NEW_WINDOW: u32 = 0x0000_0010;
static ASKED: AtomicBool = AtomicBool::new(false);
/// Somebody has just come to the computer.
static HELLO: AtomicBool = AtomicBool::new(true);
/// The house to go on with, from the greeting.
static WISH: Mutex<Option<String>> = Mutex::new(None);
/// What the logs of the last weeks say, read once when the city is founded.
static PAST: Mutex<Option<Doctor>> = Mutex::new(None);

#[derive(Default)]
pub struct Watch {
    town: Option<Town>,
    /// The logs of the weeks before are in.
    settled: bool,
    saved: Option<Instant>,
}

pub fn ask() {
    ASKED.store(true, Relaxed);
    watch::read_now();
}

/// The person is back: the computer was started, unlocked or woken.
pub fn back() {
    HELLO.store(true, Relaxed);
    watch::read_now();
}

pub fn go(key: String) {
    *lock(&WISH) = Some(key);
    watch::read_now();
}

/// Greets once in each part of the day, and never over a game, the lock screen or the first questions.
fn greet(town: &Town, now: DateTime<Local>) {
    let ready = { let settings = lock(&KAVRA.settings); (settings.greet, !settings.asking() && settings.tour == 0) };
    if !HELLO.load(Relaxed) || !ready.1 || KAVRA.full.load(Relaxed) || shell::locked() {
        return;
    }
    HELLO.store(false, Relaxed);
    let (key, place) = (kavra_core::greet::key(now), folder().join("greet.txt"));
    if ready.0 && std::fs::read_to_string(&place).ok().as_deref() != Some(key.as_str()) && std::fs::write(place, key).is_ok() {
        *lock(&KAVRA.greet) = Some(kavra_core::greet::word(town, now, crate::words::turkish()));
        crate::news();
    }
}

pub fn write(name: &str, text: &str) -> bool {
    let (new, place) = (folder().join(format!("{name}.new")), folder().join(format!("{name}.json")));
    std::fs::write(&new, text).is_ok() && std::fs::rename(new, place).is_ok()
}

impl Watch {
    pub fn look(&mut self, reader: &Reader, sessions: &[Session], now: DateTime<Local>) {
        let (home, ignored) = (home().to_string_lossy().into_owned(), std::env::temp_dir().to_string_lossy().trim_end_matches('\\').to_string());
        let town = self.town.get_or_insert_with(|| {
            let kept: Option<Town> = std::fs::read(folder().join("city.json")).ok().and_then(|data| serde_json::from_slice(&data).ok());
            self.settled = kept.is_some();
            if kept.is_none() {
                std::thread::spawn(move || {
                    let from: NaiveDate = now.date_naive() - chrono::Days::new(60);
                    *lock(&PAST) = Some(Reader::weeks(crate::config::home(), from, now));
                    watch::read_now();
                });
            }
            kept.unwrap_or_default()
        });
        let before = town.clone();
        let new = town.gather(&reader.doctor, &home, &ignored);
        if let Some(past) = lock(&PAST).take() {
            town.gather(&past, &home, &ignored);
            self.settled = true;
        } else if self.settled {
            if let Some(house) = new.iter().filter_map(|key| town.houses.get(key)).find(|house| !house.name.is_empty() && now.timestamp() - house.born < 3600) {
                *lock(&KAVRA.notice) = Some(l(format!("{} has a house in your city", house.name), format!("{} için şehrine ev kuruldu", house.name)));
            }
        }
        let asked = ASKED.swap(false, Relaxed);
        // The logs are written all the time while an AI works. The file can wait a minute, everything in it can be counted again.
        if self.settled && before.houses != town.houses && (asked || !new.is_empty() || self.saved.is_none_or(|time| time.elapsed() > Duration::from_secs(60))) {
            self.saved = Some(Instant::now());
            if !serde_json::to_string(town).is_ok_and(|text| write("city", &text)) {
                note("the city could not be saved");
            }
        }
        if let Some((key, house)) = lock(&WISH).take().and_then(|key| town.houses.get_key_value(&key)) {
            open(key, &house.chat);
        }
        if self.settled {
            greet(town, now);
        }
        if asked {
            let wish = folder().join("town-wish.json");
            let wanted: Value = std::fs::read(&wish).ok().and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or(Value::Null);
            let _ = std::fs::remove_file(&wish);
            // Only a house of this city. The window cannot name a folder or a program.
            if let Some(house) = wanted["open"].as_str().and_then(|key| town.houses.get_key_value(key)) {
                open(house.0, &house.1.chat);
            }
            let asking: Vec<String> = lock(&KAVRA.asks).iter().map(|ask| ask.project.clone()).collect();
            let houses = town.told(sessions, &asking, now.timestamp(), now.date_naive(), &home, &ignored);
            write("town", &json!({ "houses": houses, "settled": self.settled, "snow": lock(&KAVRA.settings).season && kavra_core::season::snows(now.month(), now.day()), "at": now.timestamp_millis() }).to_string());
        }
    }
}

/// Goes on with the newest chat of a project. Without the tool, or without a chat, the folder opens.
fn open(key: &str, (tool, id, cwd, log): &(String, String, String, String)) {
    let there = Path::new(log).is_file();
    let place = if Path::new(cwd).is_dir() { cwd.as_str() } else { key };
    if !Path::new(place).is_dir() {
        *lock(&KAVRA.notice) = Some(l("This folder is no longer there", "Bu klasör artık yerinde yok").into());
        return crate::news();
    }
    let program = ["claude", "codex"].contains(&tool.as_str()).then(|| shell::on_path(tool)).flatten();
    let started = program.map(|program| Command::new(program).args(onward(tool, id, there)).current_dir(place).env_remove("KAVRA_JOB").env(shell::STRICT.0, shell::STRICT.1).creation_flags(NEW_WINDOW).spawn());
    match started {
        Some(Ok(_)) => {}
        Some(Err(trouble)) => note(&format!("going on: {trouble}")),
        None => drop(shell::open(place)),
    }
}

/// How the houses look and where they stand. The page made it up, so it is only kept, not understood.
pub fn looks() -> Value {
    std::fs::read(folder().join("city-look.json")).ok().and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or(Value::Null)
}

pub fn keep(looks: &Value) -> bool {
    let text = looks.to_string();
    looks.is_object() && text.len() < 2_000_000 && write("city-look", &text)
}

/// The city in 3D is a page in the browser. What it shows stands behind the # of the address, and that part never leaves the browser.
pub fn web(data: &str) -> bool {
    let plain = (4..2000).contains(&data.len()) && data.bytes().all(|sign| sign.is_ascii_alphanumeric() || sign == b'-' || sign == b'_');
    plain && shell::open(&format!("{}/city/#{data}", crate::phone::SHARED))
}

/// The picture of the city, drawn by the page.
pub fn picture(data: &str) -> bool {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let Some(png) = data.strip_prefix("data:image/png;base64,").and_then(|text| STANDARD.decode(text).ok()).filter(|png| png.starts_with(b"\x89PNG") && png.len() < 30_000_000) else { return false };
    let desk = home().join("Pictures");
    let desk = if desk.is_dir() { desk } else { folder() };
    let path = desk.join(format!("Kavra {}.png", l(format!("city {}", Local::now().format("%Y-%m-%d")), format!("şehir {}", Local::now().format("%Y-%m-%d")))));
    let done = std::fs::write(&path, png).is_ok();
    if done {
        shell::com();
        shell::open(&path.to_string_lossy());
    }
    done
}
