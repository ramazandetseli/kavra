//! Jobs from the phone. Claude Code does them in one of the person's projects. Every command asks on the phone, nothing is deleted, and a copy is made first.
use crate::config::{folder, note};
use crate::phone::Saved;
use crate::words::l;
use crate::{lock, KAVRA};
use kavra_core::risk::{risks, Place, Risk};
use kavra_core::queue::{split, Queue, Wish, MARGIN, MOST as LINE};
use kavra_core::jobs::{SHOWN, again, clip, events, look, request, rules, surplus, verdict, Event};
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{LazyLock, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

const NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Running,
    Finished,
    Failed,
    Stopped,
    /// The limit is used up, and it goes on by itself when that renews.
    Waiting,
}

#[derive(Clone, Debug)]
struct Job {
    name: String,
    path: PathBuf,
    state: State,
    session: Option<String>,
    doing: String,
    answer: String,
    files: BTreeSet<String>,
    copy: Option<PathBuf>,
    process: u32,
    card: i64,
    /// What was asked last, and the place in the line it came from.
    goal: String,
    wish: Option<Wish>,
    /// Grows with every start, so that one that was stopped and still tidies up does not speak for the next one.
    round: u32,
}

/// Why a job did not finish.
enum End {
    Limit(Option<i64>),
    Trouble(String),
}

#[derive(Default)]
struct Desk {
    next: u32,
    drafts: HashMap<u32, (String, Vec<PathBuf>)>,
    jobs: HashMap<u32, Job>,
    /// The next message belongs to this job.
    follow: Option<u32>,
    queue: Queue,
    /// Something looks every few seconds whether the next one may start.
    beating: bool,
    /// Kavra is closing. What waits stays as it is.
    ending: bool,
}

static DESK: LazyLock<Mutex<Desk>> = LazyLock::new(Mutex::default);

fn button(text: impl Into<String>, data: String) -> Value {
    json!({ "text": text.into(), "callback_data": data })
}

fn name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.to_string_lossy().into_owned(), |name| name.to_string_lossy().into_owned())
}

// ---- what comes from the phone

/// A message that starts a job, or goes on with one. Says whether it was one.
pub fn hear(saved: &Saved, text: &str) -> bool {
    let word = text.split_whitespace().next().unwrap_or("").to_lowercase();
    let follow = lock(&DESK).follow.take();
    if ["/job", "/is", "/iş"].contains(&word.as_str()) {
        let goal = text[text.split_whitespace().next().unwrap_or("").len()..].trim();
        if goal.is_empty() {
            saved.write(l("Write the job after it: /job run the tests", "İşi yanına yaz: /is testleri çalıştır"), None);
        } else {
            draft(saved, goal);
        }
        return true;
    }
    if let Some(id) = follow {
        start(saved.clone(), id, text.into());
        return true;
    }
    false
}

/// Offers to make a job of a text that went to the clipboard.
pub fn offer(text: &str) -> Value {
    let mut desk = lock(&DESK);
    desk.next += 1;
    let id = desk.next;
    desk.drafts.insert(id, (text.into(), vec![]));
    if desk.drafts.len() > 20 {
        let old = desk.drafts.keys().min().copied();
        old.and_then(|old| desk.drafts.remove(&old));
    }
    json!({ "inline_keyboard": [[button(l("Give it to Claude as a job", "Claude'a iş olarak ver"), format!("task:{id}"))]] })
}

pub fn draft(saved: &Saved, goal: &str) {
    let mut seen = std::collections::HashSet::new();
    let sessions = lock(&KAVRA.facts).snapshot.sessions.clone();
    let places: Vec<PathBuf> = sessions.iter().filter(|work| !work.cwd.is_empty() && seen.insert(work.cwd.to_lowercase())).map(|work| PathBuf::from(&work.cwd)).filter(|path| path.is_dir()).take(8).collect();
    if places.is_empty() {
        return saved.write(l("I know no project yet. Use Claude Code once in a project on the computer, then it shows up here.", "Henüz bildiğim proje yok. Bilgisayarda bir projede Claude Code'u bir kez kullan, sonra burada görünür."), None);
    }
    let id = {
        let mut desk = lock(&DESK);
        desk.next += 1;
        let id = desk.next;
        desk.drafts.insert(id, (goal.into(), places.clone()));
        id
    };
    let mut rows: Vec<Value> = places.iter().enumerate().map(|(at, path)| json!([button(clip(&name(path), 40), format!("go:{id}:{at}"))])).collect();
    rows.push(json!([button(l("Cancel", "Vazgeç"), format!("drop:{id}"))]));
    let many = split(goal).len();
    let question = if many > 1 { l(format!("{many} jobs, one after another. Where?"), format!("{many} iş, sırayla yapacağım. Nerede yapayım?")) } else { l("Where should I do it?", "Nerede yapayım?").into() };
    saved.write(&format!("{question}\n\n{}", clip(goal, 300)), Some(json!({ "inline_keyboard": rows })));
}

pub fn list(saved: &Saved) {
    let (jobs, waiting) = {
        let desk = lock(&DESK);
        (desk.jobs.clone(), !desk.queue.wishes.is_empty())
    };
    if jobs.is_empty() && !waiting {
        return saved.write(l("No jobs yet. Start one with /job and what you want done.", "Henüz iş yok. Başlatmak için /is yazıp yanına ne istediğini ekle."), None);
    }
    let mut ids: Vec<u32> = jobs.keys().copied().collect();
    ids.sort_unstable();
    for id in ids.iter().rev().take(5).rev() {
        saved.write(&words(&jobs[id]), Some(buttons(*id, &jobs[id])));
    }
    show_line(saved, None, None);
}

/// A button on one of our messages. Says whether it was ours.
pub fn press(saved: &Saved, data: &str, message: i64) -> bool {
    let parts: Vec<&str> = data.split(':').collect();
    let number = |at: usize| parts.get(at).and_then(|part| part.parse::<u32>().ok());
    match (parts[0], number(1)) {
        ("task", Some(id)) => {
            let old = lock(&DESK).drafts.remove(&id);
            match old {
                Some((text, _)) => draft(saved, &text),
                None => saved.rewrite(message, l("This is too old. Send the text again.", "Bu eskimiş. Metni yeniden gönder."), None),
            }
        }
        ("drop", id) => {
            id.and_then(|id| lock(&DESK).drafts.remove(&id));
            saved.rewrite(message, l("Cancelled.", "Vazgeçildi."), None);
        }
        ("go" | "now" | "line", Some(id)) => {
            let Some((goal, places)) = lock(&DESK).drafts.remove(&id) else {
                saved.rewrite(message, l("This is too old. Send the text again.", "Bu eskimiş. Metni yeniden gönder."), None);
                return true;
            };
            let Some(path) = number(2).and_then(|at| places.get(at as usize)).cloned() else { return true };
            let running = lock(&DESK).jobs.values().filter(|job| job.state == State::Running).map(|job| job.path.clone()).collect::<Vec<_>>();
            let texts = split(&goal);
            let holding = lock(&DESK).queue.holding(now());
            if texts.len() > 1 || parts[0] == "line" || holding || running.contains(&path) {
                enqueue(saved, texts, &path, Some(message));
                return true;
            }
            if !running.is_empty() && parts[0] == "go" || running.len() >= 3 {
                let place = parts.get(2).copied().unwrap_or("0");
                let mut row = vec![button(l("Put it in line", "Sıraya koy"), format!("line:{id}:{place}"))];
                if running.len() < 3 {
                    row.push(button(l("Start now", "Şimdi başlat"), format!("now:{id}:{place}")));
                }
                let text = format!("{}: {}\n\n{}", name(&path), clip(&goal, 1000), l("Another job is running.", "Şu an başka bir iş çalışıyor."));
                lock(&DESK).drafts.insert(id, (goal, places));
                saved.rewrite(message, &text, Some(json!({ "inline_keyboard": [row, [button(l("Cancel", "Vazgeç"), format!("drop:{id}"))]] })));
                return true;
            }
            saved.rewrite(message, &format!("{}: {}", name(&path), clip(&goal, 1000)), None);
            let id = {
                let mut desk = lock(&DESK);
                desk.next += 1;
                let id = desk.next;
                desk.jobs.insert(id, Job { name: name(&path), path, state: State::Finished, session: None, doing: String::new(), answer: String::new(), files: BTreeSet::new(), copy: None, process: 0, card: 0, goal: String::new(), wish: None, round: 0 });
                id
            };
            start(saved.clone(), id, goal);
        }
        ("qgo", _) => {
            {
                let queue = &mut lock(&DESK).queue;
                queue.paused = false;
                queue.wishes.iter_mut().for_each(|wish| wish.tries = wish.tries.min(1));
            }
            keep_line();
            pump();
            show_line(saved, Some(message), None);
        }
        ("qwait", _) => {
            lock(&DESK).queue.paused = true;
            keep_line();
            show_line(saved, Some(message), None);
        }
        ("qdel", Some(id)) => {
            lock(&DESK).queue.wishes.retain(|wish| wish.id != id);
            keep_line();
            show_line(saved, Some(message), None);
        }
        ("qnone", _) => {
            let old = std::mem::take(&mut lock(&DESK).queue.wishes);
            lock(&DESK).queue.paused = false;
            keep_line();
            let text = if old.is_empty() { l("Nothing is waiting.", "Sırada iş yok.").into() } else { format!("{}\n\n{}", l("I emptied the line. These will not run:", "Sırayı boşalttım. Bunlar yapılmayacak:"), numbered(&old)) };
            saved.rewrite(message, &text, None);
        }
        ("stop", Some(id)) => stop(id),
        ("more", Some(id)) => {
            let job = lock(&DESK).jobs.get(&id).cloned();
            if let Some(job) = job.filter(|job| job.state != State::Running) {
                lock(&DESK).follow = Some(id);
                saved.write(&l(format!("Write what comes next in {}.", job.name), format!("{} için sıradaki isteğini yaz.", job.name)), None);
            }
        }
        ("diff", Some(id)) => {
            let job = lock(&DESK).jobs.get(&id).cloned();
            if let Some(job) = job {
                saved.write(&changes(&job), None);
            }
        }
        ("undo", Some(id)) => {
            let job = lock(&DESK).jobs.get(&id).cloned();
            if let Some(job) = job.filter(|job| job.state != State::Running && job.copy.is_some()) {
                let text = l(
                    format!("Put {} back to how it was before this job? Your own changes since then go back too. What disappears is moved into Kavra's folder and stays there for 30 days.", job.name),
                    format!("{} bu işten önceki haline dönsün mü? O zamandan beri senin yaptıkların da geri alınır. Kaybolan dosyalar Kavra'nın klasörüne taşınır ve 30 gün orada kalır.", job.name),
                );
                saved.write(&text, Some(json!({ "inline_keyboard": [[button(l("Yes, undo", "Evet, geri al"), format!("back:{id}")), button(l("No", "Hayır"), "drop:0".into())]] })));
            }
        }
        ("back", Some(id)) => {
            let job = lock(&DESK).jobs.get(&id).cloned();
            if let Some((job, copy)) = job.filter(|job| job.state != State::Running).and_then(|job| job.copy.clone().map(|copy| (job, copy))) {
                if !copy.is_dir() {
                    saved.rewrite(message, l("The copy from before this job is no longer there, because newer ones took its place. I changed nothing.", "Bu işten önceki yedek artık yok, yerini yenileri aldı. Hiçbir şeye dokunmadım."), None);
                    return true;
                }
                saved.rewrite(message, l("Undoing…", "Geri alıyorum…"), None);
                let text = match restore(&copy, &job.path) {
                    Ok(aside) => l(format!("{} is back to how it was before the job. What was there in between is in {}", job.name, aside.display()), format!("{} işten önceki haline döndü. Aradaki hali burada: {}", job.name, aside.display())),
                    Err(trouble) => {
                        note(&format!("undo: {trouble}"));
                        l(format!("I could not undo all of it. Nothing was lost: the copy is in {}", copy.display()), format!("Hepsini geri alamadım. Bir şey kaybolmadı, yedek burada: {}", copy.display()))
                    }
                };
                saved.rewrite(message, &text, None);
            }
        }
        ("yes" | "no" | "sure", _) => decide(saved, parts.get(1).copied().unwrap_or(""), parts[0] != "no", parts[0] == "sure", message),
        _ => return false,
    }
    true
}

// ---- the work

fn words(job: &Job) -> String {
    let head = match job.state {
        State::Running => l(format!("Working on {}", job.name), format!("{} üzerinde çalışıyor", job.name)),
        State::Finished => l(format!("Done: {}", job.name), format!("Bitti: {}", job.name)),
        State::Failed => l(format!("Did not finish: {}", job.name), format!("Tamamlanamadı: {}", job.name)),
        State::Stopped => l(format!("Stopped: {}", job.name), format!("Durduruldu: {}", job.name)),
        State::Waiting => l(format!("Waiting for the limit: {}", job.name), format!("Limit bekliyor: {}", job.name)),
    };
    let more = if job.state == State::Running { &job.doing } else { &job.answer };
    let files = if job.state != State::Running && !job.files.is_empty() { l(format!("\n\n{} files changed", job.files.len()), format!("\n\n{} dosya değişti", job.files.len())) } else { String::new() };
    if more.is_empty() { head + &files } else { format!("{head}\n\n{more}{files}") }
}

fn buttons(id: u32, job: &Job) -> Value {
    if job.state == State::Running {
        return json!({ "inline_keyboard": [[button(l("Stop", "Durdur"), format!("stop:{id}"))]] });
    }
    let mut first = vec![button(l("Go on", "Devam et"), format!("more:{id}"))];
    if !job.files.is_empty() {
        first.push(button(l("Changes", "Değişiklikler"), format!("diff:{id}")));
    }
    let mut rows = vec![json!(first)];
    if job.copy.is_some() {
        rows.push(json!([button(l("Undo", "Geri al"), format!("undo:{id}"))]));
    }
    json!({ "inline_keyboard": rows })
}

fn asks() -> PathBuf {
    folder().join("asks")
}

fn start(saved: Saved, id: u32, goal: String) {
    let round = {
        let mut desk = lock(&DESK);
        let Some(job) = desk.jobs.get_mut(&id).filter(|job| job.state != State::Running) else { return };
        (job.state, job.doing, job.answer) = (State::Running, String::new(), String::new());
        job.goal = goal.clone();
        job.files.clear();
        job.process = 0;
        job.round += 1;
        job.round
    };
    std::thread::spawn(move || {
        crate::words::to_phone();
        crate::lid::tend();
        let job = lock(&DESK).jobs[&id].clone();
        let card = saved.write_id(&words(&job), Some(buttons(id, &job)));
        change(id, |job| job.card = card);
        // One that goes on after the limit keeps the copy from before it began, so undo takes all of it back.
        let kept = job.wish.as_ref().and_then(|wish| wish.copy.clone()).filter(|copy| copy.is_dir());
        let end = match kept.map_or_else(|| save(&job.path, &|| runs(id, round)), Ok) {
            // Somebody pressed Stop while the copy was made.
            _ if !runs(id, round) => Err(End::Trouble(String::new())),
            Err(trouble) => {
                note(&format!("backup: {trouble}"));
                Err(End::Trouble(l(format!("I could not make a copy of {} first, so I did not start. Is it very big, or is the disk full?", job.name), format!("{} önce yedeklenemedi, bu yüzden başlamadım. Çok büyük olabilir ya da disk dolu olabilir.", job.name))))
            }
            Ok(copy) => {
                change(id, |job| job.copy = Some(copy));
                run(&saved, id, round, &goal)
            }
        };
        // It was stopped and has already begun anew. That one tells the rest.
        if lock(&DESK).jobs.get(&id).is_none_or(|job| job.round != round) {
            return;
        }
        change(id, |job| {
            let stopped = job.state != State::Running;
            if !stopped {
                job.state = match &end {
                    Ok(()) => State::Finished,
                    Err(End::Limit(_)) => State::Waiting,
                    Err(End::Trouble(_)) => State::Failed,
                };
            }
            job.process = 0;
            if let (Err(End::Trouble(trouble)), false) = (&end, stopped) {
                job.answer = trouble.clone();
            }
        });
        if lock(&DESK).ending {
            return;
        }
        let job = lock(&DESK).jobs[&id].clone();
        if card != 0 {
            saved.rewrite(card, &words(&Job { answer: String::new(), files: BTreeSet::new(), ..job.clone() }), None);
        }
        if job.state != State::Waiting {
            saved.write(&words(&job), Some(buttons(id, &job)));
        }
        settle(&saved, id, match end { Err(End::Limit(renews)) => renews, _ => None });
        crate::lid::tend();
    });
}

// ---- the line

fn now() -> i64 {
    chrono::Local::now().timestamp()
}

fn margin() -> i64 {
    // The check does not wait a minute and a half.
    std::env::var("KAVRA_MARGIN").ok().filter(|_| std::env::var_os("KAVRA_CHECK_PORT").is_some()).and_then(|text| text.parse().ok()).unwrap_or(MARGIN)
}

/// Whether a job runs, and whether one waits that will go on by itself.
pub fn load() -> (bool, bool) {
    let desk = lock(&DESK);
    (desk.jobs.values().any(|job| job.state == State::Running), !desk.queue.paused && !desk.queue.wishes.is_empty())
}

fn place() -> PathBuf {
    folder().join("queue.json")
}

/// What was waiting when Kavra was closed.
pub fn load_line() {
    let Some(mut queue) = std::fs::read(place()).ok().and_then(|data| serde_json::from_slice::<Queue>(&data).ok()) else { return };
    queue.wake();
    if queue.wishes.is_empty() {
        return;
    }
    let mut desk = lock(&DESK);
    desk.next = queue.wishes.iter().map(|wish| wish.id).max().unwrap_or(0);
    desk.queue = queue;
    drop(desk);
    std::thread::spawn(|| {
        crate::words::to_phone();
        // The line to the phone needs a moment.
        for _ in 0..60 {
            if let Some(saved) = crate::phone::paired().filter(|saved| saved.full) {
                return show_line(&saved, None, Some(l("Kavra was closed while jobs were waiting. Shall I go on?", "Sırada iş varken Kavra kapanmıştı. Devam edeyim mi?")));
            }
            sleep(Duration::from_secs(5));
        }
    });
}

fn keep_line() {
    let (queue, beat) = {
        let mut desk = lock(&DESK);
        if desk.queue.wishes.is_empty() && desk.queue.now.is_none() {
            desk.queue = Queue::default();
        }
        let beat = !desk.queue.wishes.is_empty() && !desk.beating;
        desk.beating |= beat;
        (desk.queue.clone(), beat)
    };
    if queue == Queue::default() {
        let _ = std::fs::remove_file(place());
    } else if let Ok(text) = serde_json::to_vec(&queue) {
        let new = folder().join("queue.new");
        if std::fs::write(&new, text).is_ok() {
            let _ = std::fs::rename(new, place());
        }
    }
    if beat {
        std::thread::spawn(|| {
            crate::words::to_phone();
            loop {
                sleep(Duration::from_secs(if margin() < 10 { 1 } else { 15 }));
                {
                    let mut desk = lock(&DESK);
                    if desk.queue.wishes.is_empty() || desk.ending {
                        desk.beating = false;
                        return;
                    }
                }
                pump();
            }
        });
    }
}

/// Starts the next one, if nothing runs and nothing holds it.
fn pump() {
    let Some(saved) = crate::phone::paired().filter(|saved| saved.full) else { return };
    let wish = {
        let mut desk = lock(&DESK);
        if desk.ending || desk.jobs.values().any(|job| job.state == State::Running) || !desk.queue.ready(now()) {
            return;
        }
        let wish = desk.queue.wishes.remove(0);
        desk.queue.hold = None;
        if wish.path.is_dir() {
            desk.queue.now = Some(wish.clone());
            let job = desk.jobs.entry(wish.id).or_insert_with(|| Job { name: wish.name.clone(), path: wish.path.clone(), state: State::Finished, session: None, doing: String::new(), answer: String::new(), files: BTreeSet::new(), copy: None, process: 0, card: 0, goal: String::new(), wish: None, round: 0 });
            job.session = wish.session.clone().or(job.session.take());
            job.wish = Some(wish.clone());
        }
        wish
    };
    keep_line();
    if !wish.path.is_dir() {
        return saved.write(&format!("{}{}", l("I skipped a job because its folder is gone: ", "Klasörü bulunamadığı için bir işi atladım: "), wish.name), None);
    }
    start(saved, wish.id, wish.prompt);
}

fn enqueue(saved: &Saved, texts: Vec<String>, path: &Path, message: Option<i64>) {
    let left = {
        let mut desk = lock(&DESK);
        let room = LINE.saturating_sub(desk.queue.wishes.len());
        for text in texts.iter().take(room) {
            desk.next += 1;
            let id = desk.next;
            desk.queue.wishes.push(Wish { id, name: name(path), path: path.into(), prompt: text.clone(), ..Wish::default() });
        }
        texts.len().saturating_sub(room)
    };
    keep_line();
    if left > 0 {
        saved.write(&l(format!("The line holds {LINE} jobs. I left out the last {left}."), format!("Sıraya en fazla {LINE} iş sığıyor. Son {left} işi almadım.")), None);
    }
    show_line(saved, message, None);
    pump();
    crate::lid::tend();
}

fn numbered(wishes: &[Wish]) -> String {
    wishes.iter().enumerate().map(|(at, wish)| format!("{}. {}: {}", at + 1, wish.name, clip(&wish.goal().replace(['\r', '\n'], " "), 110))).collect::<Vec<_>>().join("\n")
}

/// When the five hour limit renews, if Kavra has read it.
fn renewal() -> Option<i64> {
    lock(&KAVRA.claude).clone().and_then(|left| left.five).and_then(|five| five.renews).filter(|time| *time > now())
}

fn clock(at: i64) -> String {
    use chrono::TimeZone;
    chrono::Local.timestamp_opt(at, 0).earliest().map(crate::words::clock).unwrap_or_default()
}

fn show_line(saved: &Saved, message: Option<i64>, title: Option<&str>) {
    let queue = lock(&DESK).queue.clone();
    if queue.wishes.is_empty() {
        if let Some(message) = message {
            saved.rewrite(message, l("Nothing is waiting.", "Sırada iş yok."), None);
        }
        return;
    }
    let count = queue.wishes.len();
    let head = title.map_or_else(
        || {
            let how = match queue.hold.filter(|_| queue.holding(now())) {
                _ if queue.paused => l("The line is stopped.", "Sıra durduruldu.").to_string(),
                Some(hold) => l(format!("Your Claude limit is used up. I go on at {}.", clock(hold)), format!("Claude limitin dolu. Devam edeceğim saat: {}", clock(hold))),
                None => l("I do them one after another.", "Birbiri ardına yapıyorum.").into(),
            };
            format!("{}\n{how}", l(format!("Waiting in line: {count}"), format!("Sırada {count} iş var")))
        },
        String::from,
    );
    let text = format!("{head}\n\n{}", numbered(&queue.wishes));
    let marks: Vec<Value> = queue.wishes.iter().take(8).enumerate().map(|(at, wish)| button(l(format!("Remove {}", at + 1), format!("Çıkar: {}", at + 1)), format!("qdel:{}", wish.id))).collect();
    let mut rows: Vec<Value> = marks.chunks(4).map(|row| json!(row)).collect();
    rows.push(json!([if queue.paused { button(l("Go on", "Devam et"), "qgo".into()) } else { button(l("Stop the line", "Sırayı durdur"), "qwait".into()) }, button(l("Remove all", "Hepsini çıkar"), "qnone".into())]));
    let keys = Some(json!({ "inline_keyboard": rows }));
    match message {
        Some(message) => saved.rewrite(message, &text, keys),
        None => saved.write(&text, keys),
    }
}

/// A job has ended. What comes next depends on how.
fn settle(saved: &Saved, id: u32, renews: Option<i64>) {
    let mut desk = lock(&DESK);
    let Some(job) = desk.jobs.get_mut(&id) else { return };
    let (state, wish) = (job.state, job.wish.take());
    let job = job.clone();
    let queued = wish.is_some();
    if queued {
        desk.queue.now = None;
    }
    if state == State::Waiting {
        let mut wish = wish.unwrap_or(Wish { id, name: job.name.clone(), path: job.path, prompt: job.goal, ..Wish::default() });
        (wish.session, wish.copy) = (job.session, job.copy);
        desk.queue.wait(wish, renews.or_else(renewal), now(), margin());
        let (paused, hold) = (desk.queue.paused, desk.queue.hold.unwrap_or(0));
        drop(desk);
        keep_line();
        let text = if paused {
            l(format!("The Claude limit keeps stopping {}. Press Go on under Jobs when you want me to try again.", job.name), format!("{} sürekli limite takılıyor. Yeniden denememi istersen İşler'den Devam et'e bas.", job.name))
        } else {
            l(format!("Your Claude limit is used up. I go on with {} at {}, from where it stopped.", job.name, clock(hold)), format!("Claude limitin doldu. {} işine kaldığım yerden devam edeceğim, saat: {}", job.name, clock(hold)))
        };
        return saved.write(&text, Some(json!({ "inline_keyboard": [[button(l("Do not go on", "Devam etme"), format!("qdel:{id}"))]] })));
    }
    let trouble = queued && state != State::Finished && !desk.queue.wishes.is_empty();
    desk.queue.paused |= trouble;
    drop(desk);
    keep_line();
    if trouble {
        show_line(saved, None, Some(l("That job did not finish, so I stopped the line. Shall I go on with the rest?", "Bu iş bitmediği için sırayı durdurdum. Kalanlarla devam edeyim mi?")));
    } else {
        pump();
    }
}

// ---- the settings window

/// The window is a program of its own. It leaves its wish in a file, and finds in another one how things stand.
pub fn desk() {
    let wish = folder().join("desk-wish.json");
    let asked: Value = std::fs::read(&wish).ok().and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or(Value::Null);
    let _ = std::fs::remove_file(&wish);
    crate::words::to_phone();
    let saved = crate::phone::paired().filter(|saved| saved.full);
    let facts = lock(&KAVRA.facts).clone();
    let mut seen = std::collections::HashSet::new();
    let places: Vec<PathBuf> = facts.snapshot.sessions.iter().filter(|work| !work.cwd.is_empty() && seen.insert(work.cwd.to_lowercase())).map(|work| PathBuf::from(&work.cwd)).filter(|path| path.is_dir()).take(12).collect();
    let renews = renewal();
    if let (Some(saved), Some(text)) = (&saved, asked["text"].as_str().map(str::trim).filter(|text| !text.is_empty())) {
        // Only a project that Claude Code already knows.
        if let Some(path) = places.iter().find(|path| Some(path.to_string_lossy().as_ref()) == asked["path"].as_str()) {
            if let Some(renews) = renews.filter(|_| asked["later"] == true) {
                let queue = &mut lock(&DESK).queue;
                queue.hold = queue.hold.max(Some(renews + margin()));
            }
            enqueue(saved, split(text), path, None);
        }
    }
    if let Some(id) = asked["remove"].as_u64() {
        lock(&DESK).queue.wishes.retain(|wish| u64::from(wish.id) != id);
        keep_line();
    }
    if let Some(on) = asked["go"].as_bool() {
        lock(&DESK).queue.paused = !on;
        keep_line();
        pump();
    }
    let desk = lock(&DESK);
    let running: Vec<_> = desk.jobs.values().filter(|job| job.state == State::Running).map(|job| json!({ "name": job.name, "doing": job.doing })).collect();
    let waiting: Vec<_> = desk.queue.wishes.iter().map(|wish| json!({ "id": wish.id, "name": wish.name, "text": clip(wish.goal(), 200) })).collect();
    let told = json!({ "ready": saved.is_some(), "claude": crate::shell::on_path("claude").is_some(), "places": places.iter().map(|path| json!({ "name": name(path), "path": path })).collect::<Vec<_>>(), "running": running, "waiting": waiting, "hold": desk.queue.hold.filter(|time| *time > now()), "paused": desk.queue.paused, "renews": renews, "battery": crate::tray::battery().is_some(), "at": chrono::Local::now().timestamp_millis() });
    drop(desk);
    let new = folder().join("desk.new");
    if std::fs::write(&new, told.to_string()).is_ok() {
        let _ = std::fs::rename(new, folder().join("desk.json"));
    }
    crate::lid::tend();
}

fn change(id: u32, act: impl FnOnce(&mut Job)) {
    if let Some(job) = lock(&DESK).jobs.get_mut(&id) {
        act(job);
    }
}

/// Whether this start of the job still goes on.
fn runs(id: u32, round: u32) -> bool {
    lock(&DESK).jobs.get(&id).is_some_and(|job| job.state == State::Running && job.round == round)
}

fn run(saved: &Saved, id: u32, round: u32, goal: &str) -> Result<(), End> {
    let wrong = |trouble: std::io::Error| {
        note(&format!("job: {trouble}"));
        End::Trouble(l("Claude Code could not be started. Is it installed and signed in?", "Claude Code başlatılamadı. Kurulu ve oturumu açık mı?").to_string())
    };
    std::fs::create_dir_all(asks()).map_err(wrong)?;
    let program = std::env::current_exe().map_err(wrong)?.to_string_lossy().into_owned();
    let settings = folder().join("job-settings.json");
    let own = std::fs::read(crate::config::home().join(".claude/settings.json")).ok().and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or(Value::Null);
    std::fs::write(&settings, rules(&program, &asks().to_string_lossy(), &own).to_string()).map_err(wrong)?;
    let job = lock(&DESK).jobs[&id].clone();
    let resume = job.session.as_ref().filter(|session| session.chars().all(|letter| letter.is_ascii_alphanumeric() || letter == '-')).map(|session| format!(" --resume {session}")).unwrap_or_default();
    let how = "The user reads your answer on a phone. End with a short plain-text summary in the language of the user. Never delete files or throw changes away. Name what should be deleted instead.";
    // Settings and servers that a project brings along could run commands without a question, and so could what the person has allowed
    // at the computer once. So none are read, and the rules above bring along what is needed.
    let claude = crate::shell::on_path("claude").ok_or_else(|| End::Trouble(l("Claude Code could not be started. Is it installed and signed in?", "Claude Code başlatılamadı. Kurulu ve oturumu açık mı?").to_string()))?;
    let line = format!("/D /S /C \"\"{}\" -p --setting-sources \"\" --strict-mcp-config --output-format stream-json --verbose --permission-mode acceptEdits --append-system-prompt \"{how}\" --settings \"{}\"{resume}\"", claude.display(), settings.display());
    let mut child = Command::new("cmd").raw_arg(line).current_dir(&job.path).env("KAVRA_JOB", "1").env(crate::shell::STRICT.0, crate::shell::STRICT.1).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(NO_WINDOW).spawn().map_err(wrong)?;
    // Whoever pressed Stop in this very moment could not know the process yet.
    let on = lock(&DESK).jobs.get_mut(&id).filter(|job| job.state == State::Running && job.round == round).map(|job| job.process = child.id()).is_some();
    if !on {
        kill(child.id());
        let _ = child.wait();
        return Err(End::Trouble(String::new()));
    }
    let watching = saved.clone();
    std::thread::spawn(move || {
        crate::words::to_phone();
        ask_phone(&watching, id, round);
    });
    if let Some(mut input) = child.stdin.take() {
        let _ = input.write_all(goal.as_bytes());
    }
    let mut said = None;
    let mut limit = None;
    let mut told = Instant::now();
    let mut shown = String::new();
    for line in BufReader::new(child.stdout.take().ok_or(End::Trouble(String::new()))?).lines().map_while(Result::ok) {
        if !runs(id, round) {
            // What it still says belongs to nobody.
            continue;
        }
        for event in events(&line) {
            match event {
                Event::Session(session) => change(id, |job| job.session = Some(session)),
                Event::Doing(text, file) => change(id, |job| {
                    job.doing = text;
                    job.files.extend(file);
                }),
                Event::Finished(text, failed) => said = Some((text, failed)),
                Event::Limit(renews) => limit = Some(renews),
                Event::Paid => {
                    limit = Some(None);
                    kill(child.id());
                }
            }
        }
        let job = lock(&DESK).jobs[&id].clone();
        if job.card != 0 && job.doing != shown && told.elapsed() > Duration::from_secs(4) {
            (told, shown) = (Instant::now(), job.doing.clone());
            saved.rewrite(job.card, &words(&job), Some(buttons(id, &job)));
        }
    }
    let _ = child.wait();
    match (said, limit) {
        (Some((text, false)), _) => {
            change(id, |job| job.answer = clip(&text, 3200));
            Ok(())
        }
        (_, Some(renews)) => Err(End::Limit(renews)),
        (Some((text, true)), None) if !text.is_empty() => Err(End::Trouble(clip(&text, 3200))),
        _ => Err(End::Trouble(l("Is Claude Code installed and signed in on the computer?", "Bilgisayarda Claude Code kurulu ve oturumu açık mı?").into())),
    }
}

/// Ends a program with everything that it has started.
pub fn kill(process: u32) {
    if process > 4 {
        let _ = Command::new("taskkill").args(["/T", "/F", "/PID", &process.to_string()]).creation_flags(NO_WINDOW).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
}

fn stop(id: u32) {
    let mut process = 0;
    change(id, |job| {
        if job.state == State::Running {
            job.state = State::Stopped;
            process = job.process;
        }
    });
    kill(process);
}

/// Kavra closes. The line stays in its file, with the job that was running.
pub fn end() {
    lock(&DESK).ending = true;
    stop_all();
}

/// When Kavra ends or the phone goes, its jobs end too.
pub fn stop_all() {
    let ids: Vec<u32> = lock(&DESK).jobs.keys().copied().collect();
    ids.into_iter().for_each(stop);
}

fn changes(job: &Job) -> String {
    let git = Command::new("git").args(["-c", "core.fsmonitor=false", "-C", &job.path.to_string_lossy(), "diff", "--no-ext-diff", "--no-textconv", "--no-color", "--stat", "-p"]).creation_flags(NO_WINDOW).stderr(Stdio::null()).output();
    let text = git.map(|said| String::from_utf8_lossy(&said.stdout).into_owned()).unwrap_or_default();
    if !text.trim().is_empty() {
        return clip(&text, 3400);
    }
    let names: Vec<String> = job.files.iter().map(|file| name(Path::new(file))).collect();
    format!("{}\n{}", l("Files changed:", "Değişen dosyalar:"), names.join("\n"))
}

// ---- permission from the phone

/// Whether Claude Code still waits for this answer. The name of a question begins with the process that asks it.
fn waits(key: &str) -> bool {
    key.split('-').next().and_then(|process| process.parse().ok()).is_some_and(crate::door::alive)
}

fn ask_phone(saved: &Saved, id: u32, round: u32) {
    let mut asked = std::collections::HashSet::new();
    while runs(id, round) {
        for file in std::fs::read_dir(asks()).into_iter().flatten().flatten().map(|file| file.path()).filter(|file| file.extension().is_some_and(|end| end == "json")) {
            let Some(ask) = std::fs::read(&file).ok().and_then(|data| serde_json::from_slice::<Value>(&data).ok()) else { continue };
            let path = lock(&DESK).jobs.get(&id).map(|job| job.path.clone()).unwrap_or_default();
            // Each job looks after its own questions.
            if !Path::new(ask["cwd"].as_str().unwrap_or("")).starts_with(&path) {
                continue;
            }
            let key = file.file_stem().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            // A job that was stopped leaves its question behind.
            if !waits(&key) {
                let _ = std::fs::remove_file(&file);
                continue;
            }
            if !asked.insert(key.clone()) {
                continue;
            }
            let (text, found) = question(&ask, &path);
            let open = kavra_core::jobs::whole(ask["detail"].as_str().unwrap_or("")) && !found.contains(&Risk::Secret);
            let refuse = button(l("Refuse", "Reddet"), format!("no:{key}"));
            let row = if open { json!([button(l("Allow", "İzin ver"), format!("yes:{key}")), refuse]) } else { json!([refuse]) };
            saved.write(&text, Some(json!({ "inline_keyboard": [row] })));
        }
        sleep(Duration::from_millis(700));
    }
}

/// The question as the phone shows it, with what is risky about it first.
fn question(ask: &Value, project: &Path) -> (String, Vec<Risk>) {
    let (tool, detail) = (ask["tool"].as_str().unwrap_or(""), ask["detail"].as_str().unwrap_or(""));
    let (project, home) = (project.to_string_lossy().into_owned(), crate::config::home().to_string_lossy().into_owned());
    let found = risks(tool, detail, &Place { windows: true, project: &project, folder: ask["cwd"].as_str().unwrap_or(&project), home: &home });
    let warnings: String = found.iter().map(|(risk, part)| match risk {
        Risk::Secret => l(format!("⚠️ It looks at a password or a key: {part}. This cannot be allowed from the phone.\n"), format!("⚠️ Şifreye ya da anahtara bakıyor: {part}. Buna telefondan izin verilemez.\n")),
        Risk::Outside => l(format!("⚠️ It goes out of the project: {part}\n"), format!("⚠️ Projenin dışına çıkıyor: {part}\n")),
        Risk::Net => l(format!("⚠️ It goes to the internet: {part}\n"), format!("⚠️ İnternete bağlanıyor: {part}\n")),
        Risk::Hidden => l(format!("⚠️ It hides a part of what it does: {part}\n"), format!("⚠️ Yaptığının bir kısmını gizliyor: {part}\n")),
    }).collect();
    let more = if kavra_core::jobs::whole(detail) { String::new() } else { format!("\n\n{}", l("Too long to show in full, so it cannot be allowed from the phone.", "Tamamı buraya sığmıyor, bu yüzden telefondan izin verilemez.")) };
    let gap = if warnings.is_empty() { "" } else { "\n" };
    let title = name(Path::new(&project));
    (format!("{}\n\n{warnings}{gap}{tool}\n{}{more}", l(format!("{title} asks for permission"), format!("{title} izin istiyor")), clip(detail, SHOWN)), found.into_iter().map(|(risk, _)| risk).collect())
}

fn decide(saved: &Saved, key: &str, yes: bool, sure: bool, message: i64) {
    let good = !key.is_empty() && key.chars().all(|letter| letter.is_ascii_digit() || letter == '-');
    let ask = asks().join(format!("{key}.json"));
    let Some(raw) = std::fs::read(&ask).ok().filter(|_| good && waits(key)).and_then(|data| serde_json::from_slice::<Value>(&data).ok()) else {
        return saved.rewrite(message, l("This request is over.", "Bu isteğin süresi geçmiş."), None);
    };
    let detail = raw["detail"].as_str().unwrap_or("");
    let folder = PathBuf::from(raw["cwd"].as_str().unwrap_or(""));
    let project = lock(&DESK).jobs.values().filter(|job| folder.starts_with(&job.path)).map(|job| job.path.clone()).next().unwrap_or(folder);
    let (text, found) = question(&raw, &project);
    let yes = yes && kavra_core::jobs::whole(detail) && !found.contains(&Risk::Secret);
    if yes && !found.is_empty() && !sure {
        let row = json!([button(l("Yes, allow it", "Evet, izin ver"), format!("sure:{key}")), button(l("Refuse", "Reddet"), format!("no:{key}"))]);
        return saved.rewrite(message, &format!("{text}\n\n{}", l("Read the warnings once more. Allow it anyway?", "Uyarıları bir daha oku. Yine de izin vereyim mi?")), Some(json!({ "inline_keyboard": [row] })));
    }
    let _ = std::fs::write(asks().join(format!("{key}.answer")), if yes { "yes" } else { "no" });
    saved.rewrite(message, &format!("{}\n\n{}\n{}", if yes { l("Allowed", "İzin verdin") } else { l("Refused", "Reddettin") }, raw["tool"].as_str().unwrap_or(""), clip(detail, SHOWN)), None);
}

/// `kavra.exe --approve <folder>`: Claude Code waits here until the phone answers.
pub fn approve(place: &str) {
    let mut input = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut input);
    let place = PathBuf::from(place);
    let key = format!("{}-{}", std::process::id(), chrono::Local::now().timestamp_millis());
    let (file, answer) = (place.join(format!("{key}.json")), place.join(format!("{key}.answer")));
    let raw: Value = serde_json::from_slice(&input).unwrap_or_default();
    let mut said = verdict(false, "Kavra could not pass this to the phone.");
    if let Some((tool, detail)) = request(&raw) {
        let new = place.join(format!("{key}.new"));
        let ask = json!({ "tool": tool, "detail": detail, "cwd": raw["cwd"] }).to_string();
        if std::fs::write(&new, ask).is_ok() && std::fs::rename(&new, &file).is_ok() {
            said = verdict(false, "No answer came from the phone.");
            let begin = Instant::now();
            while begin.elapsed() < Duration::from_secs(1500) {
                if let Ok(text) = std::fs::read_to_string(&answer) {
                    if text.is_empty() {
                        continue;
                    }
                    said = verdict(text == "yes", "The user did not allow this from the phone.");
                    break;
                }
                sleep(Duration::from_millis(300));
            }
        }
    }
    let _ = std::fs::remove_file(file);
    let _ = std::fs::remove_file(answer);
    print!("{said}");
}

/// `kavra.exe --look`: stops a command that would delete something.
pub fn guard() {
    let mut input = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut input);
    if let Some(said) = look(&input) {
        print!("{said}");
    }
}

// ---- the copy

const MOST: u64 = 2_000_000_000;
/// All copies together. The newest stays in any case, and so do those that a job still needs.
const ROOM: u64 = 5_000_000_000;
/// What an undo has moved aside is kept for so many days.
const DAYS: i64 = 30;

fn files(place: &Path) -> Result<Vec<(PathBuf, u64)>, String> {
    let (mut all, mut size) = (Vec::new(), 0);
    let mut next = vec![PathBuf::new()];
    while let Some(inside) = next.pop() {
        let all_here = std::fs::read_dir(place.join(&inside)).and_then(Iterator::collect::<std::io::Result<Vec<_>>>).map_err(|trouble| trouble.to_string())?;
        let names: Vec<String> = all_here.iter().map(|one| one.file_name().to_string_lossy().into_owned()).collect();
        for one in all_here {
            let about = one.file_type().map_err(|trouble| trouble.to_string())?;
            let path = inside.join(one.file_name());
            if about.is_symlink() {
                continue;
            }
            if about.is_dir() {
                if !again(&one.file_name().to_string_lossy(), &names) {
                    next.push(path);
                }
            } else {
                let long = one.metadata().map_or(0, |about| about.len());
                size += long;
                all.push((path, long));
            }
        }
        if size > MOST || all.len() > 100_000 {
            return Err("too big".into());
        }
    }
    Ok(all)
}

fn size_of(copy: &Path) -> PathBuf {
    copy.with_extension("size")
}

fn save(project: &Path, go: &dyn Fn() -> bool) -> Result<PathBuf, String> {
    let copy = folder().join("backups").join(chrono::Local::now().timestamp_millis().to_string());
    let done = fill(project, &copy, go);
    if done.is_err() {
        // Half a copy is of no use to anybody, and this one is Kavra's own.
        let _ = std::fs::remove_dir_all(&copy);
    }
    let size = done?;
    let _ = std::fs::write(size_of(&copy), size.to_string());
    tidy(&copy);
    Ok(copy)
}

fn fill(project: &Path, copy: &Path, go: &dyn Fn() -> bool) -> Result<u64, String> {
    std::fs::create_dir_all(copy).map_err(|trouble| trouble.to_string())?;
    let mut size = 0;
    for (file, long) in files(project)? {
        if !go() {
            return Err("stopped".into());
        }
        let to = copy.join(&file);
        std::fs::create_dir_all(to.parent().unwrap_or(copy)).map_err(|trouble| trouble.to_string())?;
        std::fs::copy(project.join(&file), to).map_err(|trouble| format!("{}: {trouble}", file.display()))?;
        size += long;
    }
    Ok(size)
}

/// Throws away the oldest of Kavra's own copies when there are too many or they take too much room.
fn tidy(newest: &Path) {
    let dated = |place: &Path| -> Vec<(i64, PathBuf)> { std::fs::read_dir(place).into_iter().flatten().flatten().filter_map(|one| Some((one.file_name().to_str()?.parse().ok()?, one.path()))).collect() };
    let needed: Vec<PathBuf> = {
        let desk = lock(&DESK);
        let running = desk.jobs.values().filter(|job| job.state == State::Running).filter_map(|job| job.copy.clone());
        running.chain(desk.queue.wishes.iter().chain(&desk.queue.now).filter_map(|wish| wish.copy.clone())).chain([newest.to_path_buf()]).collect()
    };
    let copies = dated(&folder().join("backups"));
    let known: Vec<(i64, u64, bool)> = copies
        .iter()
        .map(|(time, path)| {
            // Copies from before 0.41.2 did not write down how big they are.
            let size = std::fs::read_to_string(size_of(path)).ok().and_then(|text| text.trim().parse().ok()).unwrap_or_else(|| {
                let size = files(path).map_or(MOST, |all| all.iter().map(|(_, long)| long).sum());
                let _ = std::fs::write(size_of(path), size.to_string());
                size
            });
            (*time, size, needed.contains(path))
        })
        .collect();
    let old = surplus(&known, 20, ROOM);
    for (_, path) in copies.iter().filter(|(time, _)| old.contains(time)) {
        if std::fs::remove_dir_all(path).is_ok() {
            let _ = std::fs::remove_file(size_of(path));
        }
    }
    let long_ago = chrono::Local::now().timestamp_millis() - DAYS * 86_400_000;
    for (_, path) in dated(&folder().join("undone")).iter().filter(|(time, _)| *time < long_ago) {
        let _ = std::fs::remove_dir_all(path);
    }
}

/// Puts the copy back. Whatever is different now is moved aside first, so nothing is ever lost.
fn restore(copy: &Path, project: &Path) -> Result<PathBuf, String> {
    let wrong = |trouble: std::io::Error| trouble.to_string();
    // Without the copy everything would count as different, and the whole project would be moved away.
    let kept = files(copy)?;
    let aside = folder().join("undone").join(chrono::Local::now().timestamp_millis().to_string());
    std::fs::create_dir_all(&aside).map_err(wrong)?;
    let same = |file: &Path| {
        let (one, two) = (copy.join(file), project.join(file));
        one.metadata().ok().map(|about| about.len()) == two.metadata().ok().map(|about| about.len()) && std::fs::read(one).ok() == std::fs::read(two).ok()
    };
    for (file, _) in files(project)? {
        if !same(&file) {
            let to = aside.join(&file);
            std::fs::create_dir_all(to.parent().unwrap_or(&aside)).map_err(wrong)?;
            std::fs::copy(project.join(&file), &to).map_err(wrong)?;
            std::fs::remove_file(project.join(&file)).map_err(wrong)?;
        }
    }
    for (file, _) in kept {
        let to = project.join(&file);
        // A job could have put a link in the way that leads out of the project.
        for part in file.ancestors().filter(|part| !part.as_os_str().is_empty()).map(|part| project.join(part)) {
            if part.symlink_metadata().is_ok_and(|about| about.file_type().is_symlink()) {
                std::fs::remove_file(&part).or_else(|_| std::fs::remove_dir(&part)).map_err(wrong)?;
            }
        }
        if !to.exists() {
            std::fs::create_dir_all(to.parent().unwrap_or(project)).map_err(wrong)?;
            std::fs::copy(copy.join(&file), to).map_err(wrong)?;
        }
    }
    Ok(aside)
}
