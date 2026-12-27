//! The picture of the week by itself, when a week is over: Sunday at 23:59, or as soon as the computer is on again after that.
//! It goes to Telegram if the phone is connected. If not, a cloud above the island waits until somebody has opened it.
use crate::config::{folder, home, note};
use crate::words::{self, l};
use crate::{city, lock, news, phone, shell, KAVRA};
use chrono::{DateTime, Local, NaiveDate};
use kavra_core::logs::Reader;
use kavra_core::week::{due, monday};
use kavra_core::Snapshot;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// The Monday of the last week that was told.
    told: Option<NaiveDate>,
    /// The Monday of the week whose cloud waits.
    cloud: Option<NaiveDate>,
}

static BUSY: AtomicBool = AtomicBool::new(false);
/// When Telegram did not take it, it is tried again after a while.
static TRIED: Mutex<Option<Instant>> = Mutex::new(None);

fn place() -> std::path::PathBuf {
    folder().join("week.json")
}

fn load() -> Kept {
    std::fs::read(place()).ok().and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or_default()
}

fn keep(kept: Kept) {
    let new = folder().join("week.new");
    if serde_json::to_vec(&kept).is_ok_and(|text| std::fs::write(&new, text).is_ok()) {
        let _ = std::fs::rename(new, place());
    }
    *lock(&KAVRA.cloud) = kept.cloud;
    news();
}

/// The logs are read anew for it, so every picture has the newest numbers.
pub fn snapshot(week: NaiveDate) -> Snapshot {
    Reader::past(home(), &std::env::temp_dir().to_string_lossy(), week, Local::now())
}

pub fn now() -> Snapshot {
    snapshot(monday(Local::now().date_naive()))
}

/// Asked again and again by the thread that reads the logs.
pub fn tend(now: DateTime<Local>) {
    let mut kept = load();
    let week = due(now);
    if !lock(&KAVRA.settings).weekly || kept.told.is_none() {
        // Switched off, or here for the first time: the weeks before are over and nobody is told about them.
        if kept != (Kept { told: Some(week), cloud: None }) {
            keep(Kept { told: Some(week), cloud: None });
        }
        return;
    }
    if *lock(&KAVRA.cloud) != kept.cloud {
        *lock(&KAVRA.cloud) = kept.cloud;
        news();
    }
    if kept.told.is_some_and(|told| told >= week) || lock(&TRIED).is_some_and(|time| time.elapsed() < Duration::from_secs(300)) || BUSY.swap(true, Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        shell::com();
        let snapshot = snapshot(week);
        let quiet = snapshot.days.iter().all(|day| *day == 0);
        let saved = phone::paired();
        let sent = quiet || saved.as_ref().is_some_and(|saved| words::for_phone(|| picture(&snapshot).is_some_and(|png| saved.send_report(&png, &l(format!("Your week, {}", words::span(week)), format!("Haftalık karnen, {}", words::span(week)))))));
        if sent || saved.is_none() {
            kept.told = Some(week);
            if !sent {
                kept.cloud = Some(week);
            }
            keep(kept);
        } else {
            *lock(&TRIED) = Some(Instant::now());
        }
        BUSY.store(false, Relaxed);
    });
}

pub fn picture(snapshot: &Snapshot) -> Option<Vec<u8>> {
    let marks = lock(&KAVRA.marks).clone();
    city::card(snapshot, &marks).map_err(|trouble| note(&format!("card: {trouble}"))).ok().and_then(|card| shell::png(&card))
}

/// A click on the cloud. It goes away only when the picture is there.
pub fn open() {
    let mut kept = load();
    let Some(week) = kept.cloud else { return };
    let desk = home().join("Pictures");
    let desk = if desk.is_dir() { desk } else { folder() };
    let path = desk.join(format!("Kavra {}.png", l(format!("week {week}"), format!("hafta {week}"))));
    if picture(&snapshot(week)).is_some_and(|png| std::fs::write(&path, png).is_ok()) {
        shell::open(&path.to_string_lossy());
        kept.cloud = None;
        keep(kept);
    } else {
        *lock(&KAVRA.said) = Some(l("I could not save the picture.", "Resmi kaydedemedim.").into());
        news();
    }
}
