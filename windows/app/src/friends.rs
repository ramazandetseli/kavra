//! Friends who see each other's cities. The rules and the locks are in kavra_core::friends; here are the server, the file, and when to do something.
//! Only the bar does this, on one thread that is there while there are friends. The city's window asks it.
use crate::config::{folder, note};
use crate::words::l;
use crate::{lock, phone, wire, KAVRA};
use chrono::Local;
use kavra_core::friends::{clean, Book, Boxes, News};
use kavra_core::town::Town;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use std::thread::{park_timeout, Thread};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};

static THREAD: Mutex<Option<Thread>> = Mutex::new(None);
static ASKED: AtomicBool = AtomicBool::new(false);

/// With the computer's start: only if there are friends.
pub fn start() {
    if folder().join("friends.key").exists() {
        wake();
    }
}

/// The city's window wants to know, or has a wish.
pub fn ask() {
    ASKED.store(true, Relaxed);
    wake();
}

fn wake() {
    let mut thread = lock(&THREAD);
    match &*thread {
        Some(thread) => thread.unpark(),
        None => *thread = Some(std::thread::spawn(run).thread().clone()),
    }
}

/// Windows locks the file with the person's sign-in, so a copy of it is worth nothing on another computer.
fn guard(data: &[u8], open: bool) -> Option<Vec<u8>> {
    let given = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
    let mut made = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if open {
            CryptUnprotectData(&given, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut made).ok()?;
        } else {
            CryptProtectData(&given, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut made).ok()?;
        }
        let all = std::slice::from_raw_parts(made.pbData, made.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(made.pbData as *mut _)));
        Some(all)
    }
}

fn load() -> Book {
    let place = folder().join("friends.key");
    let Ok(data) = std::fs::read(&place) else { return Book::default() };
    match guard(&data, true).and_then(|data| serde_json::from_slice(&data).ok()) {
        Some(book) => book,
        None => {
            note("the friends could not be read, they are kept in friends.old");
            let _ = std::fs::rename(&place, folder().join("friends.old"));
            Book::default()
        }
    }
}

fn save(text: &str) -> bool {
    let (new, place) = (folder().join("friends.new"), folder().join("friends.key"));
    guard(text.as_bytes(), false).is_some_and(|data| std::fs::write(&new, data).is_ok() && std::fs::rename(new, place).is_ok())
}

struct Server(String);

impl Boxes for Server {
    fn take(&mut self, place: &str) -> Option<(u32, Vec<u8>)> {
        wire::ask(&self.0, "", "GET", &format!("/box/{place}"), "", &[]).map(|answer| (answer.code, answer.body))
    }
    fn put(&mut self, place: &str, pen: &str, data: &[u8], brief: bool) -> Option<u32> {
        wire::ask(&self.0, "", "PUT", &format!("/box/{place}"), &format!("X-Pen: {pen}\r\n{}", if brief { "X-Days: 1\r\n" } else { "" }), data).map(|answer| answer.code)
    }
    fn empty(&mut self, place: &str, pen: &str) -> Option<u32> {
        wire::ask(&self.0, "", "DELETE", &format!("/box/{place}"), &format!("X-Pen: {pen}\r\n"), &[]).map(|answer| answer.code)
    }
}

/// Does what the page wishes. Says whether it could.
fn wish(book: &mut Book, wish: &Value, now: i64) -> bool {
    let id = wish["id"].as_str().unwrap_or("");
    match wish["do"].as_str() {
        Some("me") => {
            book.me = clean(wish["name"].as_str().unwrap_or(""));
            !book.me.is_empty()
        }
        Some("invite") => book.invite(now),
        Some("join") => book.join(wish["link"].as_str().unwrap_or(""), now),
        Some("yes") => { book.yes(id, now); true }
        Some("no") => { book.no(id, now); true }
        Some("names") => { book.names(id, wish["on"] == true); true }
        _ => true,
    }
}

fn run() {
    let mut book = load();
    let mut kept = serde_json::to_string(&book).unwrap_or_default();
    let mut open: Option<Instant> = None;
    let wait = std::env::var("KAVRA_FRIENDS_WAIT").ok().and_then(|text| text.parse().ok()).unwrap_or(1800);
    loop {
        if ASKED.swap(false, Relaxed) {
            open = Some(Instant::now());
            let place = folder().join("friends-wish.json");
            let wanted: Value = std::fs::read(&place).ok().and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or(Value::Null);
            let _ = std::fs::remove_file(&place);
            let good = wish(&mut book, &wanted, Local::now().timestamp());
            let mut told = book.told(phone::SHARED, wanted["visit"].as_str().unwrap_or(""));
            told["good"] = json!(good);
            told["at"] = json!(Local::now().timestamp_millis());
            crate::town::write("friends", &told.to_string());
        }
        // The page asks every few seconds while it is open.
        let looking = open.is_some_and(|time| time.elapsed() < Duration::from_secs(15));
        let mut did = false;
        if let Some(server) = phone::relay().filter(|_| book.busy()) {
            let town: Option<Town> = std::fs::read(folder().join("city.json")).ok().and_then(|data| serde_json::from_slice(&data).ok());
            let looks = crate::town::looks();
            let (some, news) = book.step(&mut Server(server), town.as_ref().map(|town| (&town.houses, &looks)), looking, wait, Local::now());
            did = some;
            if let Some(news) = news {
                *lock(&KAVRA.notice) = Some(match news {
                    News::Met(name) => l(format!("{name} is here. Open your city and compare the signs"), format!("{name} geldi. Şehrini açıp işaretleri karşılaştır")),
                    News::Friend(name) => l(format!("You can visit {name}'s city now"), format!("Artık {name} adlı arkadaşının şehrini gezebilirsin")),
                });
                crate::news();
            }
        }
        let text = serde_json::to_string(&book).unwrap_or_default();
        if text != kept {
            // Without anybody in it, only the name is left, and that needs no thread at the next start.
            let done = if book.busy() || !book.me.is_empty() { save(&text) } else { true };
            if done { kept = text } else { note("the friends could not be saved") }
        }
        if ASKED.load(Relaxed) || did {
            continue;
        }
        if !book.busy() && !looking {
            let mut thread = lock(&THREAD);
            if !ASKED.load(Relaxed) {
                // What the window was told needs to stay nowhere.
                let _ = std::fs::remove_file(folder().join("friends.json"));
                *thread = None;
                return;
            }
        } else {
            if !looking && open.take().is_some() {
                let _ = std::fs::remove_file(folder().join("friends.json"));
                book.friends.iter_mut().for_each(|friend| friend.city = None);
            }
            let pause = book.pause(Local::now().timestamp(), looking, wait);
            park_timeout(Duration::from_secs(if looking { pause.min(15) } else { pause } as u64));
        }
    }
}
