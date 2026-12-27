import AppKit
import ServiceManagement
import SwiftUI

/// Everything that can be changed, in one window. The menu beside the clock only has what is needed at once.
struct SettingsView: View {
    enum Page: String, CaseIterable, Identifiable {
        case notch, tools, jobs, phone, voice, taps, word, general

        var id: String { rawValue }

        var title: String {
            switch self {
            case .notch: return L("Notch", "Çentik")
            case .tools: return L("AI tools", "Yapay zeka")
            case .jobs: return L("Jobs", "İşler")
            case .phone: return L("Phone", "Telefon")
            case .voice: return L("Lips and whispers", "Dudak ve fısıltı")
            case .taps: return L("Taps", "Vuruşlar")
            case .word: return L("Write to us", "Bize yaz")
            case .general: return L("General", "Genel")
            }
        }

        var sign: String {
            switch self {
            case .notch: return "rectangle.topthird.inset.filled"
            case .tools: return "chart.bar.fill"
            case .jobs: return "list.bullet"
            case .phone: return "iphone"
            case .voice: return "mouth"
            case .taps: return "hand.tap"
            case .word: return "bubble.left"
            case .general: return "gearshape"
            }
        }
    }

    static let size = CGSize(width: 740, height: 560)
    @ObservedObject var store: Store

    var body: some View {
        HStack(spacing: 0) {
            VStack(alignment: .leading, spacing: 2) {
                ForEach(Page.allCases) { page in
                    Button { store.section = page } label: {
                        HStack(spacing: 10) {
                            Image(systemName: page.sign).font(.system(size: 13)).frame(width: 18)
                            Text(page.title).font(.system(size: 13, weight: .medium)).lineLimit(1)
                            Spacer(minLength: 0)
                        }
                        .foregroundStyle(store.section == page ? Color.light : Color.dim)
                        .padding(.horizontal, 10)
                        .frame(height: 32)
                        .background(RoundedRectangle(cornerRadius: 8).fill(Color.light.opacity(store.section == page ? 0.12 : 0)))
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityAddTraits(store.section == page ? .isSelected : [])
                }
                Spacer(minLength: 0)
                if let release = store.release, release.newer(than: Updater.version) {
                    Button { store.showNews() } label: {
                        Text(L("Version \(release.version) is ready", "\(release.version) sürümü hazır")).font(.system(size: 12, weight: .semibold)).foregroundStyle(Color.amber)
                    }
                    .buttonStyle(.plain)
                    .padding(.horizontal, 10)
                }
            }
            .padding(.horizontal, 12)
            .padding(.top, 44)
            .padding(.bottom, 16)
            .frame(width: 192)
            .background(Color.light.opacity(0.035))
            Shown(scrolls: !store.posing) {
                VStack(alignment: .leading, spacing: 0) {
                    Text(store.section.title).font(.system(size: 20, weight: .semibold)).foregroundStyle(Color.light).padding(.bottom, 14)
                    content
                }
                .padding(.horizontal, 30)
                .padding(.top, 40)
                .padding(.bottom, 26)
                .frame(maxWidth: .infinity, alignment: .topLeading)
            }
        }
        .frame(width: Self.size.width, height: Self.size.height)
        .background(Color(red: 0.05, green: 0.06, blue: 0.085))
        .environment(\.colorScheme, .dark)
        .ignoresSafeArea()
    }

    @ViewBuilder private var content: some View {
        switch store.section {
        case .notch: NotchPage(store: store)
        case .tools: ToolsPage(store: store)
        case .jobs: JobsPage(store: store)
        case .phone: PhonePage(store: store)
        case .voice: VoicePage(store: store)
        case .taps: TapsPage(store: store)
        case .word: WordPage(store: store)
        case .general: GeneralPage(store: store)
        }
    }
}

/// The check draws the page without a window, where nothing can scroll.
private struct Shown<Inside: View>: View {
    var scrolls: Bool
    @ViewBuilder var inside: () -> Inside

    var body: some View {
        if scrolls { ScrollView { inside() } } else { inside().frame(maxHeight: .infinity, alignment: .top).clipped() }
    }
}

// MARK: the parts

private struct Setting<Control: View>: View {
    var title: String
    var note: String?
    @ViewBuilder var control: () -> Control

    var body: some View {
        VStack(alignment: .leading, spacing: 5) {
            HStack(spacing: 16) {
                Text(title).font(.system(size: 13, weight: .medium)).foregroundStyle(Color.light)
                Spacer(minLength: 0)
                control()
            }
            .frame(minHeight: 26)
            if let note {
                Text(note).font(.system(size: 12)).foregroundStyle(Color.dim).fixedSize(horizontal: false, vertical: true).padding(.trailing, 70)
            }
        }
        .padding(.vertical, 11)
        .frame(maxWidth: .infinity, alignment: .leading)
        .overlay(alignment: .bottom) { Rectangle().fill(Color.light.opacity(0.07)).frame(height: 1) }
    }
}

/// Under the switch, only while macOS keeps the copies back.
private struct ClipsHeld: View {
    @ObservedObject var clips: Clips

    var body: some View {
        if let hold = clips.hold {
            HStack(spacing: 14) {
                Text(hold.reason).font(.system(size: 12)).foregroundStyle(Color.light).fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 0)
                Button(L("Open System Settings", "Sistem Ayarları'nı aç"), action: Clips.openSettings).buttonStyle(Pill(strong: true))
            }
            .padding(.vertical, 12)
            .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in clips.check() }
        }
    }
}

private struct Flip: View {
    var title: String
    var on: Bool
    var act: () -> Void

    var body: some View {
        Button(action: act) {
            Capsule().fill(on ? Color.ice : Color.light.opacity(0.18))
                .frame(width: 38, height: 22)
                .overlay(alignment: on ? .trailing : .leading) { Circle().fill(on ? Color.black.opacity(0.85) : Color.light).padding(3) }
                .animation(.easeOut(duration: 0.15), value: on)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(title)
        .accessibilityValue(on ? L("on", "açık") : L("off", "kapalı"))
        .accessibilityAddTraits(.isToggle)
    }
}

struct Pick: View {
    var all: [(String, Bool, () -> Void)]

    var body: some View {
        HStack(spacing: 2) {
            ForEach(all.indices, id: \.self) { index in
                Button(action: all[index].2) {
                    Text(all[index].0).font(.system(size: 12, weight: .semibold)).lineLimit(1).fixedSize()
                        .foregroundStyle(all[index].1 ? Color.black : Color.light)
                        .padding(.horizontal, 12).frame(height: 24)
                        .background(Capsule().fill(all[index].1 ? Color.light : .clear))
                        .contentShape(Capsule())
                }
                .buttonStyle(.plain)
            }
        }
        .padding(2)
        .background(Capsule().fill(Color.light.opacity(0.1)))
    }
}

private func words(_ text: String) -> some View {
    Text(text).font(.system(size: 12)).foregroundStyle(Color.dim).fixedSize(horizontal: false, vertical: true).padding(.bottom, 8)
}

// MARK: the pages

private struct NotchPage: View {
    @ObservedObject var store: Store

    var body: some View {
        // The closed notch as it is now, so a switch shows at once what it does.
        ZStack(alignment: .top) {
            RoundedRectangle(cornerRadius: 12).fill(LinearGradient(colors: [Color(red: 0.16, green: 0.2, blue: 0.31), Color(red: 0.29, green: 0.25, blue: 0.33)], startPoint: .topLeading, endPoint: .bottomTrailing))
            let badges = store.badges
            HStack(spacing: 0) {
                HStack { if let first = badges.first { first } }.frame(width: CGFloat(max(1, badges.count - 1)) * Badge.width, alignment: .trailing)
                Color.clear.frame(width: 150)
                HStack(spacing: 0) { ForEach(badges.dropFirst(), id: \.tool) { $0 } }.frame(width: CGFloat(max(1, badges.count - 1)) * Badge.width, alignment: .leading)
            }
            .padding(.horizontal, 8)
            .frame(height: 32)
            .background(NotchShape(flare: 5, corner: 11).fill(Color.black))
        }
        .frame(height: 74)
        .padding(.bottom, 8)
        .accessibilityHidden(true)
        Setting(title: L("Today's tokens", "Bugünkü token"), note: L("Beside the sign of each tool. It grows while the tool works.", "Her aracın kendi simgesinin yanında yazar, araç çalıştıkça artar.")) {
            Flip(title: L("Today's tokens", "Bugünkü token"), on: store.tokensOn) { store.tokensOn.toggle() }
        }
        Setting(title: L("What is left of my limits", "Kalan limitlerim"), note: L("Kavra never asks you to sign in. The percentage shows up if Claude Code or Codex is already signed in on this Mac.", "Kavra senden giriş yapmanı istemez. Claude Code ya da Codex bu Mac'te zaten açıksa yüzde görünür.")) {
            Flip(title: L("What is left of my limits", "Kalan limitlerim"), on: store.limitsOn) { store.limitsOn.toggle() }
        }
        if store.hasClaude {
            Setting(title: L("Answer Claude Code from the notch", "Claude Code'a çentikten cevap ver"), note: L("Its questions and permissions open here. The terminal still asks too.", "İzin ve soruları burada açılır. Terminal de sormaya devam eder.")) {
                Flip(title: L("Answer Claude Code from the notch", "Claude Code'a çentikten cevap ver"), on: store.doorOn, act: store.toggleDoor)
            }
        }
        Setting(title: L("What I copied", "Pano geçmişi"), note: L("The last 20 texts you copied. Press ⌃⌘V anywhere and choose one. They stay in memory only and are gone when Kavra quits.", "Kopyaladığın son 20 yazı. Her yerde ⌃⌘V'ye bas, birini seç. Sadece bellekte durur, Kavra kapanınca silinir.")) {
            Flip(title: L("What I copied", "Pano geçmişi"), on: store.clipsOn, act: store.toggleClips)
        }
        ClipsHeld(clips: store.clips)
        Setting(title: L("Music", "Müzik"), note: L("The song and its buttons, when you open the notch.", "Çentiği açınca çalan şarkı ve düğmeleri görünür.")) {
            Flip(title: L("Music", "Müzik"), on: store.musicOn, act: store.toggleMusic)
        }
        Setting(title: L("Prices", "Piyasa"), note: L("Currencies, gold and stocks from Yahoo Finance.", "Döviz, altın ve borsa. Yahoo Finance'ten gelir.")) {
            Flip(title: L("Prices", "Piyasa"), on: store.marketOn, act: store.toggleMarket)
        }
        if store.marketOn { PriceList(store: store) }
        Setting(title: L("Snow around New Year", "Yılbaşında kar yağsın"), note: L("From 15 December to 3 January.", "15 Aralık ile 3 Ocak arasında.")) {
            Flip(title: L("Snow around New Year", "Yılbaşında kar yağsın"), on: store.season) { store.season.toggle() }
        }
    }
}

private struct PriceList: View {
    @ObservedObject var store: Store

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            ForEach(store.assets.indices, id: \.self) { index in
                HStack(spacing: 8) {
                    field(L("Name", "Ad"), \.name, index)
                    field(L("Symbol, such as THYAO.IS", "Kod, mesela THYAO.IS"), \.symbol, index)
                    Button(L("Remove", "Çıkar")) { store.keepAssets(store.assets.enumerated().filter { $0.offset != index }.map(\.element)) }.buttonStyle(Pill(strong: false))
                }
            }
            HStack {
                if store.assets.count < 8 { Button(L("Add", "Ekle")) { store.keepAssets(store.assets + [Asset(name: "", symbol: "")]) }.buttonStyle(Pill(strong: false)) }
                Text(L("The symbols are the ones on finance.yahoo.com.", "Kodlar finance.yahoo.com'daki kodlar.")).font(.system(size: 11)).foregroundStyle(Color.dim)
            }
        }
        .padding(.vertical, 10)
    }

    private func field(_ hint: String, _ path: WritableKeyPath<Asset, String>, _ index: Int) -> some View {
        let text = Binding(get: { store.assets.indices.contains(index) ? store.assets[index][keyPath: path] : "" }, set: { new in
            var all = store.assets
            guard all.indices.contains(index) else { return }
            all[index][keyPath: path] = new
            store.keepAssets(all)
        })
        return TextField(hint, text: text).textFieldStyle(.plain).font(.system(size: 12)).foregroundStyle(Color.light)
            .padding(.horizontal, 9).frame(height: 26).background(RoundedRectangle(cornerRadius: 7).fill(Color.light.opacity(0.08)))
    }
}

private struct ToolsPage: View {
    @ObservedObject var store: Store

    var body: some View {
        let shot = store.snapshot
        HStack(spacing: 0) {
            Text(L("Tool", "Araç")).frame(maxWidth: .infinity, alignment: .leading)
            ForEach([L("Today", "Bugün"), L("7 days", "7 gün"), L("Last work", "Son iş"), L("Left", "Kalan")], id: \.self) { Text($0).frame(width: 78, alignment: .trailing) }
        }
        .font(.system(size: 12)).foregroundStyle(Color.dim).padding(.bottom, 4)
        ForEach(shot.found, id: \.self) { tool in
            HStack(spacing: 0) {
                HStack(spacing: 8) {
                    if let icon = Badge.icon(tool) { Image(nsImage: icon).resizable().frame(width: 18, height: 18) }
                    Text(tool.counted)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                cell((store.amount(tool).guess ? "≈" : "") + short(store.amount(tool).tokens, turkish: turkish), strong: true)
                cell(short(shot.spent[tool] ?? 0, turkish: turkish))
                cell(shot.last[tool].map { since($0) } ?? "–")
                cell(store.lefts(of: tool).first?.least().map(percent) ?? "–")
            }
            .font(.system(size: 13, weight: .medium)).foregroundStyle(Color.light).frame(height: 32)
            .overlay(alignment: .bottom) { Rectangle().fill(Color.light.opacity(0.07)).frame(height: 1) }
        }
        if !shot.others.isEmpty { words(L("Also on this Mac, but they write no count anywhere: ", "Bu Mac'te bunlar da var ama sayılarını hiçbir yere yazmıyorlar: ") + shot.others.joined(separator: ", ") + ".").padding(.top, 12) }
        if let text = store.spent.text { words(L("Claude's limit: ", "Claude limitin: ") + text + ".").padding(.top, 12) }
        words(L("Tokens are read from the logs that coding tools keep on this Mac, when one of them writes something. The chat apps of Claude, ChatGPT and Gemini keep no count, and neither does work in the cloud, so what you write there does not add tokens here. It does lower the limit, so for Claude Kavra guesses the tokens from that and puts ≈ in front.",
                "Token'lar, kod araçlarının bu Mac'te tuttuğu kayıtlardan, araç bir şey yazdığı anda okunur. Claude, ChatGPT ve Gemini'ın sohbet uygulamaları sayı tutmaz, bulutta yapılan iş de buraya yazılmaz. O yüzden orada yazdıkların token'ı artırmaz ama limiti düşürür. Kavra Claude için token'ı bundan tahmin eder ve önüne ≈ koyar."))
            .padding(.top, 4)
        Setting(title: L("Read the limits now", "Limitleri şimdi oku"), note: store.planSeen == .distantPast ? nil : L("Last read ", "Son okuma: ") + since(store.planSeen)) {
            Button(L("Read", "Oku")) { store.refreshPlan(now: true) }.buttonStyle(Pill(strong: false))
        }
        if shot.found.contains(.cursor) {
            Setting(title: L("Count Cursor's tokens", "Cursor token'larını say"), note: L("Adds a small helper to Cursor.", "Cursor'a küçük bir yardımcı ekler.")) {
                Flip(title: L("Count Cursor's tokens", "Cursor token'larını say"), on: store.cursorOn, act: store.toggleCursor)
            }
        }
        if store.hasAntigravity {
            Setting(title: L("Antigravity's limit", "Antigravity limiti"), note: L("Adds a small helper to Antigravity.", "Antigravity'ye küçük bir yardımcı ekler.")) {
                Flip(title: L("Antigravity's limit", "Antigravity limiti"), on: store.quotaOn, act: store.toggleQuota)
            }
        }
        Setting(title: L("My week as a picture", "Haftamın karnesi"), note: nil) {
            Button(L("Make it", "Hazırla"), action: store.shareReport).buttonStyle(Pill(strong: false)).disabled(shot.spent.isEmpty)
        }
    }

    private func cell(_ text: String, strong: Bool = false) -> some View {
        Text(text).monospacedDigit().foregroundStyle(strong ? Color.light : Color.dim).lineLimit(1).minimumScaleFactor(0.7).frame(width: 78, alignment: .trailing)
    }
}

/// Work that waits in line, also until the limit renews.
private struct JobsPage: View {
    @ObservedObject var store: Store
    @State private var text = ""
    @State private var place = ""

    var body: some View {
        let remote = store.remote
        words(L("Give Claude Code work that waits in line. When the limit is used up it waits, and goes on by itself when the limit renews.", "Claude Code'a sırada bekleyen işler ver. Limit dolunca bekler, yenilenince kendiliğinden devam eder."))
        if store.posing || remote.active && remote.full {
            let places = store.posing ? [(name: "magaza", path: "/magaza")] : Array(store.projects.prefix(12))
            if places.isEmpty {
                words(L("Use Claude Code once in a project, then it shows up here.", "Claude Code'u bir projede bir kez kullan, sonra burada görünür."))
            } else {
                form(places).padding(.top, 10)
            }
            if !remote.queue.wishes.isEmpty { line(remote) }
        } else {
            Setting(title: L("First connect your phone", "Önce telefonunu bağla"), note: L("Every command asks there first. Connect it under Phone and press Allow everything.", "Her komut önce orada sorulur. Telefon bölümünden bağla, Her şeye izin ver'i aç.")) {
                Button(L("Phone", "Telefon")) { store.section = .phone }.buttonStyle(Pill(strong: true))
            }
        }
        if store.posing || Lid.closed != nil {
            Setting(title: L("With the lid closed", "Kapak kapalıyken"), note: L("A sleeping Mac cannot be reached. So Kavra can keep it awake, and it locks the screen when the lid closes. Always costs the most battery. Below 30% it sleeps anyway, unless it is plugged in. When it gets hot it always sleeps. Do not put it into a bag like this.", "Uyuyan Mac'e ulaşılamaz. O yüzden Kavra onu uyanık tutabilir, kapak kapanınca da ekranı kilitler. Pili en çok \"Hep\" harcar. Prizde değilse %30'un altında yine uyur, çok ısınırsa prizdeyken de uyur. Bu haldeyken çantaya koyma.")) {
                Pick(all: [(L("Sleep", "Uyusun"), store.lidChoice == .never, { store.lidChoice = .never }),
                           (L("Awake for jobs", "İş varsa uyanık"), store.lidChoice == .jobs, { store.lidChoice = .jobs }),
                           (L("Always", "Hep"), store.lidChoice == .always, { store.lidChoice = .always })])
            }
        }
    }

    @ViewBuilder private func form(_ places: [(name: String, path: String)]) -> some View {
        let chosen = places.first { $0.path == place } ?? places[0]
        let renewal = store.lefts(of: .claude).first?.five?.reset.flatMap { $0 > Date() ? $0 : nil }
        let empty = text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        VStack(alignment: .leading, spacing: 10) {
            Group {
                if store.posing { Text(chosen.name) } else {
                    Picker(L("Project", "Proje"), selection: Binding(get: { chosen.path }, set: { place = $0 })) { ForEach(places, id: \.path) { Text($0.name).tag($0.path) } }.labelsHidden().frame(maxWidth: 260)
                }
            }
            .font(.system(size: 13)).foregroundStyle(Color.light)
            Group {
                let hint = L("What should be done? For several jobs, start each line with a dash.", "Ne yapılsın? Birden çok iş için her satırı tireyle başlat.")
                if store.posing { Text(hint).foregroundStyle(Color.dim).frame(maxWidth: .infinity, minHeight: 60, alignment: .topLeading) } else {
                    TextField(hint, text: $text, axis: .vertical).textFieldStyle(.plain).lineLimit(4...10).foregroundStyle(Color.light)
                }
            }
            .font(.system(size: 13)).padding(.horizontal, 12).padding(.vertical, 9)
            .background(RoundedRectangle(cornerRadius: 9).fill(Color.light.opacity(0.07)))
            HStack(spacing: 8) {
                Button(L("Put it in line", "Sıraya koy")) { give(chosen, nil) }.buttonStyle(Pill(strong: true)).disabled(empty)
                if let renewal {
                    Button(L("When the limit renews, \(Left.clock(renewal))", "Limit yenilenince, \(Left.clock(renewal))")) { give(chosen, renewal) }.buttonStyle(Pill(strong: false)).disabled(empty)
                }
            }
            words(L("Every command asks on your phone first. If you do not answer, the job waits and then gives up on that command.", "Her komut önce telefonunda sorulur. Cevap vermezsen iş bir süre bekler, sonra o komuttan vazgeçer."))
        }
    }

    private func give(_ place: (name: String, path: String), _ renewal: Date?) {
        store.remote.give(text, place, after: renewal)
        text = ""
    }

    @ViewBuilder private func line(_ remote: Remote) -> some View {
        let queue = remote.queue
        Setting(title: queue.paused ? L("The line is stopped", "Sıra durduruldu") : queue.holding() ? L("Goes on at \(Left.clock(queue.hold ?? Date()))", "Devam saati \(Left.clock(queue.hold ?? Date()))") : L("One after another", "Sırayla yapılıyor"), note: nil) {
            Button(queue.paused ? L("Go on", "Devam et") : L("Stop the line", "Sırayı durdur")) { remote.holdLine(!queue.paused) }.buttonStyle(Pill(strong: false))
        }
        ForEach(queue.wishes, id: \.id) { wish in
            Setting(title: wish.name, note: Telegram.clip(wish.prompt.components(separatedBy: "\n\n").last ?? "", 200)) {
                Button(L("Remove", "Çıkar")) { remote.drop(wish) }.buttonStyle(Pill(strong: false))
            }
        }
    }
}

private struct PhonePage: View {
    @ObservedObject var store: Store

    var body: some View {
        let remote = store.remote
        if remote.paired {
            Setting(title: L("Your phone is connected", "Telefonun bağlı"), note: "@\(remote.saved.bot)" + (remote.saved.person.map { ", " + $0 } ?? "")) {
                Button(L("Disconnect", "Bağlantıyı kaldır")) { remote.forget() }.buttonStyle(Pill(strong: false))
            }
            Setting(title: L("Control from my phone", "Telefondan yönet"), note: L("Off, Kavra does not listen to Telegram at all.", "Kapalıyken Kavra Telegram'ı hiç dinlemez.")) {
                Flip(title: L("Control from my phone", "Telefondan yönet"), on: remote.active) { remote.toggle() }
            }
            if remote.shared {
                Setting(title: L("Allow everything", "Her şeye izin ver"), note: L("Jobs, the live screen and files. Off, the phone may only look. Whoever runs the shared bot could in theory use this too, so turn it on only if you trust them.", "İş verme, canlı ekran ve dosyalar. Kapalıyken telefon sadece bakar. Ortak botu işleten kişi de teoride bunu kullanabilir, güveniyorsan aç.")) {
                    Flip(title: L("Allow everything", "Her şeye izin ver"), on: remote.full) { remote.allow(!remote.full) }
                }
            }
            Setting(title: L("Keep the screen on", "Ekran hep açık kalsın"), note: L("So that the live screen always has something to show.", "Canlı ekranda gösterecek bir şey hep olsun diye.")) {
                Flip(title: L("Keep the screen on", "Ekran hep açık kalsın"), on: store.bright) { store.bright.toggle() }
            }
            if store.live.state != .off {
                Setting(title: L("Your phone can see this screen now", "Telefonun şu an bu ekranı görebiliyor"), note: nil) {
                    Button(L("Stop", "Kes"), action: store.closeLive).buttonStyle(Pill(strong: true))
                }
            }
        } else {
            words(L("Kavra's Telegram bot tells you when a job is done and when a limit runs low. If you allow it, you also give jobs and see the screen from there. It only ever answers about your own computers.",
                    "Kavra'nın Telegram botu iş bitince ve limit azalınca sana yazar. İzin verirsen oradan iş verir, ekranı da görürsün. Sana sadece kendi bilgisayarlarını anlatır."))
            Setting(title: L("Connect my phone", "Telefonumu bağla"), note: L("A code opens in the notch. Scan it and press Start in Telegram.", "Çentikte bir kod açılır. Okut, Telegram'da Başlat'a bas.")) {
                Button(L("Connect", "Bağla"), action: store.showPhone).buttonStyle(Pill(strong: true))
            }
        }
    }
}

private struct VoicePage: View {
    @ObservedObject var store: Store

    var body: some View {
        words(L("Experimental. Tap the right ⌥ key and mouth a command, or hold it and whisper what you want done.", "Deneysel. Sağ ⌥ tuşuna dokunup komutu sessizce söyle ya da basılı tutup ne istediğini fısılda."))
        Setting(title: L("Control the Mac with lips and whispers", "Mac'i dudak ve fısıltıyla yönet"), note: L("Uses the camera and the microphone, only while you use it.", "Kamerayı ve mikrofonu sadece kullanırken açar.")) {
            Flip(title: L("Control the Mac with lips and whispers", "Mac'i dudak ve fısıltıyla yönet"), on: store.commandsOn, act: store.toggleCommands)
        }
        Setting(title: L("Teach my commands again", "Komutlarımı yeniden öğret"), note: L("Four times each. Any language works.", "Her birini dört kez söylersin. Her dilde olur.")) {
            Button(L("Teach", "Öğret")) { store.trainCommands(all: true) }.buttonStyle(Pill(strong: false))
        }
        Setting(title: L("Teach the answers", "Cevap kelimelerini öğret"), note: LipReader.answers.joined(separator: ", ")) {
            Button(L("Teach", "Öğret"), action: store.trainAnswers).buttonStyle(Pill(strong: false))
        }
        Setting(title: L("Change the commands", "Komutları değiştir"), note: L("Opens the list as a text file.", "Listeyi metin dosyası olarak açar.")) {
            Button(L("Open", "Aç"), action: store.editCommands).buttonStyle(Pill(strong: false))
        }
    }
}

private struct TapsPage: View {
    @ObservedObject var store: Store

    var body: some View {
        words(Motion.present ? L("Tap beside the trackpad, on the left or on the right, once to three times. Each does what you choose.", "Trackpad'in soluna ya da sağına bir, iki ya da üç kez vur. Her biri senin seçtiğin işi yapar.")
            : L("This Mac does not have the motion sensor that this needs.", "Bu Mac'te bunun için gereken hareket sensörü yok."))
        if Motion.present {
            Setting(title: L("Taps", "Vuruşlar"), note: nil) { Flip(title: L("Taps", "Vuruşlar"), on: store.knocksOn, act: store.toggleKnocks) }
            Setting(title: L("What each tap does", "Hangi vuruş ne yapsın"), note: L("Opens in the notch, where you can try them.", "Çentikte açılır, orada deneyebilirsin.")) {
                Button(L("Choose", "Seç"), action: store.showKnocks).buttonStyle(Pill(strong: false))
            }
        }
    }
}

private struct GeneralPage: View {
    @ObservedObject var store: Store
    @State private var atLogin = SMAppService.mainApp.status == .enabled

    var body: some View {
        Setting(title: L("Language", "Dil"), note: L("Only for this Mac. In Telegram, /language changes the bot's.", "Sadece bu Mac için. Telegram'da botun dilini /dil ile değiştirirsin.")) {
            Pick(all: Tongue.allCases.map { language in (language.title, Tongue.app == language, { store.speak(language) }) })
        }
        Setting(title: L("Open when the Mac starts", "Mac açılınca başlat"), note: nil) {
            Flip(title: L("Open when the Mac starts", "Mac açılınca başlat"), on: atLogin) {
                if atLogin { try? SMAppService.mainApp.unregister() } else { try? SMAppService.mainApp.register() }
                atLogin = SMAppService.mainApp.status == .enabled
            }
        }
        Setting(title: L("Tell me about new versions", "Yeni sürüm çıkınca haber ver"), note: L("Kavra looks every hour and when the Mac wakes up.", "Kavra saatte bir ve Mac uyanınca bakar.")) {
            Flip(title: L("Tell me about new versions", "Yeni sürüm çıkınca haber ver"), on: store.updatesOn) { store.updatesOn.toggle() }
        }
        Setting(title: L("Count me in", "Kullananlar arasında say"), note: L("We count how many people use Kavra. Once a day only the version and that it is a Mac goes along. This count does not tell us your name or what you do.", "Kaç kişinin Kavra kullandığını sayıyoruz. Günde bir kez sadece sürüm ve Mac olduğu gider. Bu sayımda adın ve ne yaptığın bize gelmez.")) {
            Flip(title: L("Count me in", "Kullananlar arasında say"), on: store.counted) { store.counted.toggle() }
        }
        Setting(title: L("Version ", "Sürüm ") + Updater.version, note: store.updateNote) {
            Button(L("Look now", "Şimdi bak")) { store.lookForUpdate(asked: true) }.buttonStyle(Pill(strong: false))
        }
        Setting(title: L("Tour", "Tur"), note: nil) { Button(L("Show me around", "Tekrar göster"), action: store.startTour).buttonStyle(Pill(strong: false)) }
        Setting(title: L("Terms", "Şartlar"), note: nil) { Button(L("Read", "Oku"), action: store.readTerms).buttonStyle(Pill(strong: false)) }
        Setting(title: L("Kavra on GitHub", "GitHub'da Kavra"), note: nil) {
            Button(L("Open", "Aç")) { NSWorkspace.shared.open(URL(string: "https://github.com/ramazandetseli/mac-island")!) }.buttonStyle(Pill(strong: false))
        }
        Setting(title: L("Quit Kavra", "Kavra'yı kapat"), note: nil) { Button(L("Quit", "Kapat")) { NSApp.terminate(nil) }.buttonStyle(Pill(strong: false)) }
    }
}

/// Kavra has no icon in the Dock, except while this window is open, so that it can be found again.
final class SettingsWindow: NSObject, NSWindowDelegate {
    private var window: NSWindow?

    func show(_ store: Store) {
        store.readAssets()
        if window == nil {
            let new = NSWindow(contentRect: NSRect(origin: .zero, size: SettingsView.size), styleMask: [.titled, .closable, .miniaturizable, .fullSizeContentView], backing: .buffered, defer: false)
            new.titlebarAppearsTransparent = true
            new.titleVisibility = .hidden
            new.isMovableByWindowBackground = true
            new.isReleasedWhenClosed = false
            new.appearance = NSAppearance(named: .darkAqua)
            new.contentView = NSHostingView(rootView: SettingsView(store: store))
            new.delegate = self
            new.center()
            window = new
        }
        window?.title = L("Kavra settings", "Kavra ayarları")
        NSApp.setActivationPolicy(.regular)
        NSApp.activate(ignoringOtherApps: true)
        window?.makeKeyAndOrderFront(nil)
    }

    func windowWillClose(_ notification: Notification) {
        window = nil
        NSApp.setActivationPolicy(.accessory)
    }
}
