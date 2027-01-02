let settings = {}, version = "", tab = "features", found = null
let pending = null
let draft = { bug: false, text: "", contact: "", log: false, sent: "" }
let pair = null, typed = { code: "", address: "" }, misfit = false
let claude = false, phone = null, code = null, trouble = "", desk = null, doctor = null, span = "week"
const job = { text: "", path: "" }
function save(change) {
  Object.assign(settings, change)
  if (pending) return Object.assign(pending, change)
  pending = { ...change }
  setTimeout(() => { invoke("save", { change: pending }); pending = null }, 30)
}
const tabs = { features: L("Features", "Özellikler"), look: L("Appearance", "Görünüm"), act: L("Behaviour", "Davranış"), apps: L("Apps", "Uygulamalar"), search: L("Search", "Arama"), jobs: L("Jobs", "İşler"), doctor: L("Token doctor", "Token Doktoru"), phone: L("Phone", "Telefon"), across: L("Two computers", "İki bilgisayar"), word: L("Write to us", "Bize yaz"), kavra: "Kavra" }

const row = (title, control, note) => make("div", { class: "row" }, make("strong", {}, title), control, note && make("small", {}, note))
function slide(title, name, low, high, step, show, note) {
  const out = make("output", {}, show(settings[name]))
  const input = make("input", { type: "range", min: low, max: high, step, value: settings[name], "aria-label": title })
  const paint = () => input.style.setProperty("--at", (input.value - low) / (high - low) * 100 + "%")
  input.oninput = () => { paint(); out.textContent = show(+input.value); save({ [name]: +input.value }) }
  paint(); return row(title, make("div", { class: "slide" }, input, out), note)
}
function flip(title, name, note) {
  const input = make("input", { type: "checkbox", "aria-label": title }); input.checked = settings[name]
  input.onchange = () => save({ [name]: input.checked }); return row(title, input, note)
}
function pick(title, name, options, note) {
  const box = make("div", { class: "pick" }, ...Object.entries(options).map(([value, text]) => make("button", { "aria-pressed": settings[name] === value, onclick: () => { save({ [name]: value }); render() } }, text)))
  return row(title, box, note)
}

// What only the Kavra bar has.
const bar = () => [
    pick(L("Hide the bar", "Barı gizle"), "hide", { never: L("Never", "Hiç"), covered: L("Under windows", "Pencere altında"), always: L("Always", "Her zaman") }, L("A hidden bar comes back when the mouse touches the bottom of the screen. If it never hides, windows leave room for it.", "Gizli bar, fareyi ekranın en altına değdirince gelir. Hiç gizlenmezse pencereler ona yer bırakır.")),
    flip(L("Start button", "Başlat düğmesi"), "start"), flip(L("Clock", "Saat"), "clock", L("A click opens the calendar.", "Tıklayınca takvim açılır.")), flip(L("Bell", "Zil"), "bell", L("A click opens the notifications, and below them Bluetooth, airplane mode, focus and more.", "Tıklayınca bildirimler, altında da Bluetooth, uçak modu, odak ve diğerleri açılır.")), flip(L("Notifications in Kavra's panel", "Bildirimler Kavra'nın panelinde"), "notices", L("Kavra reads them only while the panel of the bell is open. It does not keep them and sends them nowhere.", "Kavra onları sadece zilin paneli açıkken okur. Saklamaz, hiçbir yere göndermez.")), flip(L("Pictures of the windows", "Pencere önizlemesi"), "glance", L("Rest the mouse on an app and its windows appear above it. A click brings one up, the cross closes it. The pictures stay in the memory of this computer.", "Fareyi bir uygulamanın üstünde tut, pencereleri üstünde küçük görünür. Tıklayınca öne gelir, çarpı kapatır. Görüntüler bilgisayarının belleğinden çıkmaz.")),
    flip(L("Put windows aside", "Pencereleri kenara koy"), "nook", L("Win+Alt+H takes the window in front out of sight, also out of Alt+Tab. It goes on working. A sign on the bar brings it back, and so does Win+Alt+Shift+H.", "Win+Alt+H öndeki pencereyi ortadan kaldırır, Alt+Tab'da da görünmez. Program çalışmaya devam eder. Bardaki işaret ya da Win+Alt+Shift+H geri getirir.")),
    flip(L("Hidden icons", "Gizli simgeler"), "hidden", L("The programs that Windows keeps behind its small arrow, such as Steam or Discord. Right-click one for its own menu.", "Windows'un küçük okunun arkasında tuttuğu programlar, mesela Steam ya da Discord. Kendi menüsü için sağ tıkla.")),
    flip(L("Language of the keyboard", "Klavye dili"), "tongue", L("Only there if you have more than one. A click changes it.", "Birden çok klavye dilin varsa görünür. Tıklayınca değişir.")),
    flip(L("Network, sound and battery", "İnternet, ses ve pil"), "tray", L("A click opens Kavra's own panel for the sound or the Wi-Fi. The battery is only there on a laptop.", "Tıklayınca Kavra'nın ses ya da Wi-Fi paneli açılır. Pil sadece laptopta görünür.")), flip(L("Line that shows the desktop", "Masaüstünü gösteren çizgi"), "desk", L("At the right end of the bar. A second click brings the windows back.", "Barın en sağında. İkinci tıklama pencereleri geri getirir.")), flip(L("Names above the icons", "İkonların üstünde ad"), "names"),
]

function door() {
  const input = make("input", { type: "checkbox", "aria-label": L("Answer Claude Code from the island", "Claude Code'a adadan cevap ver") }), note = make("small", {}, L("When it asks for permission or has a question, the answer is one click away. The terminal still asks too. This adds one line to Claude Code's settings, and turning it off takes it out.", "İzin isteyince ya da soru sorunca cevabı adadan verirsin. Terminal de sormaya devam eder. Claude Code'un ayarına bir satır ekler, kapatınca o satırı siler."))
  input.checked = settings.door
  input.onchange = async () => { if (!await invoke("door", { on: input.checked })) { input.checked = !input.checked; note.textContent = L("Claude Code's settings file could not be changed. Is it broken or open elsewhere?", "Claude Code'un ayar dosyası değiştirilemedi. Bozuk ya da başka yerde açık olabilir mi?") } else settings.door = input.checked }
  return make("div", { class: "row" }, make("strong", {}, L("Answer Claude Code from the island", "Claude Code'a adadan cevap ver")), input, note)
}
// The list of prices, with a symbol from finance.yahoo.com for each.
let assets = null
function prices() {
  const box = make("div", { class: "assets" }), keep = () => invoke("save_assets", { list: assets.filter(asset => asset.symbol.trim()) })
  const show = () => box.replaceChildren(...(assets ?? []).map(asset => {
    const field = (name, hint) => { const input = make("input", { type: "text", value: asset[name], placeholder: hint, "aria-label": hint, spellcheck: "false" }); input.onchange = () => { asset[name] = input.value.trim(); keep() }; return input }
    return make("div", {}, field("name", L("Name", "Ad")), field("symbol", L("Symbol, such as THYAO.IS", "Kod, mesela THYAO.IS")), make("button", { class: "soft", onclick: () => { assets = assets.filter(one => one !== asset); keep(); show() } }, L("Remove", "Çıkar")))
  }), assets?.length < 8 ? make("button", { class: "soft", onclick: () => { assets.push({ name: "", symbol: "" }); show(); box.querySelectorAll("div:last-of-type input")[0]?.focus() } }, L("Add a price", "Fiyat ekle")) : "")
  if (assets) show(); else invoke("assets").then(all => { assets = all; show() })
  return make("details", { class: "row" }, make("summary", {}, L("Change the list", "Listeyi değiştir")), box)
}
// The page is made anew in the other language, and stays where it was.
const tongue = () => row(L("Language", "Dil"), make("div", { class: "pick" }, ...Object.entries({ auto: L("As in Windows", "Windows gibi"), en: "English", tr: "Türkçe" }).map(([value, text]) => make("button", { "aria-pressed": settings.language === value, onclick: async () => {
  const other = await invoke("tongue", { language: value }); location.search = `?lang=${other ? "tr" : "en"}&tab=${tab}`
} }, text))), L("Only for this computer. In Telegram, /language changes the bot's.", "Sadece bu bilgisayar için. Telegram'da botun dilini /dil ile değiştirirsin."))
const link = (title, text, act, note) => row(title, make("button", { class: "soft", onclick: act }, text), note)

const pages = {
  features: () => [make("h1", {}, tabs.features), make("p", {}, L("Turn on what you want and off what you do not. The same switches are on the island: right-click it.", "İstediğini aç, istemediğini kapat. Aynı düğmeler adada da var: üstüne sağ tıkla.")),
    tongue(),
    link(L("My city", "Şehrim"), L("Open", "Aç"), () => invoke("town_open"), L("Every project you work on with Claude Code or Codex becomes a house. It grows with the jobs you finish. You choose how it looks.", "Claude Code ya da Codex ile çalıştığın her proje bir ev olur. İş bitirdikçe büyür. Nasıl görüneceğini sen seçersin.")),
    claude && door(),
    flip(L("Show what is left of my limits", "Kalan limitlerimi göster"), "limits", L("Kavra never asks you to sign in. If Claude Code or Codex is already signed in on this computer, what is left of the limit stands beside your tokens. Kavra asks that tool itself. If not, you see your tokens.", "Kavra senden giriş yapmanı istemez. Claude Code ya da Codex bu bilgisayarda zaten açıksa, token'larının yanında limitinden kalan da yazar, Kavra bunu o aracın kendisine sorar. Değilse sadece token'larını görürsün.")),
    flip(L("Tell me when a chat grows big", "Sohbet şişince haber ver"), "grown", L("A chat carries everything in it along with each new message. From about 120 thousand tokens on, Kavra offers a new chat with short notes of the old one.", "Sohbet, içindeki her şeyi her yeni mesajda yeniden taşır. 120 bin token civarını geçince Kavra eskisinin kısa özetiyle yeni sohbet açmayı önerir.")),
    flip(L("Tell me when a job is done", "İş bitince haber ver"), "done", L("The island says which project is done.", "Hangi projenin bittiği adada yazar.")),
    flip(L("Picture of my week on Sunday night", "Pazar gecesi haftalık karnem gelsin"), "weekly", L("A week goes from Monday to Sunday. At 23:59 on Sunday the picture comes to Telegram. If your phone is not connected, a cloud waits above the island until you open it. If the computer is off then, it comes when you turn it on.", "Hafta pazartesiden pazara sayılır. Pazar 23.59'da karnen Telegram'a gelir. Telefonun bağlı değilse adanın üstünde bir bulut, sen açana kadar bekler. Bilgisayar o an kapalıysa açınca gelir.")),
    flip(L("Snow around New Year", "Yılbaşında kar yağsın"), "season", L("From 15 December to 3 January, now and then and when the mouse comes to the bar.", "15 Aralık ile 3 Ocak arasında, ara ara ve fare bara gelince.")),
    flip(L("Show music", "Müziği göster"), "music", L("While something plays, its picture stands on the bar with two buttons. A click on the picture opens the island.", "Bir şey çalarken kapağı iki düğmeyle barda durur. Kapağa tıklayınca ada açılır.")),
    flip(L("Tell me when a Bluetooth device comes or goes", "Bluetooth cihazı bağlanınca söyle"), "blue", L("The island says it for a moment.", "Adada kısa süre yazar.")),
    flip(L("Greet me when I come back", "Bilgisayara dönünce karşıla"), "greet", L("Once in the morning, at noon, in the evening and at night, when you start or unlock the computer. The island greets you. Open it and it says what you finished and goes on with your last project.", "Bilgisayarı açınca ya da kilidini kaldırınca sabah, öğle, akşam ve gece birer kez. Ada selam verir. Açınca ne bitirdiğini söyler, son projene devam ettirir.")),
    flip(L("Show prices", "Piyasayı göster"), "market", L("Exchange rates, gold and stocks from Yahoo Finance, while the island is open.", "Döviz, altın ve borsa, ada açıkken Yahoo Finance'ten gelir.")),
    prices(),
    tabs.phone && link(L("Phone", "Telefon"), phone?.connected ? L("Connected", "Bağlı") : L("Connect", "Bağla"), () => { tab = "phone"; render() }, L("News, limits and your week in Telegram.", "Haberler, limitler ve karnen Telegram'da.")),
    flip(L("Tell me about new versions", "Yeni sürüm çıkınca haber ver"), "updates"),
    flip(L("Open when Windows starts", "Windows açılınca başlat"), "autostart"),
    link(L("Tour", "Tur"), L("Show me around", "Tekrar göster"), () => save({ tour: 1, welcome: false }))],
  look() {
    const looks = { night: [L("Night", "Gece"), "#11141c"], day: [L("Day", "Gündüz"), "#f4f6fa"], dusk: [L("Dusk", "Alacakaranlık"), "linear-gradient(180deg,#1d2444,#4a3a55 70%,#a9694a)"], auto: [L("Follow Windows", "Windows gibi"), "linear-gradient(90deg,#11141c 50%,#f4f6fa 50%)"], custom: [L("Your colour", "Kendi rengin"), settings.tint] }
    const picker = make("input", { type: "color", value: settings.tint, "aria-label": L("Your colour", "Kendi rengin") }); picker.oninput = () => save({ tint: picker.value, look: "custom" }); picker.onchange = render
    if (!settings.taskbar) return [make("h1", {}, tabs.look), make("p", {}, L("These belong to the Kavra bar. Your Windows taskbar looks as Windows draws it.", "Bunlar Kavra barı için. Windows çubuğunu Windows nasıl çiziyorsa öyle durur.")),
      row(L("Kavra bar", "Kavra barı"), make("button", { class: "soft", onclick: () => { save({ taskbar: true, welcome: false }); render() } }, L("Use it", "Kullan")))]
    return [make("h1", {}, tabs.look), make("p", {}, L("Every change shows on the bar at once.", "Her değişiklik anında barda görünür.")),
      make("div", { class: "row" }, make("strong", {}, L("Colour", "Renk")), settings.look === "custom" ? picker : null,
        make("div", { class: "looks" }, ...Object.entries(looks).map(([key, [name, back]]) => { const node = make("button", { "aria-pressed": settings.look === key, onclick: () => { save({ look: key }); render() } }, make("i"), name); node.style.setProperty("--back", back); return node }))),
      slide(L("Icon size", "İkon boyu"), "icon", 24, 64, 1, value => value + " px"),
      slide(L("Growth under the mouse", "Üstüne gelince büyüme"), "grow", 1, 2.4, .05, value => value === 1 ? L("off", "kapalı") : "×" + value.toFixed(2).replace(".", L(".", ","))),
      slide(L("Space between icons", "İkon arası boşluk"), "gap", 2, 20, 1, value => value + " px"),
      slide(L("Corners", "Köşe yuvarlaklığı"), "round", 0, 36, 1, value => value + " px"),
      slide(L("Solidity", "Doluluk"), "solid", .15, 1, .01, value => percent(Math.round(value * 100)), L("Lower lets more of the wallpaper through.", "Düşürdükçe arkadaki duvar kağıdı daha çok görünür."))]
  },
  act: () => [make("h1", {}, tabs.act), make("p", {}, L("How Kavra stands at the bottom of your screen.", "Kavra ekranın altında nasıl dursun.")),
    row(L("Mode", "Mod"), make("div", { class: "pick" }, ...[[false, L("Windows taskbar", "Windows çubuğu")], [true, L("Kavra bar", "Kavra barı")]].map(([value, text]) => make("button", { "aria-pressed": settings.taskbar === value, onclick: () => { save({ taskbar: value, welcome: false }); render() } }, text))),
      settings.taskbar ? L("Kavra is your only bar. The Windows taskbar comes back when you close Kavra.", "Tek barın Kavra. Kapatınca Windows çubuğu geri gelir.") : L("Your taskbar stays as it is, and Kavra is a small island beside the clock.", "Çubuğun olduğu gibi kalır, Kavra saatin yanında küçük bir ada olur.")),
    ...(settings.taskbar ? bar() : [])],
  apps() {
    const list = make("div"), search = make("input", { type: "search", placeholder: L("Search your apps", "Uygulamalarında ara") })
    const show = () => {
      const word = search.value.toLocaleLowerCase()
      const rows = (found ?? []).filter(app => app.name.toLocaleLowerCase().includes(word)).sort((a, b) => b.pinned - a.pinned || a.name.localeCompare(b.name)).slice(0, 60)
      list.replaceChildren(...(found ? rows.length ? rows.map(app => {
        const icon = app.icon ? make("img", { src: app.icon, alt: "" }) : make("u", {}, app.name.slice(0, 1).toUpperCase())
        if (!app.icon && !app.asked) { app.asked = true; invoke("icon", { key: app.key }).then(url => { if (url) { app.icon = url; icon.replaceWith(make("img", { src: url, alt: "" })) } }) }
        return make("div", { class: "app" }, icon, make("b", {}, app.name), make("button", { class: "soft", onclick: async () => { app.pinned = !app.pinned; await invoke("pin", { key: app.key, on: app.pinned, name: app.name }); show() } }, app.pinned ? L("Remove", "Çıkar") : L("Add", "Ekle")))
      }) : [make("p", {}, L("No app has this name.", "Bu adda uygulama yok."))] : [make("p", {}, L("Looking for your apps…", "Uygulamaların aranıyor…"))]))
    }
    search.oninput = show; if (!found) invoke("all_apps").then(all => { found = all; show() }); show()
    return [make("h1", {}, tabs.apps), make("p", {}, L("Pick what stays on the bar. To change the order, drag the icons on the bar.", "Barda hangileri dursun, seç. Sırayı değiştirmek için barda sürükle.")), search, list]
  },
  search: () => [make("h1", {}, tabs.search), make("p", {}, L("Kavra's own Start. Type a few letters and press Enter: an app, a project, a file, a Windows setting, a sum or a web search.", "Kavra'nın kendi Başlat'ı. Birkaç harf yaz, Enter'a bas: uygulama, proje, dosya, Windows ayarı, hesap ya da internet araması.")),
    flip(L("Use Kavra's search", "Kavra'nın aramasını kullan"), "launcher", L("The start button on the Kavra bar opens it. Turned off, the button opens the Windows menu.", "Kavra barındaki başlat düğmesi bunu açar. Kapatırsan düğme Windows'un menüsünü açar.")),
    flip(L("The Windows key opens it too", "Windows tuşu da bunu açsın"), "winkey", L("With the Kavra bar, the key alone or with S opens this search instead of the one of Windows. Other shortcuts, such as Windows and D, stay as they are.", "Kavra barı açıkken tuş tek başına ya da S ile Windows'un araması yerine bunu açar. Windows ve D gibi öbür kısayollar aynı kalır.")),
    pick(L("Search the web with", "İnternette ara"), "engine", { google: "Google", duck: "DuckDuckGo", yandex: "Yandex", bing: "Bing" }),
    flip(L("Find my projects", "Projelerimi bul"), "find_projects", L("The folders you last used with an AI tool.", "Yapay zeka araçlarıyla en son çalıştığın klasörler.")),
    flip(L("Find my files", "Dosyalarımı bul"), "find_files", L("By name, in Desktop, Documents and Downloads. The names stay in Kavra's memory and go nowhere.", "Masaüstü, Belgeler ve İndirilenler'de ada göre. İsimler Kavra'nın belleğinde kalır, hiçbir yere gitmez."))],
  jobs() {
    const button = (text, act, strong) => make("button", { class: strong ? "strong" : "soft", onclick: act }, text), time = at => new Date(at * 1000).toLocaleTimeString(L("en-US", "tr-TR"), { hour: "numeric", minute: "2-digit" })
    const head = [make("h1", {}, tabs.jobs), make("p", {}, L("Give Claude Code work that waits in line. When the limit is used up it waits, and goes on by itself when the limit renews.", "Claude Code'a sırada bekleyen işler ver. Limit dolunca bekler, yenilenince kendiliğinden devam eder."))]
    const lid = settings.lid !== undefined && desk?.battery ? [pick(L("With the lid closed", "Kapak kapalıyken"), "lid", { never: L("Sleep", "Uyusun"), jobs: L("Awake for jobs", "İş varsa uyanık"), always: L("Always reachable", "Hep ulaşılabilir") }), make("p", {}, L("A sleeping laptop cannot be reached. So Kavra can keep it awake with the lid closed. It sets what Windows does then to nothing, puts your own choice back afterwards, and locks the screen when the lid closes.", "Uyuyan laptopa ulaşılamaz. O yüzden Kavra onu kapak kapalıyken uyanık tutabilir. Bunun için Windows'un kapak ayarını geçici olarak değiştirir, sonra senin seçimini geri koyar. Kapak kapanınca ekranı kilitler.")), make("p", {}, L("Always reachable costs the most battery. Below 30% it sleeps anyway, unless it is plugged in. Some new laptops may still sleep on the battery. Do not put it into a bag like this, it can get hot.", "Pili en çok \"Hep ulaşılabilir\" harcar. Prizde değilse %30'un altında yine uyur. Bazı yeni laptoplar pildeyken yine de uyuyabilir. Bu haldeyken çantaya koyma, ısınabilir."))] : []
    if (!desk) return head
    if (!desk.ready) return [...head, make("p", {}, L("Every command asks on your phone first, so connect it under Phone and switch on Jobs and the screen.", "Her komut önce telefonunda sorulur. O yüzden Telefon bölümünden telefonunu bağla, İş verme ve ekran'ı aç.")), make("div", { class: "row" }, button(tabs.phone, () => { tab = "phone"; render() }, true)), ...lid]
    if (!desk.claude) return [...head, make("p", {}, L("Install Claude Code on this computer first and sign in.", "Önce bu bilgisayara Claude Code'u kur ve giriş yap.")), ...lid]
    if (!desk.places.length) return [...head, make("p", {}, L("Use Claude Code once in a project, then it shows up here.", "Claude Code'u bir projede bir kez kullan, sonra burada görünür.")), ...lid]
    if (!desk.places.some(place => place.path === job.path)) job.path = desk.places[0].path
    const where = make("select", { class: "write", "aria-label": L("Project", "Proje") }, ...desk.places.map(place => make("option", { value: place.path }, place.name))); where.value = job.path; where.onchange = () => job.path = where.value
    const text = make("textarea", { class: "write", rows: 4, maxlength: 4000, placeholder: L("What should be done? For several jobs, start each line with a dash.", "Ne yapılsın? Birden çok iş için her satırı tireyle başlat."), "aria-label": L("The job", "İş") }); text.value = job.text
    const give = async later => { const wish = { path: job.path, text: job.text, later }; job.text = ""; await ask(wish) }
    const start = button(L("Put it in line", "Sıraya koy"), () => give(false), true), wait = desk.renews && button(L(`Start at ${time(desk.renews)}, when the limit renews`, `Limit yenilenince başlat, ${time(desk.renews)}`), () => give(true))
    const fit = () => { for (const one of [start, wait]) if (one) one.disabled = !job.text.trim() }; text.oninput = () => { job.text = text.value; fit() }; fit()
    const list = [...desk.running.map(one => row(one.name, null, one.doing || L("Working", "Çalışıyor"))), ...desk.waiting.map(one => row(one.name, button(L("Remove", "Çıkar"), () => ask({ remove: one.id })), one.text))]
    return [...head, where, text, make("div", { class: "row" }, start, wait || null),
      make("p", {}, L("Every command asks on your phone first. If you do not answer, the job waits and then gives up on that command.", "Her komut önce telefonunda sorulur. Cevap vermezsen iş bir süre bekler, sonra o komuttan vazgeçer.")),
      desk.waiting.length ? row(desk.paused ? L("The line is stopped", "Sıra durduruldu") : desk.hold ? L(`Goes on at ${time(desk.hold)}`, `Devam saati ${time(desk.hold)}`) : L("One after another", "Sırayla yapılıyor"), button(desk.paused ? L("Go on", "Devam et") : L("Stop the line", "Sırayı durdur"), () => ask({ go: desk.paused }))) : null,
      ...list, ...lid]
  },
  doctor() {
    const button = (text, act, strong) => make("button", { class: strong ? "strong" : "soft", onclick: act }, text)
    const told = number => turkish ? short(number).replace(" B", " bin") : short(number)
    const head = [make("h1", {}, tabs.doctor), make("p", {}, L("Where your Claude Code and Codex tokens go. Kavra works it out from the logs on this computer. That costs no tokens, and nothing leaves the computer.", "Claude Code ve Codex token'larının nereye gittiği. Kavra bunu bu bilgisayardaki kayıtlardan hesaplar. Token yemez, hiçbir şey dışarı çıkmaz."))]
    if (!doctor) return [...head, make("p", {}, L("Reading the logs…", "Kayıtlar okunuyor…"))]
    const pickSpan = make("div", { class: "pick" }, ...[["today", L("Today", "Bugün")], ["week", L("7 days", "7 gün")]].map(([value, text]) => make("button", { "aria-pressed": span === value, onclick: () => { span = value; render() } }, text)))
    const now = doctor[span], share = part => percent(Math.round(part * 100 / now.total)), many = L("tokens", "token"), chatName = one => one.title || one.name
    if (!now.total) return [...head, pickSpan, make("p", {}, L("No tokens counted here yet. Chats in the Claude app or in the browser leave no count on this computer.", "Burada henüz sayılmış token yok. Claude uygulamasındaki ya da tarayıcıdaki sohbetler bu bilgisayarda sayı bırakmaz."))]
    const causes = {
      again: [L("Chats loaded again", "Baştan yüklenen sohbetler"), L("After a break the AI has dropped the chat from its memory, and the next message loads all of it once more.", "Ara verince yapay zeka sohbeti belleğinden siler, sonraki mesaj hepsini baştan yükler.")],
      start: [L("Starting chats", "Sohbet açılışları"), L("Each chat begins by reading the rules, the tools and the MCP servers.", "Her sohbet kuralları, araçları ve MCP'leri okuyarak başlar.")],
      helpers: [L("Helpers", "Yardımcı ajanlar"), L("Smaller agents that the AI sends off for a part of the work.", "Yapay zekanın işin bir parçası için çalıştırdığı küçük ajanlar.")],
      output: [L("Answers and code", "Cevaplar ve kod"), L("What the AI wrote itself.", "Yapay zekanın kendi yazdıkları.")],
      input: [L("Files, results and your messages", "Dosyalar, çıktılar ve mesajların"), L("What was new for the AI to read.", "Yapay zekanın yeni okuduğu her şey.")],
    }
    const advice = {
      big: (name, size) => [L(`The chat in ${name} carries ${told(size)} tokens`, `${name} sohbeti ${told(size)} token taşıyor`), L("Every new message takes all of it along. Go on in a new chat with the notes, below.", "Her yeni mesaj hepsini beraberinde götürür. Aşağıdan özetle yeni sohbete geç.")],
      again: (_, size) => [L(`${percent(size)} went to loading old chats again`, `Token'larının ${percent(size)} kadarı eski sohbetleri baştan yüklemeye gitti`), L("After a long break, open a new chat rather than writing into the old one.", "Uzun bir aradan sonra eski sohbete yazma, yenisini aç.")],
      start: (_, size) => [L(`A chat begins with ${told(size)} tokens on average`, `Bir sohbet ortalama ${told(size)} token ile başlıyor`), L("Shorten a long CLAUDE.md and turn off MCP servers you do not use.", "Uzun CLAUDE.md dosyanı kısalt, kullanmadığın MCP'leri kapat.")],
      helpers: (_, size) => [L(`${percent(size)} went to helpers`, `Token'larının ${percent(size)} kadarı yardımcı ajanlara gitti`), L("For small jobs, ask the AI to work without helpers.", "Küçük işlerde yapay zekaya yardımcı kullanmamasını söyle.")],
      heavy: (name, size) => [L(`${name} alone was about ${told(size)} tokens to read`, `${name} tek başına yaklaşık ${told(size)} token okuttu`), L("Ask the AI to read only the part it needs.", "Yapay zekaya sadece gereken kısmı okumasını söyle.")],
    }
    const bar = ([name, size]) => make("div", { class: "cause" }, make("strong", {}, causes[name][0]), make("span", {}, `${share(size)}, ${told(size)}`), make("i", { style: `--part:${Math.max(size * 100 / now.total, 1)}%` }), make("small", {}, causes[name][1]))
    const list = (title, all) => all.length ? [make("h2", {}, title), ...all] : []
    const send = async wish => { await consult(wish) }
    return [...head, pickSpan, make("p", { class: "total" }, make("b", {}, told(now.total)), " " + many + L(`, ${now.answers} answers`, `, ${now.answers} cevap`)),
      ...list(L("What would help", "Ne yapmalı"), now.tips.length ? now.tips.map(([what, name, size]) => { const [title, text] = advice[what](name, size); return make("div", { class: "tip" }, make("strong", {}, title), make("small", {}, text)) }) : [make("p", {}, L("I see no waste worth a word.", "Söylemeye değer bir israf görmedim."))]),
      ...list(L("Where they went", "Nereye gitti"), now.causes.map(bar)),
      ...list(L("Biggest chats", "En çok yiyen sohbetler"), now.chats.map(one => make("div", { class: "row chat" }, make("strong", {}, chatName(one)), make("div", { class: "pair" }, one.tool === "Claude" && doctor.claude ? button(L("New chat with notes", "Özetle yeni sohbet"), () => send({ fresh: one.key })) : null, button(L("Copy notes", "Özeti kopyala"), () => send({ copy: one.key }))), make("small", {}, L(`${one.tool}, ${one.name}. ${told(one.tokens)} ${many}, carries ${told(one.context)} now`, `${one.tool}, ${one.name}. ${told(one.tokens)} ${many} yedi, şu an ${told(one.context)} taşıyor`))))),
      ...list(L("Projects", "Projeler"), now.projects.map(([name, size]) => row(name, make("span", {}, `${share(size)}, ${told(size)}`)))),
      ...list(L("Big files and results", "Büyük dosya ve çıktılar"), now.heavy.map(([name, size]) => row(name, make("span", {}, "≈ " + told(size))))),
      make("p", {}, L("The notes hold what you asked, the files that changed and the last answer. Kavra makes them itself and takes out keys and passwords it recognises. Look over them before you share them with anybody.", "Özette istediklerin, değişen dosyalar ve son cevap var. Kavra kendisi hazırlar, tanıdığı anahtar ve şifreleri çıkarır. Yine de birine göndermeden önce göz at."))]
  },
  phone() {
    const button = (text, act, strong) => make("button", { class: strong ? "strong" : "soft", onclick: act }, text)
    if (phone?.connected) {
      const input = make("input", { type: "checkbox", "aria-label": L("Jobs and the screen", "İş verme ve ekran") }); input.checked = phone.full
      input.onchange = async () => { await invoke("phone_allow", { on: input.checked }); look() }
      return [make("h1", {}, L("Your phone is connected", "Telefonun bağlı")), make("p", {}, L("Write to the bot in Telegram, or press its buttons. It only answers about your own computers.", "Telegram'da bota yaz ya da düğmelerine bas. Sana sadece kendi bilgisayarlarını anlatır.")),
        row(L("Person", "Bağlı kişi"), make("span", {}, phone.person)), row("Bot", button("@" + phone.bot, () => invoke("telegram", { link: "https://t.me/" + phone.bot }))),
        row(L("Jobs and the screen", "İş verme ve ekran"), input, L("Off, it gets news when a job is done, limits, your week, music and the lock. On, you can give Claude Code jobs and see the screen. Each command asks on the phone first. Whoever runs the shared bot could in theory do the same, so turn it on only if you trust them.", "Kapalıyken iş bitince haber alır, limitlere, karneye ve müziğe bakar, bilgisayarı kilitler. Açıkken Claude Code'a iş verebilir, ekranı görebilirsin. Her komut önce telefonda sorulur. Ortak botu işleten kişi de teoride aynısını yapabilir, güveniyorsan aç.")),
        row(L("Disconnect", "Bağlantıyı kaldır"), button(L("Disconnect", "Kaldır"), async () => { await invoke("phone_forget"); look() }))]
    }
    if (code) {
      const picture = document.createElementNS("http://www.w3.org/2000/svg", "svg"), dots = document.createElementNS("http://www.w3.org/2000/svg", "path")
      picture.setAttribute("viewBox", `-3 -3 ${code.size + 6} ${code.size + 6}`); picture.setAttribute("class", "code"); picture.setAttribute("role", "img"); picture.setAttribute("aria-label", L("The code for your phone", "Telefonun için kod")); dots.setAttribute("d", code.path); picture.append(dots)
      return [make("h1", {}, L("Scan this with your phone", "Bunu telefonunla okut")), make("p", {}, L("Point the camera at it, open Telegram and press Start. This page changes by itself when it worked. The code works for 10 minutes.", "Kamerayı koda tut, Telegram'ı aç, Başlat'a bas. Olunca bu sayfa kendiliğinden değişir. Kod 10 dakika geçerli.")),
        picture, make("div", { class: "row" }, button(L("Open Telegram on this computer", "Bu bilgisayarda Telegram'ı aç"), () => invoke("telegram", { link: code.link })), button(L("Cancel", "Vazgeç"), async () => { code = null; await invoke("phone_forget"); look() }))]
    }
    return [make("h1", {}, L("Take Kavra with you", "Kavra'yı telefonuna al")), make("p", {}, L("Kavra's Telegram bot tells you when a job is done and when a limit runs low.", "Kavra'nın Telegram botu iş bitince ve limit azalınca sana yazar.")),
      make("ol", {}, make("li", {}, L("Press Connect. A code comes.", "Bağla'ya bas, bir kod çıkar.")), make("li", {}, L("Scan it with your phone's camera.", "Telefonunun kamerasıyla okut.")), make("li", {}, L("Press Start in Telegram. That is all.", "Telegram'da Başlat'a bas. Bu kadar."))),
      make("div", { class: "row" }, button(L("Connect", "Bağla"), async event => {
        event.target.disabled = true; code = await invoke("phone_connect"); trouble = code ? "" : L("The bot's server did not answer. This network may block it.", "Botun sunucusu cevap vermedi. Bu ağ engelliyor olabilir."); render()
      }, true)), trouble && make("p", { class: "trouble" }, trouble),
      make("p", {}, L("The bot is shared, but everybody only reaches their own computer. Messages pass through a small server that does not keep them. Whoever runs it could in theory read them, so the screen stays closed until you open it.", "Bot ortak ama herkes yalnız kendi bilgisayarına ulaşır. Mesajlar, onları saklamayan küçük bir sunucudan geçer. Sunucuyu işleten kişi teoride okuyabilir, bu yüzden ekran sen açana kadar kapalı kalır."))].filter(Boolean)
  },
  across() {
    const button = (text, act, strong) => make("button", { class: strong ? "strong" : "soft", onclick: act }, text), head = [make("h1", {}, tabs.across)]
    const again = async (name, more) => { await invoke(name, more); await nearby(true) }
    const saved = pair?.saved, set = change => { Object.assign(saved, change); invoke("across_change", { change }); render() }
    const check = (title, name, note) => { const input = make("input", { type: "checkbox", "aria-label": title }); input.checked = saved[name]; input.onchange = () => set({ [name]: input.checked }); return row(title, input, note) }
    if (pair?.pair?.host) return [...head, make("p", {}, L("On the other computer open Kavra's settings, choose Two computers and type this code there. This page changes by itself when it worked. The code works for 10 minutes.", "Öbür bilgisayarda Kavra'nın ayarlarını aç, İki bilgisayar'a gir ve bu kodu orada yaz. Olunca bu sayfa kendiliğinden değişir. Kod 10 dakika geçerli.")),
      make("p", { class: "key", "aria-label": L("The code", "Kod") }, pair.pair.code), pair.pair.address && make("p", {}, L("If they do not find each other, this computer's address is ", "Birbirini bulamazlarsa bu bilgisayarın adresi: ") + pair.pair.address + "."),
      pair.trouble === "busy" && make("p", { class: "trouble" }, L("Another program uses the door that Kavra needs. Show the code on the other computer instead.", "Kavra'nın kullandığı kapı başka bir programda. Kodu öbür bilgisayarda göster.")),
      make("p", {}, L("If Windows asks whether Kavra may use the network, allow it for private networks.", "Windows, Kavra ağı kullansın mı diye sorarsa özel ağlar için izin ver.")), make("div", { class: "acts" }, button(L("Cancel", "Vazgeç"), () => again("across_stop")))].filter(Boolean)
    if (pair?.pair) return [...head, make("p", {}, L("Looking for the computer with this code. Both have to be in the same Wi-Fi or on the same router.", "Bu koddaki bilgisayar aranıyor. İkisi de aynı Wi-Fi'da ya da aynı modemde olmalı.")),
      pair.trouble === "code" && make("p", { class: "trouble" }, L("It is there, but it does not know this code. Is it still shown, and typed right?", "Bilgisayar bulundu ama bu kodu tanımıyor. Kod hâlâ ekranda mı, doğru yazdın mı?")),
      pair.trouble === "nobody" && make("p", { class: "trouble" }, L("Nobody answers yet. Is the code still shown there? You can also cancel and type the address below the code.", "Henüz cevap veren yok. Kod orada hâlâ görünüyor mu? Vazgeçip kodun altındaki adresi de yazabilirsin.")), make("div", { class: "acts" }, button(L("Cancel", "Vazgeç"), () => again("across_stop")))].filter(Boolean)
    if (saved) return [...head, make("p", {}, !saved.on ? L("Switched off.", "Kapalı.") : pair.state === "on" ? L(`${saved.name} is there. Push the mouse over the edge.`, `${saved.name} bağlı. Fareyi kenardan it, oraya geçsin.`) : L(`Waiting for ${saved.name}. Is Kavra open there?`, `${saved.name} bekleniyor. Orada Kavra açık mı?`)),
      check(L("One mouse and keyboard for both", "Tek fare ve klavye"), "on"),
      row(L(`Where ${saved.name} stands`, `${saved.name} nerede duruyor`), make("div", { class: "pick" }, ...Object.entries({ left: L("Left", "Solda"), right: L("Right", "Sağda"), top: L("Above", "Üstte"), bottom: L("Below", "Altta") }).map(([side, text]) => make("button", { "aria-pressed": saved.side === side, onclick: () => set({ side }) }, text))), L("The mouse goes over there. Both Shift keys together always bring it back.", "Fare o kenardan geçer. İki Shift'e birlikte basınca her zaman geri gelir.")),
      check(L("What I copy is on both", "Kopyaladığım ikisinde de olsun"), "copies", L("Texts and pictures up to 40 MB. What a password manager marks as secret stays here.", "Yazı ve 40 MB'a kadar resim. Şifre yöneticisinin gizli işaretlediği şey gitmez.")),
      check(L("Carry a browser tab over", "Tarayıcı sekmesini taşı"), "pages", L("Hold a tab and push it over the edge. The page opens there, and the tab stays here.", "Sekmeyi tutup kenardan it. Sayfa orada açılır, sekme burada da kalır.")),
      saved.system !== "windows" && check(L("Shortcuts as on that computer", "Kısayollar karşıdakine uysun"), "turned", L("The Mac's Command key works as Ctrl here. So copy and paste stay under the same fingers.", "Mac'in Command tuşu burada Ctrl olur. Kopyala ve yapıştır aynı parmakta kalır.")),
      row(L("Forget this computer", "Bu bilgisayarı unut"), button(L("Forget", "Unut"), () => again("across_forget")))].filter(Boolean)
    const field = (name, hint, label) => { const input = make("input", { type: "text", class: "write", placeholder: hint, "aria-label": label, spellcheck: "false", autocomplete: "off" }); input.value = typed[name]; input.oninput = () => typed[name] = input.value; input.onkeydown = event => { if (event.key === "Enter") join() }; return input }
    const join = async () => { misfit = !await invoke("across_pair", { code: typed.code, address: typed.address }); if (!misfit) typed = { code: "", address: "" }; await nearby(true) }
    return [...head, make("p", {}, L("Use one mouse and one keyboard on two computers. Push the mouse over the edge and it is on the other one. What you copy is there too, pictures as well. It works between Windows and Mac.", "İki bilgisayarı tek fare ve klavyeyle kullan. Fareyi kenardan it, öbürüne geçsin. Kopyaladığın da orada olur, resimler de. Windows ve Mac arasında çalışır.")),
      make("ol", {}, make("li", {}, L("Install Kavra on both, in the same Wi-Fi.", "İkisine de Kavra kur, aynı Wi-Fi'da olsunlar.")), make("li", {}, L("With a Mac, press Show a code there.", "Biri Mac ise Kod göster'e orada bas.")), make("li", {}, L("Type that code here.", "Çıkan kodu buraya yaz."))),
      field("code", "ABCD-EFGH-JKLM", L("The code of the other computer", "Öbür bilgisayardaki kod")), misfit && make("p", { class: "trouble" }, L("A code has 12 letters and digits.", "Kod 12 harf ve rakamdan oluşur.")),
      make("details", {}, make("summary", {}, L("They do not find each other", "Birbirini bulamıyorlar")), field("address", "192.168.1.20", L("The address of the other computer", "Öbür bilgisayarın adresi"))),
      make("div", { class: "acts" }, button(L("Connect", "Bağlan"), join, true), button(L("Show a code here", "Kodu burada göster"), () => again("across_pair", { code: null, address: "" }))),
      make("p", {}, L("They talk to each other directly and encrypted. Nothing goes through the internet, and Kavra keeps no keys that you press.", "İkisi doğrudan ve şifreli konuşur. İnternetten geçmez, Kavra bastığın tuşları saklamaz."))].filter(Boolean)
  },
  word() {
    const field = (tag, more) => make(tag, { ...more, class: "write" })
    const text = field("textarea", { rows: 6, maxlength: 2000, placeholder: draft.bug ? L("What happened, and what did you do before?", "Ne oldu, öncesinde ne yapmıştın?") : L("What would make Kavra better?", "Kavra'da ne olsa güzel olur?"), "aria-label": L("Your message", "Mesajın") }); text.value = draft.text; text.oninput = () => { draft.text = text.value; send.disabled = draft.text.trim().length < 3 }
    const contact = field("input", { type: "text", maxlength: 100, placeholder: L("Telegram name or mail, if you want an answer", "Cevap istersen Telegram adın ya da e-postan"), "aria-label": L("How to answer you", "Sana nasıl ulaşayım") }); contact.value = draft.contact; contact.oninput = () => draft.contact = contact.value
    const shown = make("pre", { class: "log", hidden: "" }), log = make("input", { type: "checkbox", "aria-label": L("Add the end of the log", "Kayıtların sonunu ekle") }); log.checked = draft.log
    const peek = async () => { shown.hidden = !log.checked; if (log.checked) shown.textContent = await invoke("log") || L("The log is empty.", "Kayıt boş.") }; log.onchange = () => { draft.log = log.checked; peek() }; if (draft.bug) peek()
    const note = make("small", {}, draft.sent), send = make("button", { class: "strong", onclick: async () => {
      send.disabled = true; note.textContent = L("Sending…", "Gönderiyorum…")
      const done = await invoke("word", { bug: draft.bug, text: draft.text, contact: draft.contact, log: draft.bug && draft.log })
      if (done) { draft = { ...draft, text: "", sent: L("Thank you, it has arrived.", "Teşekkürler, ulaştı.") }; render(); draft.sent = "" } else { note.textContent = L("That did not go through. Is there internet?", "Gönderemedim. İnternet var mı?"); send.disabled = false }
    } }, L("Send", "Gönder")); send.disabled = draft.text.trim().length < 3
    const kinds = make("div", { class: "pick" }, ...[[false, L("An idea", "Öneri")], [true, L("A bug", "Hata")]].map(([bug, name]) => make("button", { "aria-pressed": draft.bug === bug, onclick: () => { draft.bug = bug; render() } }, name)))
    return [make("h1", {}, tabs.word), make("p", {}, L("It goes straight to the person who builds Kavra, with your Kavra version and that it is Windows. Nothing else goes along.", "Doğrudan Kavra'yı geliştirene gider. Yanında sadece Kavra sürümün ve Windows olduğu gider.")), kinds, text, contact,
      draft.bug && row(L("Add the end of the log", "Kayıtların sonunu ekle"), log, L("It helps to find the bug. Your name and folder are taken out. This is what would go along:", "Hatayı bulmaya yarar. Adın ve klasörün çıkarılır. Gidecek olan bu:")), draft.bug && shown, make("div", { class: "send" }, send, note)]
  },
  kavra: () => [make("h1", {}, "Kavra"), make("p", {}, L("The black island in the bar. Click it to see your latest work, tokens and what is left of your limits.", "Bardaki siyah ada. Tıklayınca son işlerin, token'ların ve kalan limitlerin açılır.")),
    flip(L("Show the island", "Adayı göster"), "island"),
    flip(L("Count me in", "Kullananlar arasında say"), "count", L("We count how many people use Kavra. Once a day only the version and that it is Windows goes along. This count does not tell us your name or what you do.", "Kaç kişinin Kavra kullandığını sayıyoruz. Günde bir kez sadece sürüm ve Windows olduğu gider. Bu sayımda adın ve ne yaptığın bize gelmez.")),
    row(L("Version", "Sürüm") + " " + version, make("button", { class: "soft", onclick: async event => {
      const button = event.target; button.disabled = true; button.textContent = L("Looking…", "Bakılıyor…")
      button.textContent = { newer: L("There is a new one, see the island", "Yenisi var, adaya bak"), current: L("Up to date", "Güncel") }[await invoke("look")] ?? L("GitHub did not answer", "GitHub cevap vermedi"); button.disabled = false
    } }, L("Look for a new one", "Yenisi var mı, bak"))),
    row(L("Terms", "Şartlar"), make("button", { class: "soft", onclick: () => invoke("terms") }, L("Read", "Oku"))),
    row(L("Kavra on GitHub", "GitHub'da Kavra"), make("button", { class: "soft", onclick: () => invoke("site") }, L("Open", "Aç"))),
    row(L("Quit Kavra", "Kavra'yı kapat"), make("button", { class: "soft", onclick: () => invoke("quit") }, L("Quit", "Kapat")))],
}

function render() {
  $("tabs").replaceChildren(...Object.entries(tabs).map(([key, name]) => make("button", { role: "tab", "aria-selected": key === tab, onclick: () => { tab = key; render(); $("page").scrollTop = 0; if (key === "jobs") ask(); if (key === "doctor") consult(); if (key === "across") nearby(true) } }, name)))
  $("page").replaceChildren(...pages[tab]().filter(Boolean))
}
async function look() {
  const now = await invoke("phone_now"), changed = JSON.stringify(now) !== JSON.stringify(phone)
  phone = now; if (phone?.connected || !phone) { if (code && (phone?.connected || changed)) code = null }
  if (changed && (tab === "phone" || tab === "features")) render()
}
async function nearby(now) {
  const next = await invoke("across_now"), changed = JSON.stringify(next) !== JSON.stringify(pair); pair = next
  // Somebody who is typing the code keeps the cursor.
  if ((changed && !document.activeElement?.matches("input[type=text]") || now) && tab === "across") render()
}
async function ask(wish = null) {
  const now = await invoke("jobs", { wish }); if (!now) return
  const bare = ({ at, ...rest }) => JSON.stringify(rest), changed = !desk || bare(now) !== bare(desk) || wish
  desk = now
  // Somebody who is writing keeps the cursor.
  if (changed && tab === "jobs") { const write = document.activeElement?.matches("textarea"), at = document.activeElement?.selectionStart; render(); if (write && !wish) { const text = $("page").querySelector("textarea"); text?.focus(); text?.setSelectionRange(at, at) } }
}
async function consult(wish = null) {
  const now = await invoke("doctor", { wish }); if (!now) return
  const bare = ({ at, ...rest }) => JSON.stringify(rest), changed = !doctor || bare(now) !== bare(doctor)
  doctor = now; if (changed && tab === "doctor") render()
}
setInterval(() => { if (tab === "across" && document.visibilityState === "visible") nearby() }, 1000)
setInterval(() => { if (tab === "doctor" && document.visibilityState === "visible") consult() }, 10000)
setInterval(() => { if (tab === "jobs" && document.visibilityState === "visible") ask() }, 2000)
setInterval(() => { if (tab === "phone" && document.visibilityState === "visible") look() }, 1500)
listen("settings", event => { const other = JSON.stringify(event.payload) !== JSON.stringify(settings); if (other && !document.activeElement?.matches("input[type=range], input[type=color]")) { settings = event.payload; render() } })
nearby()
invoke("begin").then(first => { settings = first.settings; version = first.version; claude = first.claude; if (!first.phone) { delete tabs.phone; delete tabs.word; delete tabs.jobs } { const wanted = asked.get("tab") ?? first.tab; if (tabs[wanted]) tab = wanted } look(); render(); if (tab === "jobs") ask(); if (tab === "doctor") consult() })
