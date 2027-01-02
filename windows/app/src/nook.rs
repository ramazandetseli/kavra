//! Windows that are put aside. They are neither on the bar nor in Alt+Tab, but the programs go on, and a click brings them back.
//!
//! A hidden window cannot be found again by the person alone. So what is hidden is written down before it goes, and whoever
//! comes after Kavra, the next start or the small guard, brings back what is left.
use crate::bar::{Act, Bar};
use crate::config::folder;
use crate::paint::{font, Area, Colour, Side, DIM, LIGHT};
use crate::quick::{Part, Quick};
use crate::words::l;
use crate::{lock, news, shell, Window, KAVRA};
use kavra_core::dock::Kind;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN};
use windows::Win32::UI::WindowsAndMessaging::*;

const LINE: f32 = 40.0;
/// More do not fit above the bar of a small laptop.
const MOST: usize = 10;

#[derive(Clone)]
struct Kept {
    id: isize,
    key: String,
    title: String,
    /// Small windows that belong to it, such as a search box. They go and come with it.
    parts: Vec<isize>,
    since: Instant,
}

static ALL: Mutex<Vec<Kept>> = Mutex::new(Vec::new());

fn file() -> PathBuf {
    folder().join("nook.json")
}

fn handle(id: isize) -> HWND {
    HWND(id as *mut _)
}

fn process(id: isize) -> u32 {
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(handle(id), Some(&mut process)) };
    process
}

fn seen(id: isize) -> bool {
    unsafe { IsWindowVisible(handle(id)).as_bool() }
}

fn write(all: &[Kept]) -> bool {
    if all.is_empty() {
        let _ = std::fs::remove_file(file());
        return true;
    }
    let list: Vec<(isize, u32)> = all.iter().flat_map(|kept| kept.parts.iter().chain([&kept.id])).map(|id| (*id, process(*id))).collect();
    let _ = std::fs::create_dir_all(folder());
    std::fs::write(file(), serde_json::to_vec(&list).unwrap_or_default()).is_ok()
}

fn parts(id: isize) -> Vec<isize> {
    unsafe extern "system" fn each(window: HWND, list: LPARAM) -> BOOL {
        let (owner, all) = &mut *(list.0 as *mut (isize, Vec<isize>));
        if GetWindow(window, GW_OWNER).is_ok_and(|over| over.0 as isize == *owner) && IsWindowVisible(window).as_bool() {
            all.push(window.0 as isize);
        }
        true.into()
    }
    let mut all = (id, Vec::new());
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut all as *mut _ as isize));
    }
    all.1
}

pub fn count() -> usize {
    lock(&ALL).len()
}

fn say(text: String) {
    *lock(&KAVRA.notice) = Some(text);
    news();
}

/// Hides a window. Only what is written down goes.
pub fn put(window: &Window, key: &str) {
    let id = window.id;
    let kept = Kept { id, key: key.into(), title: window.title.clone(), parts: parts(id), since: Instant::now() };
    {
        let mut all = lock(&ALL);
        if all.iter().any(|kept| kept.id == id) {
            return;
        }
        all.push(kept.clone());
        if !write(&all) {
            all.pop();
            return;
        }
    }
    unsafe {
        for part in kept.parts.iter().chain([&id]) {
            let _ = ShowWindowAsync(handle(*part), SW_HIDE);
        }
    }
    crate::bar::aside(move || {
        for _ in 0..10 {
            std::thread::sleep(Duration::from_millis(100));
            if !seen(id) {
                return news();
            }
        }
        // Windows protects programs that run as administrator from others.
        lock(&ALL).retain(|kept| kept.id != id);
        show(&kept.parts);
        write(&lock(&ALL));
        say(l("This program does not let itself be put aside", "Bu program kenara konmaya izin vermiyor").into());
    });
    news();
}

fn show(ids: &[isize]) {
    for id in ids {
        unsafe {
            let _ = ShowWindowAsync(handle(*id), SW_SHOW);
        }
    }
}

/// Brings one back to where it was.
pub fn take(id: isize) {
    let kept = {
        let mut all = lock(&ALL);
        let Some(at) = all.iter().position(|kept| kept.id == id) else { return };
        all.remove(at)
    };
    show(&[id]);
    show(&kept.parts);
    crate::bar::aside(move || {
        for _ in 0..20 {
            if seen(id) {
                break;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        shell::focus(id);
        // Only now, so that a sudden end in between loses nothing.
        write(&lock(&ALL));
        news();
    });
}

/// Brings back everything, also what an earlier Kavra has left behind.
pub fn all_back() {
    lock(&ALL).clear();
    let Ok(data) = std::fs::read(file()) else { return };
    let list: Vec<(isize, u32)> = serde_json::from_slice(&data).unwrap_or_default();
    // Windows gives a number again when its window is gone, so the process has to be the same.
    let ids: Vec<isize> = list.into_iter().filter(|(id, owner)| *owner != 0 && process(*id) == *owner).map(|(id, _)| id).collect();
    show(&ids);
    let _ = std::fs::remove_file(file());
}

/// A window may end or come back by itself, for example when its program is started again.
fn sweep() {
    let mut all = lock(&ALL);
    let before = all.len();
    all.retain(|kept| unsafe { IsWindow(Some(handle(kept.id))).as_bool() } && (!seen(kept.id) || kept.since.elapsed() < Duration::from_secs(2)));
    if all.len() != before {
        write(&all);
    }
}

impl Bar {
    /// Win+Alt+H puts the window in front aside, and with Shift the last one comes back. Another program may have these keys already, then only the menu is left.
    pub fn hear_keys(&self) {
        let on = self.settings.nook && self.settings.taskbar && self.settings.agreed();
        unsafe {
            for (id, more) in [(1, MOD_NOREPEAT), (2, MOD_NOREPEAT | MOD_SHIFT)] {
                let _ = UnregisterHotKey(Some(self.window()), id);
                if on {
                    let _ = RegisterHotKey(Some(self.window()), id, MOD_WIN | MOD_ALT | more, u32::from(b'H'));
                }
            }
        }
        if !on && count() > 0 {
            all_back();
        }
    }

    pub fn put_front(&mut self) {
        let front = shell::front().0 as isize;
        let found = self.all_apps().iter().find_map(|app| app.windows.iter().find(|window| window.id == front).map(|window| (window.clone(), app.key.clone())));
        if let Some((window, key)) = found {
            put(&window, &key);
        }
    }

    pub fn take_last(&mut self) {
        let last = lock(&ALL).last().map(|kept| kept.id);
        if let Some(id) = last {
            take(id);
        }
    }

    /// The window of an app that is aside. A click on the app means that one, not a new window.
    pub fn nooked(&self, key: &str) -> Option<isize> {
        lock(&ALL).iter().rev().find(|kept| kept.key == key).map(|kept| kept.id)
    }

    pub fn hear_nook(&mut self) {
        sweep();
        if count() == 0 && self.quick.as_ref().is_some_and(|quick| quick.part == Part::Nook) {
            self.close_quick(false);
        }
    }

    pub fn nook_size(&self) -> (f32, f32) {
        (320.0, 50.0 + count().clamp(1, MOST) as f32 * LINE + 34.0)
    }

    pub fn draw_nook(&mut self, quick: &mut Quick, area: Area) {
        let all = lock(&ALL).clone();
        for (at, kept) in all.iter().rev().take(MOST).enumerate() {
            let place = Area::new(area.x + 10.0, area.y + 48.0 + at as f32 * LINE, area.w - 20.0, LINE - 2.0);
            self.quick_spot(quick, &kept.title, place, Some(Act::Unput(kept.id)), 9.0);
            if let Some(icon) = self.icon_of(&kept.key).and_then(|pixels| self.paint.picture(&format!("nook {}", kept.key), &pixels, 22.0)) {
                self.paint.put(&icon, Area::new(place.x + 8.0, place.y + 8.0, 22.0, 22.0), 1.0);
            }
            self.paint.text(&kept.title, Area::new(place.x + 40.0, place.y, place.w - 50.0, place.h), font(12.5, 500), LIGHT);
        }
        let foot = Area::new(area.x + 18.0, area.y + area.h - 34.0, area.w - 36.0, 24.0);
        self.paint.text(l("Win+Alt+H puts the window in front aside", "Win+Alt+H öndeki pencereyi kenara koyar"), foot, font(11.5, 400), DIM);
    }

    pub fn draw_aside(&mut self, ink: Colour) {
        let Some((from, wide)) = self.place(Kind::Nook) else { return };
        let (x, y) = (from + wide / 2.0, (self.floor() - self.edge() - self.tall() / 2.0).round());
        if self.lit(Part::Nook, from, wide) {
            self.paint.fill(Area::new(from - 5.0, y - 15.0, wide + 10.0, 30.0), 8.0, ink.solid(0.12));
        }
        // A window behind another one, with how many there are.
        let box_ = Area::new(x - 9.0, y - 6.0, 15.0, 13.0);
        self.paint.frame(box_, 3.5, 1.3, ink);
        self.paint.line((x - 5.5, y - 9.0), (x + 7.0, y - 9.0), 1.3, ink.solid(0.6));
        self.paint.line((x + 9.0, y - 7.0), (x + 9.0, y + 3.5), 1.3, ink.solid(0.6));
        self.paint.text(&count().min(99).to_string(), box_, font(9.5, 700).side(Side::Middle), ink);
    }
}

/// For the check script.
pub fn state() -> Vec<String> {
    lock(&ALL).iter().map(|kept| kept.title.clone()).collect()
}
