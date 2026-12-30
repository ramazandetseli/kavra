//! The frosted glass of the panels for the network, the sound, the clock and the bell. Really looking through a window costs a picture of the whole screen again and again.
//! So the glass is the wallpaper, once, tiny and blurred: a few kilobytes that never change while it stays the same.
use crate::paint::Pixels;
use crate::{lock, news, shell, KAVRA};
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;
use windows::core::{Result, HSTRING};
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapDecoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapTransform, ColorManagementMode, ExifOrientationMode};
use windows::Storage::{FileAccessMode, StorageFile};
use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETDESKWALLPAPER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};

pub const WIDE: u32 = 96;

fn wallpaper() -> Option<PathBuf> {
    let mut buffer = [0u16; 520];
    unsafe { SystemParametersInfoW(SPI_GETDESKWALLPAPER, buffer.len() as u32, Some(buffer.as_mut_ptr() as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) }.ok()?;
    let end = buffer.iter().position(|letter| *letter == 0)?;
    (end > 0).then(|| PathBuf::from(std::ffi::OsString::from_wide(&buffer[..end])))
}

/// Reads it again only when it is another one.
pub fn look() {
    static LAST: Mutex<Option<(PathBuf, SystemTime)>> = Mutex::new(None);
    let now = wallpaper().and_then(|path| Some((path.clone(), path.metadata().ok()?.modified().ok()?)));
    if std::mem::replace(&mut *lock(&LAST), now.clone()) == now {
        return;
    }
    shell::free();
    let screen = lock(&KAVRA.stage).screen;
    let tall = (WIDE as i32 * (screen.bottom - screen.top) / (screen.right - screen.left).max(1)).clamp(20, 200) as u32;
    *lock(&KAVRA.glass) = now.and_then(|(path, _)| read(&path, tall).ok()).map(Arc::new);
    news();
}

fn read(path: &std::path::Path, tall: u32) -> Result<Pixels> {
    let stream = StorageFile::GetFileFromPathAsync(&HSTRING::from(path))?.get()?.OpenAsync(FileAccessMode::Read)?.get()?;
    let decoder = BitmapDecoder::CreateAsync(&stream)?.get()?;
    let (width, height) = (f64::from(decoder.PixelWidth()?.max(1)), f64::from(decoder.PixelHeight()?.max(1)));
    // It fills the screen, and what is too much is cut off on both sides, as Windows does.
    let share = (f64::from(WIDE) / width).max(f64::from(tall) / height);
    let (width, height) = (((width * share).ceil() as u32).max(WIDE), ((height * share).ceil() as u32).max(tall));
    let size = BitmapTransform::new()?;
    size.SetScaledWidth(width)?;
    size.SetScaledHeight(height)?;
    size.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
    let data = decoder.GetPixelDataTransformedAsync(BitmapPixelFormat::Rgba8, BitmapAlphaMode::Ignore, &size, ExifOrientationMode::IgnoreExifOrientation, ColorManagementMode::DoNotColorManage)?.get()?.DetachPixelData()?;
    let (left, top) = ((width - WIDE) / 2, (height - tall) / 2);
    let part = (0..tall).flat_map(|row| { let from = (((top + row) * width + left) * 4) as usize; data[from..from + WIDE as usize * 4].iter().copied() }).collect();
    Ok(Pixels { data: frost(part, WIDE as usize, tall as usize), width: WIDE, height: tall })
}

/// Softer, darker and with little colour, so that white words can be read on every wallpaper.
fn frost(mut data: Vec<u8>, width: usize, height: usize) -> Vec<u8> {
    for pixel in data.chunks_exact_mut(4) {
        let grey = (u32::from(pixel[0]) * 54 + u32::from(pixel[1]) * 183 + u32::from(pixel[2]) * 19) / 256;
        for part in &mut pixel[..3] {
            *part = (10 + (grey * 2 + u32::from(*part)) / 3 * 3 / 8) as u8;
        }
        pixel[3] = 255;
    }
    for _ in 0..3 {
        for (step, line, lines, long) in [(1, width, height, width), (width, 1, width, height)] {
            for one in 0..lines {
                let from = |at: usize| (one * line + at * step) * 4;
                for part in 0..3 {
                    let old: Vec<u32> = (0..long).map(|at| u32::from(data[from(at) + part])).collect();
                    for at in 0..long {
                        let near = &old[at.saturating_sub(3)..(at + 4).min(long)];
                        data[from(at) + part] = (near.iter().sum::<u32>() / near.len() as u32) as u8;
                    }
                }
            }
        }
    }
    data
}
