# Security

*Türkçesi aşağıda.*

Kavra can show your screen to your phone and start jobs on your computer. So this page says what protects you, and what does not.

**What protects you**

- A new phone can only look at the numbers, press the music buttons and lock the computer. Jobs, the screen, files and text to the clipboard open when you allow them in Kavra's settings on the computer, and you can close them there at any time.
- A computer belongs to one Telegram account. The code that connects them works once, for 10 minutes. Messages from anybody else are dropped.
- The live screen has a new address each time that nobody can guess. The computer also checks Telegram's own signature, so knowing the address is not enough. The line is encrypted, and it closes by itself when nobody watches. It passes through Cloudflare, which could technically see it.
- Jobs from the phone ask before they run a command. The question shows the whole command, and one that is too long to show can only be refused. Kavra says above it when a command leaves the project, goes to the internet, changes the system or hides what it does, and asks a second time. One that looks at passwords or keys cannot be allowed from the phone. Commands that delete are stopped, and the project is copied first. What you have allowed for Claude Code at the computer once and for all does not count here: the phone is asked anyway.
- An update is installed only if it comes from Kavra's own page on GitHub and is exactly the file that is listed there.
- The password of a wireless network goes to Windows and nowhere else.
- A laptop sleeps when its lid closes, unless you choose otherwise under Jobs. When Kavra keeps it awake, it locks the screen as soon as the lid closes.
- On Windows, Kavra reads your notifications only if you allow it, and only while the panel of the bell is open. It does not keep them, write them down or send them to the phone. If you open that panel while the live screen is on, the phone sees it like everything else on the screen.
- On Windows, Kavra takes a small picture of an app's windows while you rest the mouse on it, or when you put one down from the bar. The pictures stay in the memory until Kavra or the window closes, and go nowhere. A window that does not want to be photographed stays empty. To show the hidden icons, Kavra hears what programs tell the Windows taskbar about them and passes it on unchanged. You can turn both off in the settings.
- Two computers with one mouse: both have to be connected by you, with a code that works once and for ten minutes. They talk to each other directly in your network, encrypted, with new keys for every talk. Nobody without the key can come in, listen or repeat something. Kavra passes your keys on to the other computer only while the mouse is there, and keeps none. What you copy goes along, except what a password manager marks as secret. Whoever sits at one of the two computers can use the other one, so lock both.
- When a chat has grown too big, Kavra can write short notes of it for a new one. It makes them on your computer, takes out the keys and passwords it recognises, and throws them away after a day. It cannot recognise every secret. The new chat reads them, so they go to your AI like everything else you write to it.
- The city in 3D is a page in your browser. Your houses and their names stand in the link behind the #, a part that browsers never send to a server. The page may not talk to anybody. The link that you copy there leaves the names out. Whoever has a link can see the city in it.

**What does not**

- Whoever holds the phone's unlocked Telegram has what you allowed the phone. Lock Telegram with a code, and turn on its two-step verification.
- The shared bot runs on a small server. Whoever controls that server or the bot's key could send messages to connected computers. That is why jobs and the screen start closed. You can also [run your own](relay/README.md).
- In a job from the phone, Claude Code may change files in the project without asking. A harmless command such as `npm test` can then run what it has changed. Look at the changed files if you did not expect that, and use Undo.
- Whoever takes over the GitHub account of this project could publish a bad update.
- These warnings and the stop for commands that delete are a safety net and no wall. Somebody who wants to can write a command that gets through, so read what you allow. On Windows, jobs do not run in a sandbox as they do on the Mac.
- Kavra is not signed with a paid certificate, so Windows and macOS warn when you open it for the first time.

**Found something?** Please open an [issue](https://github.com/ramazandetseli/kavra/issues/new) that only says that you did, without the details, and we find a private way to talk.

# Güvenlik

Kavra ekranını telefonuna gösterebilir ve bilgisayarında iş başlatabilir. Bu sayfa seni neyin koruduğunu ve neyin korumadığını anlatır.

**Seni koruyanlar**

- Yeni bağlanan telefon sadece sayılara bakabilir, müzik düğmelerine basabilir ve bilgisayarı kilitleyebilir. İşler, ekran, dosyalar ve panoya yazı, bilgisayarda Kavra'nın ayarlarından izin verince açılır. İstediğin an oradan kapatırsın.
- Bilgisayar tek bir Telegram hesabına bağlıdır. Bağlama kodu bir kez ve 10 dakika çalışır. Başkasından gelen mesaj yok sayılır.
- Canlı ekranın adresi her seferinde yenidir ve tahmin edilemez. Bilgisayar ayrıca Telegram'ın imzasına bakar, yani adresi bilmek yetmez. Bağlantı şifrelidir, izleyen olmayınca kendiliğinden kapanır. Cloudflare üzerinden geçer, onlar teknik olarak görebilir.
- Telefondan verilen iş, komut çalıştırmadan önce sorar. Soruda komutun tamamı görünür. Sığmayacak kadar uzun olana izin verilemez, sadece reddedilir. Komut projenin dışına çıkıyorsa, internete bağlanıyorsa, sistemi değiştiriyorsa ya da ne yaptığını gizliyorsa Kavra bunu üstüne yazar ve ikinci kez sorar. Şifrelere ya da anahtarlara bakan komuta telefondan izin verilemez. Silen komutlar durdurulur ve projenin önce kopyası alınır. Bilgisayarda Claude Code'a verdiğin kalıcı izinler burada geçmez, telefona yine sorulur.
- Güncelleme, sadece Kavra'nın kendi GitHub sayfasından geliyorsa ve oradaki dosyanın birebir aynısıysa kurulur.
- Wi-Fi şifresi Windows'a gider, başka yere gitmez.
- Laptop, kapağı kapanınca uyur. İşler bölümünden başka türlü seçersen Kavra onu uyanık tutar ama kapak kapanır kapanmaz ekranı kilitler.
- Windows'ta Kavra bildirimlerini sadece izin verirsen ve sadece zilin paneli açıkken okur. Saklamaz, bir yere yazmaz, telefona göndermez. Canlı ekran açıkken o paneli açarsan telefon ekrandaki her şey gibi onu da görür.
- Windows'ta Kavra, fareyi bir uygulamanın üstünde tutunca ya da pencereyi bardan küçültünce o uygulamanın pencerelerinin küçük bir görüntüsünü alır. Görüntüler Kavra ya da pencere kapanana kadar bellekte kalır, hiçbir yere gitmez. Görüntüsünün alınmasını istemeyen pencere boş kalır. Gizli simgeleri göstermek için programların Windows çubuğuna simgeleri hakkında söylediklerini duyar ve aynen iletir. İkisini de ayarlardan kapatabilirsin.
- Tek fareyle iki bilgisayar: ikisini sen bağlarsın, bir kez ve on dakika çalışan bir kodla. Kendi ağında doğrudan ve şifreli konuşurlar, her bağlantıda anahtarlar yenilenir. Anahtarı olmayan giremez, dinleyemez, bir şeyi tekrar edemez. Kavra bastığın tuşları sadece fare oradayken öbür bilgisayara iletir, saklamaz. Kopyaladığın da gider, şifre yöneticisinin gizli işaretlediği hariç. İki bilgisayardan birinin başına oturan öbürünü de kullanabilir, o yüzden ikisini de kilitle.
- Sohbet çok şişince Kavra yenisi için kısa bir özet yazabilir. Özeti bilgisayarında hazırlar, tanıdığı anahtar ve şifreleri çıkarır, bir gün sonra siler. Her gizli bilgiyi tanıyamaz. Yeni sohbet özeti okur, yani yapay zekana yazdığın her şey gibi o da ona gider.
- 3D şehir, tarayıcında açılan bir sayfadır. Evlerin ve adları linkte # işaretinden sonra durur, tarayıcılar o kısmı hiçbir sunucuya göndermez. Sayfa kimseyle konuşamaz. Oradan kopyaladığın linkte adlar yoktur. Link kimdeyse o şehri görebilir.

**Korumayanlar**

- Telefonunda açık duran Telegram'ı eline alan kişi, telefona verdiğin izinleri de almış olur. Telegram'a kod koy ve iki adımlı doğrulamayı aç.
- Ortak bot küçük bir sunucuda çalışır. O sunucuyu ya da botun anahtarını ele geçiren biri, bağlı bilgisayarlara mesaj gönderebilir. İşler ve ekran bu yüzden kapalı başlar. İstersen [kendi botunu](relay/README.md) da kurabilirsin.
- Telefondan verilen işte Claude Code, projedeki dosyaları sormadan değiştirebilir. Zararsız görünen `npm test` gibi bir komut da değiştirdiği şeyi çalıştırabilir. Beklemediğin bir değişiklik görürsen Geri al'ı kullan.
- Bu projenin GitHub hesabını ele geçiren biri kötü bir güncelleme yayınlayabilir.
- Bu uyarılar ve silen komutları durdurmak bir emniyet ağıdır, duvar değildir. Uğraşan biri bunu aşan bir komut yazabilir, o yüzden izin verdiğini oku. Windows'ta işler, Mac'teki gibi korumalı alanda çalışmaz.
- Kavra ücretli bir sertifikayla imzalı değil. Bu yüzden Windows ve macOS ilk açılışta uyarır.

**Bir açık mı buldun?** Ayrıntıya girmeden, sadece bir açık bulduğunu söyleyen bir [issue](https://github.com/ramazandetseli/kavra/issues/new) aç. Gerisini özelden konuşuruz.
