//! The settings window. It is a web page in a process of its own, so its browser is in memory only while the window is open.
use crate::config::{note, Pin, Settings};
use crate::{phone, shell, update, words::l, DOCTOR, JOBS, LOOK, PHONE, SETTINGS, TOWN};
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;
use tauri::{Manager, State, WebviewUrl, WebviewWindowBuilder};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_CLOSE};

#[derive(Default)]
struct Known(Mutex<Vec<Pin>>);

fn tell(message: u32) {
    unsafe {
        if let Ok(bar) = FindWindowW(w!("KavraBar"), PCWSTR::null()) {
            let _ = PostMessageW(Some(bar), message, WPARAM(0), LPARAM(0));
        }
    }
}

fn change(act: impl FnOnce(&mut Settings)) {
    let mut settings = Settings::load();
    act(&mut settings);
    settings.save();
    tell(SETTINGS);
}

#[tauri::command]
fn begin() -> Value {
    json!({ "settings": Settings::load(), "version": update::VERSION, "tab": std::env::args().nth(2), "phone": phone::relay().is_some(), "claude": crate::door::has_claude(), "turkish": crate::words::turkish() })
}

#[tauri::command]
fn save(change: Value) {
    match Settings::load().with(&change) {
        Some(next) => self::change(|settings| *settings = next),
        None => note("settings: a field did not fit"),
    }
}

/// Changes the language and says which one it is now. The page loads itself again with it.
#[tauri::command]
fn tongue(window: tauri::WebviewWindow, language: String) -> bool {
    crate::words::choose(&language);
    change(|settings| settings.language = language);
    let _ = window.set_title(l("Kavra settings", "Kavra ayarları"));
    crate::words::turkish()
}

#[derive(Serialize)]
struct Entry {
    key: String,
    name: String,
    pinned: bool,
}

#[tauri::command(async)]
fn all_apps(known: State<Known>) -> Vec<Entry> {
    shell::com();
    let pins = Settings::load().pins.unwrap_or_default();
    let mut all = pins.clone();
    all.extend(shell::installed().into_iter().filter(|app| !pins.iter().any(|pin| pin.key == app.key)));
    let entries = all.iter().enumerate().map(|(at, app)| Entry { key: app.key.clone(), name: app.name.clone(), pinned: at < pins.len() }).collect();
    *crate::lock(&known.0) = all;
    entries
}

#[tauri::command(async)]
fn icon(known: State<Known>, key: String) -> Option<String> {
    shell::com();
    let open = crate::lock(&known.0).iter().find(|app| app.key == key).map(|app| app.open.clone())?;
    shell::picture_url(&shell::icon(&open)?)
}

#[tauri::command]
fn pin(known: State<Known>, key: String, on: bool) {
    let app = crate::lock(&known.0).iter().find(|app| app.key == key).cloned();
    change(|settings| settings.pin(&key, app.filter(|_| on)));
}

#[tauri::command(async)]
fn site() {
    shell::com();
    shell::open("https://github.com/ramazandetseli/kavra");
}

#[tauri::command]
fn terms() {
    shell::com();
    shell::open(&crate::words::l("https://github.com/ramazandetseli/kavra/blob/main/TERMS.md", "https://github.com/ramazandetseli/kavra/blob/main/TERMS.tr.md"));
}

/// Says whether there is a newer version. The bar shows what is new in it.
#[tauri::command(async)]
fn look() -> &'static str {
    match update::ask() {
        None => "unknown",
        Some(release) if release.newer(update::VERSION) => {
            tell(LOOK);
            "newer"
        }
        _ => "current",
    }
}

#[tauri::command(async)]
fn phone_now() -> Value {
    phone::Saved::load().map_or(Value::Null, |saved| json!({ "connected": saved.chat != 0, "person": saved.person, "bot": saved.bot, "full": saved.full }))
}

#[tauri::command(async)]
fn phone_connect() -> Value {
    let Some(link) = phone::invite() else { return Value::Null };
    tell(PHONE);
    let (path, size) = phone::code(&link).unwrap_or_default();
    json!({ "link": link, "path": path, "size": size })
}

#[tauri::command(async)]
fn phone_allow(on: bool) {
    phone::allow(on);
    tell(PHONE);
}

#[tauri::command(async)]
fn phone_forget() {
    phone::forget();
    tell(PHONE);
}

#[tauri::command(async)]
fn across_now() -> Value {
    crate::across::now()
}

/// Without a code this computer shows one. With a code it looks for the computer that shows it.
#[tauri::command(async)]
fn across_pair(code: Option<String>, address: String) -> bool {
    let fits = crate::across::pair(code.as_deref(), &address);
    tell(crate::ACROSS);
    fits
}

#[tauri::command(async)]
fn across_stop() {
    crate::across::stop();
    tell(crate::ACROSS);
}

#[tauri::command(async)]
fn across_forget() {
    crate::across::forget();
    tell(crate::ACROSS);
}

#[tauri::command(async)]
fn across_change(change: Value) {
    crate::across::change(&change);
    tell(crate::ACROSS);
}

#[tauri::command(async)]
fn telegram(link: String) {
    if link.starts_with("https://t.me/") {
        shell::com();
        shell::open(&link);
    }
}

#[tauri::command]
fn assets() -> Vec<kavra_core::market::Asset> {
    crate::config::assets()
}

#[tauri::command]
fn save_assets(list: Vec<kavra_core::market::Asset>) {
    let _ = std::fs::create_dir_all(crate::config::folder());
    let _ = std::fs::write(crate::config::folder().join("market.json"), serde_json::to_vec_pretty(&list).unwrap_or_default());
}

/// Claude Code's questions on the island. Says whether its settings could be changed.
#[tauri::command(async)]
fn door(on: bool) -> bool {
    let done = crate::door::connect(on);
    if done {
        change(|settings| settings.door = on);
    }
    done
}

/// The end of the log, as it would be sent.
#[tauri::command(async)]
fn log() -> String {
    crate::alive::log()
}

#[tauri::command(async)]
fn word(bug: bool, text: String, contact: String, log: bool) -> bool {
    crate::alive::send(bug, &text, &contact, log)
}

/// Where the tokens went, or a wish: a new chat, or its notes on the clipboard.
#[tauri::command(async)]
fn doctor(wish: Value) -> Value {
    ask(DOCTOR, "doctor", wish)
}

/// The houses, or a wish: to go on in one of them.
#[tauri::command(async)]
fn town(wish: Value) -> Value {
    ask(TOWN, "town", wish)
}

#[tauri::command]
fn town_looks() -> Value {
    crate::town::looks()
}

#[tauri::command]
fn town_keep(looks: Value) -> bool {
    crate::town::keep(&looks)
}

#[tauri::command(async)]
fn town_picture(data: String) -> bool {
    crate::town::picture(&data)
}

#[tauri::command(async)]
fn town_web(data: String) -> bool {
    shell::com();
    crate::town::web(&data)
}

/// The city has a window of its own.
#[tauri::command]
fn town_open() {
    if let Err(trouble) = std::env::current_exe().and_then(|program| std::process::Command::new(program).args(["--settings", "city"]).spawn()) {
        note(&format!("city: {trouble}"));
    }
}

/// Asks the bar how the jobs stand, or leaves a wish there first.
#[tauri::command(async)]
fn jobs(wish: Value) -> Value {
    ask(JOBS, "desk", wish)
}

fn ask(what: u32, name: &str, wish: Value) -> Value {
    let folder = crate::config::folder();
    let read = || std::fs::read(folder.join(format!("{name}.json"))).ok().and_then(|data| serde_json::from_slice::<Value>(&data).ok()).unwrap_or(Value::Null);
    let old = read()["at"].clone();
    if !wish.is_null() {
        let _ = std::fs::write(folder.join(format!("{name}-wish.json")), wish.to_string());
    }
    tell(what);
    for _ in 0..100 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        let new = read();
        if new["at"] != old {
            return new;
        }
    }
    Value::Null
}

#[tauri::command]
fn quit(app: tauri::AppHandle) {
    tell(WM_CLOSE);
    app.exit(0);
}

/// The city takes much memory. Whoever goes on to something else gets it back: the window closes by itself after a while.
fn leave(window: &tauri::WebviewWindow) {
    static AWAY: AtomicU64 = AtomicU64::new(0);
    let wait = std::env::var("KAVRA_CITY_WAIT").ok().and_then(|wait| wait.parse().ok()).unwrap_or(20);
    let app = window.app_handle().clone();
    window.on_window_event(move |event| {
        let tauri::WindowEvent::Focused(here) = event else { return };
        let this = AWAY.fetch_add(1, Relaxed) + 1;
        if *here {
            return;
        }
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(wait));
            if AWAY.load(Relaxed) == this {
                app.exit(0);
            }
        });
    });
}

pub fn run() {
    let city = std::env::args().nth(2).as_deref() == Some("city");
    let title = if city { l("My city, Kavra", "Şehrim, Kavra") } else { l("Kavra settings", "Kavra ayarları") };
    if let Ok(open) = unsafe { FindWindowW(PCWSTR::null(), &HSTRING::from(title)) } {
        return shell::focus(open.0 as isize);
    }
    // The check script looks inside the page through this port.
    let port = std::env::var("KAVRA_CHECK_PORT").ok().and_then(|port| port.parse::<u16>().ok()).map(|port| format!(" --remote-debugging-port={port}")).unwrap_or_default();
    let build = tauri::Builder::default()
        .manage(Known::default())
        .invoke_handler(tauri::generate_handler![begin, save, tongue, all_apps, icon, pin, site, terms, look, door, assets, save_assets, phone_now, phone_connect, phone_allow, phone_forget, telegram, across_now, across_pair, across_stop, across_forget, across_change, log, word, jobs, doctor, town, town_looks, town_keep, town_picture, town_web, town_open, quit])
        .setup(move |app| {
            // A small laptop with big letters has less room than the window would like.
            let room = app.primary_monitor()?.map_or(620.0, |screen| screen.size().height as f64 / screen.scale_factor() - 90.0);
            let window = WebviewWindowBuilder::new(app, "settings", WebviewUrl::App(format!("{}.html?lang={}", if city { "city" } else { "settings" }, l("en", "tr")).into()))
                .title(title)
                .additional_browser_args(&format!("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection{port}"))
                .inner_size(if city { 1080.0 } else { 780.0 }, room.clamp(440.0, if city { 720.0 } else { 620.0 }))
                .min_inner_size(640.0, 440.0)
                .center()
                .theme(Some(tauri::Theme::Dark))
                .background_color(tauri::webview::Color(13, 16, 23, 255))
                .build()?;
            shell::focus(window.hwnd()?.0 as isize);
            if city {
                leave(&window);
            }
            Ok(())
        })
        .run(tauri::generate_context!());
    if let Err(trouble) = build {
        note(&format!("settings window: {trouble}"));
    }
}
