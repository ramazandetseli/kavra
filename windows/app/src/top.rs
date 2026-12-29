//! The top of the screen: three pills of frosted glass that hang below the edge. On the left the city and the tokens, in the middle the song or a greeting,
//! on the right the network, the sound, the clock and the bell. They come when the mouse rests at the edge, or stay there while nothing needs the place.
//! A click opens what is behind a sign right below it. A song that begins and a Bluetooth device show themselves in the middle for a moment.
use crate::bar::{Act, Bar, Spot, Under};
use crate::config::note;
use crate::paint::{font, Area, Colour, Side, AMBER, DIM, EMBER, ICE, LIGHT};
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
/// The middle of the edge, where the mouse is seldom by chance.
const MIDDLE: f32 = 420.0;
/// How far they hang below the edge of the screen, and how high they are.
const GAP: f32 = 8.0;
const PILL: f32 = 34.0;
const SIGN: f32 = 34.0;
/// The room for the three buttons of a window that lies below.
const BUTTONS: f32 = 158.0;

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
    /// The three pills.
    Peek,
    Note,
    Open,
}

pub struct Top {
    pub window: HWND,
    wide: Spring,
    tall: Spring,
    /// How far the pills on both sides have come down.
    sides: Spring,
    /// How wide they are, as measured last.
    flanks: (f32, f32),
    /// The last greeting, for a click on the middle while no song plays.
    hello: Option<(String, kavra_core::greet::Word)>,
    /// The sign the mouse rests on while another panel is open.
    over: Option<(Part, Instant)>,
    /// Everything the pills say, to see whether it is something else.
    says: String,
    glass: usize,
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
        Top { window, wide: Spring::new(420.0, 34.0), tall: Spring::new(420.0, 34.0), sides: Spring::new(380.0, 32.0), flanks: (0.0, 0.0), hello: None, over: None, says: String::new(), glass: 0, word: None, open: false, peek: false, pinned: false, on: None, armed: None, left: None, blocked: false, through: false, song: None, spots: vec![], busy: false, dirty: true, shown: false, was: None, stood: (0.0, 0.0) }
    }

    pub fn step(&mut self, time: f32) -> bool {
        self.busy = [self.wide.step(time), self.tall.step(time), self.sides.step(time)].contains(&true);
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

    /// The pills are there without the mouse: somebody wants them to stay, and no window needs the place.
    fn top_stays(&self) -> bool {
        self.settings.top == "always" && self.top_on() && !KAVRA.lofty.load(Relaxed)
    }

    /// All three are down.
    fn top_crown(&self) -> bool {
        !KAVRA.full.load(Relaxed) && self.top_on() && (self.top.open || self.top.peek || self.top_stays() || self.quick.as_ref().is_some_and(|quick| quick.high))
    }

    fn top_view(&self) -> View {
        let playing = self.top_on() && self.settings.music && self.song.as_ref().is_some_and(|song| song.playing);
        match () {
            _ if KAVRA.full.load(Relaxed) => View::Away,
            _ if self.top.open => View::Open,
            _ if self.top.word.is_some() => View::Note,
            _ if self.top_crown() => View::Peek,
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
            View::Open => match self.top_song() {
                Some(_) => {
                    // On a narrow screen it leaves the pill on the right alone.
                    let room = (self.top_flanks()[1].x - self.wide() / 2.0 - 10.0) * 2.0;
                    (room.clamp(300.0, 400.0).round(), 78.0)
                }
                None => {
                    let word = self.top_hello();
                    self.greeting_size(&word)
                }
            },
            View::Peek => {
                let text = self.top_peek();
                let text = self.paint.measure(&text, font(12.5, 600), 260.0).0.min(260.0);
                ((text + if self.top_song().is_some() { 58.0 } else { 36.0 }).ceil(), PILL)
            }
            View::Note => match self.top.word.clone() {
                Some((Word::Greet(word), _)) => self.greeting_size(&word),
                Some((word, _)) => {
                    let (first, second) = said(&word);
                    let text = self.paint.measure(&first, font(12.5, 600), 2000.0).0 + self.paint.measure(&second, font(12.0, 400), 2000.0).0;
                    ((text + 74.0).clamp(170.0, 420.0).ceil(), 38.0)
                }
                None => (90.0, 0.0),
            },
        }
    }

    fn greeting_size(&mut self, word: &kavra_core::greet::Word) -> (f32, f32) {
        let text = self.paint.measure(&word.text, font(12.5, 400), 2000.0).0;
        ((text + 62.0).clamp(340.0, 520.0).ceil(), 106.0)
    }

    /// The greeting of this part of the day, with the work of the person if it is known.
    fn top_hello(&self) -> kavra_core::greet::Word {
        let now = chrono::Local::now();
        match &self.top.hello {
            Some((key, word)) if *key == kavra_core::greet::key(now) => word.clone(),
            _ => kavra_core::greet::word(&Default::default(), now, words::turkish()),
        }
    }

    /// What the middle says: the song, or good evening.
    fn top_peek(&self) -> String {
        self.top_song().map_or_else(|| self.top_hello().title, |song| song.title.clone())
    }

    /// The signs on the right, from left to right, and how wide each is.
    fn top_signs(&mut self) -> Vec<(&'static str, Act, f32)> {
        let time = self.paint.measure(&words::clock(chrono::Local::now()), font(12.5, 600), 200.0).0;
        let mut signs = vec![("net", Act::High(Part::Net), SIGN)];
        if self.tray.sound.is_some() {
            signs.push(("sound", Act::High(Part::Sound), SIGN));
        }
        if let Some((left, _)) = self.tray.battery {
            signs.push(("battery", Act::Start("ms-settings:powersleep".into()), self.paint.measure(&words::percent(left), font(11.5, 600), 200.0).0.ceil() + 42.0));
        }
        signs.extend([("time", Act::High(Part::Time), time.ceil() + 20.0), ("bell", Act::High(Part::Bell), SIGN)]);
        signs
    }

    fn top_song(&self) -> Option<&media::Song> {
        self.song.as_ref().filter(|_| self.settings.music)
    }

    /// The left end for a thing of this width in the middle.
    fn top_left(&self, wide: f32) -> f32 {
        ((self.wide() - wide) / 2.0).clamp(8.0, (self.wide() - wide - 8.0).max(8.0)).round()
    }

    pub fn top_area(&self) -> Area {
        let wide = self.top.wide.value.max(0.0);
        let tall = self.top.tall.value.max(0.0);
        Area::new(self.top_left(wide), 3.0 + (GAP - 3.0) * ((tall - 4.0) / 30.0).clamp(0.0, 1.0), wide, tall)
    }

    /// The pills on the left and on the right.
    fn top_flanks(&self) -> [Area; 2] {
        let y = GAP - (GAP + PILL + 8.0) * (1.0 - self.top.sides.value);
        let (left, right) = self.top.flanks;
        // A window that lies below keeps its three buttons.
        let edge = if KAVRA.lofty.load(Relaxed) { BUTTONS } else { 12.0 };
        [Area::new(12.0, y, left, PILL), Area::new((self.wide() - edge - right).round(), y, right, PILL)]
    }

    /// The place of a panel that was opened from up here: right below its pill.
    pub fn top_panel(&self, wide: f32, tall: f32) -> Area {
        let [_, pill] = self.top_flanks();
        let left = (pill.x + pill.w - wide).min(self.wide() - wide - 12.0);
        Area::new(left.max(8.0).round(), GAP + PILL + 8.0, wide, tall)
    }

    /// Where the mouse can rest to bring them, while nothing is shown: the whole edge, but not over the button that closes a window.
    fn top_strip(&self) -> Area {
        Area::new(0.0, 0.0, self.wide() - 170.0, 2.0)
    }

    /// How long it has to rest there. Over the tabs of a browser a little longer.
    fn top_patience(&self, x: f32) -> Duration {
        let near = (x - self.wide() / 2.0).abs() < MIDDLE / 2.0 || !KAVRA.lofty.load(Relaxed);
        Duration::from_millis(if near { 240 } else { 450 })
    }

    /// Whether the mouse counts as being there.
    fn top_inside(&self, x: f32, y: f32) -> bool {
        // The way from the edge down to a pill counts too.
        let near = |area: Area| Area::new(area.x - 8.0, 0.0, area.w + 16.0, area.y + area.h + 8.0).holds(x, y);
        match self.top_view() {
            View::Away => false,
            View::Rest | View::Line => Area { h: if self.top.armed.is_some() { 6.0 } else { 2.0 }, ..self.top_strip() }.holds(x, y),
            _ => near(self.top_area()) || self.top_crown() && self.top_flanks().into_iter().any(near),
        }
    }

    pub fn top_under(&self, x: f32, y: f32) -> Option<Under> {
        let middle = matches!(self.top_view(), View::Open | View::Note | View::Peek) && self.top_area().holds(x, y);
        let there = middle || self.top_crown() && self.top_flanks().iter().any(|area| area.holds(x, y));
        there.then(|| Under::Top(self.top.spots.iter().position(|spot| spot.area.holds(x, y))))
    }

    /// Goes to its next size, and begins to look after the mouse if it has to.
    pub fn top_stir(&mut self) {
        let crown = self.top_crown();
        if KAVRA.crowned.swap(self.top.open || self.top.peek || crown && !self.top_stays(), Relaxed) != (self.top.open || self.top.peek || crown && !self.top_stays()) {
            watch::rouse();
        }
        if crown {
            if self.top.sides.goal == 0.0 {
                std::thread::spawn(crate::glass::look);
            }
            let signs: f32 = self.top_signs().iter().map(|sign| sign.2).sum();
            self.top.flanks = (SIGN + 8.0 + self.counts_wide(), signs + 8.0);
        }
        let goal = if crown { 1.0 } else { 0.0 };
        if self.top.sides.goal != goal {
            self.top.sides.goal = goal;
            if KAVRA.full.load(Relaxed) {
                self.top.sides.jump();
            }
            self.top.busy = true;
            self.beat_now();
        }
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
        let stands = (self.wide(), self.scale());
        let says = if matches!(view, View::Open | View::Note | View::Peek) { format!("{:?} {:?} {:?} {:?} {:?}", self.top.flanks, words::clock(chrono::Local::now()), self.tray, self.song, self.counts()) } else { String::new() };
        let glass = lock(&KAVRA.glass).as_ref().map_or(0, |glass| std::sync::Arc::as_ptr(glass) as usize);
        if self.top.glass != glass {
            self.top.glass = glass;
            self.top.says.clear();
            self.paint.forget("glass");
        }
        if self.top.was != Some(view) || self.top.stood != stands || self.top.says != says {
            self.top.says = says;
            self.top.stood = stands;
            self.top.dirty = true;
        }
        if self.top.word.is_some() || self.top.open || self.top.peek || crown && !self.top_stays() {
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
            self.top.hello = Some((kavra_core::greet::key(chrono::Local::now()), word.clone()));
            self.top.word = Some((Word::Greet(word), Instant::now() + Duration::from_secs(16)));
        }
        self.top_stir();
    }

    /// The mouse has come to the edge or moves over the island.
    pub fn top_moved(&mut self) {
        let (_, x, y) = self.cursor();
        if self.top.armed.is_none() && !self.top.open && self.top_inside(x, y) {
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
        let inside = self.top_inside(x, y);
        let before = self.top_view();
        let on = self.top_area().holds(x, y) && !matches!(before, View::Rest | View::Line | View::Away);
        if self.top.open {
            if self.top.pinned && pressed() && !on {
                self.top_open(false);
            } else if inside {
                self.top.left = None;
            } else if self.top.left.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(if self.top.pinned { 60_000 } else { 700 }) {
                self.top_open(false);
            }
        } else if inside {
            self.top.left = None;
            if self.top.through && pressed() {
                self.top.blocked = true;
            }
            let since = *self.top.armed.get_or_insert_with(Instant::now);
            if self.top.through && !self.top.blocked && since.elapsed() >= self.top_patience(x) {
                self.top.peek = true;
                self.top_through(false);
                watch::rouse();
            }
            let greets = matches!(self.top.word, Some((Word::Greet(_), _)));
            self.top.on = if on { self.top.on.or_else(|| Some(Instant::now())) } else { None };
            if !greets && self.quick.is_none() && self.top_song().is_some() && self.top.on.is_some_and(|since| since.elapsed() >= Duration::from_millis(160)) {
                self.top_open(true);
            }
        } else {
            (self.top.armed, self.top.on, self.top.blocked) = (None, None, false);
            self.top_through(false);
            if self.top.peek && self.top.left.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(700) {
                (self.top.peek, self.top.left) = (false, None);
            }
        }
        // With one panel open, resting on another sign is enough.
        let high = self.quick.as_ref().filter(|quick| quick.high).map(|quick| quick.part);
        let other = high.and_then(|open| match self.top_under(x, y) {
            Some(under) => self.part_at(&under, x).filter(|part| *part != open),
            None => None,
        });
        self.top.over = other.map(|part| self.top.over.filter(|(old, _)| *old == part).unwrap_or((part, Instant::now())));
        if let Some((part, _)) = self.top.over.filter(|(_, since)| since.elapsed() >= Duration::from_millis(220)) {
            self.top.over = None;
            self.show_quick_at(part, true);
        }
        // Under the mouse nothing goes away.
        if !inside {
            self.top.word.take_if(|(_, until)| *until < Instant::now());
        }
        if self.top_view() != before {
            self.top_stir();
        }
        if !self.top.open && !self.top.peek && self.top.word.is_none() && self.top.armed.is_none() && high.is_none() {
            unsafe {
                let _ = KillTimer(Some(self.window()), TIMER);
            }
        }
    }

    pub fn top_open(&mut self, on: bool) {
        (self.top.open, self.top.left, self.top.armed, self.top.on) = (on, None, None, None);
        self.top.pinned = false;
        let (_, x, y) = self.cursor();
        self.top.peek = !on && self.top.was.is_some_and(|view| view != View::Line && view != View::Rest) && self.top_inside(x, y);
        self.top_through(false);
        self.pointed = None;
        if on {
            self.top.word = None;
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

    /// A panel up here has closed. The pills stay while the mouse is on them.
    pub fn top_back(&mut self) {
        let (_, x, y) = self.cursor();
        self.top.peek = self.top_on() && self.top_inside(x, y);
        self.top.dirty = true;
        self.top_stir();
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
        if view == View::Away && !high && self.top.sides.value <= 0.0 {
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
        let strip = self.top_strip();
        let mut scene = strip.with(Area::new(area.x - 18.0, 0.0, area.w + 36.0, area.y + area.h + if area.h > 6.0 { 22.0 } else { 4.0 }));
        let sides = self.top.sides.value > 0.0;
        if sides {
            scene = scene.with(Area::new(0.0, 0.0, self.wide(), GAP + PILL + 14.0));
        }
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
        if sides {
            self.draw_flanks();
        }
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
        self.paint.shadow(area, r, 10.0, 0.26 * (foot / 30.0).min(1.0));
        if foot < 7.0 {
            // Light in the middle and dark around it, so that it is seen on every window.
            self.paint.fill(area.grown(1.0), r + 1.0, Colour(0x1b1c1e, 0.75));
            return self.paint.fill(area, r, Colour(0xc9cacd, 1.0));
        }
        self.draw_glass(area, r);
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
                let text = self.top_peek();
                let mut x = left + 18.0;
                if self.top_song().is_some() {
                    self.draw_cover(Area::new(left + 9.0, area.y + area.h / 2.0 - 11.0, 22.0, 22.0));
                    x = left + 40.0;
                }
                self.paint.text(&text, Area::new(x, area.y, area.w - (x - left) - 14.0, area.h), font(12.5, 600), LIGHT);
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

    pub fn draw_glass(&mut self, area: Area, round: f32) {
        let (behind, screen) = (lock(&KAVRA.glass).clone(), lock(&KAVRA.stage).screen);
        let size = (self.wide(), (screen.bottom - screen.top) as f32 / self.scale());
        self.paint.glass(area, round, behind.as_deref(), size);
    }

    fn draw_flanks(&mut self) {
        let [left, right] = self.top_flanks();
        let open = self.quick.as_ref().filter(|quick| quick.high).map(|quick| quick.part);
        self.paint.fade = self.top.sides.value.clamp(0.0, 1.0);
        for area in [left, right] {
            self.paint.shadow(area, PILL / 2.0, 10.0, 0.26);
            self.draw_glass(area, PILL / 2.0);
        }
        let middle = left.y + PILL / 2.0;
        let place = |x: f32, wide: f32| Area::new(x + 1.0, left.y + 4.0, wide - 2.0, PILL - 8.0);
        // The city: three houses.
        self.top_spot("town", place(left.x + 4.0, SIGN), Act::Town, 13.0);
        let x = left.x + 4.0 + SIGN / 2.0;
        for (at, tall) in [(-6.6, 7.0), (-2.0, 12.5), (2.6, 9.5)] {
            self.paint.fill(Area::new(x + at, middle + 6.0 - tall, 4.0, tall), 1.0, LIGHT);
        }
        let counts = Area::new(left.x + 4.0 + SIGN, left.y, left.w - SIGN - 8.0, PILL);
        self.top_spot("tokens", place(counts.x, counts.w), Act::Tokens, 13.0);
        self.draw_counts(counts.x, counts.y, counts.w, counts.h);

        let mut x = right.x + 4.0;
        for (name, act, wide) in self.top_signs() {
            let area = place(x, wide);
            if matches!(&act, Act::High(part) if Some(*part) == open) {
                self.paint.fill(area, 13.0, Colour(0xffffff, 0.16));
            }
            self.top_spot(name, area, act, 13.0);
            match name {
                "net" => {
                    let (from, bars) = (x + wide / 2.0 - 8.0, self.tray.net.unwrap_or(0));
                    for bar in 0..4u8 {
                        let tall = 4.0 + 3.0 * f32::from(bar);
                        self.paint.fill(Area::new(from + 4.4 * f32::from(bar), middle + 6.5 - tall, 3.0, tall), 1.0, if bar < bars { LIGHT } else { DIM.solid(0.45) });
                    }
                    if self.tray.net.is_none() {
                        self.paint.line((from, middle - 6.0), (from + 6.0, middle), 1.6, EMBER);
                        self.paint.line((from + 6.0, middle - 6.0), (from, middle), 1.6, EMBER);
                    }
                }
                "sound" => self.draw_speaker(x + wide / 2.0 - 7.5, middle, self.tray.sound.unwrap_or(0), LIGHT, DIM),
                "battery" => {
                    let (full, plugged) = self.tray.battery.unwrap_or_default();
                    let case = Area::new(x + 9.5, middle - 5.0, 19.0, 10.0);
                    self.paint.frame(case, 3.2, 1.2, DIM);
                    self.paint.fill(Area::new(case.x + 20.0, middle - 1.8, 1.5, 3.6), 0.7, DIM);
                    let colour = if !plugged && full <= 10 { EMBER } else if !plugged && full <= 25 { AMBER } else { LIGHT };
                    self.paint.fill(Area::new(case.x + 2.0, case.y + 2.0, (case.w - 4.0) * f32::from(full) / 100.0, case.h - 4.0), 1.4, colour);
                    self.paint.text(&words::percent(full), Area::new(x + 34.0, right.y, wide - 34.0, PILL), font(11.5, 600), LIGHT);
                }
                "bell" => self.draw_bell_at(x + wide / 2.0, middle, LIGHT),
                _ => self.paint.text(&words::clock(chrono::Local::now()), Area::new(x, right.y, wide, PILL), font(12.5, 600).side(Side::Middle), LIGHT),
            }
            x += wide;
        }
        self.paint.fade = 1.0;
    }

    /// The song with its buttons, or the greeting.
    fn draw_open(&mut self, area: Area) {
        let Some(song) = self.top_song().cloned() else {
            let word = self.top_hello();
            return self.draw_greeting(area, &word);
        };
        let (left, right, y) = (area.x + 14.0, area.x + area.w - 14.0, area.y + 10.0);
        self.draw_cover(Area::new(left, y + 2.0, 54.0, 54.0));
        let room = right - left - 68.0 - 116.0;
        self.paint.text(&song.title, Area::new(left + 68.0, y + 8.0, room, 22.0), font(14.0, 600), LIGHT);
        self.paint.text(&song.artist, Area::new(left + 68.0, y + 29.0, room, 20.0), font(12.5, 400), DIM);
        for (at, (name, what)) in [("back", "back"), (if song.playing { "pause" } else { "play" }, "toggle"), ("next", "next")].into_iter().enumerate() {
            let place = Area::new(right - 108.0 + at as f32 * 37.0, y + 12.0, 34.0, 34.0);
            self.top_spot(name, place, Act::Play(what), 17.0);
            sign(&self.paint, name, place, LIGHT);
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
        let strip = self.wide() / 2.0;
        serde_json::json!({ "view": format!("{:?}", self.top_view()), "word": word, "spots": spots, "edge": [strip * scale, 0.0], "tall": self.top.tall.value, "pill": [(self.top_area().x + self.top_area().w / 2.0) * scale, (self.top_area().y + self.top_area().h / 2.0) * scale], "pinned": self.top.pinned, "glass": self.top.glass != 0, "sides": self.top.sides.value, "stays": self.top_stays(), "song": self.song.as_ref().map(|song| (&song.title, song.playing)), "cover": lock(&KAVRA.cover).is_some(), "high": self.quick.as_ref().map(|quick| quick.high) })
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
