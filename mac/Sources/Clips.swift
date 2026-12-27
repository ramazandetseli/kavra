import AppKit
import Carbon.HIToolbox
import SwiftUI

/// The last texts that were copied. They stay in memory only: nothing is written to the disk, nothing leaves the Mac, and they are gone when Kavra quits.
final class Clips: ObservableObject {
    struct Clip: Identifiable, Equatable {
        var id: Int
        var text: String
        var date: Date
    }

    static let most = 20
    /// More than this is not kept, so the memory stays small.
    private static let room = 1_000_000

    @Published private(set) var all: [Clip] = []
    var called: () -> Void = {}
    private var timer: Timer?
    private var seen = 0
    private var next = 0
    private var key: EventHotKeyRef?
    private var ear: EventHandlerRef?

    var on: Bool { timer != nil }

    /// Why nothing new arrives: macOS asks at every single copy, or it never hands them over.
    enum Hold { case asks, never }
    @Published var hold: Hold?
    /// A read is on its way. While macOS asks the person, it waits for the answer.
    private var reading = false
    private var turn = 0

    /// What macOS says about reading copies of other apps: 0 not decided, 1 ask, 2 always, 3 never. Older versions have no such rule.
    private static var rule: Int? {
        let board = NSPasteboard.general
        guard board.responds(to: Selector(("accessBehavior"))) else { return nil }
        return (board.value(forKey: "accessBehavior") as? NSNumber)?.intValue
    }

    /// macOS has asked once already. Kavra does not make it ask again at every copy.
    private static var asked: Bool {
        get { UserDefaults.standard.bool(forKey: "clipsAsked") }
        set { UserDefaults.standard.set(newValue, forKey: "clipsAsked") }
    }

    private static var state: Hold? {
        guard let rule, rule != 2 else { return nil }
        return rule == 3 ? .never : asked ? .asks : nil
    }

    /// `fresh` when the person has just switched it on. Then the copy that is there now is read, and if macOS wants to ask, it asks now.
    func start(fresh: Bool = false) {
        guard !on else { return }
        if fresh { Self.asked = false }
        seen = fresh ? -1 : NSPasteboard.general.changeCount
        hold = Self.state
        // Asking for the number of the last copy costs next to nothing. The copy itself is read only when that number has changed.
        let timer = Timer(timeInterval: 1, repeats: true) { [weak self] _ in self?.look() }
        timer.tolerance = 0.5
        RunLoop.main.add(timer, forMode: .common)
        self.timer = timer
        listen()
        if fresh { look() }
    }

    /// The person may have changed the rule in System Settings.
    func check() {
        guard on, !reading, hold != nil else { return }
        hold = Self.state
        if hold == nil { seen = -1 }
    }

    static func openSettings() {
        URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Pasteboard").map { _ = NSWorkspace.shared.open($0) }
    }

    func stop() {
        turn += 1
        hold = nil
        timer?.invalidate()
        timer = nil
        all = []
        if let key { UnregisterEventHotKey(key) }
        if let ear { RemoveEventHandler(ear) }
        (key, ear) = (nil, nil)
    }

    private func look() {
        guard !reading else { return }
        let count = NSPasteboard.general.changeCount
        guard count != seen else { return }
        seen = count
        let state = Self.state
        if hold != state { hold = state }
        guard state == nil else { return }
        reading = true
        let turn = turn
        // Never on the main thread: macOS may ask the person first, and until there is an answer the read does not come back.
        Self.read(count) { text, slow in
            self.reading = false
            if slow, let rule = Self.rule, rule != 2 { Self.asked = true }
            guard self.on, turn == self.turn else { return }
            self.hold = Self.state
            if let text { self.add(text) }
        }
    }

    private static func read(_ count: Int, then: @escaping (String?, Bool) -> Void) {
        Thread.detachNewThread {
            autoreleasepool {
                // Here macOS may ask the person.
                if let rule, rule != 2 { _ = Icons.ready }
                let board = NSPasteboard.general
                let start = Date()
                var text = open(board.types ?? []) ? board.string(forType: .string) : nil
                // Something else was copied meanwhile, maybe a password. That one is looked at from the start.
                if board.changeCount != count { text = nil }
                let slow = Date().timeIntervalSince(start) > 0.7
                DispatchQueue.main.async { then(text, slow) }
            }
        }
    }

    /// The copy that is there now, for something the person has just pressed. If macOS asks first, Kavra goes on without it.
    static func now<Value>(_ get: @escaping (NSPasteboard) -> Value?) -> Value? {
        guard state == nil else { return nil }
        let box = Answer<Value>(), done = DispatchSemaphore(value: 0)
        Thread.detachNewThread {
            autoreleasepool {
                if let rule, rule != 2 { _ = Icons.ready }
                let value = get(NSPasteboard.general)
                box.value = value
                done.signal()
            }
        }
        guard done.wait(timeout: .now() + 0.4) == .success else {
            if let rule, rule != 2 { asked = true }
            return nil
        }
        return box.value
    }

    /// Password managers mark what they copy. That is never read.
    static func open(_ types: [NSPasteboard.PasteboardType]) -> Bool {
        let marks = ["org.nspasteboard.ConcealedType", "org.nspasteboard.TransientType", "org.nspasteboard.AutoGeneratedType", "com.agilebits.onepassword", "de.petermaurer.TransientPasteboardType"]
        return types.contains(.string) && !types.contains { marks.contains($0.rawValue) }
    }

    /// Keys of well known services are left out too, whoever copies them.
    static func secret(_ text: String) -> Bool {
        let text = text.trimmingCharacters(in: .whitespacesAndNewlines)
        if text.contains("PRIVATE KEY-----") { return true }
        guard text.count < 400, !text.contains(where: \.isWhitespace) else { return false }
        return text.range(of: "^(sk-|sk_live|rk_live|ghp_|gho_|github_pat_|glpat-|xox[abprs]-|AKIA|AIza|hf_|npm_|[0-9]{8,10}:[A-Za-z0-9_-]{35}$|eyJ[A-Za-z0-9_-]+\\.eyJ)", options: .regularExpression) != nil
    }

    func add(_ text: String, at date: Date = Date()) {
        guard !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty, text.utf8.count <= Self.room / 4, !Self.secret(text) else { return }
        all.removeAll { $0.text == text }
        next += 1
        all.insert(Clip(id: next, text: text, date: date), at: 0)
        var sum = 0
        all = Array(all.prefix(Self.most).prefix { clip in
            sum += clip.text.utf8.count
            return sum <= Self.room
        })
    }

    func remove(_ clip: Clip) { all.removeAll { $0.id == clip.id } }
    func clear() { all = [] }

    /// Puts it back as the last copy, and into the app in front if Kavra may press keys.
    func use(_ clip: Clip) {
        let board = NSPasteboard.general
        board.clearContents()
        board.setString(clip.text, forType: .string)
        seen = board.changeCount
        add(clip.text)
        guard Hands.allowed else { return }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.15) { Hands.press((code: UInt16(kVK_ANSI_V), command: true, control: false, option: false, shift: false)) }
    }

    /// ⌃⌘V from any app. macOS hands over only these keys, so it needs no permission.
    private func listen() {
        var kind = EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
        InstallEventHandler(GetApplicationEventTarget(), { _, _, info in
            guard let info else { return noErr }
            Unmanaged<Clips>.fromOpaque(info).takeUnretainedValue().called()
            return noErr
        }, 1, &kind, Unmanaged.passUnretained(self).toOpaque(), &ear)
        RegisterEventHotKey(UInt32(kVK_ANSI_V), UInt32(controlKey | cmdKey), EventHotKeyID(signature: 0x4B61_7672, id: 1), GetApplicationEventTarget(), 0, &key)
    }

    /// For the check.
    static var trial: String {
        let clips = Clips()
        for at in 1...25 { clips.add("text \(at)") }
        clips.add("text 20")
        clips.add("  \n ")
        clips.add("ghp_0123456789abcdefghijklmnopqrstuvwxyz")
        clips.add(String(repeating: "x", count: 300_000))
        let hidden = open([.string, NSPasteboard.PasteboardType("org.nspasteboard.ConcealedType")])
        let kept = "\(clips.all.count) \(clips.all[0].text) \(clips.all[1].text) \(clips.all.last?.text ?? "") \(hidden)"
        for at in 1...8 { clips.add(String(repeating: "\(at)", count: 200_000)) }
        return kept + " \(clips.all.count)"
    }
}

private final class Answer<Value> { var value: Value? }

extension Clips.Hold {
    var reason: String {
        switch self {
        case .asks: return L("macOS wants to ask you at every copy, so Kavra has stopped reading them. Set Kavra to Allow there and the list fills by itself.", "macOS her kopyada sana sormak istiyor, bu yüzden Kavra okumayı durdurdu. Orada Kavra için İzin Ver'i seç, liste kendiliğinden dolar.")
        case .never: return L("macOS keeps the copies of other apps from Kavra. Set Kavra to Allow there and the list fills by itself.", "macOS başka uygulamalardan kopyaladıklarını Kavra'ya vermiyor. Orada Kavra için İzin Ver'i seç, liste kendiliğinden dolar.")
        }
    }
}

struct ClipsView: View {
    @ObservedObject var store: Store
    @ObservedObject var clips: Clips

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 8) {
                Text(L("Copied", "Pano geçmişi")).font(.system(size: 15, weight: .semibold)).foregroundStyle(Color.light)
                Spacer(minLength: 0)
                if !clips.all.isEmpty { Button(L("Forget all", "Hepsini unut"), action: clips.clear).buttonStyle(Pill(strong: false)) }
            }
            if let hold = clips.hold {
                Text(hold.reason).font(.system(size: 13)).foregroundStyle(Color.dim).fixedSize(horizontal: false, vertical: true)
                Button(L("Open System Settings", "Sistem Ayarları'nı aç"), action: Clips.openSettings).buttonStyle(Pill(strong: true))
            }
            if clips.all.isEmpty {
                Text(clips.hold != nil ? "" : L("Nothing yet. What you copy from now on shows up here, until Kavra quits.", "Henüz bir şey yok. Bundan sonra kopyaladıkların burada görünür, Kavra kapanınca silinir."))
                    .font(.system(size: 13)).foregroundStyle(Color.dim).fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 0)
            } else if store.posing {
                rows
                Spacer(minLength: 0)
            } else {
                ScrollView(showsIndicators: false) { rows }
            }
        }
        .padding(.horizontal, 24)
        .padding(.top, 8)
        .padding(.bottom, 16)
    }

    private var rows: some View {
        VStack(spacing: 2) { ForEach(clips.all) { ClipRow(store: store, clips: clips, clip: $0) } }
    }
}

private struct ClipRow: View {
    var store: Store
    var clips: Clips
    var clip: Clips.Clip
    @State private var over = false

    var body: some View {
        HStack(spacing: 8) {
            Text(clip.text.prefix(300).split(whereSeparator: \.isWhitespace).joined(separator: " ")).font(.system(size: 13)).foregroundStyle(Color.light).lineLimit(1)
            Spacer(minLength: 0)
            if over {
                Button { clips.remove(clip) } label: { Image(systemName: "xmark").font(.system(size: 10, weight: .semibold)).foregroundStyle(Color.dim).frame(width: 22, height: 22).contentShape(Rectangle()) }
                    .buttonStyle(.plain).help(L("Forget this", "Bunu unut"))
            } else {
                Text(since(clip.date)).font(.system(size: 11)).foregroundStyle(Color.dim)
            }
        }
        .padding(.horizontal, 10).frame(height: 30)
        .background(RoundedRectangle(cornerRadius: 8).fill(Color.light.opacity(over ? 0.12 : 0.05)))
        .contentShape(Rectangle())
        .onHover { over = $0 }
        .onTapGesture { store.paste(clip) }
        .help(String(clip.text.prefix(600)))
    }
}

/// What the AI changed at the last request in one piece of work.
struct ChangeView: View {
    @ObservedObject var store: Store
    var session: Session

    static func height(_ session: Session) -> CGFloat {
        let rows = CGFloat(min(6, session.files.count)) * 22
        let lines = CGFloat(min(14, Self.lines(session).count)) * 16
        return 118 + rows + (lines > 0 ? lines + 22 : 0)
    }

    var body: some View {
        let lines = Self.lines(session)
        VStack(alignment: .leading, spacing: 10) {
            VStack(alignment: .leading, spacing: 2) {
                Text(session.files.count == 1 ? L("1 file changed", "1 dosya değişti") : L("\(session.files.count) files changed", "\(session.files.count) dosya değişti")).font(.system(size: 15, weight: .semibold)).foregroundStyle(Color.light)
                Text(session.prompt.split(whereSeparator: \.isNewline).joined(separator: " ")).font(.system(size: 12)).foregroundStyle(Color.dim).lineLimit(1)
            }
            VStack(alignment: .leading, spacing: 0) {
                ForEach(session.files.suffix(6), id: \.self) { file in
                    HStack(spacing: 8) {
                        Image(systemName: "doc.text").font(.system(size: 11)).foregroundStyle(Color.dim)
                        Text(file).font(.system(size: 13, weight: .medium)).foregroundStyle(Color.light).lineLimit(1).truncationMode(.head)
                    }
                    .frame(height: 22).contentShape(Rectangle())
                    .onTapGesture { store.show(file, of: session) }
                    .help(L("Show it in Finder", "Finder'da göster"))
                }
            }
            if !lines.isEmpty {
                Group {
                    if store.posing { code(Array(lines.prefix(14))) } else { ScrollView([.vertical, .horizontal], showsIndicators: false) { code(lines) } }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                .padding(8)
                .background(RoundedRectangle(cornerRadius: 8).fill(Color.light.opacity(0.06)))
                .clipped()
            } else {
                Spacer(minLength: 0)
            }
            HStack(spacing: 8) {
                Button(L("Open the folder", "Klasörü aç")) { store.openFolder(session) }.buttonStyle(Pill(strong: true))
                Button(L("Copy the command that goes on", "Devam komutunu kopyala")) { store.copyResume(session) }.buttonStyle(Pill(strong: false))
                Spacer(minLength: 0)
                Button(L("Back", "Geri")) { store.change(.home) }.buttonStyle(Pill(strong: false))
            }
        }
        .padding(.horizontal, 24)
        .padding(.top, 8)
        .padding(.bottom, 16)
    }

    private func code(_ lines: [String]) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(lines.indices, id: \.self) { at in
                let line = lines[at]
                Text(line.isEmpty ? " " : String(line.prefix(200))).font(.system(size: 11, design: .monospaced)).lineLimit(1).fixedSize()
                    .foregroundStyle(line.hasPrefix("+") ? Color.ice : line.hasPrefix("-") ? Color.ember : line.hasPrefix("▸") ? Color.light : Color.dim)
                    .frame(height: 16)
            }
        }
    }

    static func lines(_ session: Session) -> [String] {
        var all: [String] = [], last = ""
        for edit in session.edits {
            if edit.file != last { all.append("▸ " + edit.file) }
            last = edit.file
            all += edit.text.split(separator: "\n", omittingEmptySubsequences: false).map(String.init)
        }
        return Array(all.prefix(400))
    }
}
