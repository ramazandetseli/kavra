import SwiftUI

/// A word to whoever comes back to the Mac: once in the morning, at noon, in the evening and at night. windows/core/src/greet.rs does the same, and shared/greet.txt keeps the two equal.
enum Greet {
    struct Word: Equatable {
        var title = "", text = ""
        /// The project to go on with: its key in the city, and its name.
        var next: (key: String, name: String)?

        static func == (a: Word, b: Word) -> Bool { a.title == b.title && a.text == b.text && a.next?.key == b.next?.key }
    }

    /// 0 is the morning, 1 the afternoon, 2 the evening and 3 the night.
    private static func part(_ now: Date) -> Int {
        switch Calendar.current.component(.hour, from: now) {
        case 5..<12: return 0
        case 12..<17: return 1
        case 17..<22: return 2
        default: return 3
        }
    }

    /// The day somebody means. After midnight it is still the one before.
    private static func day(_ now: Date, _ back: Int = 0) -> String {
        let late = Calendar.current.component(.hour, from: now) < 5 ? 1 : 0
        return Week.text(Calendar.current.date(byAdding: .day, value: -late - back, to: Calendar.current.startOfDay(for: now)) ?? now)
    }

    /// Who was greeted under this name needs no greeting until it is another.
    static func key(_ now: Date) -> String { "\(day(now)) \(part(now))" }

    static func word(_ town: Town, _ now: Date, turkish: Bool) -> Word {
        let l = { (english: String, local: String) in turkish ? local : english }
        let done = { (day: String) in town.houses.values.reduce(0) { $0 + ($1.days[day]?.jobs ?? 0) } }
        let today = done(day(now)), before = done(day(now, 1)), jobs = { (count: Int) in count == 1 ? "job" : "jobs" }
        let next = town.houses.filter { !$0.key.isEmpty && !$0.value.name.isEmpty && Int(now.timeIntervalSince1970) - $0.value.last < 14 * 86_400 }
            .max { ($0.value.last, $0.key) < ($1.value.last, $1.key) }.map { (key: $0.key, name: $0.value.name) }
        switch part(now) {
        case 0:
            return Word(title: l("Good morning", "Günaydın"), text: before == 0 ? l("A new day. What do we build?", "Yeni bir gün. Bugün ne yapıyoruz?") : l("You finished \(before) \(jobs(before)) yesterday.", "Dün \(before) iş bitirdin."), next: next)
        case 1:
            return Word(title: l("Good afternoon", "Tünaydın"), text: today == 0 ? l("The day is not over yet.", "Gün daha bitmedi.") : l("\(today) \(jobs(today)) finished so far today.", "Bugün şimdiden \(today) iş bitti."), next: next)
        case 2:
            // Without a project nobody waits.
            let quiet = next == nil ? l("Time for something new?", "Yeni bir şeye başlamaya ne dersin?") : l("Your last project is waiting for you.", "Son projen seni bekliyor.")
            return Word(title: l("Good evening", "İyi akşamlar"), text: today == 0 ? quiet : l("You finished \(today) \(jobs(today)) today. Well done.", "Bugün \(today) iş bitirdin, eline sağlık."), next: next)
        default:
            return Word(title: l("Still up?", "Hâlâ ayakta mısın?"), text: today == 0 ? l("Do not make it too late.", "Çok geçe kalma.") : l("You finished \(today) \(jobs(today)) today. Do not make it too late.", "Bugün \(today) iş bitirdin. Çok geçe kalma."), next: next)
        }
    }

    /// For the check, the same as in greet.rs.
    static func trial() -> String {
        let at = { (day: Int, hour: Int, minute: Int) in Calendar.current.date(from: DateComponents(year: 2026, month: 12, day: day, hour: hour, minute: minute)) ?? Date() }
        let last = { (day: Int, hour: Int) in Int(at(day, hour, 0).timeIntervalSince1970) }
        var town = Town()
        let empty = town
        town.houses[""] = Town.House(last: last(28, 11), days: ["2026-12-27": Town.House.Day(jobs: 1, tokens: 5)])
        town.houses["/w/shop"] = Town.House(name: "shop", last: last(28, 10), days: ["2026-12-26": Town.House.Day(jobs: 1, tokens: 9), "2026-12-27": Town.House.Day(jobs: 2, tokens: 9), "2026-12-28": Town.House.Day(jobs: 5, tokens: 9)])
        town.houses["/w/old"] = Town.House(name: "old", last: last(1, 9))
        return [(28, 5, 0), (28, 11, 59), (28, 12, 0), (28, 16, 59), (28, 17, 0), (28, 21, 59), (28, 22, 0), (29, 0, 30), (29, 4, 59), (29, 5, 0), (30, 13, 0), (30, 18, 0), (27, 9, 0)].flatMap { day, hour, minute in
            let now = at(day, hour, minute)
            return [(town, true), (town, false), (empty, true)].map { town, turkish in
                let word = word(town, now, turkish: turkish)
                return "\(key(now))|\(word.title)|\(word.text)|\(word.next?.name ?? "")"
            }
        }.joined(separator: "\n")
    }
}

extension Store {
    /// The person is back: Kavra was started, or the Mac was woken or unlocked.
    func back() {
        hello = true
        later(1.5) { self.greetSoon() }
    }

    /// Greets once in each part of the day, and never over the lock screen, the first questions or something that is open.
    func greetSoon() {
        let locked = (CGSessionCopyCurrentDictionary() as? [String: Any])?["CGSSessionScreenIsLocked"] as? Bool ?? false
        guard hello, agreed, toured, !locked, mode == .closed else { return }
        let now = Date(), key = Greet.key(now), local = turkish
        guard greetOn, UserDefaults.standard.string(forKey: "greeted") != key else { return hello = false }
        queue.async { [weak self] in
            guard let self else { return }
            // The weeks before are still being read.
            guard self.town.settled else { return DispatchQueue.main.async { self.later(3) { self.greetSoon() } } }
            let word = self.town.greeting(now, local)
            DispatchQueue.main.async {
                guard self.hello, self.mode == .closed else { return }
                self.hello = false
                UserDefaults.standard.set(key, forKey: "greeted")
                self.greeting = word
                self.remain(.greet, for: 16)
            }
        }
    }
}

struct GreetView: View {
    static let size = CGSize(width: 480, height: 104)
    @ObservedObject var store: Store
    var word: Greet.Word

    var body: some View {
        VStack(alignment: .leading, spacing: 3) {
            Text(word.title).font(.system(size: 17, weight: .semibold)).foregroundStyle(Color.light)
            Text(word.text).font(.system(size: 13)).foregroundStyle(Color.light.opacity(0.75)).lineLimit(1)
            HStack(spacing: 7) {
                if let next = word.next {
                    Button(L("Go on with \(next.name)", "Devam et: \(next.name)")) {
                        store.change(.closed)
                        store.goOn(next.key)
                    }
                    .buttonStyle(Pill(strong: true)).lineLimit(1).frame(maxWidth: 260, alignment: .leading).fixedSize(horizontal: true, vertical: false)
                }
                Button(L("My city", "Şehrim")) {
                    store.change(.closed)
                    store.showTown()
                }
                .buttonStyle(Pill(strong: false))
                Button(L("Close", "Kapat")) { store.change(.closed) }.buttonStyle(Pill(strong: false))
                Spacer(minLength: 0)
            }
            .padding(.top, 9)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .padding(.horizontal, 30)
        .padding(.top, store.notch.height + 8)
        .padding(.bottom, 14)
    }
}
