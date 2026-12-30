//! The song on the bar: the picture of the record, a button that stops and goes on, and one for the next song.
use crate::bar::Bar;
use crate::paint::{Area, Colour};
use crate::panel::sign;
use crate::{lock, KAVRA};
use kavra_core::dock::Kind;
use std::time::{Duration, Instant};

pub const WIDE: f32 = 78.0;
/// A song that was stopped stays on the bar for so long, to go on with it.
const RESTS: Duration = Duration::from_secs(300);

/// What a click on this part does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Cover,
    Toggle,
    Next,
}

const PARTS: [(Part, f32, f32); 3] = [(Part::Cover, 0.0, 28.0), (Part::Toggle, 28.0, 53.0), (Part::Next, 53.0, WIDE)];

impl Bar {
    /// Keeps in mind since when it is silent. A film that somebody stopped yesterday in the browser is no song.
    pub fn hear_song(&mut self) {
        let was = self.song.as_ref().is_some_and(|song| song.playing);
        self.song = lock(&KAVRA.song).clone();
        match &self.song {
            Some(song) if !song.playing => {
                if was {
                    self.rested = Some(Instant::now());
                }
            }
            _ => self.rested = None,
        }
    }

    pub fn song_shows(&self) -> bool {
        self.settings.music && self.settings.agreed() && self.song.as_ref().is_some_and(|song| song.playing || self.rested.is_some_and(|since| since.elapsed() < RESTS))
    }

    pub fn song_part(&self, x: f32) -> Part {
        let from = self.place(Kind::Song).map_or(0.0, |(from, _)| from);
        PARTS.iter().find(|(_, _, to)| x - from < *to).map_or(Part::Next, |(part, ..)| *part)
    }

    /// The song and who sings it, for the label above.
    pub fn song_name(&self) -> Option<String> {
        self.song.as_ref().map(|song| if song.artist.is_empty() { song.title.clone() } else { format!("{} · {}", song.title, song.artist) })
    }

    pub fn draw_song(&mut self, on: Option<f32>, ink: Colour) {
        let Some((from, wide)) = self.place(Kind::Song) else { return };
        let playing = self.song.as_ref().is_some_and(|song| song.playing);
        let middle = (self.floor() - self.edge() - self.tall() / 2.0).round();
        let under = on.filter(|x| (from - 4.0..from + wide + 4.0).contains(x)).map(|x| self.song_part(x));
        self.draw_cover(Area::new(from, middle - 13.0, 26.0, 26.0), ink);
        for (part, left, right) in PARTS.into_iter().skip(1) {
            let place = Area::new(from + left, middle - 14.0, right - left, 28.0);
            if under == Some(part) {
                self.paint.fill(place, 8.0, ink.solid(0.12));
            }
            sign(&self.paint, if part == Part::Next { "next" } else if playing { "pause" } else { "play" }, place, ink);
        }
    }

    /// The picture of the record, or a note if there is none.
    fn draw_cover(&mut self, area: Area, ink: Colour) {
        let cover = lock(&KAVRA.cover).clone();
        match cover.and_then(|cover| self.paint.picture("cover", &cover, area.w)) {
            Some(picture) => self.paint.put(&picture, area, 1.0),
            None => {
                self.paint.fill(area, area.w * 0.2, ink.solid(0.12));
                let (x, y, unit) = (area.x + area.w / 2.0, area.y + area.h / 2.0, area.w / 22.0);
                self.paint.fill(Area::new(x - 3.0 * unit, y + 3.5 * unit, 0.0, 0.0).grown(2.4 * unit), 2.4 * unit, ink);
                self.paint.line((x - 1.0 * unit, y + 3.0 * unit), (x - 1.0 * unit, y - 6.0 * unit), 1.4 * unit, ink);
                self.paint.line((x - 1.0 * unit, y - 5.6 * unit), (x + 4.5 * unit, y - 3.6 * unit), 1.8 * unit, ink);
            }
        }
    }

    pub fn draw_glass(&mut self, area: Area, round: f32) {
        let (behind, screen) = (lock(&KAVRA.glass).clone(), lock(&KAVRA.stage).screen);
        let size = (self.wide(), (screen.bottom - screen.top) as f32 / self.scale());
        self.paint.glass(area, round, behind.as_deref(), size);
    }
}
