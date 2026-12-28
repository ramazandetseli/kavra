use crate::paint::Pixels;
use crate::watch::hum;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use windows::core::Result;
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapDecoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapTransform, ColorManagementMode, ExifOrientationMode};
use windows::Media::Control::{GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager, GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Song {
    pub title: String,
    pub artist: String,
    pub playing: bool,
}

/// Windows says when a song begins, stops or changes, so nobody has to ask again and again.
#[derive(Default)]
pub struct Ear {
    manager: Option<Manager>,
    session: Option<Session>,
    of: String,
}

/// The list of players has changed, so the one that is listened to may be gone.
static MOVED: AtomicBool = AtomicBool::new(false);

impl Ear {
    fn manager(&mut self) -> Result<Manager> {
        if let Some(manager) = &self.manager {
            return Ok(manager.clone());
        }
        let manager = Manager::RequestAsync()?.get()?;
        manager.CurrentSessionChanged(&TypedEventHandler::new(|_, _| {
            MOVED.store(true, Relaxed);
            hum();
            Ok(())
        }))?;
        manager.SessionsChanged(&TypedEventHandler::new(|_, _| {
            MOVED.store(true, Relaxed);
            hum();
            Ok(())
        }))?;
        self.manager = Some(manager.clone());
        Ok(manager)
    }

    pub fn now(&mut self) -> Option<Song> {
        let session = self.manager().ok()?.GetCurrentSession().ok()?;
        let of = session.SourceAppUserModelId().ok()?.to_string();
        if MOVED.swap(false, Relaxed) || self.of != of || self.session.is_none() {
            let _ = session.PlaybackInfoChanged(&TypedEventHandler::new(|_, _| {
                hum();
                Ok(())
            }));
            let _ = session.MediaPropertiesChanged(&TypedEventHandler::new(|_, _| {
                hum();
                Ok(())
            }));
            (self.session, self.of) = (Some(session.clone()), of);
        }
        let about = session.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
        let title = about.Title().ok()?.to_string();
        let playing = session.GetPlaybackInfo().ok()?.PlaybackStatus().ok()? == Status::Playing;
        (!title.is_empty()).then(|| Song { title, artist: about.Artist().map(|artist| artist.to_string()).unwrap_or_default(), playing })
    }

    /// The picture that belongs to it, small.
    pub fn cover(&self) -> Option<Pixels> {
        let look = || -> Result<Pixels> {
            let session = self.session.as_ref().ok_or_else(windows::core::Error::empty)?;
            let stream = session.TryGetMediaPropertiesAsync()?.get()?.Thumbnail()?.OpenReadAsync()?.get()?;
            let decoder = BitmapDecoder::CreateAsync(&stream)?.get()?;
            let (wide, tall) = (decoder.PixelWidth()?.max(1), decoder.PixelHeight()?.max(1));
            let share = (160.0 / f64::from(wide.min(tall))).min(1.0);
            let (width, height) = (((f64::from(wide) * share) as u32).max(1), ((f64::from(tall) * share) as u32).max(1));
            let size = BitmapTransform::new()?;
            size.SetScaledWidth(width)?;
            size.SetScaledHeight(height)?;
            size.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
            let data = decoder.GetPixelDataTransformedAsync(BitmapPixelFormat::Rgba8, BitmapAlphaMode::Straight, &size, ExifOrientationMode::IgnoreExifOrientation, ColorManagementMode::DoNotColorManage)?.get()?.DetachPixelData()?;
            // The middle of it, as a square.
            let side = width.min(height);
            let (x, y) = ((width - side) / 2, (height - side) / 2);
            let line = |row: u32| ((y + row) * width + x) as usize * 4;
            let square = (0..side).flat_map(|row| data[line(row)..line(row) + side as usize * 4].iter().copied()).collect();
            Ok(Pixels { data: square, width: side, height: side })
        };
        look().ok()
    }
}

pub fn play(what: &str) -> Result<()> {
    let session = Manager::RequestAsync()?.get()?.GetCurrentSession()?;
    match what {
        "back" => session.TrySkipPreviousAsync()?.get()?,
        "next" => session.TrySkipNextAsync()?.get()?,
        _ => session.TryTogglePlayPauseAsync()?.get()?,
    };
    Ok(())
}
