//! What the clock and the bell open: a calendar, and the notifications with the switches of Windows below them.
//! Notifications are read only while the panel is open. They are not kept, not written down and not sent anywhere.
use crate::bar::{aside, Act, Bar};
use crate::config::note;
use crate::paint::{font, Area, Colour, Side, DIM, ICE, LIGHT};
use crate::panel::sign;
use crate::quick::{Part, Quick};
use crate::words::{self, l};
use crate::{lock, news, shell, watch, KAVRA};
use chrono::{Datelike, Local, Timelike};
use kavra_core::calendar;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{LazyLock, Mutex};
use windows::core::{Interface, IUnknown, IUnknown_Vtbl, Result, GUID, HRESULT, HSTRING, PCWSTR, PWSTR};
use windows::Devices::Radios::{Radio, RadioKind, RadioState};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_LOCAL_SERVER};
use windows::Win32::System::Registry::{RegGetValueW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
use windows::UI::Notifications::Management::{UserNotificationListener as Listener, UserNotificationListenerAccessStatus as Access};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds, UserNotification};

const NOTICE: f32 = 64.0;
const TILE: f32 = 60.0;

#[derive(Clone, PartialEq)]
pub struct Notice {
    id: u32,
    app: String,
    /// The name Windows has for the app, to open it.
    open: String,
    title: String,
    text: String,
    at: i64,
}

#[derive(Clone, Default, PartialEq)]
pub enum View {
    #[default]
    Asking,
    /// Kavra says what it is for before Windows asks.
    Why,
    Refused,
    /// This Windows does not hand them over.
    Without,
    On(Vec<Notice>),
}

/// Nothing means that this computer has no such thing or does not tell.
#[derive(Clone, Default, PartialEq)]
pub struct Center {
    view: View,
    blue: Option<bool>,
    fly: Option<bool>,
    quiet: Option<bool>,
    place: Option<bool>,
}

static CENTER: LazyLock<Mutex<Center>> = LazyLock::new(Mutex::default);
/// The radios that were on before the plane. While this is there, airplane mode is on, also when Bluetooth is switched on again in between.
static BEFORE: Mutex<Option<Vec<RadioKind>>> = Mutex::new(None);

static ASK: AtomicBool = AtomicBool::new(false);

pub fn forget() {
    *lock(&CENTER) = Center::default();
}

/// Looks at everything once. `still` says whether the panel is still there when the answer has come.
pub fn look(still: impl Fn() -> bool) {
    let state = Center { view: View::Asking, blue: radio(RadioKind::Bluetooth), fly: flying(), quiet: quiet(), place: place() };
    {
        let mut center = lock(&CENTER);
        if !still() {
            return;
        }
        let view = std::mem::take(&mut center.view);
        *center = Center { view, ..state };
    }
    news();
    let view = notices();
    let mut center = lock(&CENTER);
    // A list that is there does not go away because Windows was busy once.
    if still() && !(view == View::Without && matches!(center.view, View::On(_))) {
        center.view = view;
    }
}

/// These parts of Windows answer on other threads.
fn apart(work: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        shell::free();
        work();
    });
}

fn notices() -> View {
    if !lock(&KAVRA.settings).notices {
        return View::Why;
    }
    let all = || -> Result<View> {
        let listener = Listener::Current()?;
        let mut access = listener.GetAccessStatus()?;
        // Only right after the person has pressed the button, never by itself.
        if access == Access::Unspecified && ASK.swap(false, Relaxed) {
            access = listener.RequestAccessAsync()?.get()?;
        }
        if access != Access::Allowed {
            note(&format!("notifications: access {}", access.0));
            return Ok(View::Refused);
        }
        let found = listener.GetNotificationsAsync(NotificationKinds::Toast)?.get()?;
        let mut all: Vec<Notice> = found.into_iter().filter_map(|one| read(&one).ok()).collect();
        all.sort_by_key(|one| std::cmp::Reverse(one.at));
        all.truncate(50);
        Ok(View::On(all))
    };
    all().unwrap_or_else(|trouble| {
        note(&format!("notifications: {}", trouble.code()));
        View::Without
    })
}

fn read(one: &UserNotification) -> Result<Notice> {
    let lines = one.Notification()?.Visual()?.GetBinding(&KnownNotificationBindings::ToastGeneric()?)?.GetTextElements()?;
    let mut lines = lines.into_iter().filter_map(|line| line.Text().ok()).map(|line| line.to_string().split_whitespace().collect::<Vec<_>>().join(" ").chars().take(300).collect::<String>()).filter(|line| !line.is_empty());
    let info = one.AppInfo();
    let title = lines.next().unwrap_or_default();
    Ok(Notice {
        id: one.Id()?,
        app: info.as_ref().ok().and_then(|info| info.DisplayInfo().ok()?.DisplayName().ok()).map(|name| name.to_string()).unwrap_or_default(),
        open: info.as_ref().ok().and_then(|info| info.AppUserModelId().ok()).map(|id| id.to_string()).unwrap_or_default(),
        title,
        text: lines.collect::<Vec<_>>().join(" "),
        // Windows counts in tenths of a microsecond since 1601.
        at: one.CreationTime()?.UniversalTime / 10_000_000 - 11_644_473_600,
    })
}

fn radios() -> Result<Vec<Radio>> {
    Ok(Radio::GetRadiosAsync()?.get()?.into_iter().collect())
}

fn on(radio: &Radio) -> bool {
    radio.State().is_ok_and(|state| state == RadioState::On)
}

fn radio(kind: RadioKind) -> Option<bool> {
    let all: Vec<_> = radios().ok()?.into_iter().filter(|radio| radio.Kind().is_ok_and(|own| own == kind)).collect();
    (!all.is_empty()).then(|| all.iter().any(on))
}

/// Not the same as "everything is off": without Wi-Fi in the computer Bluetooth is the only one, and it can be off without a plane.
fn flying() -> Option<bool> {
    let all = radios().ok()?;
    (!all.is_empty()).then(|| lock(&BEFORE).is_some())
}

fn switch(on: bool, which: impl Fn(RadioKind) -> bool) -> Result<()> {
    Radio::RequestAccessAsync()?.get()?;
    for radio in radios()? {
        if which(radio.Kind()?) {
            radio.SetStateAsync(if on { RadioState::On } else { RadioState::Off })?.get()?;
        }
    }
    Ok(())
}

/// Everything that sends goes quiet. Afterwards only what was on before comes back.
fn fly(up: bool) -> Result<()> {
    if up {
        let before = radios()?.iter().filter(|radio| on(radio)).filter_map(|radio| radio.Kind().ok()).collect();
        switch(false, |_| true)?;
        *lock(&BEFORE) = Some(before);
        return Ok(());
    }
    let before = lock(&BEFORE).take().unwrap_or_default();
    switch(true, |kind| before.contains(&kind))
}

/// "Do not disturb" has no official door. This is the service that the settings of Windows use themselves; if it is ever gone, the tile opens the settings.
#[repr(C)]
struct Hours {
    base: IUnknown_Vtbl,
    get: unsafe extern "system" fn(*mut c_void, *mut PWSTR) -> HRESULT,
    put: unsafe extern "system" fn(*mut c_void, PCWSTR) -> HRESULT,
}

fn hours<T>(act: impl FnOnce(*mut c_void, &Hours) -> Result<T>) -> Result<T> {
    unsafe {
        let service: IUnknown = CoCreateInstance(&GUID::from_u128(0xf53321fa_34f8_4b7f_b9a3_361877cb94cf), None, CLSCTX_LOCAL_SERVER)?;
        let mut raw = std::ptr::null_mut();
        service.query(&GUID::from_u128(0x6bff4732_81ec_4ffb_ae67_b6c1bc29631f), &mut raw).ok()?;
        // Gives it back at the end.
        let _own = IUnknown::from_raw(raw);
        act(raw, &**(raw as *const *const Hours))
    }
}

fn quiet() -> Option<bool> {
    hours(|this, table| unsafe {
        let mut text = PWSTR::null();
        (table.get)(this, &mut text).ok()?;
        let name = if text.is_null() { String::new() } else { text.to_string().unwrap_or_default() };
        CoTaskMemFree(Some(text.0 as *const c_void));
        Ok(name)
    })
    .ok()
    .filter(|name| name.starts_with("Microsoft.QuietHoursProfile."))
    .map(|name| !name.ends_with(".Unrestricted"))
}

fn hush(on: bool) -> Result<()> {
    let name = HSTRING::from(if on { "Microsoft.QuietHoursProfile.PriorityOnly" } else { "Microsoft.QuietHoursProfile.Unrestricted" });
    // Right after another change Windows sometimes says yes and leaves it as it was.
    for _ in 0..4 {
        hours(|this, table| unsafe { (table.put)(this, PCWSTR(name.as_ptr())).ok() })?;
        std::thread::sleep(std::time::Duration::from_millis(350));
        if quiet() == Some(on) {
            return Ok(());
        }
    }
    Err(windows::core::Error::from(windows::Win32::Foundation::E_FAIL))
}

/// Only looked at. Who may know the place is decided in the settings of Windows.
fn place() -> Option<bool> {
    let allowed = |root: HKEY| {
        let mut buffer = [0u16; 16];
        let mut size = std::mem::size_of_val(&buffer) as u32;
        let path = HSTRING::from("Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\location");
        unsafe { RegGetValueW(root, &path, &HSTRING::from("Value"), RRF_RT_REG_SZ, None, Some(buffer.as_mut_ptr() as *mut _), Some(&mut size)) }.ok().ok()?;
        Some(String::from_utf16_lossy(&buffer).trim_end_matches('\0') == "Allow")
    };
    let (all, own) = (allowed(HKEY_LOCAL_MACHINE), allowed(HKEY_CURRENT_USER));
    all.or(own).map(|_| all != Some(false) && own != Some(false))
}

/// 0 is Monday.
fn first_day() -> u32 {
    use windows::Win32::Globalization::{GetLocaleInfoEx, LOCALE_IFIRSTDAYOFWEEK};
    let mut buffer = [0u16; 4];
    unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_IFIRSTDAYOFWEEK, Some(&mut buffer)) };
    u32::from(buffer[0]).checked_sub(48).filter(|day| *day < 7).unwrap_or(0)
}

/// For the check. It says how many there are, never what stands in them.
pub fn state() -> serde_json::Value {
    let center = lock(&CENTER);
    let (view, count) = match &center.view {
        View::Asking => ("asking", 0),
        View::Why => ("why", 0),
        View::Refused => ("refused", 0),
        View::Without => ("without", 0),
        View::On(all) => ("on", all.len()),
    };
    serde_json::json!({ "view": view, "count": count, "blue": center.blue, "fly": center.fly, "quiet": center.quiet, "place": center.place })
}

struct Tile {
    name: &'static str,
    glyph: char,
    title: &'static str,
    on: bool,
    act: Act,
}

fn tiles(center: &Center, net: bool) -> Vec<Tile> {
    let page = |page: &str| Act::Start(format!("ms-settings:{page}"));
    let tile = |name, glyph, title, on, act| Tile { name, glyph, title, on, act };
    let flip = |state: Option<bool>, name, other: &str| if state.is_some() { Act::Tile(name) } else { page(other) };
    vec![
        tile("net", '\u{e701}', l("Network", "Ağ"), net, Act::Tile("net")),
        tile("blue", '\u{e702}', "Bluetooth", center.blue == Some(true), flip(center.blue, "blue", "bluetooth")),
        tile("fly", '\u{e709}', l("Airplane mode", "Uçak modu"), center.fly == Some(true), flip(center.fly, "fly", "network-airplanemode")),
        tile("quiet", '\u{e708}', l("Focus", "Odak"), center.quiet == Some(true), flip(center.quiet, "quiet", "quiethours")),
        tile("night", '\u{e706}', l("Night light", "Gece ışığı"), false, page("nightlight")),
        tile("place", '\u{e81d}', l("Location", "Konum"), center.place == Some(true), page("privacy-location")),
        tile("cast", '\u{ec15}', l("Connect", "Bağlan"), false, Act::Tile("cast")),
        tile("project", '\u{ebc6}', l("Project", "Yansıt"), false, Act::Tile("project")),
        tile("snip", '\u{e7a8}', l("Screenshot", "Ekran alıntısı"), false, Act::Start("ms-screenclip:".into())),
        tile("hotspot", '\u{e704}', l("Hotspot", "Etkin nokta"), false, page("network-mobilehotspot")),
        tile("power", '\u{e83f}', l("Power", "Güç"), false, page("powersleep")),
        tile("all", '\u{e713}', l("All settings", "Tüm ayarlar"), false, page("")),
    ]
}

impl Bar {
    fn notice_room(&self) -> usize {
        ((self.floor() - 76.0 - 300.0) / NOTICE).clamp(1.0, 4.0) as usize
    }

    pub fn center_tall(&self) -> f32 {
        let list = match &lock(&CENTER).view {
            View::Why => 176.0,
            View::Refused | View::Without => 112.0,
            View::On(all) if !all.is_empty() => all.len().min(self.notice_room()) as f32 * NOTICE,
            _ => 44.0,
        };
        52.0 + list + 14.0 + 3.0 * (TILE + 8.0) + 10.0
    }

    pub fn center_act(&mut self, act: Act) {
        match act {
            Act::Month(by) => {
                if let Some(quick) = &mut self.quick {
                    quick.month = if by == 0 { 0 } else { quick.month.saturating_add(by).clamp(-1200, 1200) };
                    if by == 0 {
                        quick.day = None;
                    }
                }
            }
            Act::Day(day) => {
                if let Some(quick) = &mut self.quick {
                    quick.day = (quick.day != Some(day)).then_some(day);
                }
            }
            Act::Notices => {
                ASK.store(true, Relaxed);
                crate::change(|settings| settings.notices = true);
                lock(&CENTER).view = View::Asking;
                crate::quick::hurry();
            }
            Act::Toss(id) => {
                let mut gone = vec![];
                if let View::On(all) = &mut lock(&CENTER).view {
                    all.retain(|one| {
                        let stays = id.is_some_and(|id| one.id != id);
                        if !stays {
                            gone.push(one.id);
                        }
                        stays
                    });
                }
                // One by one: clearing all at once does nothing for a program that is not from the Store.
                apart(move || {
                    if let Ok(listener) = Listener::Current() {
                        for id in gone {
                            if let Err(trouble) = listener.RemoveNotification(id) {
                                note(&format!("notifications: not cleared, {}", trouble.code()));
                            }
                        }
                    }
                    crate::quick::hurry();
                });
            }
            Act::Follow(open) => {
                self.close_quick(false);
                aside(move || {
                    let _ = shell::open(&format!("shell:AppsFolder\\{open}"));
                });
            }
            Act::Tile("net") => self.show_quick(Part::Net),
            Act::Tile(name @ ("cast" | "project")) => {
                self.close_quick(false);
                shell::press(name);
            }
            Act::Tile(name) => {
                let mut center = lock(&CENTER);
                let state = match name {
                    "blue" => &mut center.blue,
                    "fly" => &mut center.fly,
                    _ => &mut center.quiet,
                };
                let next = !state.unwrap_or(false);
                *state = Some(next);
                drop(center);
                apart(move || {
                    let done = match name {
                        "blue" => switch(next, |kind| kind == RadioKind::Bluetooth),
                        "fly" => fly(next),
                        _ => hush(next),
                    };
                    if let Err(trouble) = done {
                        note(&format!("{name}: {}", trouble.code()));
                    }
                    watch::rouse();
                    crate::quick::hurry();
                });
            }
            _ => {}
        }
        self.dirty = true;
    }

    /// The wheel turns the pages of the calendar and moves the list.
    pub fn center_wheel(&mut self, lines: i32) -> bool {
        match &mut self.quick {
            Some(quick) if quick.part == Part::Time => quick.month = (quick.month - lines.signum()).clamp(-1200, 1200),
            Some(quick) if quick.part == Part::Bell => quick.skip = quick.skip.saturating_add_signed(-lines.signum() as isize),
            _ => return false,
        }
        self.dirty = true;
        true
    }

    pub fn draw_time(&mut self, quick: &mut Quick, area: Area) {
        let (left, wide) = (area.x + 20.0, area.w - 40.0);
        let now = Local::now();
        let today = now.date_naive();
        let time = words::clock(now);
        self.paint.text(&time, Area::new(left, area.y + 14.0, wide, 46.0), font(36.0, 600), LIGHT);
        let end = self.paint.measure(&time, font(36.0, 600), 400.0).0;
        self.paint.text(&format!("{:02}", now.second()), Area::new(left + end + 8.0, area.y + 27.0, 40.0, 26.0), font(16.0, 500), ICE);
        let shown = quick.day.unwrap_or(today);
        self.paint.text(&words::whole_date(shown), Area::new(left, area.y + 62.0, wide, 18.0), font(13.0, 500), LIGHT);
        self.paint.text(&words::distance((shown - today).num_days()), Area::new(left, area.y + 80.0, wide, 16.0), font(11.5, 400), DIM);
        let gear = Area::new(area.x + area.w - 44.0, area.y + 14.0, 30.0, 28.0);
        self.quick_spot(quick, "gear", gear, Some(Act::Start("ms-settings:dateandtime".into())), 8.0);
        sign(&self.paint, "gear", gear, DIM);

        let month = calendar::away(today, quick.month);
        let y = area.y + 110.0;
        self.paint.line((left, y - 4.0), (left + wide, y - 4.0), 1.0, Colour(0xffffff, 0.08));
        let name = format!("{} {}", words::month_name(month.month0()), month.year());
        let place = Area::new(left - 8.0, y + 4.0, self.paint.measure(&name, font(13.5, 600), 300.0).0 + 16.0, 28.0);
        self.quick_spot(quick, "today", place, Some(Act::Month(0)), 8.0);
        self.paint.text(&name, Area { x: left, ..place }, font(13.5, 600), LIGHT);
        for (name, by, x) in [("before", -1, left + wide - 58.0), ("after", 1, left + wide - 26.0)] {
            let place = Area::new(x, y + 4.0, 30.0, 28.0);
            self.quick_spot(quick, name, place, Some(Act::Month(by)), 8.0);
            let (x, y) = (place.x + 15.0, place.y + 14.0);
            let by = by as f32 * 2.5;
            self.paint.line((x - by, y - 5.0), (x + by, y), 1.6, LIGHT);
            self.paint.line((x + by, y), (x - by, y + 5.0), 1.6, LIGHT);
        }
        let (step, first) = (wide / 7.0, first_day());
        for at in 0..7 {
            let area = Area::new(left + step * at as f32, y + 38.0, step, 20.0);
            self.paint.text(words::weekday_name((first + at) % 7), area, font(11.0, 500).side(Side::Middle), DIM);
        }
        for (at, day) in calendar::page(month, first).into_iter().enumerate() {
            let cell = Area::new(left + step * (at % 7) as f32, y + 60.0 + 34.0 * (at / 7) as f32, step, 34.0);
            let place = Area::new(cell.x + (step - 32.0) / 2.0, cell.y + 1.0, 32.0, 32.0);
            let (is_today, own) = (day == today, day.month() == month.month());
            if is_today {
                self.paint.fill(place, 16.0, ICE);
            }
            self.quick_spot(quick, &format!("day {day}"), place, Some(Act::Day(day)), 16.0);
            if quick.day == Some(day) {
                self.paint.frame(place, 16.0, 1.5, if is_today { LIGHT } else { ICE });
            }
            let ink = if is_today { Colour(0x0b0d13, 1.0) } else if own { LIGHT } else { DIM.solid(0.5) };
            self.paint.text(&day.day().to_string(), place, font(12.5, if is_today { 700 } else { 400 }).side(Side::Middle), ink);
        }
    }

    pub fn draw_center(&mut self, quick: &mut Quick, area: Area) {
        let center = lock(&CENTER).clone();
        let (left, wide) = (area.x + 18.0, area.w - 36.0);
        let mut y = area.y + 50.0;
        let bottom = area.y + area.h - 10.0 - 3.0 * (TILE + 8.0);
        let say = match &center.view {
            View::Asking => l("Looking…", "Bakıyorum…"),
            View::Why => l(
                "Windows may ask whether Kavra may read your notifications, so they can be shown here. Kavra reads them only while this panel is open. It does not keep them and sends them nowhere, not to your phone either. They can hold private messages and codes, so say no if you would rather not. The buttons below work anyway.",
                "Bildirimlerin burada görünsün diye Windows, Kavra'nın onları okumasına izin verip vermediğini sorabilir. Kavra sadece bu panel açıkken okur. Saklamaz, telefonun dahil hiçbir yere göndermez. İçlerinde özel mesaj ve kod olabilir, istemezsen izin verme. Alttaki düğmeler yine çalışır.",
            ),
            View::Refused => l("Windows does not let Kavra read your notifications. You can change that in its settings.", "Windows, Kavra'nın bildirimlerini okumasına izin vermiyor. Bunu Windows'un ayarından değiştirebilirsin."),
            View::Without => l("This Windows does not hand its notifications to other programs. Its own panel shows them.", "Bu Windows bildirimlerini başka programlara vermiyor. Kendi panelinde görebilirsin."),
            View::On(all) if all.is_empty() => l("Nothing new.", "Yeni bildirim yok."),
            View::On(_) => "",
        };
        if !say.is_empty() {
            self.paint.text(say, Area::new(left, y, wide, 126.0), font(12.5, 400).wrap(), DIM);
            let first = match center.view {
                View::Why => Some(("notices", l("Show them here", "Burada göster"), Act::Notices)),
                View::Refused => Some(("allow", l("Open the setting", "Ayarı aç"), Act::Start("ms-settings:privacy-notifications".into()))),
                View::Without => None,
                _ => return self.draw_tiles(quick, &center, left, bottom, wide),
            };
            let foot = bottom - 50.0;
            let edge = first.map_or(left + wide + 8.0, |(name, text, act)| self.pill(quick, name, text, left + wide, foot, Some(act)));
            self.pill(quick, "instead", l("Windows' panel", "Windows'un paneli"), edge - 8.0, foot, Some(Act::Press("news")));
        }
        if let View::On(all) = &center.view {
            let room = self.notice_room();
            quick.skip = quick.skip.min(all.len().saturating_sub(room));
            if !all.is_empty() {
                let text = l("Clear all", "Hepsini sil");
                let size = self.paint.measure(text, font(12.0, 500), 200.0).0 + 16.0;
                let place = Area::new(area.x + area.w - 52.0 - size, area.y + 14.0, size, 28.0);
                self.quick_spot(quick, "clear", place, Some(Act::Toss(None)), 8.0);
                self.paint.text(text, place, font(12.0, 500).side(Side::Middle), DIM);
            }
            watch::want(all.iter().filter(|one| !one.open.is_empty()).map(|one| (key(one), format!("shell:AppsFolder\\{}", one.open))).collect());
            for one in all.iter().skip(quick.skip).take(room) {
                let place = Area::new(left - 8.0, y, wide + 16.0, NOTICE - 4.0);
                let at = quick.spots.len();
                let act = (!one.open.is_empty()).then(|| Act::Follow(one.open.clone()));
                self.quick_spot(quick, "notice", place, act, 11.0);
                let over = self.pointed.is_some_and(|on| on == at || on == at + 1);
                let icon = Area::new(left, y + 8.0, 28.0, 28.0);
                match self.icon_of(&key(one)).and_then(|pixels| self.paint.picture(&format!("notice {}", key(one)), &pixels, 28.0)) {
                    Some(picture) => self.paint.put(&picture, icon, 1.0),
                    None => {
                        self.paint.fill(icon, 9.0, ICE.solid(0.16));
                        let letter = one.app.chars().next().unwrap_or('•').to_uppercase().to_string();
                        self.paint.text(&letter, icon, font(13.0, 600).side(Side::Middle), ICE);
                    }
                }
                let (x, room) = (left + 40.0, wide - 40.0);
                let about = if one.app.is_empty() { words::ago(one.at) } else { format!("{}, {}", one.app, words::ago(one.at)) };
                self.paint.text(&about, Area::new(x, y + 5.0, room - 26.0, 15.0), font(11.0, 400), DIM);
                self.paint.text(&one.title, Area::new(x, y + 20.0, room, 18.0), font(13.0, 600), LIGHT);
                self.paint.text(&one.text, Area::new(x, y + 38.0, room, 17.0), font(12.0, 400), DIM);
                let cross = Area::new(left + wide - 18.0, y + 3.0, 22.0, 22.0);
                self.quick_spot(quick, "toss", cross, Some(Act::Toss(Some(one.id))), 7.0);
                if over {
                    let (x, y) = (cross.x + 11.0, cross.y + 11.0);
                    self.paint.line((x - 3.5, y - 3.5), (x + 3.5, y + 3.5), 1.4, LIGHT);
                    self.paint.line((x + 3.5, y - 3.5), (x - 3.5, y + 3.5), 1.4, LIGHT);
                }
                y += NOTICE;
            }
        }
        self.draw_tiles(quick, &center, left, bottom, wide);
    }

    fn draw_tiles(&mut self, quick: &mut Quick, center: &Center, left: f32, top: f32, wide: f32) {
        self.paint.line((left, top - 9.0), (left + wide, top - 9.0), 1.0, Colour(0xffffff, 0.08));
        let step = (wide + 8.0) / 4.0;
        for (at, tile) in tiles(center, self.tray.net.is_some()).into_iter().enumerate() {
            let place = Area::new(left + step * (at % 4) as f32, top + (TILE + 8.0) * (at / 4) as f32, step - 8.0, TILE);
            self.paint.fill(place, 13.0, if tile.on { ICE } else { Colour(0xffffff, 0.07) });
            self.quick_spot(quick, tile.name, place, Some(tile.act), 13.0);
            let ink = if tile.on { Colour(0x0b0d13, 1.0) } else { LIGHT };
            self.paint.text(&tile.glyph.to_string(), Area::new(place.x, place.y + 9.0, place.w, 22.0), font(17.0, 400).side(Side::Middle).signs(), ink);
            self.paint.text(tile.title, Area::new(place.x, place.y + 36.0, place.w, 16.0), font(10.5, 500).side(Side::Middle), ink);
        }
    }
}

fn key(one: &Notice) -> String {
    format!("app:{}", one.open.to_lowercase())
}
