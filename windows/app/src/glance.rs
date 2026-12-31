//! A look at the windows of an app: small pictures above its icon while the mouse rests there.
use crate::bar::{Act, Bar, Spot, Under};
use crate::paint::{font, Area, Colour, Ink, Pixels, Side, AMBER, DIM, EMBER, ICE, LIGHT};
use crate::words::l;
use crate::{lock, news, shell, Window, KAVRA};
use kavra_core::dock::Kind;
use kavra_core::glance::{inside, Cards, HEAD};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::IsIconic;

/// The mouse rests for so long before the first look. From then on the next app follows quickly.
const RESTS: Duration = Duration::from_millis(350);
const NEXT: Duration = Duration::from_millis(80);
/// On its way to the pictures the mouse may leave for a moment.
const LEAVES: Duration = Duration::from_millis(300);

/// The last picture of each window, with a number that changes with it. They stay in the memory and go nowhere.
static SEEN: LazyLock<Mutex<HashMap<isize, (Arc<Pixels>, u32)>>> = LazyLock::new(Mutex::default);
static TURN: AtomicU32 = AtomicU32::new(0);

pub struct Glance {
    pub key: String,
    pub spots: Vec<Spot>,
    left: Option<Instant>,
    drawn: HashMap<isize, u32>,
}

/// What the mouse rests on before a look opens.
#[derive(Default)]
pub struct Rest {
    on: Option<(String, Instant)>,
    /// The app that was just clicked. It shows nothing until the mouse has been somewhere else.
    quiet: Option<String>,
    runs: bool,
}

fn low(window: isize) -> bool {
    unsafe { IsIconic(HWND(window as *mut _)).as_bool() }
}

/// Takes a picture of a window, whatever lies before it. Nothing of one that is down, does not answer or does not want to be seen.
fn look(window: isize, most: (f32, f32)) -> Option<Pixels> {
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
    if low(window) || shell::hung(window) {
        return None;
    }
    let handle = HWND(window as *mut _);
    unsafe {
        let mut whole = RECT::default();
        GetWindowRect(handle, &mut whole).ok()?;
        let size = (whole.right - whole.left, whole.bottom - whole.top);
        // Around a window is an edge that nobody sees.
        let mut seen = RECT::default();
        if DwmGetWindowAttribute(handle, DWMWA_EXTENDED_FRAME_BOUNDS, &mut seen as *mut _ as *mut _, std::mem::size_of::<RECT>() as u32).is_err() || seen.left < whole.left || seen.right > whole.right || seen.top < whole.top || seen.bottom > whole.bottom || seen.right <= seen.left {
            seen = whole;
        }
        let cut = (seen.right - seen.left, seen.bottom - seen.top);
        if size.0 < 8 || size.1 < 8 || size.0 > 16000 || size.1 > 16000 {
            return None;
        }
        let small = inside((cut.0 as f32, cut.1 as f32), most);
        let small = (small.0.round().max(1.0) as i32, small.1.round().max(1.0) as i32);
        let screen = GetDC(None);
        let (one, two) = (CreateCompatibleDC(Some(screen)), CreateCompatibleDC(Some(screen)));
        let (big, little) = (CreateCompatibleBitmap(screen, size.0, size.1), CreateCompatibleBitmap(screen, small.0, small.1));
        let (old, before) = (SelectObject(one, big.into()), SelectObject(two, little.into()));
        // 2 also reads what the graphics card has drawn.
        let taken = PrintWindow(handle, one, PRINT_WINDOW_FLAGS(2)).as_bool();
        SetStretchBltMode(two, HALFTONE);
        let _ = SetBrushOrgEx(two, 0, 0, None);
        let shrink = |share: f32| {
            let part = |value: i32| (value as f32 * share) as i32;
            let _ = StretchBlt(two, 0, 0, small.0, small.1, Some(one), part(seen.left - whole.left), part(seen.top - whole.top), part(cut.0).max(1), part(cut.1).max(1), SRCCOPY);
            let mut about = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: small.0, biHeight: -small.1, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut data = vec![0u8; (small.0 * small.1 * 4) as usize];
            SelectObject(two, before);
            GetDIBits(two, little, 0, small.1 as u32, Some(data.as_mut_ptr() as *mut _), &mut about, DIB_RGB_COLORS);
            SelectObject(two, little.into());
            data
        };
        let mut data = shrink(1.0);
        // A program that does not know about big screens draws itself smaller, and Windows blows it up later.
        let (mut x, mut y) = (96, 96);
        let _ = GetDpiForMonitor(MonitorFromWindow(handle, MONITOR_DEFAULTTONEAREST), MDT_EFFECTIVE_DPI, &mut x, &mut y);
        let share = GetDpiForWindow(handle) as f32 / x as f32;
        if share < 0.95 {
            let (right, foot) = ((small.0 as f32 * share) as i32 + 2, (small.1 as f32 * share) as i32 + 2);
            let empty = data.chunks_exact(4).enumerate().filter(|(at, _)| *at as i32 % small.0 > right || *at as i32 / small.0 > foot).all(|(_, pixel)| pixel[..3] == [0, 0, 0]);
            if empty {
                data = shrink(share);
            }
        }
        SelectObject(one, old);
        SelectObject(two, before);
        let _ = DeleteObject(big.into());
        let _ = DeleteObject(little.into());
        let _ = DeleteDC(one);
        let _ = DeleteDC(two);
        ReleaseDC(None, screen);
        for pixel in data.chunks_exact_mut(4) {
            pixel.swap(0, 2);
            pixel[3] = 255;
        }
        (taken && data.chunks_exact(4).any(|pixel| pixel[..3] != [0, 0, 0])).then_some(Pixels { data, width: small.0 as u32, height: small.1 as u32 })
    }
}

fn keep(window: isize, most: (f32, f32)) -> bool {
    let Some(picture) = look(window, most) else { return false };
    let mut seen = lock(&SEEN);
    if seen.get(&window).is_some_and(|(old, _)| old.data == picture.data) {
        return false;
    }
    let next = seen.get(&window).map_or(1, |(_, number)| number + 1);
    seen.insert(window, (Arc::new(picture), next));
    true
}

/// Looks again and again while the pictures are open.
fn watch(turn: u32, windows: Vec<isize>, most: (f32, f32)) {
    unsafe {
        let _ = windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    loop {
        for window in &windows {
            if TURN.load(Relaxed) != turn {
                return;
            }
            if keep(*window, most) {
                news();
            }
        }
        let wait = if crate::tray::saving() { 3000 } else { 1000 };
        for _ in 0..wait / 100 {
            std::thread::sleep(Duration::from_millis(100));
            if TURN.load(Relaxed) != turn {
                return;
            }
        }
    }
}

impl Bar {
    fn glanced(&self) -> Option<Vec<Window>> {
        let glance = self.glance.as_ref()?;
        self.app(&glance.key).map(|(_, windows)| windows)
    }

    fn cards(&self, count: usize) -> Cards {
        let floor = self.floor() - self.edge() - self.tall();
        Cards::new(count, self.wide() - 24.0, (floor - 40.0).max(160.0))
    }

    /// Above the icon, high enough for it to grow.
    pub fn glance_area(&self) -> Option<Area> {
        let glance = self.glance.as_ref()?;
        let (at, windows) = self.app(&glance.key)?;
        let (wide, tall) = self.cards(windows.len()).size();
        let middle = self.middle(Kind::App(at))?;
        let high = (self.icon_size() * self.settings.grow as f32 + 11.0).max(self.tall());
        let top = self.floor() - self.edge() - high - 12.0 - tall;
        Some(Area::new((middle - wide / 2.0).clamp(8.0, (self.wide() - wide - 8.0).max(8.0)).round(), top.max(8.0).round(), wide, tall))
    }

    /// The way from the bar up to the pictures.
    pub fn glance_way(&self) -> Option<Area> {
        let area = self.glance_area()?;
        let foot = self.floor() - self.edge() - self.tall();
        Some(Area::new(area.x, area.y + area.h, area.w, (foot - area.y - area.h).max(0.0)))
    }

    pub fn show_glance(&mut self, key: &str) {
        let Some((_, windows)) = self.app(key).filter(|(_, windows)| !windows.is_empty()) else { return };
        self.close_glance();
        std::thread::spawn(crate::glass::look);
        let cards = self.cards(windows.len());
        let scale = self.scale();
        let most = ((cards.wide - 12.0) * scale, (cards.tall - HEAD - 6.0) * scale);
        let ids: Vec<isize> = windows.iter().map(|window| window.id).collect();
        // What is gone does not come back.
        let there: Vec<isize> = lock(&KAVRA.apps).iter().flat_map(|app| &app.windows).map(|window| window.id).collect();
        lock(&SEEN).retain(|id, _| there.contains(id));
        let turn = TURN.fetch_add(1, Relaxed) + 1;
        std::thread::spawn(move || watch(turn, ids, most));
        self.glance = Some(Glance { key: key.into(), spots: vec![], left: None, drawn: HashMap::new() });
        self.decide();
        self.run_rest();
        self.wake();
        self.dirty = true;
    }

    pub fn close_glance(&mut self) {
        let Some(glance) = self.glance.take() else { return };
        TURN.fetch_add(1, Relaxed);
        for id in glance.drawn.keys() {
            self.paint.forget(&format!("glance {id}"));
        }
        self.pointed = None;
        self.decide();
        self.wake();
        self.dirty = true;
    }

    /// The person has chosen. Nothing opens again before the mouse has left the icon.
    pub fn quiet(&mut self, key: &str) {
        self.close_glance();
        self.rest.quiet = Some(key.into());
        self.rest.on = None;
    }

    fn run_rest(&mut self) {
        if !std::mem::replace(&mut self.rest.runs, true) {
            self.rest_timer(true);
        }
    }

    /// The mouse is on an app, so a look may follow.
    pub fn rest_on(&mut self, under: &Under) {
        if self.settings.glance && matches!(under, Under::App(_)) {
            self.run_rest();
        }
    }

    /// Runs only while the mouse is on an app or pictures are open.
    pub fn look_rest(&mut self) {
        let (point, x, y) = self.cursor();
        let here = unsafe { windows::Win32::UI::WindowsAndMessaging::WindowFromPoint(point) } == self.window();
        let under = if here { self.under(x, y) } else { Under::Nothing };
        let free = self.settings.glance && !self.settings.asking() && self.alone();
        if !free {
            self.close_glance();
        }
        let app = match &under {
            Under::App(key) if free => Some(key.clone()),
            _ => None,
        };
        if self.rest.quiet.is_some() && self.rest.quiet != app {
            self.rest.quiet = None;
        }
        let shown = self.glance.as_ref().map(|glance| glance.key.clone());
        let ready = app.clone().filter(|key| shown.as_ref() != Some(key) && self.rest.quiet.as_ref() != Some(key));
        match ready {
            Some(key) => {
                if self.rest.on.as_ref().is_none_or(|(on, _)| *on != key) {
                    self.rest.on = Some((key.clone(), Instant::now()));
                }
                let rested = self.rest.on.as_ref().map_or(Duration::ZERO, |(_, since)| since.elapsed());
                if self.app(&key).is_some_and(|(_, windows)| windows.is_empty()) {
                    if rested >= NEXT {
                        self.close_glance();
                    }
                } else if rested >= if shown.is_some() { NEXT } else { RESTS } {
                    self.rest.on = None;
                    return self.show_glance(&key);
                }
            }
            None => self.rest.on = None,
        }
        let gone = self.glanced().is_some_and(|windows| windows.is_empty()) || self.glance.is_some() && self.glanced().is_none();
        if let Some(glance) = &mut self.glance {
            let stays = matches!(under, Under::Glance(_)) || app.is_some();
            if stays {
                glance.left = None;
            }
            if gone || !stays && glance.left.get_or_insert_with(Instant::now).elapsed() >= LEAVES {
                self.close_glance();
            }
        }
        if self.glance.is_none() && app.is_none() {
            self.rest.runs = false;
            self.rest_timer(false);
        }
    }

    /// A window that goes down cannot be looked at any more, so its picture is taken before.
    pub fn put_down(&mut self, window: isize) {
        if !self.settings.glance {
            return shell::minimize(window);
        }
        let cards = self.cards(1);
        let most = ((cards.wide - 12.0) * self.scale(), (cards.tall - HEAD - 6.0) * self.scale());
        crate::bar::aside(move || {
            keep(window, most);
            shell::minimize(window);
        });
    }

    pub fn draw_glance(&mut self) {
        let (Some(area), Some(way)) = (self.glance_area(), self.glance_way()) else { return };
        let Some(windows) = self.glanced().filter(|windows| !windows.is_empty()) else { return };
        let Some(mut glance) = self.glance.take() else { return };
        glance.spots.clear();
        let cards = self.cards(windows.len());
        let front = KAVRA.front.load(Relaxed);
        self.paint.fill(way, 0.0, Colour(0, 0.0042));
        self.paint.shadow(area, 16.0, 16.0, 0.42);
        let was = std::mem::replace(&mut self.paint.grey, true);
        self.draw_glass(area, 16.0);
        self.paint.grey = was;
        for (at, window) in windows.iter().take(cards.count).enumerate() {
            let (x, y) = cards.place(at);
            let card = Area::new(area.x + x, area.y + y, cards.wide, cards.tall);
            let cross = Area::new(card.x + card.w - 27.0, card.y + 4.0, 23.0, 23.0);
            let (on, shut) = (self.pointed == Some(at * 2), self.pointed == Some(at * 2 + 1));
            self.paint.fill(card, 10.0, Colour(0x0b0d13, if on || shut { 0.62 } else { 0.4 }));
            if on || shut {
                // The horizon of Kavra around the one under the mouse.
                self.paint.frame(card, 10.0, 1.5, Ink::Blend((card.x, 0.0), (card.x + card.w, 0.0), vec![(0.0, AMBER), (0.5, LIGHT), (1.0, ICE)]));
            }
            let mut left = card.x + 9.0;
            if let Some(icon) = self.icon_of(&glance.key).and_then(|pixels| self.paint.picture(&format!("glance {}", glance.key), &pixels, 16.0)) {
                self.paint.put(&icon, Area::new(left, card.y + 7.0, 16.0, 16.0), 1.0);
                left += 22.0;
            }
            let light = if self.called(window.id) { Some(EMBER) } else { (window.id == front).then_some(AMBER) };
            if let Some(light) = light {
                self.paint.fill(Area::new(left, card.y + 12.5, 5.0, 5.0), 2.5, light);
                left += 10.0;
            }
            self.paint.text(&window.title, Area::new(left, card.y + 3.0, cross.x - left - 3.0, 24.0), font(12.0, 500), LIGHT);
            if shut {
                self.paint.fill(cross, 7.0, EMBER.solid(0.9));
            }
            let (cx, cy, ink) = (cross.x + cross.w / 2.0, cross.y + cross.h / 2.0, if shut { LIGHT } else { DIM });
            self.paint.line((cx - 3.6, cy - 3.6), (cx + 3.6, cy + 3.6), 1.4, ink);
            self.paint.line((cx + 3.6, cy - 3.6), (cx - 3.6, cy + 3.6), 1.4, ink);
            let place = Area::new(card.x + 6.0, card.y + HEAD, card.w - 12.0, card.h - HEAD - 6.0);
            let down = low(window.id);
            let picture = lock(&SEEN).get(&window.id).cloned();
            match picture {
                Some((pixels, number)) => {
                    let name = format!("glance {}", window.id);
                    if glance.drawn.insert(window.id, number) != Some(number) {
                        self.paint.forget(&name);
                    }
                    if let Some(picture) = self.paint.picture(&name, &pixels, 4000.0) {
                        let scale = self.scale();
                        let (wide, tall) = inside((pixels.width as f32 / scale, pixels.height as f32 / scale), (place.w, place.h));
                        let there = Area::new(place.x + (place.w - wide) / 2.0, place.y + (place.h - tall) / 2.0, wide, tall);
                        self.paint.rounded(&picture, (pixels.width as f32, pixels.height as f32), there, 6.0, if down { 0.45 } else { 1.0 });
                    }
                }
                None => {
                    let middle = Area::new(place.x + place.w / 2.0, place.y + place.h / 2.0 - if down { 9.0 } else { 0.0 }, 0.0, 0.0);
                    if let Some(icon) = self.icon_of(&glance.key).and_then(|pixels| self.paint.picture(&format!("glance big {}", glance.key), &pixels, 40.0)) {
                        self.paint.put(&icon, middle.grown(20.0), 0.9);
                    }
                }
            }
            if down {
                let text = l("Minimised", "Küçültülmüş");
                let wide = self.paint.measure(text, font(11.0, 600), 200.0).0 + 18.0;
                let place = Area::new(place.x + (place.w - wide) / 2.0, place.y + place.h - 27.0, wide, 21.0);
                self.paint.fill(place, 10.5, Colour(0x0b0d13, 0.82));
                self.paint.text(text, place, font(11.0, 600).side(Side::Middle), LIGHT);
            }
            glance.spots.push(Spot { name: window.title.clone(), area: card, act: Some(Act::Focus(window.id)), hint: String::new() });
            glance.spots.push(Spot { name: "close".into(), area: cross, act: Some(Act::Close(vec![window.id])), hint: String::new() });
        }
        self.glance = Some(glance);
    }

    /// For the check script: how many of the windows have a picture now.
    pub fn glance_state(&self) -> Option<serde_json::Value> {
        let windows = self.glanced()?;
        let seen = lock(&SEEN);
        Some(serde_json::json!({ "key": self.glance.as_ref()?.key, "windows": windows.len(), "pictures": windows.iter().filter(|window| seen.contains_key(&window.id)).count() }))
    }
}
