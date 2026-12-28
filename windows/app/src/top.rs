//! The island at the top of the screen: the song that has just begun, a Bluetooth device that came or went, and a word to whoever comes back.
//! It floats below the edge. At rest it is only a small line while something plays. The mouse at the edge brings it, the mouse on it or a click opens it,
//! and then the network, the sound and the notifications are there too.
use crate::bar::{Act, Bar, Spot, Under};
use crate::config::note;
use crate::paint::{font, Area, Colour, Ink, Side, DIM, EMBER, ICE, LIGHT};
use crate::panel::sign;
use crate::quick::Part;
use crate::words::{self, l};
use crate::{lock, media, watch, KAVRA};
use kavra_core::dock::Spring;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const TIMER: usize = 8;
const GLASS: Colour = Colour(0, 0.0042);
/// Where the mouse can rest to open it, while nothing is shown.
const STRIP: f32 = 200.0;
/// How far it floats below the edge of the screen.
const GAP: f32 = 8.0;

/// The dark grey it is made of, a little lighter above.
pub fn steel(area: Area) -> Ink {
    Ink::Blend((0.0, area.y), (0.0, area.y + area.h), vec![(0.0, Colour(0x37383b, 1.0)), (1.0, Colour(0x232427, 1.0))])
}

/// Something that shows itself for a while.
#[derive(Clone, Debug, PartialEq)]
pub enum Word {
    Song(media::Song),
    /// A Bluetooth device, and whether it came.
    Blue(String, bool),
    Greet(kavra_core::greet::Word),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum View {
    /// A game or a film, or switched off.
    Away,
    Rest,
    Line,
    /// The mouse is at the edge: the time and what plays.
    Peek,
    Note,
    Open,
}

pub struct Top {
    pub window: HWND,
    wide: Spring,
    tall: Spring,
    word: Option<(Word, Instant)>,
    open: bool,
    peek: bool,
    /// Somebody clicked on it, so it stays open until a click elsewhere.
    pinned: bool,
    /// Since when the mouse has been on it, resting at the edge, and gone.
    on: Option<Instant>,
    armed: Option<Instant>,
    left: Option<Instant>,
    /// Somebody clicked through it, so it stays closed until the mouse has left.
    blocked: bool,
    through: bool,
    /// What it said last, so that a song that goes on is not news.
    song: Option<media::Song>,
    pub spots: Vec<Spot>,
    pub busy: bool,
    pub dirty: bool,
    shown: bool,
    /// What was drawn last, and where the island stood.
    was: Option<View>,
    stood: (f32, f32),
}

impl Top {
    pub fn new(window: HWND) -> Top {
        Top { window, wide: Spring::new(420.0, 34.0), tall: Spring::new(420.0, 34.0), word: None, open: false, peek: false, pinned: false, on: None, armed: None, left: None, blocked: false, through: false, song: None, spots: vec![], busy: false, dirty: true, shown: false, was: None, stood: (0.0, 0.0) }
    }

    pub fn step(&mut self, time: f32) -> bool {
        self.busy = [self.wide.step(time), self.tall.step(time)].contains(&true);
        self.busy
    }
}

/// Whether a button of the mouse is down, or was since the last question.
fn pressed() -> bool {
    [VK_LBUTTON, VK_RBUTTON].map(|key| unsafe { GetAsyncKeyState(key.0.into()) }).iter().any(|state| *state != 0)
}

impl Bar {
    fn top_on(&self) -> bool {
        self.settings.top != "off" && self.settings.agreed() && !self.settings.welcome
    }

    fn top_view(&self) -> View {
        let playing = self.top_on() && self.settings.music && self.song.as_ref().is_some_and(|song| song.playing);
        match () {
            _ if KAVRA.full.load(Relaxed) => View::Away,
            _ if self.top.open => View::Open,
            _ if self.top.word.is_some() => View::Note,
            _ if self.top.peek => View::Peek,
            _ if playing => View::Line,
            _ if self.top_on() => View::Rest,
            _ => View::Away,
        }
    }

    /// How big it wants to be now.
    fn top_size(&mut self) -> (f32, f32) {
        match self.top_view() {
            View::Away | View::Rest => (90.0, 0.0),
            View::Line => (56.0, 4.0),
            View::Open => (438.0, if self.top_song().is_some() { 132.0 } else { 62.0 }),
            View::Peek => {
                let (first, second) = self.top_peek();
                let text = self.paint.measure(&first, font(12.5, 600), 220.0).0.min(220.0) + self.paint.measure(&second, font(12.0, 400), 200.0).0;
                ((text + if self.top_song().is_some() { 66.0 } else { 42.0 }).ceil(), 34.0)
            }
            View::Note => match self.top.word.clone() {
                Some((Word::Greet(word), _)) => {
                    let text = self.paint.measure(&word.text, font(12.5, 400), 2000.0).0;
                    ((text + 62.0).max(340.0).min(520.0).ceil(), 106.0)
                }
                Some((word, _)) => {
                    let (first, second) = said(&word);
                    let text = self.paint.measure(&first, font(12.5, 600), 2000.0).0 + self.paint.measure(&second, font(12.0, 400), 2000.0).0;
                    ((text + 74.0).clamp(170.0, 420.0).ceil(), 38.0)
                }
                None => (90.0, 0.0),
            },
        }
    }

    /// What the small one says: what plays and the time, or the time and the day.
    fn top_peek(&self) -> (String, String) {
        let now = chrono::Local::now();
        match self.top_song() {
            Some(song) => (song.title.clone(), words::clock(now)),
            None => (words::clock(now), words::date(now)),
        }
    }

    fn top_song(&self) -> Option<&media::Song> {
        self.song.as_ref().filter(|_| self.settings.music)
    }

    /// The left end for a thing of this width: in the middle, or at the right beside the buttons of a window.
    fn top_left(&self, wide: f32) -> f32 {
        let left = if self.settings.top == "right" { self.wide() - 158.0 - wide } else { (self.wide() - wide) / 2.0 };
        left.clamp(8.0, (self.wide() - wide - 8.0).max(8.0)).round()
    }

    pub fn top_area(&self) -> Area {
        let wide = self.top.wide.value.max(0.0);
        let tall = self.top.tall.value.max(0.0);
        Area::new(self.top_left(wide), 3.0 + (GAP - 3.0) * ((tall - 4.0) / 30.0).clamp(0.0, 1.0), wide, tall)
    }

    /// The place of a panel that was opened from up here.
    pub fn top_panel(&self, wide: f32, tall: f32) -> Area {
        let left = if self.settings.top == "right" { self.wide() - wide - 12.0 } else { (self.wide() - wide) / 2.0 };
        Area::new(left.max(8.0).round(), GAP, wide, tall)
    }

    /// Where the mouse counts as being there.
    fn top_zone(&self) -> Area {
        match self.top_view() {
            View::Away => Area::new(-10.0, -10.0, 0.0, 0.0),
            View::Rest | View::Line => Area::new(self.top_left(STRIP), 0.0, STRIP, if self.top.armed.is_some() { 6.0 } else { 2.0 }),
            // The way from the edge down to it counts too.
            _ => {
                let area = self.top_area();
                Area::new(area.x - 6.0, 0.0, area.w + 12.0, area.y + area.h + 6.0)
            }
        }
    }

    pub fn top_under(&self, x: f32, y: f32) -> Option<Under> {
        let there = matches!(self.top_view(), View::Open | View::Note | View::Peek) && self.top_area().holds(x, y);
        there.then(|| Under::Top(self.top.spots.iter().position(|spot| spot.area.holds(x, y))))
    }

    /// Goes to its next size, and begins to look after the mouse if it has to.
    pub fn top_stir(&mut self) {
        let (wide, tall) = self.top_size();
        if (self.top.wide.goal, self.top.tall.goal) != (wide, tall) {
            (self.top.wide.goal, self.top.tall.goal) = (wide, tall);
            if self.top.tall.value <= 0.0 {
                self.top.wide.value = (wide * 0.6).max(90.0);
            }
            if self.top_view() == View::Away {
                self.top.tall.jump();
            }
            self.top.busy = true;
            self.beat_now();
        }
        // The bar hears many news that change nothing up here.
        let view = self.top_view();
        let stands = (self.top_left(STRIP), self.scale());
        if self.top.was != Some(view) || self.top.stood != stands || matches!(view, View::Open | View::Note | View::Peek) {
            self.top.stood = stands;
            self.top.dirty = true;
        }
        if self.top.word.is_some() || self.top.open || self.top.peek {
            unsafe { SetTimer(Some(self.window()), TIMER, 60, None) };
        }
    }

    /// Takes over what the threads have found.
    pub fn top_news(&mut self) {
        let song = self.song.clone().filter(|_| self.top_on() && self.settings.music);
        let new = song.as_ref().is_some_and(|song| song.playing && self.top.song.as_ref().is_none_or(|old| (&old.title, &old.artist) != (&song.title, &song.artist) || !old.playing));
        if new && !self.top.open && !matches!(self.top.word, Some((Word::Greet(_), _))) {
            self.top.word = song.clone().map(|song| (Word::Song(song), Instant::now() + Duration::from_secs(5)));
        } else if song.is_none() {
            self.top.word.take_if(|(word, _)| matches!(word, Word::Song(_)));
        }
        self.top.song = song;
        if let Some((name, came)) = lock(&KAVRA.blue).take().filter(|_| self.top_on()) {
            if !matches!(self.top.word, Some((Word::Greet(_), _))) {
                self.top.word = Some((Word::Blue(name, came), Instant::now() + Duration::from_secs(5)));
            }
        }
        if let Some(word) = lock(&KAVRA.greet).take() {
            self.top.word = Some((Word::Greet(word), Instant::now() + Duration::from_secs(16)));
        }
        self.top_stir();
    }

    /// The mouse has come to the edge or moves over the island.
    pub fn top_moved(&mut self) {
        let (_, x, y) = self.cursor();
        if self.top.armed.is_none() && !self.top.open && self.top_zone().holds(x, y) {
            self.top.armed = Some(Instant::now());
            // Windows keeps a click until somebody asks for it, and one from before is none of this.
            pressed();
            if matches!(self.top_view(), View::Rest | View::Line) {
                // From now on a click goes to the window behind, so nobody misses a tab of the browser.
                self.top_through(true);
            }
            unsafe { SetTimer(Some(self.window()), TIMER, 60, None) };
        }
    }

    fn top_through(&mut self, on: bool) {
        if self.top.through != on {
            self.top.through = on;
            unsafe {
                let style = GetWindowLongPtrW(self.top.window, GWL_EXSTYLE);
                SetWindowLongPtrW(self.top.window, GWL_EXSTYLE, if on { style | WS_EX_TRANSPARENT.0 as isize } else { style & !(WS_EX_TRANSPARENT.0 as isize) });
            }
        }
    }

    /// Runs only while the mouse is there or something is shown.
    pub fn top_tick(&mut self) {
        let (_, x, y) = self.cursor();
        let inside = self.top_zone().holds(x, y);
        let before = self.top_view();
        let on = self.top_area().holds(x, y) && !matches!(before, View::Rest | View::Line | View::Away);
        if self.top.open {
            if self.top.pinned && pressed() && !on {
                self.top_open(false);
            } else if inside {
                self.top.left = None;
            } else if self.top.left.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(if self.top.pinned { 60_000 } else { 420 }) {
                self.top_open(false);
            }
        } else if inside {
            self.top.left = None;
            if self.top.through && pressed() {
                self.top.blocked = true;
            }
            let since = *self.top.armed.get_or_insert_with(Instant::now);
            if self.top.through && !self.top.blocked && since.elapsed() >= Duration::from_millis(240) {
                self.top.peek = true;
                self.top_through(false);
                watch::rouse();
            }
            let greets = matches!(self.top.word, Some((Word::Greet(_), _)));
            self.top.on = if on { self.top.on.or_else(|| Some(Instant::now())) } else { None };
            if !greets && self.top.on.is_some_and(|since| since.elapsed() >= Duration::from_millis(160)) {
                self.top_open(true);
            }
        } else {
            (self.top.armed, self.top.on, self.top.blocked) = (None, None, false);
            self.top_through(false);
            if self.top.peek && self.top.left.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(420) {
                (self.top.peek, self.top.left) = (false, None);
            }
        }
        // Under the mouse nothing goes away.
        if !inside {
            self.top.word.take_if(|(_, until)| *until < Instant::now());
        }
        if self.top_view() != before {
            self.top_stir();
        }
        if !self.top.open && !self.top.peek && self.top.word.is_none() && self.top.armed.is_none() {
            unsafe {
                let _ = KillTimer(Some(self.window()), TIMER);
            }
        }
    }

    pub fn top_open(&mut self, on: bool) {
        (self.top.open, self.top.left, self.top.armed, self.top.on) = (on, None, None, None);
        (self.top.peek, self.top.pinned) = (false, false);
        self.top_through(false);
        self.pointed = None;
        KAVRA.crowned.store(on, Relaxed);
        if on {
            self.top.word = None;
            watch::rouse();
        }
        self.top_stir();
    }

    /// A click on it. The greeting has buttons of its own.
    pub fn top_pin(&mut self) {
        if matches!(self.top.word, Some((Word::Greet(_), _))) {
            return;
        }
        if !self.top.open {
            self.top_open(true);
        }
        pressed();
        self.top.pinned = true;
    }

    /// Whoever has seen the greeting, or has pressed a button on it.
    pub fn top_done(&mut self) {
        self.top.word = None;
        self.top_open(false);
    }

    // ---- drawing

    pub fn draw_top(&mut self) -> Result<()> {
        self.top.dirty = false;
        let view = self.top_view();
        self.top.was = Some(view);
        let high = self.quick.as_ref().is_some_and(|quick| quick.high);
        if view == View::Away && !high {
            if self.top.shown {
                self.top.shown = false;
                unsafe {
                    let _ = ShowWindow(self.top.window, SW_HIDE);
                }
            }
            self.top.spots.clear();
            return Ok(());
        }
        let area = self.top_area();
        let strip = Area::new(self.top_left(STRIP), 0.0, STRIP, 2.0);
        let mut scene = strip.with(Area::new(area.x - 18.0, 0.0, area.w + 36.0, area.y + area.h + if area.h > 6.0 { 22.0 } else { 4.0 }));
        if high {
            scene = scene.with(self.quick_area().grown(18.0));
        }
        let scale = self.scale();
        let snap = |value: f32| (value * scale).floor() / scale;
        let (left, right) = (snap(scene.x.max(0.0)), (scene.x + scene.w).min(self.wide()));
        let scene = Area::new(left, 0.0, right - left, (scene.y + scene.h).min(self.floor()));
        self.paint.begin(scene, scale)?;
        (self.paint.fade, self.paint.grey) = (1.0, true);
        // Only while nothing is there. Later a click at the edge belongs to the window behind.
        if matches!(view, View::Rest | View::Line) {
            self.paint.fill(strip, 0.0, GLASS);
        }
        self.top.spots.clear();
        if area.h > 0.5 {
            self.draw_crown(view, area);
        }
        if high {
            self.draw_quick();
        }
        self.paint.grey = false;
        self.paint.end()?;
        let at = self.corner(left, 0.0);
        self.paint.show(self.top.window, at)?;
        if !self.top.shown {
            self.top.shown = true;
            unsafe {
                let _ = ShowWindow(self.top.window, SW_SHOWNOACTIVATE);
                let _ = SetWindowPos(self.top.window, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE);
            }
        }
        Ok(())
    }

    fn draw_crown(&mut self, view: View, area: Area) {
        let (left, foot) = (area.x, area.h);
        let r = (foot / 2.0).min(19.0);
        self.paint.shadow(area, r, 12.0, 0.36 * (foot / 30.0).min(1.0));
        if foot < 7.0 {
            // Light in the middle and dark around it, so that it is seen on every window.
            self.paint.fill(area.grown(1.0), r + 1.0, Colour(0x1b1c1e, 0.75));
            return self.paint.fill(area, r, Colour(0xc9cacd, 1.0));
        }
        self.paint.fill(area, r, steel(area));
        self.paint.frame(area, r, 1.0, Colour(0xffffff, 0.16));
        let (wide, tall) = (self.top.wide.goal, self.top.tall.goal);
        // The words come when there is room for them.
        let there = (foot / tall.max(1.0)).min(area.w / wide.max(1.0));
        self.paint.fade = ((there - 0.72) / 0.28).clamp(0.0, 1.0);
        if self.paint.fade <= 0.0 {
            self.paint.fade = 1.0;
            return;
        }
        self.paint.clip(area);
        match (view, self.top.word.clone()) {
            (View::Open, _) => self.draw_open(area),
            (View::Peek, _) => {
                let (first, second) = self.top_peek();
                let mut x = left + 16.0;
                if self.top_song().is_some() {
                    self.draw_cover(Area::new(left + 9.0, area.y + area.h / 2.0 - 11.0, 22.0, 22.0));
                    x = left + 40.0;
                }
                let one = self.paint.measure(&first, font(12.5, 600), 2000.0).0.min(220.0);
                self.paint.text(&first, Area::new(x, area.y, one + 4.0, area.h), font(12.5, 600), LIGHT);
                self.paint.text(&second, Area::new(x + one + 8.0, area.y, area.w, area.h), font(12.0, 400), DIM);
            }
            (View::Note, Some((Word::Greet(word), _))) => self.draw_greeting(area, &word),
            (View::Note, Some((word, _))) => {
                let middle = area.y + area.h / 2.0;
                match &word {
                    Word::Song(_) => self.draw_cover(Area::new(left + 12.0, middle - 11.0, 22.0, 22.0)),
                    _ => self.draw_blue(left + 23.0, middle, ICE),
                }
                let (first, second) = said(&word);
                let room = area.w - 62.0;
                let one = self.paint.measure(&first, font(12.5, 600), 2000.0).0.min(room);
                self.paint.text(&first, Area::new(left + 43.0, area.y, room, area.h), font(12.5, 600), LIGHT);
                self.paint.text(&second, Area::new(left + 43.0 + one + 7.0, area.y, (room - one - 7.0).max(0.0), area.h), font(12.0, 400), DIM);
            }
            _ => {}
        }
        self.paint.unclip();
        self.paint.fade = 1.0;
    }

    /// The picture of the record, or a note if there is none.
    fn draw_cover(&mut self, area: Area) {
        let cover = lock(&KAVRA.cover).clone();
        match cover.and_then(|cover| self.paint.picture("cover", &cover, area.w)) {
            Some(picture) => self.paint.put(&picture, area, 1.0),
            None => {
                self.paint.fill(area, area.w * 0.2, Colour(0xffffff, 0.1));
                let (x, y, unit) = (area.x + area.w / 2.0, area.y + area.h / 2.0, area.w / 22.0);
                self.paint.fill(Area::new(x - 3.0 * unit, y + 3.5 * unit, 0.0, 0.0).grown(2.4 * unit), 2.4 * unit, LIGHT);
                self.paint.line((x - 1.0 * unit, y + 3.0 * unit), (x - 1.0 * unit, y - 6.0 * unit), 1.4 * unit, LIGHT);
                self.paint.line((x - 1.0 * unit, y - 5.6 * unit), (x + 4.5 * unit, y - 3.6 * unit), 1.8 * unit, LIGHT);
            }
        }
    }

    fn draw_blue(&self, x: f32, y: f32, colour: Colour) {
        for (one, two) in [((-4.0, -3.6), (4.0, 3.6)), ((4.0, 3.6), (0.0, 7.4)), ((0.0, 7.4), (0.0, -7.4)), ((0.0, -7.4), (4.0, -3.6)), ((4.0, -3.6), (-4.0, 3.6))] {
            self.paint.line((x + one.0, y + one.1), (x + two.0, y + two.1), 1.6, colour);
        }
    }

    fn top_spot(&mut self, name: &str, area: Area, act: Act, round: f32) -> bool {
        let on = self.pointed == Some(self.top.spots.len());
        if on {
            self.paint.fill(area, round, Colour(0xffffff, 0.12));
        }
        self.top.spots.push(Spot { name: name.into(), area, act: Some(act), hint: String::new() });
        on
    }

    fn draw_open(&mut self, area: Area) {
        let (left, right) = (area.x + 18.0, area.x + area.w - 18.0);
        let mut y = area.y + 12.0;
        if let Some(song) = self.top_song().cloned() {
            self.draw_cover(Area::new(left, y + 2.0, 54.0, 54.0));
            let room = right - left - 68.0 - 116.0;
            self.paint.text(&song.title, Area::new(left + 68.0, y + 8.0, room, 22.0), font(14.0, 600), LIGHT);
            self.paint.text(&song.artist, Area::new(left + 68.0, y + 29.0, room, 20.0), font(12.5, 400), DIM);
            for (at, (name, what)) in [("back", "back"), (if song.playing { "pause" } else { "play" }, "toggle"), ("next", "next")].into_iter().enumerate() {
                let place = Area::new(right - 108.0 + at as f32 * 37.0, y + 12.0, 34.0, 34.0);
                self.top_spot(name, place, Act::Play(what), 17.0);
                sign(&self.paint, name, place, LIGHT);
            }
            y += 70.0;
            self.paint.fill(Area::new(left, y - 6.0, right - left, 1.0), 0.0, Colour(0xffffff, 0.09));
        }
        let cell = (right - left) / 4.0;
        let time = words::clock(chrono::Local::now());
        let sound = self.tray.sound;
        let labels = [("net", Part::Net, l("Wi-Fi", "Wi-Fi").to_string()), ("sound", Part::Sound, sound.map_or(l("Sound", "Ses").to_string(), |sound| if sound == 0 { l("Muted", "Kapalı").into() } else { words::percent(sound) })), ("bell", Part::Bell, l("Bell", "Zil").into()), ("time", Part::Time, time)];
        for (at, (name, part, text)) in labels.into_iter().enumerate() {
            let place = Area::new(left + at as f32 * cell + 2.0, y, cell - 4.0, 38.0);
            self.top_spot(name, place, Act::High(part), 10.0);
            let words = self.paint.measure(&text, font(12.5, 500), 200.0).0.min(cell - 40.0);
            let (x, middle) = ((place.x + (place.w - words - 24.0) / 2.0).round(), y + 19.0);
            match part {
                Part::Net => {
                    let bars = self.tray.net.unwrap_or(0);
                    for bar in 0..4u8 {
                        let tall = 4.0 + 3.0 * f32::from(bar);
                        self.paint.fill(Area::new(x + 4.2 * f32::from(bar), middle + 6.5 - tall, 2.8, tall), 1.0, if bar < bars { LIGHT } else { DIM.solid(0.45) });
                    }
                    if self.tray.net.is_none() {
                        self.paint.line((x, middle - 6.0), (x + 6.0, middle), 1.6, EMBER);
                        self.paint.line((x + 6.0, middle - 6.0), (x, middle), 1.6, EMBER);
                    }
                }
                Part::Sound => self.draw_speaker(x, middle, sound.unwrap_or(0), LIGHT, DIM),
                Part::Bell => self.draw_bell_at(x + 8.0, middle, LIGHT),
                _ => {
                    self.paint.frame(Area::new(x + 8.0, middle, 0.0, 0.0).grown(7.5), 7.5, 1.5, LIGHT);
                    self.paint.line((x + 8.0, middle), (x + 8.0, middle - 4.5), 1.5, LIGHT);
                    self.paint.line((x + 8.0, middle), (x + 11.2, middle + 1.6), 1.5, LIGHT);
                }
            }
            self.paint.text(&text, Area::new(x + 24.0, y, words + 6.0, 38.0), font(12.5, 500), LIGHT);
        }
    }

    fn draw_greeting(&mut self, area: Area, word: &kavra_core::greet::Word) {
        let (left, room) = (area.x + 26.0, area.w - 52.0);
        self.paint.text(&word.title, Area::new(left, area.y + 11.0, room, 24.0), font(16.0, 600), LIGHT);
        self.paint.text(&word.text, Area::new(left, area.y + 35.0, room, 20.0), font(12.5, 400), Colour(0xb8c2d4, 1.0));
        let mut x = left;
        let buttons = [word.next.as_ref().map(|(key, name)| ("go on", l(format!("Go on with {name}"), format!("Devam et: {name}")), Act::House(key.clone()), true)), Some(("town", l("My city", "Şehrim").to_string(), Act::Town, false)), Some(("later", l("Close", "Kapat").to_string(), Act::Greeted, false))];
        for (name, text, act, strong) in buttons.into_iter().flatten() {
            let wide = (self.paint.measure(&text, font(12.5, 600), 400.0).0 + 26.0).min(230.0).ceil();
            let place = Area::new(x, area.y + 64.0, wide, 29.0);
            self.paint.fill(place, 14.5, if strong { LIGHT } else { Colour(0xffffff, 0.12) });
            self.top_spot(name, place, act, 14.5);
            self.paint.text(&text, Area::new(x + 12.0, area.y + 64.0, wide - 22.0, 29.0), font(12.5, 600).side(Side::Middle), if strong { Colour(0x0b0d13, 1.0) } else { LIGHT });
            x += wide + 7.0;
        }
    }

    /// For the check script.
    pub fn top_state(&self) -> serde_json::Value {
        let scale = self.scale();
        let spots: Vec<_> = self.top.spots.iter().map(|spot| serde_json::json!({ "name": spot.name, "at": [(spot.area.x + spot.area.w / 2.0) * scale, (spot.area.y + spot.area.h / 2.0) * scale] })).collect();
        let word = self.top.word.as_ref().map(|(word, _)| match word {
            Word::Greet(word) => format!("{} {}", word.title, word.text),
            other => said(other).0,
        });
        let strip = self.top_left(STRIP) + STRIP / 2.0;
        serde_json::json!({ "view": format!("{:?}", self.top_view()), "word": word, "spots": spots, "edge": [strip * scale, 0.0], "tall": self.top.tall.value, "pill": [(self.top_area().x + self.top_area().w / 2.0) * scale, (self.top_area().y + self.top_area().h / 2.0) * scale], "pinned": self.top.pinned, "song": self.song.as_ref().map(|song| (&song.title, song.playing)), "cover": lock(&KAVRA.cover).is_some(), "high": self.quick.as_ref().map(|quick| quick.high) })
    }

    pub fn top_window(&self, window: HWND) -> bool {
        window == self.top.window
    }

    fn corner(&self, left: f32, top: f32) -> POINT {
        let screen = lock(&KAVRA.stage).screen;
        POINT { x: screen.left + (left * self.scale()).round() as i32, y: screen.top + (top * self.scale()).round() as i32 }
    }
}

fn said(word: &Word) -> (String, String) {
    match word {
        Word::Song(song) => (song.title.clone(), song.artist.clone()),
        Word::Blue(name, came) => (name.clone(), if *came { l("connected", "bağlandı") } else { l("disconnected", "ayrıldı") }.into()),
        Word::Greet(word) => (word.title.clone(), word.text.clone()),
    }
}

/// Windows says when a Bluetooth device comes or goes, so nobody has to ask.
pub fn blue() {
    use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice};
    use windows::Devices::Enumeration::{DeviceInformation, DeviceInformationUpdate, DeviceWatcher};
    use windows::Foundation::TypedEventHandler;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    static LAST: Mutex<Option<(String, bool, Instant)>> = Mutex::new(None);
    fn tell(name: String, came: bool) {
        // Headphones often come twice, once for each kind of Bluetooth.
        let mut last = lock(&LAST);
        if name.is_empty() || last.as_ref().is_some_and(|(old, was, at)| (old, *was) == (&name, came) && at.elapsed() < Duration::from_secs(8)) {
            return;
        }
        *last = Some((name.clone(), came, Instant::now()));
        *lock(&KAVRA.blue) = Some((name, came));
        crate::news();
    }
    if let Ok(file) = std::env::var("KAVRA_BLUE") {
        // The check script has no Bluetooth, so it writes the name of a device into a file.
        std::thread::spawn(move || loop {
            if let Ok(name) = std::fs::read_to_string(&file) {
                let _ = std::fs::remove_file(&file);
                tell(name.trim_start_matches('-').to_string(), !name.starts_with('-'));
            }
            std::thread::sleep(Duration::from_millis(500));
        });
    }
    let listen = |selector: windows::core::HSTRING| -> Result<DeviceWatcher> {
        let watcher = DeviceInformation::CreateWatcherAqsFilter(&selector)?;
        let names: Arc<Mutex<HashMap<String, String>>> = Arc::default();
        // What is connected when Kavra starts is no news.
        let ready = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (known, begun) = (names.clone(), ready.clone());
        watcher.Added(&TypedEventHandler::<DeviceWatcher, DeviceInformation>::new(move |_, about| {
            if let Some(about) = about.as_ref() {
                let name = about.Name()?.to_string();
                lock(&known).insert(about.Id()?.to_string(), name.clone());
                if begun.load(Relaxed) {
                    tell(name, true);
                }
            }
            Ok(())
        }))?;
        watcher.Removed(&TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(move |_, about| {
            if let Some(about) = about.as_ref() {
                if let Some(name) = lock(&names).remove(&about.Id()?.to_string()) {
                    tell(name, false);
                }
            }
            Ok(())
        }))?;
        // Without someone who listens to this the watcher says nothing more after its first list.
        watcher.Updated(&TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(|_, _| Ok(())))?;
        watcher.EnumerationCompleted(&TypedEventHandler::new(move |_, _| {
            ready.store(true, Relaxed);
            Ok(())
        }))?;
        watcher.Start()?;
        Ok(watcher)
    };
    let all = [BluetoothDevice::GetDeviceSelectorFromConnectionStatus(BluetoothConnectionStatus::Connected), BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(BluetoothConnectionStatus::Connected)];
    let kept: Vec<_> = all.into_iter().filter_map(|selector| selector.and_then(&listen).map_err(|trouble| note(&format!("bluetooth: {trouble}"))).ok()).collect();
    // They listen as long as they are kept.
    std::mem::forget(kept);
}
