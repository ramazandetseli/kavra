//! The island says when headphones or another Bluetooth device come or go.
use crate::config::note;
use crate::words::l;
use crate::{lock, KAVRA};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};
use windows::core::Result;

/// Windows says when a Bluetooth device comes or goes, so nobody has to ask.
pub fn listen() {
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
        if lock(&KAVRA.settings).blue && lock(&KAVRA.settings).agreed() {
            *lock(&KAVRA.notice) = Some(if came { l(format!("{name} connected"), format!("{name} bağlandı")) } else { l(format!("{name} disconnected"), format!("{name} ayrıldı")) });
            crate::news();
        }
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
    let begin = |selector: windows::core::HSTRING| -> Result<DeviceWatcher> {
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
    let kept: Vec<_> = all.into_iter().filter_map(|selector| selector.and_then(&begin).map_err(|trouble| note(&format!("bluetooth: {trouble}"))).ok()).collect();
    // They listen as long as they are kept.
    std::mem::forget(kept);
}
