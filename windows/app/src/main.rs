#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![recursion_limit = "256"]

#[cfg(not(windows))]
compile_error!("Kavra Bar is for Windows. The Mac app is in the mac folder.");

mod bar;
mod center;
mod city;
mod config;
mod doctor;
mod door;
mod files;
mod friends;
mod film;
mod glass;
mod jobs;
mod launch;
mod lid;
mod live;
mod media;
mod page;
mod paint;
mod panel;
mod phone;
mod shell;
mod taskbar;
mod top;
mod touch;
mod tunnel;
mod town;
mod tray;
mod air;
mod alive;
mod quick;
mod sound;
mod update;
mod watch;
mod weekly;
mod wire;
mod words;

use config::{note, Settings};
use kavra_core::{limits::Left, Snapshot};
use paint::Pixels;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicIsize, Ordering::Relaxed};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::thread::Thread;
use windows::core::w;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

/// Something the threads look after has changed.
pub const NEWS: u32 = WM_APP + 1;
/// The settings window has saved something.
pub const SETTINGS: u32 = WM_APP + 2;
/// The settings window asks for a newer version.
pub const LOOK: u32 = WM_APP + 3;
/// It has changed something about the phone.
pub const PHONE: u32 = WM_APP + 4;
/// The settings window looks at the jobs, or adds one.
pub const JOBS: u32 = WM_APP + 6;
/// It wants to know where the tokens went.
pub const DOCTOR: u32 = WM_APP + 7;
/// The window of the city wants to know how the houses stand.
pub const TOWN: u32 = WM_APP + 8;
/// It wants to know about the friends.
pub const FRIENDS: u32 = WM_APP + 9;
/// The Windows key was pressed alone.
pub const LAUNCH: u32 = WM_APP + 5;

#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub id: isize,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct App {
    pub key: String,
    pub name: String,
    pub pinned: bool,
    pub front: bool,
    pub windows: Vec<Window>,
    pub open: String,
}

#[derive(Clone, Default, PartialEq)]
pub struct Facts {
    pub snapshot: Snapshot,
    pub lefts: Vec<Left>,
    /// About how many tokens Claude took today with the chats that leave no count here.
    pub guess: Option<u64>,
    /// When a five hour limit will be full if it goes on like this, by tool.
    pub full: Vec<(String, i64)>,
    /// A chat that has grown too big.
    pub big: Option<doctor::Big>,
}

impl Facts {
    /// The tokens of a tool today, and whether they are only a guess.
    pub fn today(&self, tool: &str) -> (u64, bool) {
        let counted = self.snapshot.rows.iter().find(|row| row.tool == tool).map_or(0, |row| row.today.fresh());
        match self.guess {
            Some(guess) if tool == "claude" && guess > counted => (guess, true),
            _ => (counted, false),
        }
    }

    /// The rows worth a line: tools with tokens this week or with a known limit, the busiest first.
    pub fn busy(&self) -> Vec<kavra_core::Row> {
        let mut rows: Vec<_> = self.snapshot.rows.iter().filter(|row| row.week > 0 || self.today(&row.tool).0 > 0 || self.lefts.iter().any(|left| left.tool == row.tool)).cloned().collect();
        rows.sort_by_key(|row| std::cmp::Reverse((self.today(&row.tool).0, row.week)));
        rows.truncate(8);
        rows
    }

    /// The names of the other AI tools on this computer: those that rest, and those that never write a count.
    pub fn quiet(&self) -> (Vec<String>, Vec<String>) {
        let busy = self.busy();
        (self.snapshot.rows.iter().filter(|row| !busy.iter().any(|one| one.tool == row.tool)).map(|row| row.title.clone()).collect(), self.snapshot.others.clone())
    }
}

/// The screen the bar stands on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stage {
    pub screen: RECT,
    pub floor: i32,
    /// Kavra is only an island on the Windows taskbar: where its right end is, and how high the taskbar is.
    pub small: Option<(i32, i32)>,
    /// The Windows taskbar is away, and the island on it too.
    pub away: bool,
    pub scale: f32,
}

/// What the window and the threads share.
#[derive(Default)]
pub struct Kavra {
    pub settings: Mutex<Settings>,
    pub stage: Mutex<Stage>,
    pub apps: Mutex<Vec<App>>,
    pub icons: Mutex<HashMap<String, Option<Arc<Pixels>>>>,
    pub facts: Mutex<Facts>,
    /// The icons of the AI tools, by tool.
    pub marks: Mutex<HashMap<String, Arc<Pixels>>>,
    pub claude: Mutex<Option<Left>>,
    pub tray: Mutex<tray::Tray>,
    /// How much of the weekly limit of Claude each day took.
    pub share: Mutex<kavra_core::limits::Share>,
    /// This laptop runs on its battery.
    pub saving: AtomicBool,
    pub song: Mutex<Option<media::Song>>,
    /// The picture of the record that plays.
    pub cover: Mutex<Option<Arc<Pixels>>>,
    /// A Bluetooth device that has just come, or gone.
    pub blue: Mutex<Option<(String, bool)>>,
    /// A word to whoever has just come back.
    pub greet: Mutex<Option<kavra_core::greet::Word>>,
    /// The island at the top is open.
    pub crowned: AtomicBool,
    pub said: Mutex<Option<String>>,
    /// A job that is done, for the island.
    pub notice: Mutex<Option<String>>,
    /// The Monday of the week whose picture waits in a cloud above the island.
    pub cloud: Mutex<Option<chrono::NaiveDate>>,
    /// Windows that were asked to close and did not.
    pub stuck: Mutex<Vec<isize>>,
    /// What Claude Code asks, the oldest first.
    pub asks: Mutex<Vec<kavra_core::door::Ask>>,
    /// What somebody has dropped on the island.
    pub hole: Mutex<Option<files::Hole>>,
    pub shelf: Mutex<Vec<std::path::PathBuf>>,
    /// Every app on this computer.
    pub known: Mutex<Vec<config::Pin>>,
    /// The names of the person's files, and when they were read.
    pub names: Mutex<(Option<std::time::Instant>, Vec<(String, std::path::PathBuf)>)>,
    pub quotes: Mutex<Vec<kavra_core::market::Quote>>,
    /// A newer version that waits for an answer.
    pub offer: Mutex<Option<update::Offer>>,
    /// A newer version, for as long as it is not installed. The panel says so at its top.
    pub ready: Mutex<Option<kavra_core::release::Release>>,
    pub bar: AtomicIsize,
    /// The last window in front.
    pub front: AtomicIsize,
    /// Until when the Windows taskbar stays visible although it is set to hide.
    pub peek: AtomicI64,
    /// The bar has to ask Windows for its room again.
    pub moved: AtomicBool,
    /// Something fills the whole screen, such as a game.
    pub full: AtomicBool,
    pub covered: AtomicBool,
    /// The window in front lies where the pills at the top hang.
    pub lofty: AtomicBool,
    /// The window of the pills at the top.
    pub crown: AtomicIsize,
    /// The wallpaper, tiny and blurred.
    pub glass: Mutex<Option<Arc<Pixels>>>,
    /// The panel is open, so its content has to be fresh.
    pub looked_at: AtomicBool,
    pub sleepers: Mutex<Vec<Thread>>,
}

pub static KAVRA: LazyLock<Kavra> = LazyLock::new(Kavra::default);

pub fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(|broken| broken.into_inner())
}

pub fn news() {
    let bar = HWND(KAVRA.bar.load(Relaxed) as *mut _);
    if !bar.is_invalid() {
        unsafe {
            let _ = PostMessageW(Some(bar), NEWS, WPARAM(0), LPARAM(0));
        }
    }
}

/// Changes a setting from the bar itself.
pub fn change(act: impl FnOnce(&mut Settings)) {
    {
        let mut settings = lock(&KAVRA.settings);
        act(&mut settings);
        settings.save();
    }
    watch::stir();
    phone::state();
    news();
}

fn main() {
    let words: Vec<String> = std::env::args().collect();
    words::choose(&Settings::load().language);
    // An older Claude Code does not know the arguments of a helper and starts it without them.
    if words.len() == 1 && std::env::var_os("CLAUDE_PROJECT_DIR").is_some() && !std::io::IsTerminal::is_terminal(&std::io::stdin()) {
        return door::wait();
    }
    match words.get(1).map(String::as_str) {
        Some("--door") => return door::wait(),
        Some("--look") => return jobs::guard(),
        Some("--approve") => return jobs::approve(words.get(2).map_or("", String::as_str)),
        Some("--leave") => {
            door::connect(false);
            return;
        }
        Some("--guard") => return taskbar::guard(words.get(2).and_then(|id| id.parse().ok()).unwrap_or(0)),
        Some("--restore") => return taskbar::restore(),
        Some("--settings") => return page::run(),
        _ => {}
    }
    let only = unsafe { CreateMutexW(None, false, w!("KavraBar")) };
    if only.is_err() || unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        // The terms come before everything else, and they stand on the island.
        if Settings::load().silent() {
            return;
        }
        // Kavra is already there, so whoever starts it again wants to change something.
        return page::run();
    }
    std::panic::set_hook(Box::new(|trouble| note(&format!("panic: {trouble}"))));
    let _ = std::fs::create_dir_all(config::folder());
    if let Ok(program) = std::env::current_exe() {
        let _ = std::process::Command::new(program).arg("--guard").arg(std::process::id().to_string()).spawn();
    }
    *lock(&KAVRA.settings) = Settings::load();
    if words.get(1).is_some_and(|word| word == "--pair") {
        // Connects a phone to the shared bot and prints the link.
        println!("{}", phone::invite().unwrap_or("no answer".into()));
    }
    lid::give_back();
    jobs::load_line();
    phone::start();
    door::start();
    friends::start();
    files::load();
    launch::start();
    if let Err(trouble) = bar::run() {
        note(&format!("the bar: {trouble}"));
    }
    jobs::end();
    lid::give_back();
    live::close("");
    taskbar::reserve(HWND(KAVRA.bar.load(Relaxed) as *mut _), None);
    taskbar::restore();
}
