//! The settings and tools of Windows, and the words people use for them in English and in Turkish.
use crate::search::{fold, near};

pub struct Place {
    pub en: &'static str,
    pub tr: &'static str,
    /// Other words for it, already without marks.
    words: &'static str,
    /// Its sign in the font that Windows itself uses for its settings.
    pub sign: char,
    pub open: &'static str,
}

const fn place(en: &'static str, tr: &'static str, sign: char, open: &'static str, words: &'static str) -> Place {
    Place { en, tr, words, sign, open }
}

/// A page of the settings starts with ms-settings, "power" is for the computer itself, everything else is a tool.
#[rustfmt::skip]
pub const PLACES: &[Place] = &[
    // sound and screen
    place("Sound", "Ses", '\u{E767}', "ms-settings:sound", "volume audio speaker speakers headphones output input hoparlor kulaklik ses seviyesi cikis giris"),
    place("Volume mixer", "Ses karıştırıcı", '\u{E9E9}', "ms-settings:apps-volume", "sound audio app uygulama sesi mikser"),
    place("Sound control panel", "Eski ses paneli", '\u{E7F5}', "mmsys.cpl", "playback recording devices classic kayittan yurutme cihazlari klasik"),
    place("Display", "Ekran", '\u{E7F4}', "ms-settings:display", "screen monitor resolution scale second hdr cozunurluk olcek monitor ikinci buyut"),
    place("Brightness", "Parlaklık", '\u{E706}', "ms-settings:display", "screen ekran isik light"),
    place("Night light", "Gece ışığı", '\u{F08C}', "ms-settings:nightlight", "blue mavi goz eye warm sari"),
    place("Advanced display, refresh rate", "Gelişmiş ekran, yenileme hızı", '\u{E7F4}', "ms-settings:display-advanced", "hz hertz fps 144 60 monitor"),
    place("Graphics", "Grafik", '\u{E950}', "ms-settings:display-advancedgraphics", "gpu video card ekran karti performance performans oyun"),
    place("Project to a screen", "Ekran yansıtma", '\u{EBC6}', "ms-settings:project", "cast miracast wireless tv televizyon baglan"),
    // network
    place("Wi-Fi", "Wi-Fi", '\u{E701}', "ms-settings:network-wifi", "wifi wireless internet network kablosuz ag modem"),
    place("Bluetooth", "Bluetooth", '\u{E702}', "ms-settings:bluetooth", "headphones pair device kulaklik eslestir cihaz bluetooh"),
    place("Network and internet", "Ağ ve internet", '\u{E774}', "ms-settings:network-status", "connection baglanti status durum ip"),
    place("Ethernet", "Ethernet", '\u{E839}', "ms-settings:network-ethernet", "cable wired lan kablo ip dns"),
    place("Mobile hotspot", "Mobil etkin nokta", '\u{E88A}', "ms-settings:network-mobilehotspot", "share internet tethering paylas hotspot"),
    place("VPN", "VPN", '\u{E705}', "ms-settings:network-vpn", ""),
    place("Airplane mode", "Uçak modu", '\u{E709}', "ms-settings:network-airplanemode", "flight"),
    place("Proxy", "Proxy", '\u{E774}', "ms-settings:network-proxy", "vekil sunucu server"),
    place("Network adapters", "Ağ bağdaştırıcıları", '\u{EDA3}', "ncpa.cpl", "connections dns ip ethernet adapter baglantilari adaptor"),
    // devices
    place("Mouse", "Fare", '\u{E962}', "ms-settings:mousetouchpad", "pointer speed scroll imlec hiz mause maus"),
    place("Mouse pointer", "Fare imleci", '\u{E8B0}', "ms-settings:easeofaccess-mousepointer", "cursor size colour color boyut renk isaretci"),
    place("Touchpad", "Dokunmatik yüzey", '\u{EFA5}', "ms-settings:devices-touchpad", "trackpad gestures hareket"),
    place("Keyboard", "Klavye", '\u{E765}', "ms-settings:easeofaccess-keyboard", "sticky keys yapiskan tuslar"),
    place("Typing", "Yazma", '\u{E92E}', "ms-settings:typing", "keyboard autocorrect suggestions klavye otomatik duzeltme oneri"),
    place("Printers and scanners", "Yazıcılar ve tarayıcılar", '\u{E749}', "ms-settings:printers", "printer print yazici cikti scan"),
    place("Camera", "Kamera", '\u{E722}', "ms-settings:camera", "webcam"),
    place("Connected devices", "Bağlı cihazlar", '\u{E772}', "ms-settings:connecteddevices", "usb aygit"),
    place("Pen", "Kalem", '\u{EDC6}', "ms-settings:pen", "ink stylus"),
    place("AutoPlay", "Otomatik kullan", '\u{E88E}', "ms-settings:autoplay", "usb flash bellek"),
    place("Phone Link", "Telefon bağlantısı", '\u{E8EA}', "ms-settings:mobile-devices", "android iphone mobile telefonum"),
    // system
    place("Windows settings", "Windows ayarları", '\u{E713}', "ms-settings:", "options preferences secenekler"),
    place("Windows Update", "Windows Güncelleme", '\u{E895}', "ms-settings:windowsupdate", "updates upgrade guncelle guncellestirme"),
    place("Windows Update history", "Windows güncelleme geçmişi", '\u{E81C}', "ms-settings:windowsupdate-history", "updates"),
    place("Power and battery", "Güç ve pil", '\u{E945}', "ms-settings:powersleep", "sleep energy saver charge uyku sarj batarya enerji tasarrufu kapanma suresi"),
    place("Power options", "Güç seçenekleri", '\u{E945}', "powercfg.cpl", "plan performance performans yuksek"),
    place("Storage", "Depolama", '\u{EDA2}', "ms-settings:storagesense", "disk space free full clean yer bos alan dolu temizle hafiza"),
    place("Disks and volumes", "Diskler ve birimler", '\u{EDA2}', "ms-settings:disksandvolumes", "drive partition format ssd bolum bicimlendir"),
    place("Notifications", "Bildirimler", '\u{EA8F}', "ms-settings:notifications", "alerts banners bildirim uyari sustur"),
    place("Do not disturb", "Rahatsız etme", '\u{E708}', "ms-settings:quiethours", "focus quiet odaklanma sessiz"),
    place("Multitasking", "Çoklu görev", '\u{E7C4}', "ms-settings:multitasking", "snap windows desktops alt tab pencere yasla masaustu"),
    place("Clipboard", "Pano", '\u{E77F}', "ms-settings:clipboard", "copy paste history kopyala yapistir gecmis"),
    place("Remote Desktop", "Uzak Masaüstü", '\u{E8AF}', "ms-settings:remotedesktop", "rdp baglanti"),
    place("Troubleshoot", "Sorun gider", '\u{E90F}', "ms-settings:troubleshoot", "problem fix repair onar hata duzelt"),
    place("Recovery", "Kurtarma", '\u{E777}', "ms-settings:recovery", "reset restore format atma sifirla geri yukle fabrika"),
    place("Activation", "Etkinleştirme", '\u{E930}', "ms-settings:activation", "license key product lisans anahtar"),
    place("About this computer", "Bu bilgisayar hakkında", '\u{E946}', "ms-settings:about", "system specs name ram processor cpu version sistem ozellik islemci bellek surum bilgisayar adi"),
    place("For developers", "Geliştiriciler için", '\u{EC7A}', "ms-settings:developers", "developer mode gelistirici modu terminal"),
    // looks
    place("Personalization", "Kişiselleştirme", '\u{E771}', "ms-settings:personalization", "customize look gorunum"),
    place("Wallpaper", "Duvar kağıdı", '\u{E91B}', "ms-settings:personalization-background", "background desktop picture arka plan masaustu resim"),
    place("Colours, dark mode", "Renkler, koyu mod", '\u{E790}', "ms-settings:colors", "colors theme light accent black karanlik siyah acik tema vurgu gece modu"),
    place("Themes", "Temalar", '\u{E771}', "ms-settings:themes", "desktop icons masaustu simgeleri tema"),
    place("Lock screen", "Kilit ekranı", '\u{EE3F}', "ms-settings:lockscreen", "screensaver picture"),
    place("Taskbar", "Görev çubuğu", '\u{E90E}', "ms-settings:taskbar", "icons align hide simge gizle ortala"),
    place("Start menu", "Başlat menüsü", '\u{E8A9}', "ms-settings:personalization-start", "pinned sabit"),
    place("Fonts", "Yazı tipleri", '\u{E8D2}', "ms-settings:fonts", "typeface font yazi"),
    place("Text size", "Metin boyutu", '\u{E8E9}', "ms-settings:easeofaccess-display", "bigger letters font yazi buyut buyuk"),
    // apps
    place("Installed apps", "Yüklü uygulamalar", '\u{ED35}', "ms-settings:appsfeatures", "uninstall remove programs delete program kaldir sil ekle"),
    place("Default apps", "Varsayılan uygulamalar", '\u{E7AC}', "ms-settings:defaultapps", "browser open with tarayici birlikte ac"),
    place("Startup apps", "Başlangıç uygulamaları", '\u{E7B5}', "ms-settings:startupapps", "autostart boot login acilis otomatik baslayan"),
    place("Optional features", "İsteğe bağlı özellikler", '\u{E710}', "ms-settings:optionalfeatures", "add"),
    place("Turn Windows features on or off", "Windows özelliklerini aç veya kapat", '\u{E950}', "optionalfeatures.exe", "wsl hyper-v net framework sandbox"),
    // person
    place("Your account", "Hesabın", '\u{E77B}', "ms-settings:yourinfo", "accounts profile picture microsoft hesap hesaplar profil resmi"),
    place("Sign-in options", "Oturum açma seçenekleri", '\u{E8D7}', "ms-settings:signinoptions", "password pin login hello fingerprint face sifre parola giris parmak izi yuz"),
    place("Other users", "Diğer kullanıcılar", '\u{E7EE}', "ms-settings:otherusers", "family add person aile kisi ekle kullanici"),
    place("Email and accounts", "E-posta ve hesaplar", '\u{E715}', "ms-settings:emailandaccounts", "mail eposta"),
    place("Windows Backup", "Windows Yedekleme", '\u{E753}', "ms-settings:backup", "sync onedrive esitle yedek"),
    place("Date and time", "Tarih ve saat", '\u{EC92}', "ms-settings:dateandtime", "clock zone hour saat dilimi"),
    place("Language and region", "Dil ve bölge", '\u{E775}', "ms-settings:regionlanguage", "keyboard layout country turkish english klavye duzeni ulke turkce ingilizce q f"),
    place("Speech", "Konuşma", '\u{EFA9}', "ms-settings:speech", "voice recognition ses tanima"),
    // games and help
    place("Game Mode", "Oyun Modu", '\u{E7FC}', "ms-settings:gaming-gamemode", "gaming performance"),
    place("Game Bar", "Oyun çubuğu", '\u{E7FC}', "ms-settings:gaming-gamebar", "xbox"),
    place("Captures", "Yakalamalar", '\u{E7C8}', "ms-settings:gaming-gamedvr", "record screen video clip ekran kaydi kayit"),
    place("Accessibility", "Erişilebilirlik", '\u{E776}', "ms-settings:easeofaccess", "ease of access"),
    place("Magnifier", "Büyüteç", '\u{E8A3}', "ms-settings:easeofaccess-magnifier", "zoom yakinlastir"),
    place("Narrator", "Ekran okuyucusu", '\u{ED4D}', "ms-settings:easeofaccess-narrator", "screen reader"),
    place("Contrast themes", "Karşıtlık temaları", '\u{E793}', "ms-settings:easeofaccess-highcontrast", "high kontrast"),
    place("Visual effects", "Görsel efektler", '\u{E7B3}', "ms-settings:easeofaccess-visualeffects", "animation transparency animasyon saydamlik"),
    // privacy
    place("Privacy and security", "Gizlilik ve güvenlik", '\u{EA18}', "ms-settings:privacy", "permissions izinler"),
    place("Windows Security", "Windows Güvenliği", '\u{E83D}', "windowsdefender:", "antivirus defender virus scan guvenlik tara koruma"),
    place("Firewall", "Güvenlik duvarı", '\u{EA18}', "firewall.cpl", "defender port"),
    place("Location permission", "Konum izni", '\u{E81D}', "ms-settings:privacy-location", "gps privacy gizlilik"),
    place("Microphone permission", "Mikrofon izni", '\u{E720}', "ms-settings:privacy-microphone", "mic privacy gizlilik"),
    place("Camera permission", "Kamera izni", '\u{E722}', "ms-settings:privacy-webcam", "webcam privacy gizlilik"),
    place("Find my device", "Cihazımı bul", '\u{E707}', "ms-settings:findmydevice", "lost laptop kayip"),
    // tools
    place("Task Manager", "Görev Yöneticisi", '\u{E9D9}', "taskmgr.exe", "processes cpu ram kill islem kapat"),
    place("Control Panel", "Denetim Masası", '\u{E912}', "control.exe", "classic klasik kontrol paneli"),
    place("Device Manager", "Aygıt Yöneticisi", '\u{E977}', "devmgmt.msc", "driver drivers surucu cihaz yoneticisi"),
    place("Disk Management", "Disk Yönetimi", '\u{EDA2}', "diskmgmt.msc", "partition bolum"),
    place("Disk Cleanup", "Disk Temizleme", '\u{EA99}', "cleanmgr.exe", "temp junk gecici cop"),
    place("Services", "Hizmetler", '\u{E9F5}', "services.msc", "servisler"),
    place("Event Viewer", "Olay Görüntüleyicisi", '\u{E9F9}', "eventvwr.msc", "log errors hata kayit"),
    place("Task Scheduler", "Görev Zamanlayıcı", '\u{E916}', "taskschd.msc", "planla"),
    place("Resource Monitor", "Kaynak İzleyicisi", '\u{E9D2}', "resmon.exe", "performance performans"),
    place("System information", "Sistem bilgisi", '\u{E946}', "msinfo32.exe", "specs ozellik"),
    place("System configuration", "Sistem yapılandırması", '\u{E90F}', "msconfig.exe", "boot safe mode guvenli mod"),
    place("Environment variables", "Ortam değişkenleri", '\u{E943}', "rundll32.exe sysdm.cpl,EditEnvironmentVariables", "path env degisken"),
    place("Registry Editor", "Kayıt Defteri Düzenleyicisi", '\u{E74C}', "regedit.exe", ""),
    place("Command Prompt", "Komut İstemi", '\u{E756}', "cmd.exe", "cmd terminal console konsol"),
    place("PowerShell", "PowerShell", '\u{E756}', "powershell.exe", "terminal console konsol"),
    place("File Explorer", "Dosya Gezgini", '\u{EC50}', "explorer.exe", "files folder dosyalar klasor bilgisayarim"),
    place("Recycle Bin", "Geri Dönüşüm Kutusu", '\u{E74D}', "shell:RecycleBinFolder", "trash deleted cop silinen"),
    place("Startup folder", "Başlangıç klasörü", '\u{E8B7}', "shell:startup", "autostart"),
    place("Calculator", "Hesap Makinesi", '\u{E8EF}', "calc.exe", "math"),
    place("Notepad", "Not Defteri", '\u{E70B}', "notepad.exe", "text metin"),
    place("Paint", "Paint", '\u{E790}', "mspaint.exe", "draw resim ciz boya"),
    place("Take a screenshot", "Ekran görüntüsü al", '\u{E7A8}', "ms-screenclip:", "snipping tool snip capture alinti araci ekran resmi ss"),
    place("Character Map", "Karakter Eşlem", '\u{E8C1}', "charmap.exe", "symbols letters sembol harf"),
    // the computer itself
    place("Shut down", "Kapat", '\u{E7E8}', "power:off", "turn off bilgisayari kapat"),
    place("Restart", "Yeniden başlat", '\u{E72C}', "power:restart", "reboot bilgisayari"),
    place("Sleep", "Uyku", '\u{E708}', "power:sleep", "uyut bilgisayari"),
    place("Lock", "Kilitle", '\u{E72E}', "power:lock", "bilgisayari kilit"),
];

/// Words that say nothing about which page is meant: "sound settings", "ses ayarlarını aç".
fn empty(word: &str) -> bool {
    word.starts_with("ayar") || word.starts_with("setting") || ["windows", "ac", "open", "change", "degistir", "the", "my", "to", "ve", "and", "nasil", "nerede", "how"].contains(&word)
}

/// From 0 to 120, like `search::score`. What is asked is folded already.
pub fn fits(place: &Place, asked: &str) -> u32 {
    let (en, tr) = (fold(place.en), fold(place.tr));
    if asked == en || asked == tr {
        return 120;
    }
    if asked.chars().count() > 3 && (en.starts_with(asked) || tr.starts_with(asked)) {
        return 104;
    }
    let split = |text: &str| -> Vec<String> { text.split(|letter: char| !letter.is_alphanumeric()).filter(|word| !word.is_empty()).map(String::from).collect() };
    let all = split(asked);
    let mut wanted: Vec<&String> = all.iter().filter(|word| !empty(word)).collect();
    let plain = wanted.len() == all.len();
    if wanted.is_empty() {
        wanted = all.iter().collect();
    }
    if wanted.is_empty() {
        return 0;
    }
    let (en, tr) = (split(&en), split(&tr));
    // "wi-fi" is asked for as "wifi" and as "wi fi" too.
    let whole = wanted.iter().map(|word| word.as_str()).collect::<String>();
    if whole == en.concat() || whole == tr.concat() {
        return 116;
    }
    let mut sum = 0;
    for word in &wanted {
        let of = |known: &str| {
            let (long, short) = (word.chars().count(), known.chars().count());
            match () {
                _ if known == word.as_str() => 96,
                _ if known.starts_with(word.as_str()) => if long > 1 { 90 } else { 30 },
                // Turkish hangs its endings on the word: "ekranı", "farenin".
                _ if short > 2 && word.starts_with(known) && long - short < 5 => 82,
                _ if long > 3 && near(known, word) => 64,
                _ => 0,
            }
        };
        let title = en.iter().chain(&tr).map(|known| of(known)).max().unwrap_or(0);
        let first = [&en, &tr].iter().filter_map(|name| name.first()).map(|known| of(known)).max().unwrap_or(0);
        let other = place.words.split(' ').map(of).max().unwrap_or(0u32);
        let best = (if first > 0 { first + 6 } else { 0 }).max(title.saturating_sub(10)).max(other.saturating_sub(14));
        if best < 30 {
            return 0;
        }
        sum += best;
    }
    // Whoever writes "settings" as well wants a page and not an app.
    (sum / wanted.len() as u32 + if plain { 0 } else { 8 }).min(118)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first(asked: &str) -> &'static str {
        let asked = fold(asked);
        let mut all: Vec<_> = PLACES.iter().map(|place| (fits(place, &asked), place)).filter(|(fits, _)| *fits >= 40).collect();
        all.sort_by_key(|(fits, _)| std::cmp::Reverse(*fits));
        all.first().map_or("-", |(_, place)| place.en)
    }

    #[test]
    fn people_find_them() {
        for (asked, wanted) in [
            ("sound settings", "Sound"), ("sound", "Sound"), ("soun", "Sound"), ("ses", "Sound"), ("ses ayarları", "Sound"), ("SES AYARLARI", "Sound"), ("ses ayarlarını aç", "Sound"), ("volume", "Volume mixer"), ("hoparlör", "Sound"), ("kulaklık", "Sound"),
            ("display settings", "Display"), ("ekran", "Display"), ("ekranı", "Display"), ("ekran ayarları", "Display"), ("çözünürlük", "Display"), ("parlaklık", "Brightness"), ("yenileme hızı", "Advanced display, refresh rate"),
            ("wifi", "Wi-Fi"), ("wi-fi", "Wi-Fi"), ("kablosuz", "Wi-Fi"), ("bluetooth", "Bluetooth"), ("bluethooth", "Bluetooth"), ("bluetoth", "Bluetooth"), ("internet", "Network and internet"),
            ("mouse", "Mouse"), ("fare", "Mouse"), ("fare ayarları", "Mouse"), ("klavye", "Keyboard"), ("yazıcı", "Printers and scanners"), ("mikrofon", "Microphone permission"),
            ("güncelleme", "Windows Update"), ("windows update", "Windows Update"), ("windows güncelleme", "Windows Update"), ("update", "Windows Update"),
            ("ayarlar", "Windows settings"), ("settings", "Windows settings"), ("windows ayarları", "Windows settings"),
            ("program kaldır", "Installed apps"), ("uninstall", "Installed apps"), ("koyu mod", "Colours, dark mode"), ("dark mode", "Colours, dark mode"), ("duvar kağıdı", "Wallpaper"), ("arka plan", "Wallpaper"),
            ("şifre", "Sign-in options"), ("pil", "Power and battery"), ("battery", "Power and battery"), ("görev yöneticisi", "Task Manager"), ("task manager", "Task Manager"), ("gorev yoneticsi", "Task Manager"),
            ("denetim masası", "Control Panel"), ("aygıt yöneticisi", "Device Manager"), ("sürücü", "Device Manager"), ("hesap makinesi", "Calculator"), ("ekran görüntüsü", "Take a screenshot"), ("cmd", "Command Prompt"), ("chrome", "-"), ("spotify", "-"),
            ("kapat", "Shut down"), ("yeniden başlat", "Restart"), ("bildirim", "Notifications"), ("tarih", "Date and time"), ("saat", "Date and time"), ("depolama", "Storage"), ("başlangıç uygulamaları", "Startup apps"),
        ] {
            assert_eq!(first(asked), wanted, "{asked}");
        }
    }

    #[test]
    fn they_are_well_kept() {
        for place in PLACES {
            assert_eq!(fold(place.words), place.words, "{}", place.en);
            assert!(('\u{E700}'..='\u{F8FF}').contains(&place.sign) && !place.open.is_empty());
        }
    }
}
