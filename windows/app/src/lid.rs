//! A laptop with its lid closed that the phone can still reach. Windows would send it to sleep, and nobody reaches a computer that sleeps.
//! So for as long as it is wanted, Kavra tells Windows to do nothing when the lid closes, locks the screen itself, and puts the old choice back afterwards.
use crate::config::{folder, note};
use crate::{jobs, lock, phone, shell, KAVRA};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use windows::core::{w, GUID, PWSTR};
use windows::Win32::Foundation::{LocalFree, HANDLE, HLOCAL, HWND};
use windows::Win32::System::Power::*;
use windows::Win32::System::Threading::{POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0};
use windows::Win32::UI::WindowsAndMessaging::DEVICE_NOTIFY_WINDOW_HANDLE;

const BUTTONS: GUID = GUID::from_u128(0x4f971e89_eebd_4455_a8de_9e59040e7347);
const CLOSE: GUID = GUID::from_u128(0x5ca83367_6e45_459f_a27b_476b1d01c936);
pub const SWITCH: GUID = GUID::from_u128(0xba3e0f4d_b817_4094_a2d1_d56379e6a0f3);
/// Below this the battery is worth more than a job.
const LEAST: u8 = 30;

/// What Windows did before when the lid closed: plugged in and on the battery.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Before {
    scheme: u128,
    plugged: u32,
    battery: u32,
}

static HELD: Mutex<Option<Before>> = Mutex::new(None);
static CLOSED: AtomicBool = AtomicBool::new(false);
static AWAKE: Mutex<Option<isize>> = Mutex::new(None);

fn place() -> std::path::PathBuf {
    folder().join("lid.json")
}

fn scheme() -> Option<GUID> {
    let mut found = std::ptr::null_mut();
    unsafe {
        PowerGetActiveScheme(None, &mut found).ok().ok()?;
        let scheme = *found;
        let _ = LocalFree(Some(HLOCAL(found as *mut _)));
        Some(scheme)
    }
}

fn read(scheme: &GUID) -> Option<(u32, u32)> {
    let (mut plugged, mut battery) = (0, 0);
    unsafe {
        PowerReadACValueIndex(None, Some(scheme), Some(&BUTTONS), Some(&CLOSE), &mut plugged).ok().ok()?;
        (PowerReadDCValueIndex(None, Some(scheme), Some(&BUTTONS), Some(&CLOSE), &mut battery) == 0).then_some((plugged, battery))
    }
}

fn write(scheme: &GUID, plugged: u32, battery: u32) -> bool {
    unsafe {
        let done = PowerWriteACValueIndex(None, scheme, Some(&BUTTONS), Some(&CLOSE), plugged).is_ok() && PowerWriteDCValueIndex(None, scheme, Some(&BUTTONS), Some(&CLOSE), battery) == 0;
        // Only then it counts. Somebody may have chosen another plan meanwhile, and that one stays.
        if self::scheme() == Some(*scheme) {
            let _ = PowerSetActiveScheme(None, Some(scheme));
        }
        done
    }
}

fn take() -> bool {
    let Some((scheme, (plugged, battery))) = scheme().and_then(|scheme| Some((scheme, read(&scheme)?))) else { return false };
    let before = Before { scheme: scheme.to_u128(), plugged, battery };
    // Written first: if Kavra dies, the next start still knows what to put back.
    if !serde_json::to_vec(&before).is_ok_and(|text| std::fs::write(place(), text).is_ok()) {
        return false;
    }
    *lock(&HELD) = Some(before);
    write(&scheme, 0, 0)
}

/// Puts the choice of the person back. Also right after the start, in case the last Kavra could not.
pub fn give_back() {
    let before = lock(&HELD).take().or_else(|| serde_json::from_slice(&std::fs::read(place()).ok()?).ok());
    let Some(before) = before else { return };
    let scheme = GUID::from_u128(before.scheme);
    // What somebody has changed by hand meanwhile stays.
    if read(&scheme).is_none_or(|now| now == (0, 0)) && !write(&scheme, before.plugged, before.battery) {
        return note("lid: the old choice could not be put back");
    }
    let _ = std::fs::remove_file(place());
}

fn awake(on: bool) {
    let mut request = lock(&AWAKE);
    unsafe {
        if on && request.is_none() {
            let mut why = w!("Kavra: a job or the phone").as_wide().to_vec();
            why.push(0);
            let context = REASON_CONTEXT { Version: 0, Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING, Reason: REASON_CONTEXT_0 { SimpleReasonString: PWSTR(why.as_mut_ptr()) } };
            if let Ok(made) = PowerCreateRequest(&context) {
                let _ = PowerSetRequest(made, PowerRequestSystemRequired);
                // New laptops only slow programs down instead of sleeping, and this one asks to go on.
                let _ = PowerSetRequest(made, PowerRequestExecutionRequired);
                *request = Some(made.0 as isize);
            }
        } else if !on {
            if let Some(made) = request.take() {
                let _ = windows::Win32::Foundation::CloseHandle(HANDLE(made as *mut _));
            }
        }
    }
}

/// Looks whether the computer has to stay awake. It costs next to nothing, so it can be asked often.
pub fn tend() {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = lock(&ONE);
    let battery = crate::tray::battery();
    let (busy, waiting) = jobs::load();
    let power = |least: u8| battery.is_none_or(|(left, plugged)| plugged || left > least);
    let choice = lock(&KAVRA.settings).lid.clone();
    let allowed = phone::paired().is_some_and(|saved| saved.full);
    // Without a battery there is no lid.
    let lid = battery.is_some() && allowed && power(LEAST) && match choice.as_str() {
        "jobs" => busy || waiting,
        "always" => true,
        _ => false,
    };
    awake(lid || busy && power(20));
    let held = lock(&HELD).is_some();
    if lid && !held {
        if !take() {
            note("lid: Windows did not take the change");
        }
    } else if !lid && held {
        let before = *lock(&HELD);
        give_back();
        // The lid was closed all the time, so now the computer may do what it would have done then.
        let wanted = before.is_some_and(|before| if battery.is_some_and(|(_, plugged)| plugged) { before.plugged != 0 } else { before.battery != 0 });
        if CLOSED.load(Relaxed) && wanted {
            let tool = format!("{}\\System32\\rundll32.exe", std::env::var("windir").unwrap_or("C:\\Windows".into()));
            let _ = std::process::Command::new(tool).args(["powrprof.dll,SetSuspendState", "0,1,0"]).spawn();
        }
    }
}

/// Windows tells the window of the bar when the lid moves.
pub fn listen(window: HWND) {
    let _ = unsafe { RegisterPowerSettingNotification(HANDLE(window.0), &SWITCH, DEVICE_NOTIFY_WINDOW_HANDLE) };
}

pub fn moved(closed: bool) {
    // The first word only says how it stands now.
    if !CLOSED.swap(closed, Relaxed) && closed && lock(&HELD).is_some() {
        // Asleep it would ask for the password. Awake somebody could just open it.
        shell::lock_desk();
    }
}

/// For the check.
pub fn state() -> serde_json::Value {
    serde_json::json!({ "held": lock(&HELD).is_some(), "awake": lock(&AWAKE).is_some(), "now": scheme().and_then(|scheme| read(&scheme)) })
}
