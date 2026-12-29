import CryptoKit
import Foundation

/// Friends: who they are, how two people get to know each other, and what one sees of the other's city.
/// Every two friends have a key that only their two computers know. What a friend may see is locked with it and put into a box on the server,
/// which can neither open it nor say whose it is. windows/core/src/friends.rs does the same and explains the steps, and shared/friends.txt keeps the two equal.
enum Friends {
    static let day = 86_400
    static let most = 30
    static let houses = 120
    static let shapes = ["house", "block", "tower", "steps", "round"]
    static let roofs = ["none", "garden", "mast", "pool", "sign"]
    static let marks: [String] = [
        "🐶", "🐱", "🐭", "🐰", "🦊", "🐻", "🐼", "🐸", "🐵", "🐔", "🐧", "🦆", "🦉", "🐝", "🐢", "🐙", "🐳", "🐘", "🌵", "🌲", "🌻", "🍄", "🌙", "⭐", "⚡", "🔥", "🌈", "❄️", "🍎", "🍋", "🍉", "🍇",
        "🍓", "🥕", "🌽", "🍕", "🍔", "🍩", "🍪", "🎂", "⚽", "🏀", "🎾", "🎲", "🎸", "🎺", "🥁", "🎨", "🚗", "🚌", "🚜", "🚲", "🚀", "⛵", "✈️", "🚂", "⏰", "💡", "🔑", "🔔", "🎁", "📷", "☂️", "👑",
    ]

    static func text(_ data: Data) -> String {
        data.base64EncodedString().replacingOccurrences(of: "+", with: "-").replacingOccurrences(of: "/", with: "_").replacingOccurrences(of: "=", with: "")
    }

    static func key(_ text: String) -> Data? {
        guard text.utf8.count == 43 else { return nil }
        let plain = text.replacingOccurrences(of: "-", with: "+").replacingOccurrences(of: "_", with: "/") + "="
        guard let data = Data(base64Encoded: plain), data.count == 32 else { return nil }
        return data
    }

    static func random() -> Data { SymmetricKey(size: .bits256).withUnsafeBytes { Data($0) } }

    static let salt = Data("kavra friends 1".utf8)

    /// Another secret out of a secret, one for each purpose.
    static func derive(_ secret: Data, _ salt: Data, _ purpose: String) -> Data {
        HKDF<SHA256>.deriveKey(inputKeyMaterial: SymmetricKey(data: secret), salt: salt, info: Data(purpose.utf8), outputByteCount: 32).withUnsafeBytes { Data($0) }
    }

    static func hash(_ parts: Data...) -> Data {
        var sum = SHA256()
        for part in parts { sum.update(data: part) }
        return Data(sum.finalize())
    }

    /// Locks something for one box. All of them are as long as a multiple of a kilobyte, so that the length says little.
    static func seal(_ lock: Data, _ place: String, _ data: Data, _ nonce: ChaChaPoly.Nonce = ChaChaPoly.Nonce()) -> Data? {
        guard data.count < 60_000 else { return nil }
        var plain = Data([UInt8(data.count & 255), UInt8(data.count >> 8)])
        plain.append(data)
        plain.append(Data(count: (1024 - plain.count % 1024) % 1024))
        return try? ChaChaPoly.seal(plain, using: SymmetricKey(data: lock), nonce: nonce, authenticating: Data(place.utf8)).combined
    }

    static func unseal(_ lock: Data, _ place: String, _ all: Data) -> Data? {
        guard let box = try? ChaChaPoly.SealedBox(combined: all), let plain = try? ChaChaPoly.open(box, using: SymmetricKey(data: lock), authenticating: Data(place.utf8)) else { return nil }
        let bytes = [UInt8](plain)
        guard bytes.count >= 2 else { return nil }
        let size = Int(bytes[0]) + Int(bytes[1]) << 8
        return size <= bytes.count - 2 ? Data(bytes[2 ..< 2 + size]) : nil
    }

    /// A name without line breaks, invisible signs and signs that turn the writing around.
    static func clean(_ name: String) -> String {
        let odd: [ClosedRange<UInt32>] = [0xAD ... 0xAD, 0x61C ... 0x61C, 0x200B ... 0x200F, 0x2028 ... 0x202E, 0x2060 ... 0x206F, 0xFEFF ... 0xFEFF]
        var words: [String.UnicodeScalarView] = [], word = String.UnicodeScalarView()
        for sign in name.unicodeScalars {
            if sign.properties.generalCategory == .control || odd.contains(where: { $0.contains(sign.value) }) { continue }
            if sign.properties.isWhitespace {
                if !word.isEmpty { words.append(word) }
                word = String.UnicodeScalarView()
            } else { word.append(sign) }
        }
        if !word.isEmpty { words.append(word) }
        let joined = words.map { String($0) }.joined(separator: " ")
        var short = String.UnicodeScalarView()
        short.append(contentsOf: joined.unicodeScalars.prefix(24))
        return String(short).trimmingCharacters(in: .whitespaces)
    }

    // What a friend sees

    /// One house, as a friend sees it. Neither its folder nor what was asked there ever gets in here.
    struct Card: Encodable {
        /// The name of the project, only for friends who may see it, and whether it is the person's own house.
        var n = "", o = false
        var x = 0, y = 0, s = 0, r = 0, w = 0, l = 0
        /// Finished.
        var f = false
        /// Jobs, days with work, jobs of today, and the day of the last one.
        var j = 0, d = 0, t = 0, a = 0
    }

    struct City: Encodable {
        var at = 0, who = "", name = "", day = "", week: [Int] = [], tokens = 0, houses: [Card] = []

        var data: Data? {
            let form = JSONEncoder()
            form.outputFormatting = .sortedKeys
            return try? form.encode(self)
        }

        init() {}

        /// What a friend has sent is nothing but data.
        init?(_ data: Data) {
            guard let all = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any] else { return nil }
            let number = { (value: Any?) -> Int in (value as? NSNumber).flatMap { Int(exactly: $0) } ?? 0 }
            at = number(all["at"])
            who = all["who"] as? String ?? ""
            name = all["name"] as? String ?? ""
            day = all["day"] as? String ?? ""
            week = (all["week"] as? [Any] ?? []).prefix(7).map { number($0) }
            tokens = number(all["tokens"])
            for one in (all["houses"] as? [[String: Any]] ?? []).prefix(Friends.houses) {
                var card = Card()
                card.n = one["n"] as? String ?? ""
                card.o = one["o"] as? Bool ?? false
                card.f = one["f"] as? Bool ?? false
                (card.x, card.y) = (number(one["x"]), number(one["y"]))
                (card.s, card.r) = (number(one["s"]), number(one["r"]))
                (card.w, card.l) = (number(one["w"]), number(one["l"]))
                (card.j, card.d) = (number(one["j"]), number(one["d"]))
                (card.t, card.a) = (number(one["t"]), number(one["a"]))
                houses.append(card)
            }
        }

        /// Holds every number to its limits and cleans every name.
        func tidy() -> City {
            let hold = { (value: Int, most: Int) in min(max(value, 0), most) }
            var city = self
            city.who = Friends.clean(who)
            city.name = Friends.clean(name)
            city.day = String(day.unicodeScalars.filter { (48 ... 57).contains($0.value) || $0.value == 45 }.prefix(10).map { Character($0) })
            city.week = (0 ..< 7).map { $0 < week.count ? hold(week[$0], 99_999) : 0 }
            city.tokens = hold(tokens, 1_000_000_000_000)
            city.houses = []
            var taken = Set<Int>(), own = false
            for one in houses.prefix(Friends.houses) where (0 ..< 15).contains(one.x) && (0 ..< 15).contains(one.y) && taken.insert(one.x * 15 + one.y).inserted {
                var card = one
                card.n = Friends.clean(one.n)
                card.o = one.o && !own
                own = own || one.o
                (card.s, card.r) = (hold(one.s, 4), hold(one.r, 4))
                (card.w, card.l) = (hold(one.w, 5), hold(one.l, 3))
                (card.j, card.d) = (hold(one.j, 999_999), hold(one.d, 99_999))
                (card.t, card.a) = (hold(one.t, 9999), hold(one.a, 9_999_999_999))
                city.houses.append(card)
            }
            return city
        }
    }

    /// Picks what a friend may see. Everything that is not named here stays on this Mac.
    static func city(_ houses: [String: Town.House], _ looks: [String: Any], who: String, names: Bool, now: Date) -> City {
        let all = looks["all"] as? [String: Any] ?? [:], calendar = Calendar.current, today = Week.text(now)
        let last = (0 ..< 7).map { Week.text(calendar.date(byAdding: .day, value: $0 - 6, to: now) ?? now) }
        var city = City()
        city.at = Int(now.timeIntervalSince1970)
        city.who = who
        city.name = clean(looks["town"] as? String ?? "")
        city.day = today
        city.week = Array(repeating: 0, count: 7)
        for (key, house) in houses {
            guard let look = all[key] as? [String: Any], look["hidden"] as? Bool != true else { continue }
            for (at, day) in last.enumerated() {
                guard let sum = house.days[day] else { continue }
                city.week[at] += sum.jobs
                city.tokens += sum.tokens
            }
            let small = { (name: String, most: Int) -> Int in min(max(look[name] as? Int ?? 0, 0), most) }
            let kind = { (name: String, list: [String]) -> Int in list.firstIndex(of: look[name] as? String ?? "") ?? 0 }
            let given = look["name"] as? String ?? ""
            var card = Card()
            card.n = names ? clean(!given.isEmpty ? given : key.isEmpty ? "" : house.name) : ""
            card.o = key.isEmpty
            (card.x, card.y) = (small("x", 14), small("y", 14))
            (card.s, card.r) = (kind("shape", shapes), kind("roof", roofs))
            (card.w, card.l) = (small("wall", 5), small("light", 3))
            card.f = look["flag"] as? Bool == true
            card.j = house.days.values.reduce(0) { $0 + $1.jobs }
            card.d = house.days.values.filter { $0 != Town.House.Day() }.count
            card.t = house.days[today]?.jobs ?? 0
            card.a = house.last / day * day
            city.houses.append(card)
        }
        city.houses.sort { ($1.j, $0.x, $0.y) < ($0.j, $1.x, $1.y) }
        city.houses = Array(city.houses.prefix(Friends.houses))
        return city
    }

    // The keys of two people

    static func promise(_ open: Data, _ salt: Data) -> String { text(hash(Data("kavra friends 1 promise".utf8), open, salt)) }

    static func shared(_ own: Data, _ theirs: Data, first: Bool, _ secret: Data) -> Data? {
        guard let mine = try? Curve25519.KeyAgreement.PrivateKey(rawRepresentation: own), let other = try? Curve25519.KeyAgreement.PublicKey(rawRepresentation: theirs),
              let agreed = try? mine.sharedSecretFromKeyAgreement(with: other) else { return nil }
        let both = agreed.withUnsafeBytes { Data($0) }, open = mine.publicKey.rawRepresentation
        // A public key that gives everybody the same secret is no key.
        guard both.contains(where: { $0 != 0 }) else { return nil }
        return derive(both, secret, "friends " + text(first ? hash(open, theirs) : hash(theirs, open)))
    }

    static func signs(_ lock: Data) -> [String] { derive(lock, salt, "signs").prefix(4).map { marks[Int($0 & 63)] } }

    struct Spot { var place: String, lock: Data }

    /// Place and key of a box: the one of the first or of the second person.
    static func spot(_ secret: Data, first: Bool) -> Spot {
        let who = first ? "first" : "second"
        return Spot(place: text(derive(secret, salt, "place of the \(who)")), lock: derive(secret, salt, "lock of the \(who)"))
    }

    /// The secret in a link, or alone.
    static func read(_ link: String) -> Data? {
        let plain = link.trimmingCharacters(in: .whitespacesAndNewlines)
        guard plain.utf8.count < 300 else { return nil }
        return key(plain.components(separatedBy: "#").last ?? "")
    }

    // Who the friends are

    enum Stage: String, Codable {
        /// The link is out, or this person has used somebody's link, or both keys are there and the person compares the signs.
        case sent, joined, met, friend
    }

    struct Friend: Codable {
        var id = Friends.text(Friends.random()).prefix(12).description
        var stage = Stage.sent
        var name = ""
        var since = 0
        var signs: [String] = []
        /// This person made the link.
        var first = true
        /// Only while they get to know each other: the secret of the link, the own secret key and the number that hides the promise.
        var secret = "", own = "", salt = ""
        /// The key that only the two have, and what the own boxes open with. The friend does not have that one.
        var key = "", pen = ""
        /// The friend may see the names of the projects.
        var names = false
        /// The time of the newest city from the friend. An older one is not believed.
        var seen = 0
        var sum = "", sent = 0
        var gone = false
        /// These are not kept.
        var tried = 0, looked = 0, city: City?

        private enum CodingKeys: String, CodingKey { case id, stage, name, since, signs, first, secret, own, salt, key, pen, names, seen, sum, sent, gone }

        init(first: Bool, secret: Data, now: Int) {
            (self.first, self.secret, stage, since) = (first, Friends.text(secret), first ? .sent : .joined, now)
            (own, salt, pen) = (Friends.text(Friends.random()), Friends.text(Friends.random()), Friends.text(Friends.random()))
        }

        /// The box this Mac fills, and the one it reads.
        var spots: (mine: Spot, theirs: Spot)? {
            guard let secret = Friends.key(stage == .friend || stage == .met ? key : secret) else { return nil }
            return (Friends.spot(secret, first: first), Friends.spot(secret, first: !first))
        }

        func pen(_ purpose: String) -> String { Friends.text(Friends.derive(Data(pen.utf8), Friends.salt, purpose)) }

        private var open: Data? { Friends.key(own).flatMap { try? Curve25519.KeyAgreement.PrivateKey(rawRepresentation: $0) }?.publicKey.rawRepresentation }

        /// The first one only promises his key before the second one is there.
        func hello(_ me: String, open all: Bool) -> Data? {
            guard let open, let salt = Friends.key(salt) else { return nil }
            let said = ["who": me, "promise": first ? Friends.promise(open, salt) : "", "key": all || !first ? Friends.text(open) : "", "salt": all && first ? self.salt : ""]
            return try? JSONSerialization.data(withJSONObject: said)
        }

        /// Both keys are here.
        mutating func meet(_ theirs: Data, _ name: String, _ now: Int) -> Bool {
            guard let own = Friends.key(own), let secret = Friends.key(secret), let lock = Friends.shared(own, theirs, first: first, secret) else { return false }
            signs = Friends.signs(lock)
            key = Friends.text(lock)
            self.name = Friends.clean(name)
            (stage, since) = (.met, now)
            (self.secret, self.own, salt, sum, sent) = ("", "", "", "", 0)
            return true
        }
    }

    struct Trash: Codable { var place: String, pen: String, end: Int }

    enum News: Equatable { case met(String), friend(String) }

    /// The way to the server. Nothing if it did not answer.
    typealias Call = (_ verb: String, _ place: String, _ pen: String, _ data: Data?, _ brief: Bool) -> (code: Int, data: Data)?

    struct Book: Codable {
        /// The name that friends see.
        var me = ""
        var friends: [Friend] = []
        /// Boxes that are to be emptied.
        var trash: [Trash] = []
        /// After trouble with the net it waits a little.
        var rest = 0

        private enum CodingKeys: String, CodingKey { case me, friends, trash }

        var busy: Bool { !friends.isEmpty || !trash.isEmpty }

        /// Makes a link for one person. The page behind it only explains, the secret stands behind the # and never reaches the server.
        mutating func invite(_ now: Int) -> Bool {
            guard !me.isEmpty, friends.count < Friends.most else { return false }
            friends.append(Friend(first: true, secret: Friends.random(), now: now))
            return true
        }

        mutating func join(_ link: String, _ now: Int) -> Bool {
            guard let secret = Friends.read(link), !me.isEmpty, friends.count < Friends.most, !friends.contains(where: { $0.secret == Friends.text(secret) }) else { return false }
            friends.append(Friend(first: false, secret: secret, now: now))
            return true
        }

        mutating func yes(_ id: String, _ now: Int) {
            guard let at = friends.firstIndex(where: { $0.id == id && $0.stage == .met }) else { return }
            (friends[at].stage, friends[at].since, friends[at].tried) = (.friend, now, 0)
        }

        /// No, or not any more. The key is forgotten at once, and the own box is emptied as soon as the server answers.
        mutating func no(_ id: String, _ now: Int) {
            guard let at = friends.firstIndex(where: { $0.id == id }) else { return }
            let friend = friends.remove(at: at)
            guard let place = friend.spots?.mine.place else { return }
            switch friend.stage {
            case .friend: trash.append(Trash(place: place, pen: friend.pen("city"), end: now + 45 * Friends.day))
            case .sent, .joined: trash.append(Trash(place: place, pen: friend.pen("hello"), end: now + Friends.day))
            case .met: break
            }
        }

        mutating func names(_ id: String, _ on: Bool) {
            guard let at = friends.firstIndex(where: { $0.id == id }) else { return }
            (friends[at].names, friends[at].sent, friends[at].tried) = (on, 0, 0)
        }

        private func beat(_ friend: Friend, _ now: Int, _ open: Bool, _ wait: Int) -> Int { open || now - friend.since < 900 ? min(12, wait) : 300 }

        /// When to look again, in seconds.
        func pause(_ now: Int, open: Bool, wait: Int) -> Int {
            var next = Int.max
            for friend in friends {
                switch friend.stage {
                case .sent, .joined: if !friend.gone { next = min(next, friend.tried + beat(friend, now, open, wait)) }
                case .met: break
                case .friend: next = min(next, max(friend.sent, friend.tried) + wait)
                }
            }
            if !trash.isEmpty { next = min(next, now) }
            next = max(next, rest)
            return next == Int.max ? 3600 : min(max(next - now, 1), 3600)
        }

        /// Does at most one thing with the server. Says whether it did, and what is new. `open` is true while the person looks at the friends.
        mutating func step(_ call: Call, _ town: () -> (houses: [String: Town.House], looks: [String: Any])?, open: Bool, wait: Int, now date: Date) -> (did: Bool, news: News?) {
            let now = Int(date.timeIntervalSince1970)
            // A link lives for a day. Whoever does not answer the question for a week does not want to.
            friends.removeAll { friend in
                switch friend.stage {
                case .sent, .joined: return now - friend.since >= Friends.day
                case .met: return now - friend.since >= 7 * Friends.day
                case .friend: return false
                }
            }
            trash.removeAll { now >= $0.end }
            guard now >= rest else { return (false, nil) }
            for at in friends.indices where friends[at].stage == .sent || friends[at].stage == .joined {
                guard !friends[at].gone, now - friends[at].tried >= beat(friends[at], now, open, wait), let spots = friends[at].spots else { continue }
                friends[at].tried = now
                let (answered, news) = greet(at, call, spots.mine, spots.theirs, now)
                if !answered { rest = now + 20 }
                return (true, news)
            }
            if let one = trash.first {
                if let code = call("DELETE", one.place, one.pen, nil, false)?.code, code != 429, code < 500 { trash.removeFirst() } else { rest = now + 60 }
                return (true, nil)
            }
            for at in friends.indices where friends[at].stage == .friend && now - max(friends[at].sent, friends[at].tried) >= wait {
                friends[at].tried = now
                guard let (houses, looks) = town() else { continue }
                var city = Friends.city(houses, looks, who: me, names: friends[at].names, now: date), same = city
                same.at = 0
                let sum = Friends.text(Friends.hash(same.data ?? Data()))
                // Without anything new only once a week, so that the box does not disappear.
                if sum == friends[at].sum, friends[at].sent != 0, now - friends[at].sent < 7 * Friends.day { continue }
                guard let spot = friends[at].spots?.mine else { continue }
                while (city.data?.count ?? 0) > 18_000, !city.houses.isEmpty { city.houses.removeLast() }
                guard let data = city.data, let sealed = Friends.seal(spot.lock, spot.place, data) else { continue }
                switch call("PUT", spot.place, friends[at].pen("city"), sealed, false)?.code {
                case 200: (friends[at].sum, friends[at].sent) = (sum, now)
                // Somebody else has filled this box first. That cannot happen by itself.
                case 403: friends[at].sent = now
                default: rest = now + 60
                }
                return (true, nil)
            }
            guard open else { return (false, nil) }
            for at in friends.indices where friends[at].stage == .friend && now - friends[at].looked >= min(friends[at].city == nil ? 15 : 300, wait) {
                friends[at].looked = now
                guard let spot = friends[at].spots?.theirs else { continue }
                guard let answer = call("GET", spot.place, "", nil, false), answer.code != 429, answer.code < 500 else {
                    rest = now + 20
                    return (true, nil)
                }
                if answer.code != 200 {
                    friends[at].gone = friends[at].seen != 0
                    friends[at].city = nil
                    return (true, nil)
                }
                // The server could show an old one again. It is not believed.
                guard let city = Friends.unseal(spot.lock, spot.place, answer.data).flatMap({ City($0) })?.tidy(), city.at >= friends[at].seen, city.at > 0, city.at <= now + Friends.day else { return (true, nil) }
                let new = friends[at].seen == 0
                friends[at].gone = false
                friends[at].seen = city.at
                if !city.who.isEmpty { friends[at].name = city.who }
                friends[at].city = city
                return (true, new ? .friend(friends[at].name) : nil)
            }
            return (false, nil)
        }

        /// One step of getting to know each other. Says whether the server answered.
        private mutating func greet(_ at: Int, _ call: Call, _ mine: Spot, _ theirs: Spot, _ now: Int) -> (Bool, News?) {
            let me = self.me
            func put(_ friend: Friend, _ open: Bool) -> Int? {
                guard let hello = friend.hello(me, open: open), let sealed = Friends.seal(mine.lock, mine.place, hello), let code = call("PUT", mine.place, friend.pen("hello"), sealed, true)?.code else { return nil }
                return code == 429 || code >= 500 ? nil : code
            }
            // First the own box. The second one looks before that whether the link is still good.
            if friends[at].first, friends[at].sent == 0 {
                guard let code = put(friends[at], false) else { return (false, nil) }
                if code == 200 { friends[at].sent = now }
                return (true, nil)
            }
            guard let answer = call("GET", theirs.place, "", nil, false), answer.code != 429, answer.code < 500 else { return (false, nil) }
            guard answer.code == 200, let plain = Friends.unseal(theirs.lock, theirs.place, answer.data), let said = (try? JSONSerialization.jsonObject(with: plain)) as? [String: Any] else { return (true, nil) }
            let who = said["who"] as? String ?? "", open = Friends.key(said["key"] as? String ?? "")
            if friends[at].first {
                guard let open else { return (true, nil) }
                // The answer has to be there before this one forgets what is in it.
                guard let code = put(friends[at], true) else { return (false, nil) }
                return (true, code == 200 && friends[at].meet(open, who, now) ? .met(friends[at].name) : nil)
            }
            friends[at].name = Friends.clean(who)
            if friends[at].sent == 0 {
                guard let code = put(friends[at], true) else { return (false, nil) }
                // What the first one promised is kept, a key that comes later has to be this one. Or somebody else was faster with this link.
                if code == 200 { (friends[at].sent, friends[at].sum) = (now, said["promise"] as? String ?? "") } else { friends[at].gone = true }
                return (true, nil)
            }
            guard let open, let salt = Friends.key(said["salt"] as? String ?? "") else { return (true, nil) }
            guard Friends.promise(open, salt) == friends[at].sum else {
                friends[at].gone = true
                return (true, nil)
            }
            return (true, friends[at].meet(open, who, now) ? .met(friends[at].name) : nil)
        }

        /// What the page is told. Neither keys nor secrets, except for the link that the person is to send.
        func told(_ base: String, visit: String) -> [String: Any] {
            let plain = { (city: City) -> Any in city.data.flatMap { try? JSONSerialization.jsonObject(with: $0) } ?? NSNull() }
            let all = friends.map { friend -> [String: Any] in
                var one: [String: Any] = ["id": friend.id, "stage": friend.stage.rawValue, "name": friend.name, "signs": friend.signs, "names": friend.names]
                one["gone"] = friend.gone
                one["seen"] = friend.seen != 0
                one["since"] = friend.since
                if friend.stage == .sent { one["link"] = "\(base)/friend/#\(friend.secret)" }
                if var city = friend.city {
                    city.houses = []
                    one["city"] = plain(city)
                }
                return one
            }
            let guest = friends.first { $0.id == visit }?.city
            return ["me": me, "friends": all, "full": friends.count >= Friends.most, "guest": guest.map(plain) ?? NSNull()]
        }
    }

    /// For the check, the same as in friends.rs.
    static func trial() -> String {
        let fill = { (byte: UInt8) in Data(repeating: byte, count: 32) }
        let open = { (own: Data) in (try? Curve25519.KeyAgreement.PrivateKey(rawRepresentation: own))?.publicKey.rawRepresentation ?? Data() }
        let (a, b, secret) = (fill(1), fill(2), fill(3)), lock = Friends.shared(a, open(b), first: true, secret) ?? Data(), other = Friends.shared(b, open(a), first: false, secret)
        guard lock == other, Friends.shared(a, fill(0), first: true, secret) == nil else { return "the two keys differ" }
        let spot = Friends.spot(secret, first: true)
        guard let nonce = try? ChaChaPoly.Nonce(data: Data(repeating: 9, count: 12)), let sealed = seal(spot.lock, spot.place, Data("Çiçek 🌻".utf8), nonce), unseal(spot.lock, spot.place, sealed) == Data("Çiçek 🌻".utf8) else { return "it does not open" }
        var friend = Friend(first: true, secret: secret, now: 0)
        friend.pen = text(fill(4))
        typealias House = Town.House
        let houses: [String: House] = [
            "": House(days: ["2026-12-20": House.Day(jobs: 1, tokens: 50)]),
            "/w/hidden": House(name: "hidden", days: ["2026-12-23": House.Day(jobs: 100, tokens: 100)]),
            "/w/new": House(name: "new", days: ["2026-12-23": House.Day(jobs: 100, tokens: 100)]),
            "/w/secret-client": House(name: "secret-client", first: "Build the bank", last: 1_798_037_940, days: ["2026-12-01": House.Day(jobs: 7, tokens: 7000), "2026-12-22": House.Day(), "2026-12-23": House.Day(jobs: 2, tokens: 999)]),
            "/w/shop": House(name: "shop", last: 1_797_000_000, days: ["2026-12-17": House.Day(jobs: 3, tokens: 10), "2026-12-16": House.Day(jobs: 5, tokens: 10_000)]),
        ]
        let places: [String: Any] = [
            "": ["x": 1, "y": 1, "shape": "house", "roof": "none", "wall": 2, "light": 0] as [String: Any],
            "/w/hidden": ["x": 5, "y": 5, "hidden": true] as [String: Any],
            "/w/secret-client": ["x": 2, "y": 4, "shape": "tower", "roof": "pool", "wall": 99, "light": 1, "flag": true] as [String: Any],
            "/w/shop": ["x": 4, "y": 2, "shape": "nonsense", "roof": "sign", "wall": 1, "light": 3, "name": "Dükkân \u{200b}🛒 of a very long name"] as [String: Any],
        ]
        let looks: [String: Any] = ["town": "  My\u{202e} town ", "all": places], now = Date(timeIntervalSince1970: 1_798_038_000)
        var wild = City()
        wild.at = 5
        wild.who = " A\nB\u{202e}\u{feff}  C "
        wild.name = String(repeating: "x", count: 99)
        wild.day = "2026-12-23<b>"
        wild.week = [1, 4_294_967_295]
        wild.tokens = Int.max
        wild.houses = [Card(n: "<img src=x>", o: true, x: 14, y: 0, s: 250, r: 9, w: 9, l: 9, f: true, j: 4_294_967_295, d: 4_294_967_295, t: 4_294_967_295, a: -5), Card(x: 14), Card(x: 15), Card(o: true, x: 1)]
        func show(_ city: City) -> String {
            let first = "\(city.at) / \(city.who) / \(city.name) / \(city.day) / \(city.week) / \(city.tokens)"
            return ([first] + city.houses.map { "\($0.n)|\($0.o)|\($0.x) \($0.y)|\($0.s) \($0.r) \($0.w) \($0.l)|\($0.f)|\($0.j) \($0.d) \($0.t)|\($0.a)" }).joined(separator: "\n")
        }
        let shy = Friends.city(houses, looks, who: "Ann", names: false, now: now), whole = Friends.city(houses, looks, who: "Ann", names: true, now: now)
        // What leaves this Mac is what a friend's computer reads.
        guard let back = shy.data.flatMap({ City($0) })?.tidy(), show(back) == show(shy) else { return "a city changes on its way" }
        let keys = [text(lock), signs(lock).joined(separator: " "), promise(open(a), fill(7)), spot.place, Friends.spot(secret, first: false).place, text(spot.lock), friend.pen("city"), text(hash(sealed)), "\(sealed.count)"]
        return (keys + [show(shy), show(whole), show(wild.tidy())]).joined(separator: "\n")
    }
}

/// Talks to the server and keeps the friends, on a queue of its own. Without friends it does nothing at all.
final class FriendKeeper {
    private unowned let store: Store
    private let queue = DispatchQueue(label: "kavra.friends", qos: .utility)
    private let file: URL
    private var book: Friends.Book?
    private var kept = Data()
    private var open = Date.distantPast
    private var next: DispatchWorkItem?
    private lazy var session: URLSession = {
        let setup = URLSessionConfiguration.ephemeral
        setup.timeoutIntervalForRequest = 8
        setup.timeoutIntervalForResource = 20
        setup.urlCache = nil
        return URLSession(configuration: setup)
    }()
    private let wait = UserDefaults.standard.string(forKey: "friendsWait").flatMap(Int.init) ?? 1800

    init(_ store: Store) {
        self.store = store
        file = store.folder.appendingPathComponent("friends.json")
    }

    /// With the start of Kavra: only if there are friends.
    func start() {
        guard FileManager.default.fileExists(atPath: file.path) else { return }
        queue.async { self.work() }
    }

    /// The city's window wants to know, or has a wish.
    func ask(_ wish: [String: Any], _ reply: @escaping ([String: Any]) -> Void) {
        queue.async {
            self.load()
            self.open = Date()
            let good = self.grant(wish), visit = wish["visit"] as? String ?? ""
            var told = self.book?.told(Relay.shared, visit: visit) ?? [:]
            told["good"] = good
            DispatchQueue.main.async { reply(told) }
            self.save()
            self.plan(0)
        }
    }

    private func grant(_ wish: [String: Any]) -> Bool {
        let id = wish["id"] as? String ?? "", now = Int(Date().timeIntervalSince1970)
        switch wish["do"] as? String {
        case "me":
            let name = Friends.clean(wish["name"] as? String ?? "")
            book?.me = name
            return !name.isEmpty
        case "invite": return book?.invite(now) ?? false
        case "join": return book?.join(wish["link"] as? String ?? "", now) ?? false
        case "yes": book?.yes(id, now)
        case "no": book?.no(id, now)
        case "names": book?.names(id, wish["on"] as? Bool == true)
        default: break
        }
        return true
    }

    private func load() {
        guard book == nil else { return }
        guard let data = try? Data(contentsOf: file) else { return book = Friends.Book() }
        if let known = try? JSONDecoder().decode(Friends.Book.self, from: data) {
            (book, kept) = (known, data)
        } else {
            // Better a file too many than friends who are lost.
            let old = file.deletingPathExtension().appendingPathExtension("old")
            try? FileManager.default.removeItem(at: old)
            try? FileManager.default.moveItem(at: file, to: old)
            book = Friends.Book()
        }
    }

    /// Only this person may read the file. It is made that way before anything is in it.
    private func save() {
        let form = JSONEncoder()
        form.outputFormatting = .sortedKeys
        // Whoever has only looked leaves no file.
        guard let book, book.busy || !book.me.isEmpty || !kept.isEmpty, let data = try? form.encode(book), data != kept else { return }
        let files = FileManager.default, new = file.deletingPathExtension().appendingPathExtension("new")
        try? files.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        try? files.removeItem(at: new)
        guard files.createFile(atPath: new.path, contents: data, attributes: [.posixPermissions: 0o600]), rename(new.path, file.path) == 0 else { return }
        kept = data
    }

    private func plan(_ seconds: Int) {
        next?.cancel()
        let work = DispatchWorkItem { [weak self] in self?.work() }
        next = work
        queue.asyncAfter(deadline: .now() + .seconds(seconds), execute: work)
    }

    private func work() {
        load()
        guard var now = book, now.busy else { return }
        // The page asks every few seconds while it is open.
        let looking = Date().timeIntervalSince(open) < 15
        let (did, news) = now.step({ self.call($0, $1, $2, $3, $4) }, { self.town() }, open: looking, wait: wait, now: Date())
        if !looking { for at in now.friends.indices { now.friends[at].city = nil } }
        book = now
        save()
        if let news {
            let words: String
            switch news {
            case .met(let name): words = L("\(name) is here. Open your city.", "\(name) geldi. Şehrini aç.")
            case .friend(let name): words = L("\(name) shows you the city now.", "\(name) artık şehrini gösteriyor.")
            }
            DispatchQueue.main.async { self.store.tell(words) }
        }
        if did { return plan(0) }
        let pause = now.pause(Int(Date().timeIntervalSince1970), open: looking, wait: wait)
        plan(looking ? min(pause, 15) : pause)
    }

    private func town() -> (houses: [String: Town.House], looks: [String: Any])? {
        let folder = store.folder
        guard let data = try? Data(contentsOf: folder.appendingPathComponent("city.json")), let town = try? JSONDecoder().decode(Town.self, from: data) else { return nil }
        let looks = (try? Data(contentsOf: folder.appendingPathComponent("city-look.json"))).flatMap { try? JSONSerialization.jsonObject(with: $0) } as? [String: Any]
        return (town.houses, looks ?? [:])
    }

    /// Waits for the answer. This is never the main thread.
    private func call(_ verb: String, _ place: String, _ pen: String, _ data: Data?, _ brief: Bool) -> (code: Int, data: Data)? {
        guard let home = Relay.home, let url = URL(string: "\(home)/box/\(place)") else { return nil }
        var request = URLRequest(url: url)
        request.httpMethod = verb
        request.httpBody = data
        if !pen.isEmpty { request.setValue(pen, forHTTPHeaderField: "X-Pen") }
        if data != nil { request.setValue("application/octet-stream", forHTTPHeaderField: "Content-Type") }
        if brief { request.setValue("1", forHTTPHeaderField: "X-Days") }
        let done = DispatchSemaphore(value: 0)
        var answer: (code: Int, data: Data)?
        session.dataTask(with: request) { data, response, _ in
            if let code = (response as? HTTPURLResponse)?.statusCode, let data, data.count < 60_000 { answer = (code, data) }
            done.signal()
        }.resume()
        done.wait()
        return answer
    }
}
