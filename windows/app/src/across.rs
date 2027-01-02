//! One mouse and one keyboard for two computers. The mouse leaves over the edge of the screen, and from then on everything that is
//! pressed here goes to the other computer. What both say to each other is in the core.
use crate::config::{folder, note};
use crate::paint::Pixels;
use crate::words::l;
use crate::{lock, news, shell, KAVRA};
use base64::{engine::general_purpose::STANDARD, Engine};
use kavra_core::across::{self, crosses, enters, stays, Key, Kind, Out, Parcel, Screen, Side, Word};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering::SeqCst};
use std::sync::{Arc, LazyLock, Mutex, OnceLock};
use std::thread::Thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::core::{w, BOOL};
use windows::Win32::Foundation::{LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
use windows::Win32::System::DataExchange::{GetClipboardSequenceNumber, IsClipboardFormatAvailable, RegisterClipboardFormatW};
use windows::Win32::System::Threading::{GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// The mark on everything that Kavra presses for the other computer.
pub const OURS: usize = 0x4b61_7673;
/// The other side says something at least once a second.
const SILENT: Duration = Duration::from_secs(7);

// ---- what stays on the disk

/// The computer on the other side. The page of the settings writes this too.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Saved {
    pub key: String,
    pub name: String,
    pub system: String,
    /// This one waits and the other one comes.
    pub host: bool,
    pub address: String,
    pub side: String,
    pub on: bool,
    pub copies: bool,
    pub pages: bool,
    /// Ctrl here is Command there.
    pub turned: bool,
}

impl Default for Saved {
    fn default() -> Saved {
        Saved { key: String::new(), name: String::new(), system: String::new(), host: false, address: String::new(), side: "right".into(), on: true, copies: true, pages: true, turned: true }
    }
}

/// Two computers that are about to meet.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Pair {
    pub code: String,
    pub host: bool,
    pub address: String,
    pub until: u64,
}

fn time() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

fn place(name: &str) -> PathBuf {
    folder().join(name)
}

fn write(name: &str, data: &impl Serialize) {
    let _ = std::fs::create_dir_all(folder());
    let new = place(&format!("{name}.new"));
    if std::fs::write(&new, serde_json::to_vec(data).unwrap_or_default()).is_ok() {
        let _ = std::fs::rename(new, place(name));
    }
}

fn load<T: for<'a> Deserialize<'a>>(name: &str) -> Option<T> {
    serde_json::from_slice(&std::fs::read(place(name)).ok()?).ok()
}

impl Saved {
    pub fn load() -> Option<Saved> {
        load::<Saved>("across.json").filter(|saved| saved.secret().is_some())
    }

    fn secret(&self) -> Option<Key> {
        STANDARD.decode(&self.key).ok()?.try_into().ok()
    }
}

// ---- for the page of the settings

/// What the page shows. The key stays here.
pub fn now() -> Value {
    let mut saved = Saved::load().map(|saved| json!(saved)).unwrap_or(Value::Null);
    if let Some(saved) = saved.as_object_mut() {
        saved.remove("key");
    }
    let pair = load::<Pair>("across.pair").filter(|pair| pair.until > time());
    let state: Value = load("across.state").unwrap_or(Value::Null);
    json!({ "saved": saved, "pair": pair.map(|pair| json!({ "code": pair.code, "host": pair.host, "address": across::address().map(|address| address.to_string()) })), "state": state["state"], "trouble": state["trouble"] })
}

/// Shows a code, or takes the one that the other computer shows.
pub fn pair(code: Option<&str>, address: &str) -> bool {
    let (text, host) = match code {
        None => (across::code(), true),
        Some(typed) => match across::tidy(typed) {
            Some(code) => (code, false),
            None => return false,
        },
    };
    write("across.pair", &Pair { code: text, host, address: address.trim().into(), until: time() + 600 });
    true
}

pub fn stop() {
    let _ = std::fs::remove_file(place("across.pair"));
}

pub fn forget() {
    stop();
    let _ = std::fs::remove_file(place("across.json"));
}

pub fn change(change: &Value) {
    let Some(saved) = Saved::load() else { return };
    let mut all = json!(saved);
    for name in ["side", "on", "copies", "pages", "turned"] {
        if !change[name].is_null() {
            all[name] = change[name].clone();
        }
    }
    if let Ok(saved) = serde_json::from_value::<Saved>(all) {
        if Side::from(&saved.side).is_some() {
            write("across.json", &saved);
        }
    }
}

// ---- where the mouse is now

const HOME: u8 = 0;
const AWAY: u8 = 1;
/// The mouse of the other computer is here.
const GUEST: u8 = 2;

static WHERE: AtomicU8 = AtomicU8::new(HOME);
static LINE: Mutex<Option<Line>> = Mutex::new(None);
static SCREENS: Mutex<Vec<Screen>> = Mutex::new(Vec::new());
/// Where the hidden mouse waits while it is away, and where the one of the other computer is.
static SPOT: Mutex<(f64, f64)> = Mutex::new((0.0, 0.0));
/// The buttons that are down here, as bits, and whether the mouse holds a page of a browser.
static DOWN: AtomicU8 = AtomicU8::new(0);
static TAB: AtomicBool = AtomicBool::new(false);
static CARRIES: AtomicBool = AtomicBool::new(false);
/// What is pressed there because of this computer.
static SENT: Mutex<BTreeSet<u16>> = Mutex::new(BTreeSet::new());
static SENT_BUTTONS: AtomicU8 = AtomicU8::new(0);
/// What is pressed here because of the other one.
static HELD: Mutex<(BTreeSet<u16>, u8)> = Mutex::new((BTreeSet::new(), 0));
/// The number of the last copy that is already on both.
static COPY: AtomicU32 = AtomicU32::new(0);
/// Held while something from there is put down here, so that nobody takes it for something that the person has copied.
static PASTES: Mutex<()> = Mutex::new(());

#[derive(Clone)]
struct Line {
    out: Arc<Out>,
    side: Side,
    copies: bool,
    pages: bool,
    /// The other system names Ctrl and Command the other way round.
    turned: bool,
    scale: f64,
}

pub fn away() -> bool {
    WHERE.load(SeqCst) == AWAY
}

fn say(word: Word) {
    if let Some(line) = &*lock(&LINE) {
        line.out.say(word);
    }
}

/// When the other computer said something last, in milliseconds of this program.
static HEARD: AtomicU32 = AtomicU32::new(0);
static START: LazyLock<Instant> = LazyLock::new(Instant::now);

fn clock() -> u32 {
    START.elapsed().as_millis() as u32
}

/// The other one says something every second. If it does not, it sleeps or is gone, and nobody should have to wait for that.
fn silent() -> bool {
    clock().wrapping_sub(HEARD.load(SeqCst)) > 3000
}

/// Keeps the screen on while the mouse of the other computer is here.
fn wake() {
    use windows::Win32::System::Power::{SetThreadExecutionState, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED};
    unsafe { SetThreadExecutionState(ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED) };
}

/// A screen that is off may be missing for a while. Then the last ones count.
fn measure() {
    let all = screens();
    if !all.is_empty() {
        *lock(&SCREENS) = all;
    }
}

fn screens() -> Vec<Screen> {
    unsafe extern "system" fn each(_: HMONITOR, _: HDC, place: *mut RECT, all: LPARAM) -> BOOL {
        let (place, all) = (&*place, &mut *(all.0 as *mut Vec<Screen>));
        all.push((place.left.into(), place.top.into(), place.right.into(), place.bottom.into()));
        true.into()
    }
    let mut all: Vec<Screen> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut all as *mut _ as isize));
    }
    all
}

fn cursor() -> POINT {
    let mut spot = POINT::default();
    let _ = unsafe { GetCursorPos(&mut spot) };
    spot
}

fn send(input: INPUT) {
    unsafe { SendInput(&[input], std::mem::size_of::<INPUT>() as i32) };
}

fn mouse(flags: MOUSE_EVENT_FLAGS, x: i32, y: i32, data: i32) {
    send(INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: x, dy: y, mouseData: data as u32, dwFlags: flags, dwExtraInfo: OURS, ..Default::default() } } });
}

fn go((x, y): (f64, f64)) {
    let [left, top, wide, high] = [SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN].map(|what| f64::from(unsafe { GetSystemMetrics(what) }));
    let step = |at: f64, from: f64, size: f64| (((at.floor() - from) * 65536.0 + 32768.0) / size.max(1.0)) as i32;
    mouse(MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK, step(x, left, wide), step(y, top, high), 0);
}

fn button(which: u8, down: bool) {
    // Somebody who writes with the left hand has the buttons the other way round.
    let which = if which < 2 && unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0 { 1 - which } else { which };
    let (press, release, data) = match which {
        0 => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0),
        1 => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0),
        2 => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
        other => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, i32::from(other) - 2),
    };
    mouse(if down { press } else { release }, 0, 0, data);
}

fn key(usage: u16, down: bool) {
    let Some((scan, after)) = across::scan(usage) else { return };
    let mut flags = KEYEVENTF_SCANCODE;
    if after {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if !down {
        flags |= KEYEVENTF_KEYUP;
    }
    send(INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wScan: scan, dwFlags: flags, dwExtraInfo: OURS, ..Default::default() } } });
}

/// Lets go of everything that the other computer holds here.
fn loosen() {
    let (keys, buttons) = std::mem::take(&mut *lock(&HELD));
    keys.into_iter().for_each(|one| key(one, false));
    (0..5).filter(|which| buttons & 1 << which != 0).for_each(|which| button(which, false));
}

/// The mouse goes to the other computer.
fn leave(at: f32) {
    if silent() {
        return;
    }
    let all = lock(&SCREENS).clone();
    // The arrow cannot be hidden from other programs. At the right edge only a thin line of it is left.
    let Some(far) = all.iter().copied().max_by(|one, two| one.2.total_cmp(&two.2)) else { return };
    let park = (far.2 - 1.0, (far.1 + (far.3 - far.1) * 0.4).floor());
    if WHERE.compare_exchange(HOME, AWAY, SeqCst, SeqCst).is_err() {
        return;
    }
    *lock(&SPOT) = park;
    lock(&SENT).clear();
    SENT_BUTTONS.store(0, SeqCst);
    unsafe {
        let _ = SetCursorPos(park.0 as i32, park.1 as i32);
    }
    say(Word::Enter(at));
    news();
}

/// The mouse comes back. `at` says where, if it came over the edge.
fn back(at: Option<f32>) {
    if WHERE.compare_exchange(AWAY, HOME, SeqCst, SeqCst).is_err() {
        return;
    }
    let side = lock(&LINE).as_ref().map_or(Side::Right, |line| line.side);
    let (x, y) = enters(&lock(&SCREENS).clone(), side, at.unwrap_or(0.5));
    unsafe {
        let _ = SetCursorPos(x as i32, y as i32);
    }
    if at.is_none() {
        say(Word::Release);
    }
    news();
}

// ---- what the person does here

fn heard(extra: usize) -> bool {
    extra == OURS
}

/// A program that keeps the mouse in its window, such as a game, keeps it on this computer too.
fn caught() -> bool {
    let mut place = RECT::default();
    let wide = unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) };
    unsafe { GetClipCursor(&mut place) }.is_ok() && place.right - place.left < wide - 2
}

unsafe extern "system" fn mouse_hook(code: i32, what: WPARAM, about: LPARAM) -> LRESULT {
    let pass = || CallNextHookEx(None, code, what, about);
    let data = &*(about.0 as *const MSLLHOOKSTRUCT);
    if code < 0 || heard(data.dwExtraInfo) {
        return pass();
    }
    let what = what.0 as u32;
    let high = (data.mouseData >> 16) as i16;
    let press = match what {
        WM_LBUTTONDOWN => Some((0, true)),
        WM_LBUTTONUP => Some((0, false)),
        WM_RBUTTONDOWN => Some((1, true)),
        WM_RBUTTONUP => Some((1, false)),
        WM_MBUTTONDOWN => Some((2, true)),
        WM_MBUTTONUP => Some((2, false)),
        WM_XBUTTONDOWN => Some((2 + high.clamp(1, 2) as u8, true)),
        WM_XBUTTONUP => Some((2 + high.clamp(1, 2) as u8, false)),
        _ => None,
    };
    if away() && silent() {
        back(None);
    }
    if away() {
        if let Some((which, down)) = press {
            let bit = 1 << which;
            if !down && DOWN.fetch_and(!bit, SeqCst) & bit != 0 {
                return pass();
            }
            if down {
                SENT_BUTTONS.fetch_or(bit, SeqCst);
            }
            // The button of a page that was carried over is let go there, where nobody has pressed it.
            if down || SENT_BUTTONS.fetch_and(!bit, SeqCst) & bit != 0 {
                say(Word::Button(which, down));
            }
            return LRESULT(1);
        }
        let scale = lock(&LINE).as_ref().map_or(1.0, |line| line.scale);
        match what {
            WM_MOUSEMOVE => {
                let (x, y) = *lock(&SPOT);
                let step = (f64::from(data.pt.x) - x, f64::from(data.pt.y) - y);
                if step != (0.0, 0.0) {
                    say(Word::Move((step.0 / scale) as f32, (step.1 / scale) as f32));
                }
            }
            WM_MOUSEWHEEL => say(Word::Wheel(0.0, high.into())),
            WM_MOUSEHWHEEL => say(Word::Wheel(high.into(), 0.0)),
            _ => {}
        }
        return LRESULT(1);
    }
    if let Some((which, down)) = press {
        let bit = 1 << which;
        if down { DOWN.fetch_or(bit, SeqCst) } else { DOWN.fetch_and(!bit, SeqCst) };
        if which == 0 {
            TAB.store(false, SeqCst);
            if down {
                touched(data.pt);
            }
        }
        if WHERE.load(SeqCst) == GUEST {
            take_back();
        }
        return pass();
    }
    if what != WM_MOUSEMOVE {
        return pass();
    }
    let from = cursor();
    if WHERE.load(SeqCst) == GUEST {
        // A mouse that is only shaken by the table takes nothing away from anybody.
        if (data.pt.x - from.x).abs() + (data.pt.y - from.y).abs() < 4 {
            return pass();
        }
        take_back();
    }
    let Some((side, pages)) = lock(&LINE).as_ref().map(|line| (line.side, line.pages)) else { return pass() };
    let out = crosses(&lock(&SCREENS), side, (from.x.into(), from.y.into()), (data.pt.x.into(), data.pt.y.into()));
    let Some(at) = out.filter(|_| !caught()) else { return pass() };
    match DOWN.load(SeqCst) {
        0 => {
            leave(at);
            LRESULT(1)
        }
        1 if pages && TAB.load(SeqCst) && !CARRIES.swap(true, SeqCst) => {
            std::thread::spawn(move || {
                carry(at);
                CARRIES.store(false, SeqCst);
            });
            pass()
        }
        _ => pass(),
    }
}

/// Somebody took the mouse of this computer, so it belongs to this computer again.
fn take_back() {
    if WHERE.compare_exchange(GUEST, HOME, SeqCst, SeqCst).is_ok() {
        loosen();
        say(Word::Release);
        news();
    }
}

unsafe extern "system" fn key_hook(code: i32, what: WPARAM, about: LPARAM) -> LRESULT {
    let pass = || CallNextHookEx(None, code, what, about);
    let data = &*(about.0 as *const KBDLLHOOKSTRUCT);
    if code < 0 || heard(data.dwExtraInfo) || !away() {
        return pass();
    }
    let down = matches!(what.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
    // With AltGr, Windows presses a Ctrl that nobody has touched, and around some other keys a Shift.
    if data.scanCode & 0x200 != 0 {
        return LRESULT(1);
    }
    let scan = if data.scanCode & 0xff == 0 { MapVirtualKeyW(data.vkCode, MAPVK_VK_TO_VSC) } else { data.scanCode & 0xff };
    // Windows marks the right Shift in a way that no keyboard does, and some programs leave the mark out.
    let after = data.flags.contains(LLKHF_EXTENDED);
    let Some(usage) = across::usage(scan, after).or_else(|| across::usage(scan, !after)) else { return pass() };
    {
        let mut sent = lock(&SENT);
        // What was pressed before the mouse left is let go here.
        if !down && !sent.remove(&usage) {
            return pass();
        }
        if down {
            sent.insert(usage);
        }
        // Both Shift keys together always bring the mouse back.
        if sent.contains(&0xe1) && sent.contains(&0xe5) {
            drop(sent);
            back(None);
            return LRESULT(1);
        }
    }
    say(Word::Key(usage, down));
    LRESULT(1)
}

/// Listens to the mouse and the keys while there is somebody on the other side.
fn listen() -> u32 {
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || unsafe {
        let _ = tell.send(GetCurrentThreadId());
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        let place = || {
            let hooks = [SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), None, 0), SetWindowsHookExW(WH_KEYBOARD_LL, Some(key_hook), None, 0)];
            hooks.map(|hook| hook.map_err(|trouble| note(&format!("across: {trouble}"))).ok())
        };
        let drop_all = |hooks: [Option<HHOOK>; 2]| hooks.into_iter().flatten().for_each(|hook| {
            let _ = UnhookWindowsHookEx(hook);
        });
        let mut hooks = place();
        // After a slow moment Windows drops a hook without a word.
        SetTimer(None, 0, 20_000, None);
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            if message.message == WM_TIMER && !away() {
                drop_all(std::mem::take(&mut hooks));
                hooks = place();
            }
        }
        drop_all(hooks);
    });
    told.recv().unwrap_or(0)
}

// ---- a page that is carried over

static LOOKER: OnceLock<std::sync::mpsc::Sender<POINT>> = OnceLock::new();

fn browser(window: windows::Win32::Foundation::HWND) -> bool {
    if !matches!(shell::class(window).as_str(), "Chrome_WidgetWin_1" | "MozillaWindowClass") {
        return false;
    }
    let mut id = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut id)) };
    let file = shell::file_of(id).unwrap_or_default().to_lowercase();
    ["chrome.exe", "msedge.exe", "brave.exe", "opera.exe", "vivaldi.exe", "chromium.exe", "firefox.exe", "browser.exe", "arc.exe"].iter().any(|name| file.ends_with(&format!("\\{name}")))
}

/// The left button went down. Was it on the tab of a browser? The hook has no time to ask, so somebody else does.
fn touched(spot: POINT) {
    if lock(&LINE).as_ref().is_some_and(|line| line.pages) {
        let _ = LOOKER.get_or_init(looker).send(spot);
    }
}

fn looker() -> std::sync::mpsc::Sender<POINT> {
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, UIA_TabItemControlTypeId};
    let (send, take) = std::sync::mpsc::channel::<POINT>();
    std::thread::spawn(move || {
        shell::free();
        while let Ok(spot) = take.recv() {
            let window = unsafe { GetAncestor(WindowFromPoint(spot), GA_ROOT) };
            let mut place = RECT::default();
            let _ = unsafe { GetWindowRect(window, &mut place) };
            if spot.y - place.top > 90 || !browser(window) {
                continue;
            }
            let on_tab = || unsafe {
                let eye: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
                let walker = eye.ControlViewWalker()?;
                let mut part = eye.ElementFromPoint(spot)?;
                for _ in 0..5 {
                    if part.CurrentControlType()? == UIA_TabItemControlTypeId {
                        return Ok(true);
                    }
                    part = walker.GetParentElement(&part)?;
                }
                windows::core::Result::Ok(false)
            };
            if on_tab().unwrap_or(false) && DOWN.load(SeqCst) & 1 != 0 {
                TAB.store(true, SeqCst);
            }
        }
    });
    send
}

/// What the address bar of the browser in front says. The page itself is not looked at.
fn page() -> Option<String> {
    use windows::core::Interface;
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Accessibility::*;
    let window = shell::front();
    if !browser(window) {
        return None;
    }
    unsafe {
        let eye: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let walker = eye.ControlViewWalker().ok()?;
        let mut wait = std::collections::VecDeque::from([eye.ElementFromHandle(window).ok()?]);
        let end = Instant::now() + Duration::from_millis(1500);
        while let Some(part) = wait.pop_front() {
            if Instant::now() > end {
                break;
            }
            let kind = part.CurrentControlType().unwrap_or_default();
            if kind == UIA_EditControlTypeId {
                let text = part.GetCurrentPattern(UIA_ValuePatternId).ok().and_then(|found| found.cast::<IUIAutomationValuePattern>().ok()).and_then(|value| value.CurrentValue().ok()).map(|text| text.to_string());
                if let Some(address) = text.and_then(|text| across::whole(&text)) {
                    return Some(address);
                }
            }
            if kind == UIA_DocumentControlTypeId || kind == UIA_TabControlTypeId {
                continue;
            }
            let mut next = walker.GetFirstChildElement(&part).ok();
            while let Some(child) = next {
                next = walker.GetNextSiblingElement(&child).ok();
                wait.push_back(child);
            }
        }
    }
    None
}

/// The tab goes back to its place here, and the page opens there. Nothing is closed, because half a form would be lost.
fn carry(at: f32) {
    shell::free();
    let Some(address) = page() else { return };
    if DOWN.load(SeqCst) != 1 {
        return;
    }
    for down in [true, false] {
        key(0x29, down);
    }
    std::thread::sleep(Duration::from_millis(60));
    button(0, false);
    DOWN.fetch_and(!1, SeqCst);
    TAB.store(false, SeqCst);
    std::thread::sleep(Duration::from_millis(40));
    say(Word::Page(address));
    leave(at);
}

// ---- what was copied

fn secret() -> bool {
    unsafe {
        // Password managers mark what they copy.
        [w!("ExcludeClipboardContentFromMonitorProcessing"), w!("Clipboard Viewer Ignore"), w!("CanUploadToCloudClipboard")].into_iter().enumerate().any(|(at, name)| {
            let format = RegisterClipboardFormatW(name);
            IsClipboardFormatAvailable(format).is_ok() && (at < 2 || !allowed(format))
        })
    }
}

/// This mark comes with a yes or a no.
fn allowed(format: u32) -> bool {
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
    use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
    unsafe {
        if OpenClipboard(None).is_err() {
            return false;
        }
        let yes = GetClipboardData(format).is_ok_and(|data| {
            let data = HGLOBAL(data.0);
            let value = GlobalLock(data) as *const u32;
            let yes = !value.is_null() && value.read_unaligned() != 0;
            let _ = GlobalUnlock(data);
            yes
        });
        let _ = CloseClipboard();
        yes
    }
}

/// A text, a picture, or a file that is a picture.
fn copied() -> Option<(Kind, Vec<u8>)> {
    let mut board = arboard::Clipboard::new().ok()?;
    if let Ok(files) = board.get().file_list() {
        let [file] = files.as_slice() else { return None };
        let kind = file.extension()?.to_string_lossy().to_lowercase();
        if !["png", "jpg", "jpeg", "bmp", "gif", "webp", "heic"].contains(&kind.as_str()) || file.metadata().ok()?.len() > across::ROOM as u64 {
            return None;
        }
        return Some((Kind::Picture, if kind == "png" { std::fs::read(file).ok()? } else { shell::png(&decode(file)?)? }));
    }
    if let Ok(text) = board.get_text() {
        return (!text.is_empty()).then(|| (Kind::Text, text.replace("\r\n", "\n").into_bytes()));
    }
    let picture = board.get_image().ok()?;
    Some((Kind::Picture, shell::png(&Pixels { width: picture.width as u32, height: picture.height as u32, data: picture.bytes.into_owned() })?))
}

fn decode(file: &std::path::Path) -> Option<Pixels> {
    use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat, BitmapTransform, ColorManagementMode, ExifOrientationMode};
    use windows::Storage::{FileAccessMode, StorageFile};
    shell::free();
    let read = || -> windows::core::Result<Pixels> {
        let stream = StorageFile::GetFileFromPathAsync(&file.as_os_str().into())?.get()?.OpenAsync(FileAccessMode::Read)?.get()?;
        let decoder = BitmapDecoder::CreateAsync(&stream)?.get()?;
        let data = decoder.GetPixelDataTransformedAsync(BitmapPixelFormat::Rgba8, BitmapAlphaMode::Straight, &BitmapTransform::new()?, ExifOrientationMode::RespectExifOrientation, ColorManagementMode::DoNotColorManage)?.get()?;
        Ok(Pixels { data: data.DetachPixelData()?.to_vec(), width: decoder.OrientedPixelWidth()?, height: decoder.OrientedPixelHeight()? })
    };
    read().ok()
}

/// Looks whether something new was copied. Asking for the number of the last copy costs nothing.
fn copies(out: Arc<Out>, open: Arc<AtomicBool>) {
    shell::free();
    COPY.store(unsafe { GetClipboardSequenceNumber() }, SeqCst);
    while open.load(SeqCst) {
        std::thread::sleep(Duration::from_millis(250));
        let number = unsafe { GetClipboardSequenceNumber() };
        if number == COPY.load(SeqCst) {
            continue;
        }
        // A program often puts several things there, one after the other.
        std::thread::sleep(Duration::from_millis(120));
        {
            let _quiet = lock(&PASTES);
            let number = unsafe { GetClipboardSequenceNumber() };
            if COPY.swap(number, SeqCst) == number {
                continue;
            }
        }
        if !lock(&LINE).as_ref().is_some_and(|line| line.copies) || secret() {
            continue;
        }
        if let Some((kind, data)) = copied().filter(|(_, data)| data.len() <= across::ROOM) {
            out.copied(kind, &data);
        }
    }
}

fn paste(kind: Kind, data: Vec<u8>) {
    // Before the lock, because a big picture takes a while.
    let picture = (kind == Kind::Picture).then(|| shell::decode_png(data.as_slice())).flatten();
    let _quiet = lock(&PASTES);
    let Ok(mut board) = arboard::Clipboard::new() else { return };
    let done = match kind {
        Kind::Text => String::from_utf8(data).ok().is_some_and(|text| board.set_text(text.replace('\n', "\r\n")).is_ok()),
        Kind::Picture => picture.is_some_and(|picture| board.set_image(arboard::ImageData { width: picture.width as usize, height: picture.height as usize, bytes: picture.data.into() }).is_ok()),
    };
    drop(board);
    COPY.store(unsafe { GetClipboardSequenceNumber() }, SeqCst);
    if !done {
        note("across: what was copied there did not fit here");
    }
}

// ---- the other computer

static WAITER: OnceLock<Thread> = OnceLock::new();
static TURN: AtomicU32 = AtomicU32::new(0);

/// The page of the settings has changed something.
pub fn reload() {
    TURN.fetch_add(1, SeqCst);
    if let Some(waiter) = WAITER.get() {
        waiter.unpark();
    }
    let (Some(saved), mut line) = (Saved::load(), lock(&LINE)) else { return };
    if let (Some(line), Some(side)) = (line.as_mut(), Side::from(&saved.side)) {
        (line.copies, line.pages, line.turned) = (saved.copies, saved.pages, saved.turned && saved.system != "windows");
        if line.side != side {
            line.side = side;
            line.out.say(Word::Stands(side.other()));
        }
    }
}

fn tell(state: &str, trouble: &str) {
    write("across.state", &json!({ "state": state, "trouble": trouble }));
}

pub fn start() {
    let waiter = std::thread::spawn(|| {
        tell("off", "");
        loop {
            let turn = TURN.load(SeqCst);
            let pair = load::<Pair>("across.pair").filter(|pair| pair.until > time() && !pair.code.is_empty());
            let saved = Saved::load().filter(|saved| saved.on);
            if pair.is_none() && saved.is_none() {
                tell("off", "");
                std::thread::park_timeout(Duration::from_secs(if TURN.load(SeqCst) == turn { 3600 } else { 0 }));
                continue;
            }
            let host = pair.as_ref().map_or_else(|| saved.as_ref().is_some_and(|saved| saved.host), |pair| pair.host);
            if host { wait(turn, pair, saved) } else { visit(turn, pair, saved) }
        }
    });
    let _ = WAITER.set(waiter.thread().clone());
}

fn changed(turn: u32) -> bool {
    TURN.load(SeqCst) != turn
}

fn keys(pair: &Option<Pair>, saved: &Option<Saved>) -> Vec<Key> {
    let code = pair.as_ref().filter(|pair| pair.until > time()).and_then(|pair| across::tidy(&pair.code)).map(|code| across::seed(&code));
    code.into_iter().chain(saved.as_ref().and_then(Saved::secret)).collect()
}

/// This computer waits until the other one comes.
fn wait(turn: u32, pair: Option<Pair>, saved: Option<Saved>) {
    let doors = TcpListener::bind(("0.0.0.0", across::PORT)).and_then(|door| door.set_nonblocking(true).map(|()| door)).and_then(|door| {
        let ear = UdpSocket::bind(("0.0.0.0", across::PORT))?;
        ear.set_read_timeout(Some(Duration::from_millis(150)))?;
        Ok((door, ear))
    });
    let (door, ear) = match doors {
        Ok(doors) => doors,
        Err(trouble) => {
            note(&format!("across: {trouble}"));
            tell("waiting", "busy");
            return std::thread::park_timeout(Duration::from_secs(5));
        }
    };
    tell("waiting", "");
    while !changed(turn) {
        let keys = keys(&pair, &saved);
        if keys.is_empty() {
            return;
        }
        let mut ask = [0u8; 64];
        if let Ok((size, from)) = ear.recv_from(&mut ask) {
            if let Some(answer) = across::answer(&ask[..size], &keys) {
                let _ = ear.send_to(&answer, from);
            }
        }
        if let Ok((stream, from)) = door.accept() {
            let _ = stream.set_nonblocking(false);
            let coded = pair.is_some();
            if talk(stream, from, &keys, true, coded, turn) {
                tell("waiting", "");
                // The code is used up. From now on both know the lasting key.
                if coded {
                    return;
                }
            }
        }
    }
}

/// This computer goes to the other one.
fn visit(turn: u32, pair: Option<Pair>, saved: Option<Saved>) {
    let keys = keys(&pair, &saved);
    let Some(key) = keys.first().copied() else { return };
    tell("looking", "");
    let known = pair.as_ref().map(|pair| pair.address.clone()).or_else(|| saved.as_ref().map(|saved| saved.address.clone())).unwrap_or_default();
    let reach = |address: IpAddr| TcpStream::connect_timeout(&SocketAddr::new(address, across::PORT), Duration::from_millis(1500)).ok().map(|stream| (stream, address));
    let mut slow = 1;
    while !changed(turn) && pair.as_ref().is_none_or(|pair| pair.until > time()) {
        let found = known.parse().ok().and_then(reach).or_else(|| across::find(&key, Duration::from_secs(2)).and_then(reach));
        if let Some((stream, address)) = found {
            if talk(stream, SocketAddr::new(address, across::PORT), &[key], false, pair.is_some(), turn) {
                return;
            }
            if pair.is_some() {
                tell("looking", "code");
            }
        } else if slow > 2 && pair.is_some() {
            tell("looking", "nobody");
        }
        // The other one may be off for days.
        std::thread::park_timeout(Duration::from_secs(if pair.is_some() { 1 } else { slow.min(10) }));
        slow += 1;
    }
}

/// The whole time with the other computer. Says whether they knew each other.
fn talk(mut stream: TcpStream, from: SocketAddr, keys: &[Key], host: bool, coded: bool, turn: u32) -> bool {
    if across::ready(&stream, SILENT).is_err() {
        return false;
    }
    let Ok(met) = across::meet(&mut stream, keys, host) else { return false };
    let coded = coded && met.which == 0;
    let (out, open, mut ear) = (Arc::new(Out::default()), Arc::new(AtomicBool::new(true)), met.ear);
    out.say(Word::Hello(json!({ "name": std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows".into()), "system": "windows", "version": crate::update::VERSION }).to_string()));
    let speaker = {
        let (Ok(mut stream), out) = (stream.try_clone(), out.clone()) else { return false };
        std::thread::spawn(move || out.speak(&mut stream, met.mouth))
    };
    let mut saved = None;
    // The first word proves that the other one really has the key.
    if let Ok(Some(Word::Hello(about))) = ear.hear(&mut stream) {
        let about: Value = serde_json::from_str(&about).unwrap_or_default();
        let text = |name: &str| about[name].as_str().unwrap_or("").chars().filter(|letter| !letter.is_control()).take(60).collect::<String>();
        let old = Saved::load();
        let mut now = Saved { name: text("name"), system: text("system"), address: from.ip().to_string(), host, ..old.clone().unwrap_or_default() };
        if coded {
            now = Saved { key: STANDARD.encode(met.lasting), on: true, ..now };
        }
        if Some(&now) != old.as_ref() {
            write("across.json", &now);
        }
        if coded {
            stop();
            *lock(&KAVRA.notice) = Some(l(format!("Connected with {}", now.name), format!("{} bağlandı", now.name)));
        }
        saved = Some(now);
    }
    let Some(saved) = saved else {
        out.shut();
        let _ = speaker.join();
        return false;
    };
    tell("on", "");
    measure();
    HEARD.store(clock(), SeqCst);
    let scale = || f64::from(unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() }) / 96.0;
    *lock(&LINE) = Some(Line { out: out.clone(), side: Side::from(&saved.side).unwrap_or(Side::Right), copies: saved.copies, pages: saved.pages, turned: saved.turned && saved.system != "windows", scale: scale() });
    if host {
        out.say(Word::Stands(Side::from(&saved.side).unwrap_or(Side::Right).other()));
    }
    let hooks = listen();
    {
        let (out, open) = (out.clone(), open.clone());
        std::thread::spawn(move || copies(out, open));
    }
    news();
    let (mut parcel, mut looked) = (Parcel::default(), Instant::now());
    let mut seen = turn;
    while let Ok(word) = ear.hear(&mut stream) {
        HEARD.store(clock(), SeqCst);
        if looked.elapsed() > Duration::from_secs(1) {
            looked = Instant::now();
            measure();
            if WHERE.load(SeqCst) == GUEST {
                wake();
            }
            if let Some(line) = &mut *lock(&LINE) {
                line.scale = scale();
            }
        }
        // Switched off, forgotten, or about to meet another computer.
        if changed(seen) {
            seen = TURN.load(SeqCst);
            if place("across.pair").exists() || !Saved::load().is_some_and(|now| now.on && now.key == saved.key) {
                break;
            }
        }
        if let Some(word) = word {
            take(word, &mut parcel);
        }
    }
    open.store(false, SeqCst);
    back(None);
    if WHERE.swap(HOME, SeqCst) == GUEST {
        loosen();
    }
    *lock(&LINE) = None;
    out.shut();
    let _ = stream.shutdown(std::net::Shutdown::Both);
    unsafe {
        let _ = PostThreadMessageW(hooks, WM_QUIT, WPARAM(0), LPARAM(0));
    }
    let _ = speaker.join();
    DOWN.store(0, SeqCst);
    news();
    true
}

/// What the other computer says.
fn take(word: Word, parcel: &mut Parcel) {
    let Some(line) = lock(&LINE).clone() else { return };
    let guest = WHERE.load(SeqCst) == GUEST;
    match word {
        Word::Enter(at) => {
            // If both left at the same moment, both mice go home again.
            if away() {
                back(None);
                return;
            }
            WHERE.store(GUEST, SeqCst);
            wake();
            let spot = enters(&lock(&SCREENS), line.side, at);
            *lock(&SPOT) = spot;
            go(spot);
            news();
        }
        Word::Move(x, y) if guest => {
            let from = *lock(&SPOT);
            let to = (from.0 + f64::from(x) * line.scale, from.1 + f64::from(y) * line.scale);
            let all = lock(&SCREENS).clone();
            if lock(&HELD).1 == 0 {
                if let Some(at) = crosses(&all, line.side, (from.0.floor(), from.1.floor()), to) {
                    WHERE.store(HOME, SeqCst);
                    loosen();
                    line.out.say(Word::Leave(at));
                    return news();
                }
            }
            let to = stays(&all, (from.0.floor(), from.1.floor()), to);
            *lock(&SPOT) = to;
            go(to);
        }
        Word::Button(which, down) if guest => {
            let bit = 1u8 << which;
            let held = &mut lock(&HELD).1;
            if down { *held |= bit } else { *held &= !bit }
            button(which, down);
        }
        Word::Wheel(x, y) if guest => {
            if y.abs() >= 1.0 {
                mouse(MOUSEEVENTF_WHEEL, 0, 0, y as i32);
            }
            if x.abs() >= 1.0 {
                mouse(MOUSEEVENTF_HWHEEL, 0, 0, x as i32);
            }
        }
        Word::Key(usage, down) if guest => {
            let usage = if line.turned { across::turned(usage) } else { usage };
            let held = &mut lock(&HELD).0;
            if down { held.insert(usage) } else { held.remove(&usage) };
            key(usage, down);
        }
        Word::Leave(at) => back(Some(at)),
        Word::Release => {
            back(Some(0.5));
            if WHERE.compare_exchange(GUEST, HOME, SeqCst, SeqCst).is_ok() {
                loosen();
                news();
            }
        }
        Word::Page(address) if line.pages => {
            if let Some(address) = across::page(&address).map(str::to_string) {
                crate::bar::aside(move || {
                    shell::open(&address);
                });
            }
        }
        Word::Stands(side) => {
            if let Some(line) = &mut *lock(&LINE) {
                line.side = side;
            }
            if let Some(saved) = Saved::load().filter(|saved| saved.side != side.name()) {
                write("across.json", &Saved { side: side.name().into(), ..saved });
            }
        }
        word => {
            if let Some((kind, data)) = parcel.take(&word).filter(|_| line.copies) {
                std::thread::spawn(move || paste(kind, data));
            }
        }
    }
}

/// For the check script.
pub fn state() -> Value {
    let place = ["home", "away", "guest"][usize::from(WHERE.load(SeqCst).min(2))];
    json!({ "on": lock(&LINE).is_some(), "where": place })
}

