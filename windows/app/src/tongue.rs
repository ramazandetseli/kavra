//! The language of the keyboard: a sign on the bar, and a click that changes it.
use crate::bar::{aside, Bar};
use crate::paint::{font, Area, Side};
use crate::{news, shell};
use kavra_core::dock::Kind;
use std::time::Duration;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Globalization::{GetLocaleInfoEx, LCIDToLocaleName, LOCALE_SISO639LANGNAME, LOCALE_SNATIVELANGUAGENAME};
use windows::Win32::UI::Input::Ime::ImmGetDefaultIMEWnd;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, GetKeyboardLayoutList, HKL, VIRTUAL_KEY, VK_LWIN, VK_SPACE};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowThreadProcessId, PostMessageW, WM_INPUTLANGCHANGEREQUEST};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tongue {
    pub id: isize,
    /// TR or EN.
    pub short: String,
    /// The language as it calls itself, and the keys.
    pub name: String,
}

fn list() -> Vec<isize> {
    unsafe {
        let mut all = vec![HKL::default(); GetKeyboardLayoutList(None).clamp(0, 64) as usize];
        let count = GetKeyboardLayoutList(Some(&mut all)).max(0) as usize;
        all.iter().take(count).map(|one| one.0 as isize).collect()
    }
}

/// Reads a text of the registry.
fn registry(key: &str, name: &str) -> Option<String> {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let mut buffer = [0u16; 200];
    let mut size = std::mem::size_of_val(&buffer) as u32;
    unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, &HSTRING::from(key), &HSTRING::from(name), RRF_RT_REG_SZ, None, Some(buffer.as_mut_ptr() as *mut _), Some(&mut size)).ok().ok()? };
    Some(String::from_utf16_lossy(&buffer).trim_end_matches('\0').to_string())
}

/// The name of the keys, such as "Turkish Q".
fn keys(id: isize) -> Option<String> {
    const PLACE: &str = "SYSTEM\\CurrentControlSet\\Control\\Keyboard Layouts";
    let high = (id as u32) >> 16;
    if high & 0xf000 != 0xf000 {
        return registry(&format!("{PLACE}\\{high:08x}"), "Layout Text");
    }
    // Layouts beside the usual one of a language have a number of their own.
    let own = format!("{:04x}", high & 0xfff);
    let language = (id as u32) & 0xffff;
    (0..16u32).map(|kind| format!("{PLACE}\\{:08x}", kind << 16 | language)).find(|key| registry(key, "Layout Id").is_some_and(|known| known.eq_ignore_ascii_case(&own))).and_then(|key| registry(&key, "Layout Text"))
}

fn about(id: isize) -> Tongue {
    let read = |what| unsafe {
        let mut name = [0u16; 85];
        LCIDToLocaleName((id as u32) & 0xffff, Some(&mut name), 0);
        let mut text = [0u16; 100];
        let size = GetLocaleInfoEx(PCWSTR(name.as_ptr()), what, Some(&mut text));
        String::from_utf16_lossy(&text[..(size - 1).max(0) as usize])
    };
    let (short, name) = (read(LOCALE_SISO639LANGNAME).to_uppercase(), read(LOCALE_SNATIVELANGUAGENAME));
    let mut letters = name.chars();
    let name = letters.next().map(|first| first.to_uppercase().chain(letters).collect::<String>()).unwrap_or_default();
    Tongue { id, short: if short.is_empty() { "?".into() } else { short.chars().take(3).collect() }, name: keys(id).filter(|keys| *keys != name).map_or(name.clone(), |keys| format!("{name} · {keys}")) }
}

/// The language of the window in front.
fn now() -> Option<isize> {
    let front = shell::front();
    // A console belongs to the program in it. The window for the input knows who really listens to the keys.
    let ear = if shell::class(front) == "ConsoleWindowClass" { unsafe { ImmGetDefaultIMEWnd(front) } } else { front };
    let thread = unsafe { GetWindowThreadProcessId(if ear.is_invalid() { front } else { ear }, None) };
    (thread != 0).then(|| unsafe { GetKeyboardLayout(thread) }.0 as isize).filter(|id| *id != 0)
}

pub fn choose(id: isize) {
    let front = shell::front().0 as isize;
    aside(move || {
        let front = HWND(front as *mut _);
        let done = |wait: u64| {
            for _ in 0..wait / 30 {
                std::thread::sleep(Duration::from_millis(30));
                if now() == Some(id) {
                    return true;
                }
            }
            false
        };
        let asked = unsafe { PostMessageW(Some(front), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), LPARAM(id)) }.is_ok();
        // The first time a program needs a moment to load the keys. Asking twice would bring the old language back.
        if !(asked && done(1200)) {
            // Some programs do not listen to that. The keys of Windows itself go through all languages.
            for _ in 1..list().len() {
                if shell::front() != front {
                    break;
                }
                shell::keys(&[VK_LWIN, VIRTUAL_KEY(VK_SPACE.0)]);
                if done(700) {
                    break;
                }
            }
        }
        news();
    });
}

impl Bar {
    /// Says whether something changed.
    pub fn hear_tongue(&mut self) -> bool {
        let all = list();
        let mut fresh = false;
        if all.len() != self.tongues.len() || all.iter().zip(&self.tongues).any(|(id, known)| *id != known.id) {
            self.tongues = all.into_iter().map(about).collect();
            fresh = true;
        }
        // While something of Kavra has the keyboard, the last one stays.
        if let Some(now) = now().filter(|now| *now != self.tongue && self.tongues.iter().any(|one| one.id == *now)) {
            self.tongue = now;
            fresh = true;
        }
        fresh
    }

    pub fn tongue_shows(&self) -> bool {
        self.settings.tongue && self.tongues.len() > 1 && self.tongues.iter().any(|one| one.id == self.tongue)
    }

    pub fn spoken(&self) -> Option<&crate::tongue::Tongue> {
        self.tongues.iter().find(|one| one.id == self.tongue)
    }

    pub fn next_tongue(&mut self) {
        let Some(at) = self.tongues.iter().position(|one| one.id == self.tongue) else { return };
        choose(self.tongues[(at + 1) % self.tongues.len()].id);
    }

    pub fn draw_tongue(&mut self) {
        let Some((from, wide)) = self.place(Kind::Tongue) else { return };
        let Some(short) = self.spoken().map(|one| one.short.clone()) else { return };
        let ink = self.ink();
        let y = (self.floor() - self.edge() - self.tall() / 2.0).round();
        if self.over(from, wide) {
            self.paint.fill(Area::new(from - 5.0, y - 15.0, wide + 10.0, 30.0), 8.0, ink.solid(0.12));
        }
        self.paint.text(&short, Area::new(from - 6.0, y - 10.0, wide + 12.0, 20.0), font(12.0, 600).side(Side::Middle), ink);
    }
}
