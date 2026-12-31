//! The icons that the Windows taskbar keeps beside the clock, and behind its small arrow.
//!
//! Programs hand such an icon to the window that has the class of the Windows taskbar. While the Kavra bar is there, Kavra puts
//! an invisible window of that class before the real one, reads what comes and passes all of it on as it came. So the Windows
//! taskbar always knows everything too, and nothing is lost when Kavra ends.
use crate::bar::{Act, Bar};
use crate::paint::{font, Area, Colour, Pixels, Side, Step, DIM, LIGHT};
use crate::quick::{Part, Quick};
use crate::words::l;
use crate::{lock, news, note, shell, taskbar, KAVRA};
use kavra_core::dock::Kind;
use kavra_core::signs::{self, Change, Sign, Tap};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, LRESULT, WAIT_OBJECT_0, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{GetCurrentProcessId, OpenProcess, PROCESS_SYNCHRONIZE};
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows::Win32::UI::Shell::{SHAllocShared, SHFreeShared, SHLockShared, SHUnlockShared};
use windows::Win32::UI::WindowsAndMessaging::*;

const CELL: f32 = 44.0;

#[derive(Clone)]
pub struct Icon {
    pub sign: Sign,
    /// The number of the picture. A new picture has a new one.
    turn: u64,
    picture: Option<Arc<Pixels>>,
}

impl Icon {
    fn name(&self) -> String {
        if !self.sign.tip.is_empty() {
            return self.sign.tip.clone();
        }
        let mut id = 0;
        unsafe { GetWindowThreadProcessId(window(&self.sign), Some(&mut id)) };
        shell::file_of(id).and_then(|file| std::path::Path::new(&file).file_stem().map(|name| name.to_string_lossy().into_owned())).unwrap_or_else(|| l("A program", "Bir program").into())
    }
}

static ALL: LazyLock<Mutex<(Vec<Sign>, Vec<Icon>)>> = LazyLock::new(Mutex::default);
static REAL: AtomicIsize = AtomicIsize::new(0);
static TURN: AtomicU64 = AtomicU64::new(1);
/// Whether anybody sees the pictures now.
static SEEN: AtomicBool = AtomicBool::new(false);

fn window(sign: &Sign) -> HWND {
    HWND(sign.window as i32 as isize as *mut _)
}

/// What stands in the panel.
pub fn list() -> Vec<Icon> {
    lock(&ALL).1.iter().filter(|icon| !icon.sign.hidden).cloned().collect()
}

pub fn some() -> bool {
    lock(&ALL).1.iter().any(|icon| !icon.sign.hidden)
}

fn wanted() -> bool {
    let settings = lock(&KAVRA.settings);
    settings.taskbar && settings.hidden && settings.agreed()
}

/// A program that ended without a word leaves its icon behind.
fn sweep() {
    let mut all = lock(&ALL);
    let before = all.0.len();
    while let Some(at) = all.0.iter().position(|sign| unsafe { !IsWindow(Some(window(sign))).as_bool() }) {
        all.0.remove(at);
        all.1.remove(at);
    }
    let changed = all.0.len() != before;
    drop(all);
    if changed {
        news();
    }
}

fn heard(note: &signs::Note) {
    // The program may throw its picture away as soon as this message is answered.
    let picture = (note.flags & signs::ICON != 0 && note.icon != 0).then(|| shell::of_icon(HICON(note.icon as i32 as isize as *mut _))).flatten().map(Arc::new);
    let mut all = lock(&ALL);
    let (signs, icons) = &mut *all;
    let fresh = match signs::take(signs, note) {
        Change::Nothing => false,
        Change::Gone(at) => {
            icons.remove(at);
            true
        }
        Change::At(at, new) => {
            if icons.len() <= at {
                icons.push(Icon { sign: signs[at].clone(), turn: 0, picture: None });
            }
            icons[at].sign = signs[at].clone();
            if picture.is_some() {
                (icons[at].picture, icons[at].turn) = (picture, TURN.fetch_add(1, Relaxed));
            }
            new
        }
    };
    drop(all);
    if fresh || SEEN.load(Relaxed) {
        news();
    }
}

fn pass(message: u32, first: WPARAM, second: LPARAM) -> LRESULT {
    let mut answer = 0;
    unsafe { SendMessageTimeoutW(HWND(REAL.load(Relaxed) as *mut _), message, first, second, SMTO_ABORTIFHUNG, 4000, Some(&mut answer)) };
    LRESULT(answer as isize)
}

/// Programs also ask the taskbar for its place, or for room on the screen as Kavra does. What they ask lies in a memory that was
/// opened for the window they found, which is Kavra's. So Explorer gets a copy that is open for it, and the answer goes back.
unsafe fn hand_on(parcel: &COPYDATASTRUCT, data: &[u8], first: WPARAM, second: LPARAM) -> LRESULT {
    // After the bar itself (40 letters) and the number of the message comes the memory.
    const PLACE: std::ops::Range<usize> = 48..56;
    let memory = if data.len() == 64 { usize::from_le_bytes(data[PLACE].try_into().unwrap_or_default()) } else { 0 };
    if memory == 0 {
        return pass(WM_COPYDATA, first, second);
    }
    let mut them = 0;
    GetWindowThreadProcessId(HWND(REAL.load(Relaxed) as *mut _), Some(&mut them));
    let ours = SHLockShared(HANDLE(memory as *mut _), GetCurrentProcessId()) as *mut u8;
    if ours.is_null() {
        return LRESULT(0);
    }
    let size = (*(ours as *const u32)).clamp(4, 40);
    let mut answer = LRESULT(0);
    let copy = SHAllocShared(Some(ours as *const _), size, them);
    if !copy.is_invalid() {
        let mut data = data.to_vec();
        data[PLACE].copy_from_slice(&(copy.0 as usize).to_le_bytes());
        let parcel = COPYDATASTRUCT { lpData: data.as_mut_ptr() as *mut _, ..*parcel };
        answer = pass(WM_COPYDATA, first, LPARAM(&parcel as *const _ as isize));
        let theirs = SHLockShared(copy, them) as *const u8;
        if !theirs.is_null() {
            std::ptr::copy_nonoverlapping(theirs, ours, size as usize);
            let _ = SHUnlockShared(theirs as *const _);
        }
        let _ = SHFreeShared(copy, them);
    }
    let _ = SHUnlockShared(ours as *const _);
    answer
}

unsafe extern "system" fn hear(own: HWND, message: u32, first: WPARAM, second: LPARAM) -> LRESULT {
    match message {
        WM_COPYDATA if second.0 != 0 => {
            let parcel = &*(second.0 as *const COPYDATASTRUCT);
            let data = if parcel.lpData.is_null() { &[][..] } else { std::slice::from_raw_parts(parcel.lpData as *const u8, parcel.cbData as usize) };
            if parcel.dwData == 0 {
                return hand_on(parcel, data, first, second);
            }
            let about = if parcel.dwData == 1 { signs::read(data) } else { None };
            let mut answer = pass(message, first, second);
            if let Some(about) = about {
                if about.message == signs::ADD && answer.0 == 0 {
                    // The Windows taskbar has it from before. Then it takes over what is new.
                    let mut again = data.to_vec();
                    again[4..8].copy_from_slice(&signs::MODIFY.to_le_bytes());
                    let parcel = COPYDATASTRUCT { dwData: 1, cbData: again.len() as u32, lpData: again.as_mut_ptr() as *mut _ };
                    answer = pass(message, first, LPARAM(&parcel as *const _ as isize));
                }
                heard(&about);
            }
            answer
        }
        WM_COMMAND => pass(message, first, second),
        message if message >= WM_USER => pass(message, first, second),
        _ => DefWindowProcW(own, message, first, second),
    }
}

/// Stands before the taskbar of Windows as long as both are there and the person wants it.
pub fn watch() {
    let made = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    let Ok(program) = (unsafe { GetModuleHandleW(None) }) else { return };
    unsafe { RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(hear), hInstance: program.into(), lpszClassName: w!("Shell_TrayWnd"), ..Default::default() }) };
    loop {
        let real = wanted().then(taskbar::first).flatten();
        let Some(real) = real else {
            std::thread::sleep(Duration::from_millis(1000));
            continue;
        };
        let mut id = 0;
        unsafe { GetWindowThreadProcessId(real, Some(&mut id)) };
        let Ok(process) = (unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, id) }) else {
            std::thread::sleep(Duration::from_secs(5));
            continue;
        };
        REAL.store(real.0 as isize, Relaxed);
        unsafe {
            match CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, w!("Shell_TrayWnd"), taskbar::OURS, WS_POPUP, 0, 0, 0, 0, None, None, Some(program.into()), None) {
                Ok(own) => {
                    // Programs with fewer rights than Kavra may talk to it, as they may to Windows.
                    for message in [WM_COPYDATA, WM_COMMAND] {
                        let _ = ChangeWindowMessageFilterEx(own, message, MSGFLT_ALLOW, None);
                    }
                    first(own);
                    // Every program shows its icon again when it hears this.
                    let _ = PostMessageW(Some(HWND_BROADCAST), made, WPARAM(0), LPARAM(0));
                    serve(own, process);
                    let _ = DestroyWindow(own);
                }
                Err(trouble) => {
                    note(&format!("icons beside the clock: {trouble}"));
                    std::thread::sleep(Duration::from_secs(60));
                }
            }
            let _ = CloseHandle(process);
        }
        *lock(&ALL) = Default::default();
        news();
    }
}

fn first(own: HWND) {
    unsafe {
        if FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()).is_ok_and(|top| top != own) {
            let _ = SetWindowPos(own, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOSENDCHANGING);
        }
    }
}

/// Until Explorer ends or nobody wants this any more.
fn serve(own: HWND, process: HANDLE) {
    let mut looked = Instant::now();
    let mut message = MSG::default();
    loop {
        let woken = unsafe { MsgWaitForMultipleObjectsEx(Some(&[process]), 1000, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
        // A new Explorer must not find this window and think that it is there already.
        if woken == WAIT_OBJECT_0 {
            return;
        }
        unsafe {
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&message);
            }
        }
        if looked.elapsed() >= Duration::from_secs(1) {
            looked = Instant::now();
            if !wanted() || unsafe { !IsWindow(Some(HWND(REAL.load(Relaxed) as *mut _))).as_bool() } {
                return;
            }
            first(own);
            sweep();
        }
    }
}

/// Tells the program about a click on its icon.
fn tap(sign: &Sign, how: Tap) {
    let mut spot = windows::Win32::Foundation::POINT::default();
    let mut id = 0;
    unsafe {
        let _ = GetCursorPos(&mut spot);
        GetWindowThreadProcessId(window(sign), Some(&mut id));
        // Only then may it come to the front, and its menu closes when somebody clicks beside it.
        let _ = AllowSetForegroundWindow(id);
        for (first, second) in signs::words(sign, how, (spot.x, spot.y)) {
            let _ = PostMessageW(Some(window(sign)), sign.callback, WPARAM(first), LPARAM(second));
        }
    }
}

/// For the check script.
pub fn state() -> Vec<String> {
    list().iter().map(Icon::name).collect()
}

impl Bar {
    pub fn hidden_size(&self) -> (f32, f32) {
        let count = list().len().max(1);
        let columns = count.clamp(5, 6);
        (columns as f32 * CELL + 24.0, 50.0 + count.div_ceil(columns) as f32 * CELL + 34.0)
    }

    /// A click on one of the icons.
    pub fn tap_sign(&mut self, at: usize, right: bool) {
        let Some(icon) = list().get(at).cloned() else { return };
        if right {
            tap(&icon.sign, Tap::Right);
            // Its menu opens at the mouse, so the panel makes room.
            return self.close_quick(false);
        }
        let front = shell::front();
        let Some(quick) = &mut self.quick else { return };
        let twice = quick.tapped.as_ref().is_some_and(|(last, time, _)| *last == at && time.elapsed() < Duration::from_millis(unsafe { GetDoubleClickTime() }.into()));
        quick.tapped = Some((at, Instant::now(), front.0 as isize));
        tap(&icon.sign, if twice { Tap::Double } else { Tap::Left });
        self.dirty = true;
    }

    /// The program that was clicked has come to the front, so the panel is done.
    pub fn hidden_done(&mut self) {
        let front = shell::front();
        if self.quick.as_ref().is_some_and(|quick| quick.tapped.is_some_and(|(_, _, before)| before != front.0 as isize && !shell::ours(front))) {
            self.close_quick(false);
        }
    }

    pub fn draw_hidden(&mut self, quick: &mut Quick, area: Area) {
        SEEN.store(true, Relaxed);
        let all = list();
        let columns = ((area.w - 24.0) / CELL).round() as usize;
        let mut name = String::new();
        for (at, icon) in all.iter().enumerate() {
            let place = Area::new(area.x + 12.0 + (at % columns) as f32 * CELL, area.y + 48.0 + (at / columns) as f32 * CELL, CELL, CELL).grown(-2.0);
            let tip = icon.name();
            if self.quick_spot(quick, &tip, place, Some(Act::Sign(at)), 10.0) {
                name = tip.clone();
            }
            let inside = Area::new(place.x + place.w / 2.0, place.y + place.h / 2.0, 0.0, 0.0).grown(11.0);
            // The name of the picture has its number in it, so an old one is never shown.
            let known = format!("sign {} {}", icon.sign.window, icon.sign.id);
            if quick.turns.insert(known.clone(), icon.turn) != Some(icon.turn) {
                self.paint.forget(&known);
            }
            match icon.picture.as_ref().and_then(|picture| self.paint.picture(&known, picture, 22.0)) {
                Some(picture) => {
                    // Windows keeps the colours of such icons, and so does Kavra.
                    self.paint.put(&picture, inside, 1.0);
                }
                None => {
                    self.paint.fill(inside, 6.0, Colour(0xffffff, 0.14));
                    self.paint.text(&tip.chars().take(1).collect::<String>().to_uppercase(), inside, font(12.0, 600).side(Side::Middle), LIGHT);
                }
            }
        }
        let foot = Area::new(area.x + 18.0, area.y + area.h - 34.0, area.w - 36.0, 24.0);
        let text = if all.is_empty() { l("No program has an icon here now.", "Şu an burada simgesi olan program yok.") } else if name.is_empty() { l("Right-click for the program's menu", "Programın menüsü için sağ tıkla") } else { &name };
        self.paint.text(text, foot, font(11.5, 400), if name.is_empty() { DIM } else { LIGHT });
    }

    pub fn draw_more(&mut self, ink: Colour) {
        let Some((from, wide)) = self.place(Kind::More) else { return };
        let (x, y) = (from + wide / 2.0, (self.floor() - self.edge() - self.tall() / 2.0).round());
        if self.lit(Part::More, from, wide) {
            self.paint.fill(Area::new(from - 5.0, y - 15.0, wide + 10.0, 30.0), 8.0, ink.solid(0.12));
        }
        // An arrow without a gap at its tip.
        self.paint.shape((x - 5.0, y + 2.2), &[Step::Line(x, y - 2.8), Step::Line(x + 5.0, y + 2.2), Step::Line(x + 3.9, y + 3.3), Step::Line(x, y - 0.6), Step::Line(x - 3.9, y + 3.3)], ink);
    }
}

/// Nobody looks at the pictures any more.
pub fn unseen() {
    SEEN.store(false, Relaxed);
}
