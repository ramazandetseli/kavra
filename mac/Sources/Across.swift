import CryptoKit
import Foundation

/// Two computers beside each other with one mouse and one keyboard: what both say to each other, and how they make sure that nobody else listens.
/// Windows says the same things in windows/core/src/across.rs. Nothing in this file touches the mouse itself.
enum Across {
    static let port: UInt16 = 47113
    static let mark = Data("KVA1".utf8)
    /// The biggest single message. Pictures go in parts, so the mouse never waits behind one.
    static let most = 70_000
    static let part = 32_768
    /// A picture or a text that is bigger stays where it is.
    static let room = 40_000_000

    struct Trouble: Error { var why: String }

    // MARK: who may come in

    /// No letters that look like another one.
    private static let letters = Array("ABCDEFGHJKLMNPQRSTUVWXYZ23456789")

    /// Twelve letters, which is more than anybody can try out. They are good for ten minutes and for one computer.
    static func code() -> String {
        let all = (0..<12).map { _ in letters[Int.random(in: 0..<32)] }
        return stride(from: 0, to: 12, by: 4).map { String(all[$0..<$0 + 4]) }.joined(separator: "-")
    }

    /// The code as it was typed, without lines and spaces. Nothing if it cannot be one.
    static func tidy(_ text: String) -> String? {
        let text = String(text.filter { !"- –".contains($0) }.map { "ıiİ".contains($0) ? "I" : Character($0.uppercased().prefix(1).description) })
        return text.count == 12 && text.allSatisfy(letters.contains) ? text : nil
    }

    /// The key that comes from a code, for the one meeting in which both make a lasting one.
    static func seed(_ code: String) -> Data { Data(SHA256.hash(data: Data("kavra across code \(code)".utf8))) }

    static func tag(_ key: Data, _ parts: Data...) -> Data {
        Data(HMAC<SHA256>.authenticationCode(for: parts.reduce(Data(), +), using: SymmetricKey(data: key))).prefix(16)
    }

    static func same(_ one: Data, _ other: Data) -> Bool {
        one.count == other.count && zip(one, other).reduce(0) { $0 | ($1.0 ^ $1.1) } == 0
    }

    /// One direction of the line. Every message has its own number, so none can be said twice or left out.
    struct Seal {
        let key: SymmetricKey
        var count: UInt64 = 0

        private mutating func nonce() throws -> ChaChaPoly.Nonce {
            defer { count += 1 }
            return try ChaChaPoly.Nonce(data: Data(count: 4) + withUnsafeBytes(of: count.littleEndian) { Data($0) })
        }

        mutating func close(_ plain: Data) throws -> Data {
            let box = try ChaChaPoly.seal(plain, using: key, nonce: nonce())
            return box.ciphertext + box.tag
        }

        mutating func open(_ sealed: Data) throws -> Data {
            try ChaChaPoly.open(ChaChaPoly.SealedBox(nonce: nonce(), ciphertext: sealed.dropLast(16), tag: sealed.suffix(16)), using: key)
        }
    }

    /// What two computers know after they have met.
    struct Met {
        var mouth: Seal
        var ear: Seal
        /// The key for the next time.
        var lasting: Data
        /// Which of the keys the other one had.
        var which: Int
    }

    /// Both show that they know the key without saying it, and make new keys for this talk only.
    static func meet(_ wire: Wired, keys: [Data], host: Bool) throws -> Met {
        let secret = Curve25519.KeyAgreement.PrivateKey()
        let mine = Data(secret.publicKey.rawRepresentation)
        var which = 0
        let theirs: Data
        if host {
            let hello = try wire.read(52)
            theirs = Data(hello[4..<36])
            guard hello.prefix(4) == mark, let known = keys.firstIndex(where: { same(Data(hello[36...]), tag($0, Data("hello".utf8), theirs)) }) else { throw Trouble(why: "unknown computer") }
            which = known
            try wire.write(mark + mine + tag(keys[known], Data("welcome".utf8), theirs, mine))
        } else {
            guard let key = keys.first else { throw Trouble(why: "no key") }
            try wire.write(mark + mine + tag(key, Data("hello".utf8), mine))
            let welcome = try wire.read(52)
            theirs = Data(welcome[4..<36])
            guard welcome.prefix(4) == mark, same(Data(welcome[36...]), tag(key, Data("welcome".utf8), mine, theirs)) else { throw Trouble(why: "unknown computer") }
        }
        let shared = try secret.sharedSecretFromKeyAgreement(with: Curve25519.KeyAgreement.PublicKey(rawRepresentation: theirs))
        let (guest, house) = host ? (theirs, mine) : (mine, theirs)
        let all = shared.hkdfDerivedSymmetricKey(using: SHA256.self, salt: keys[which], sharedInfo: Data("kavra across".utf8) + guest + house, outputByteCount: 96).withUnsafeBytes { Data($0) }
        let (one, two) = (Seal(key: SymmetricKey(data: all[0..<32])), Seal(key: SymmetricKey(data: all[32..<64])))
        return Met(mouth: host ? two : one, ear: host ? one : two, lasting: Data(all[64..<96]), which: which)
    }

    // MARK: what they say

    enum Side: UInt8, CaseIterable {
        case left, right, top, bottom

        var name: String { ["left", "right", "top", "bottom"][Int(rawValue)] }
        init?(name: String) {
            guard let side = Side.allCases.first(where: { $0.name == name }) else { return nil }
            self = side
        }
        /// Where this computer stands, seen from the other one.
        var other: Side { [.right, .left, .bottom, .top][Int(rawValue)] }
    }

    enum Word: Equatable {
        case hello(String), beat, enter(Float), leave(Float), release
        /// In points, so it is as fast on both.
        case move(Float, Float)
        /// 0 left, 1 right, 2 middle, 3 back, 4 forward
        case button(UInt8, Bool)
        /// In notches of 120, up and to the right.
        case wheel(Float, Float)
        /// A key by its place on the keyboard, as USB counts them.
        case key(UInt16, Bool)
        case copied(Bool, UInt32)
        case part(Data)
        case page(String)
        case stands(Side)

        var bytes: Data {
            func raw<T>(_ value: T) -> Data { withUnsafeBytes(of: value) { Data($0) } }
            func float(_ value: Float) -> Data { raw(value.bitPattern.littleEndian) }
            switch self {
            case .hello(let text): return Data([1]) + Data(text.utf8)
            case .beat: return Data([2])
            case .enter(let at): return Data([3]) + float(at)
            case .leave(let at): return Data([4]) + float(at)
            case .release: return Data([5])
            case .move(let x, let y): return Data([6]) + float(x) + float(y)
            case .button(let which, let down): return Data([7, which, down ? 1 : 0])
            case .wheel(let x, let y): return Data([8]) + float(x) + float(y)
            case .key(let key, let down): return Data([9]) + raw(key.littleEndian) + Data([down ? 1 : 0])
            case .copied(let picture, let size): return Data([10, picture ? 1 : 0]) + raw(size.littleEndian)
            case .part(let data): return Data([11]) + data
            case .page(let address): return Data([12]) + Data(address.utf8)
            case .stands(let side): return Data([13, side.rawValue])
            }
        }

        /// A word of a newer version that this one does not know is passed over.
        init?(_ data: Data) {
            let data = Data(data)
            guard let first = data.first else { return nil }
            let rest = Data(data.dropFirst())
            func whole(_ at: Int) -> UInt32? { rest.count >= at + 4 ? (0..<4).reduce(0) { $0 | UInt32(rest[at + $1]) << (8 * UInt32($1)) } : nil }
            func float(_ at: Int) -> Float? { whole(at).map(Float.init(bitPattern:)).flatMap { $0.isFinite ? min(max($0, -20_000), 20_000) : nil } }
            func share() -> Float? { float(0).map { min(max($0, 0), 1) } }
            switch first {
            case 1: guard let text = String(data: rest, encoding: .utf8) else { return nil }; self = .hello(text)
            case 2: self = .beat
            case 3: guard let at = share() else { return nil }; self = .enter(at)
            case 4: guard let at = share() else { return nil }; self = .leave(at)
            case 5: self = .release
            case 6: guard let x = float(0), let y = float(4) else { return nil }; self = .move(x, y)
            case 7: guard rest.count >= 2, rest[0] < 5 else { return nil }; self = .button(rest[0], rest[1] != 0)
            case 8: guard let x = float(0), let y = float(4) else { return nil }; self = .wheel(x, y)
            case 9: guard rest.count >= 3 else { return nil }; self = .key(UInt16(rest[0]) | UInt16(rest[1]) << 8, rest[2] != 0)
            case 10: guard rest.count >= 5, let size = whole(1) else { return nil }; self = .copied(rest[0] == 1, size)
            case 11: self = .part(rest)
            case 12: guard let text = String(data: rest, encoding: .utf8) else { return nil }; self = .page(text)
            case 13: guard let side = rest.first.flatMap(Side.init(rawValue:)) else { return nil }; self = .stands(side)
            default: return nil
            }
        }
    }

    /// Only pages of the web are opened for the other computer. Nothing that could start a program.
    static func page(_ address: String) -> URL? {
        let address = address.trimmingCharacters(in: .whitespaces), lower = address.prefix(8).lowercased()
        guard lower.hasPrefix("https://") || lower.hasPrefix("http://"), address.utf8.count <= 8000,
              !address.unicodeScalars.contains(where: { CharacterSet.whitespacesAndNewlines.union(.controlCharacters).contains($0) || "\"<>".unicodeScalars.contains($0) }),
              let url = URL(string: address), url.host?.isEmpty == false else { return nil }
        return url
    }

    /// Puts the parts of something copied together again.
    struct Parcel {
        private var picture = false, size = 0, data = Data()

        mutating func take(_ word: Word) -> (picture: Bool, data: Data)? {
            switch word {
            case .copied(let picture, let size): (self.picture, self.size, data) = (picture, Int(size) <= Across.room ? Int(size) : 0, Data())
            case .part(let part):
                guard size > 0 else { return nil }
                data += part
                guard data.count >= size else { return nil }
                defer { (size, data) = (0, Data()) }
                return data.count == size ? (picture, data) : nil
            default: break
            }
            return nil
        }
    }

    // MARK: finding each other in the same network

    /// Asks everybody in the network for the one who has this key. Only that one understands the question and answers.
    static func find(_ key: Data, for time: TimeInterval) -> String? {
        let socket = Darwin.socket(AF_INET, SOCK_DGRAM, 0)
        guard socket >= 0 else { return nil }
        defer { Darwin.close(socket) }
        var yes: Int32 = 1, wait = timeval(tv_sec: 0, tv_usec: 400_000)
        setsockopt(socket, SOL_SOCKET, SO_BROADCAST, &yes, 4)
        setsockopt(socket, SOL_SOCKET, SO_RCVTIMEO, &wait, socklen_t(MemoryLayout<timeval>.size))
        let nonce = Data((0..<16).map { _ in UInt8.random(in: 0...255) })
        let ask = [UInt8](mark + nonce + tag(key, Data("where".utf8), nonce)), right = tag(key, Data("here".utf8), nonce)
        let end = Date() + time
        while Date() < end {
            for address in ["255.255.255.255", "127.0.0.1"] {
                var to = place(address, port)
                _ = withUnsafePointer(to: &to) { $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { sendto(socket, ask, ask.count, 0, $0, socklen_t(MemoryLayout<sockaddr_in>.size)) } }
            }
            var bytes = [UInt8](repeating: 0, count: 64), from = sockaddr_in(), size = socklen_t(MemoryLayout<sockaddr_in>.size)
            while true {
                let count = withUnsafeMutablePointer(to: &from) { $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { recvfrom(socket, &bytes, 64, 0, $0, &size) } }
                guard count > 0 else { break }
                if count == 20, Data(bytes[0..<4]) == mark, same(Data(bytes[4..<20]), right) { return String(cString: inet_ntoa(from.sin_addr)) }
            }
        }
        return nil
    }

    /// The answer to such a question, if it was meant for this computer.
    static func answer(_ ask: Data, keys: [Data]) -> Data? {
        let ask = Data(ask)
        guard ask.count == 36, ask.prefix(4) == mark else { return nil }
        let nonce = Data(ask[4..<20])
        guard let key = keys.first(where: { same(Data(ask[20...]), tag($0, Data("where".utf8), nonce)) }) else { return nil }
        return mark + tag(key, Data("here".utf8), nonce)
    }

    static func place(_ address: String, _ port: UInt16) -> sockaddr_in {
        var place = sockaddr_in()
        place.sin_len = UInt8(MemoryLayout<sockaddr_in>.size)
        place.sin_family = sa_family_t(AF_INET)
        place.sin_port = port.bigEndian
        place.sin_addr.s_addr = inet_addr(address)
        return place
    }

    /// Where this Mac is in its network, for somebody who has to type it.
    static var address: String? {
        let socket = Darwin.socket(AF_INET, SOCK_DGRAM, 0)
        guard socket >= 0 else { return nil }
        defer { Darwin.close(socket) }
        // Nothing is sent. The system only says which way it would take.
        var to = place("192.0.2.1", 9), from = sockaddr_in(), size = socklen_t(MemoryLayout<sockaddr_in>.size)
        guard withUnsafePointer(to: &to, { $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { connect(socket, $0, size) } }) == 0,
              withUnsafeMutablePointer(to: &from, { $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { getsockname(socket, $0, &size) } }) == 0 else { return nil }
        let text = String(cString: inet_ntoa(from.sin_addr))
        return text.hasPrefix("127.") || text == "0.0.0.0" ? nil : text
    }

    // MARK: where the mouse goes

    /// The mouse stands on `from` and wants to go to `to`. If that leads over the edge to the other computer: how far along it.
    static func crosses(_ screens: [CGRect], _ side: Side, from: CGPoint, to: CGPoint) -> Float? {
        // A computer whose screens are off may have none. The way back stays open all the same.
        if screens.isEmpty {
            let step = [from.x - to.x, to.x - from.x, from.y - to.y, to.y - from.y][Int(side.rawValue)]
            return step >= 1 ? 0.5 : nil
        }
        guard let here = screens.first(where: { holds($0, from) }) else { return nil }
        let x = min(max(to.x, here.minX), here.maxX - 1), y = min(max(to.y, here.minY), here.maxY - 1)
        let (out, next): (Bool, CGPoint)
        switch side {
        case .left: (out, next) = (to.x < here.minX, CGPoint(x: here.minX - 1, y: y))
        case .right: (out, next) = (to.x >= here.maxX, CGPoint(x: here.maxX, y: y))
        case .top: (out, next) = (to.y < here.minY, CGPoint(x: x, y: here.minY - 1))
        case .bottom: (out, next) = (to.y >= here.maxY, CGPoint(x: x, y: here.maxY))
        }
        // Behind this edge may be another screen of this computer.
        guard out, !screens.contains(where: { holds($0, next) }) else { return nil }
        let all = bounds(screens)
        return Float(side == .left || side == .right ? (y - all.minY) / all.height : (x - all.minX) / all.width)
    }

    /// Where the mouse comes in from the other computer.
    static func enters(_ screens: [CGRect], _ side: Side, at: Float) -> CGPoint {
        let all = bounds(screens), flat = side == .left || side == .right
        let along = flat ? all.minY + CGFloat(at) * all.height : all.minX + CGFloat(at) * all.width
        func far(_ screen: CGRect) -> CGFloat { max((flat ? screen.minY : screen.minX) - along, along - ((flat ? screen.maxY : screen.maxX) - 1), 0) }
        func out(_ screen: CGRect) -> CGFloat { side == .left ? screen.minX : side == .right ? -screen.maxX : side == .top ? screen.minY : -screen.maxY }
        // The screen that lies there. If there is a hole, the nearest one.
        let screen = screens.min { (far($0), out($0)) < (far($1), out($1)) } ?? all
        let place = flat ? min(max(along, screen.minY), screen.maxY - 1) : min(max(along, screen.minX), screen.maxX - 1)
        switch side {
        case .left: return CGPoint(x: screen.minX + 1, y: place)
        case .right: return CGPoint(x: screen.maxX - 2, y: place)
        case .top: return CGPoint(x: place, y: screen.minY + 1)
        case .bottom: return CGPoint(x: place, y: screen.maxY - 2)
        }
    }

    /// A step that stays on the screens.
    static func stays(_ screens: [CGRect], from: CGPoint, to: CGPoint) -> CGPoint {
        if screens.contains(where: { holds($0, to) }) { return to }
        guard let here = screens.first(where: { holds($0, from) }) ?? screens.first else { return from }
        return CGPoint(x: min(max(to.x, here.minX), here.maxX - 1), y: min(max(to.y, here.minY), here.maxY - 1))
    }

    private static func holds(_ screen: CGRect, _ spot: CGPoint) -> Bool { spot.x >= screen.minX && spot.x < screen.maxX && spot.y >= screen.minY && spot.y < screen.maxY }
    private static func bounds(_ screens: [CGRect]) -> CGRect { screens.dropFirst().reduce(screens.first ?? .zero) { $0.union($1) } }

    // MARK: the keys

    /// How USB numbers the keys, and how macOS does.
    private static let table: [(UInt16, UInt16)] = [
        (0x04, 0), (0x05, 11), (0x06, 8), (0x07, 2), (0x08, 14), (0x09, 3), (0x0a, 5), (0x0b, 4), (0x0c, 34), (0x0d, 38), (0x0e, 40), (0x0f, 37), (0x10, 46), (0x11, 45), (0x12, 31), (0x13, 35), (0x14, 12), (0x15, 15), (0x16, 1),
        (0x17, 17), (0x18, 32), (0x19, 9), (0x1a, 13), (0x1b, 7), (0x1c, 16), (0x1d, 6), (0x1e, 18), (0x1f, 19), (0x20, 20), (0x21, 21), (0x22, 23), (0x23, 22), (0x24, 26), (0x25, 28), (0x26, 25), (0x27, 29),
        (0x28, 36), (0x29, 53), (0x2a, 51), (0x2b, 48), (0x2c, 49), (0x2d, 27), (0x2e, 24), (0x2f, 33), (0x30, 30), (0x31, 42), (0x33, 41), (0x34, 39), (0x35, 50), (0x36, 43), (0x37, 47), (0x38, 44), (0x39, 57),
        (0x3a, 122), (0x3b, 120), (0x3c, 99), (0x3d, 118), (0x3e, 96), (0x3f, 97), (0x40, 98), (0x41, 100), (0x42, 101), (0x43, 109), (0x44, 103), (0x45, 111), (0x46, 105), (0x47, 107), (0x48, 113),
        (0x49, 114), (0x4a, 115), (0x4b, 116), (0x4c, 117), (0x4d, 119), (0x4e, 121), (0x4f, 124), (0x50, 123), (0x51, 125), (0x52, 126), (0x53, 71), (0x54, 75), (0x55, 67), (0x56, 78), (0x57, 69), (0x58, 76),
        (0x59, 83), (0x5a, 84), (0x5b, 85), (0x5c, 86), (0x5d, 87), (0x5e, 88), (0x5f, 89), (0x60, 91), (0x61, 92), (0x62, 82), (0x63, 65), (0x64, 10), (0x65, 110),
        (0xe0, 59), (0xe1, 56), (0xe2, 58), (0xe3, 55), (0xe4, 62), (0xe5, 60), (0xe6, 61), (0xe7, 54),
    ]
    private static let codes = Dictionary(uniqueKeysWithValues: table), usages = Dictionary(uniqueKeysWithValues: table.map { ($0.1, $0.0) })

    /// On keyboards with a key beside the left Shift, macOS counts that one and the one above Tab the other way round.
    private static func swapped(_ code: UInt16, wide: Bool) -> UInt16 { wide && (code == 10 || code == 50) ? 60 - code : code }
    static func code(_ usage: UInt16, wide: Bool) -> UInt16? { codes[usage].map { swapped($0, wide: wide) } }
    static func usage(_ code: UInt16, wide: Bool) -> UInt16? { usages[swapped(code, wide: wide)] }

    /// What is Ctrl on Windows is Command on a Mac. So the shortcuts of the computer that is worked on stay where the fingers look for them.
    static func turned(_ usage: UInt16) -> UInt16 { [0xe0: 0xe3, 0xe3: 0xe0, 0xe4: 0xe7, 0xe7: 0xe4][usage] ?? usage }

    // MARK: for the check

    static var trial: String {
        var bad: [String] = []
        func say(_ good: Bool, _ what: String) { if !good { bad.append(what) } }
        let all: [Word] = [.hello("{\"name\":\"Çağrı\"}"), .beat, .enter(0.25), .leave(1), .release, .move(-3.5, 12), .button(4, true), .wheel(0, -120), .key(0xe7, false), .copied(true, 70_000), .part(Data([1, 2])), .page("https://x.y/?q=1"), .stands(.top)]
        for word in all {
            say(Word(word.bytes) == word, "\(word)")
            for cut in 0..<word.bytes.count { _ = Word(word.bytes.prefix(cut)) }
        }
        say(tidy(code().lowercased()) != nil && tidy("abcd efgh jklm") == "ABCDEFGHJKLM" && tidy("ABCD-EFGH-JKL0") == nil, "codes")
        say(page("https://a.b/c") != nil && ["file:///etc/passwd", "javascript:alert(1)", "https://", "https://x.y/a b", "x-apple.systempreferences:x"].allSatisfy { page($0) == nil }, "pages")
        let one = [CGRect(x: 0, y: 0, width: 1920, height: 1080)], two = one + [CGRect(x: 1920, y: 200, width: 1920, height: 1080)]
        say(crosses(one, .right, from: CGPoint(x: 1919, y: 540), to: CGPoint(x: 1925, y: 540)) == 0.5 && crosses(two, .right, from: CGPoint(x: 1919, y: 540), to: CGPoint(x: 1925, y: 540)) == nil, "the edge")
        for side in Side.allCases {
            for at: Float in [0, 0.3, 1] {
                let spot = enters(two, side, at: at), step = [CGPoint(x: -5, y: 0), CGPoint(x: 5, y: 0), CGPoint(x: 0, y: -5), CGPoint(x: 0, y: 5)][Int(side.rawValue)]
                say(crosses(two, side, from: spot, to: CGPoint(x: spot.x + step.x, y: spot.y + step.y)).map { abs($0 - at) < 0.16 } ?? false, "in and out \(side) \(at)")
            }
        }
        say(crosses([], .left, from: .zero, to: CGPoint(x: -3, y: 0)) == 0.5 && crosses([], .left, from: .zero, to: CGPoint(x: 3, y: 0)) == nil, "no screen")
        say(table.allSatisfy { code($0.0, wide: false) == $0.1 && usage($0.1, wide: true) == usage(swapped($0.1, wide: true), wide: false) }, "keys")
        return bad.isEmpty ? "ALL OK" : "WRONG: " + bad.joined(separator: ", ")
    }
}

/// A connection that waits for what it asks for.
final class Wired {
    let handle: Int32
    private let gate = NSLock()
    private var shut = false

    init(_ handle: Int32, wait: Int = 7) {
        self.handle = handle
        var yes: Int32 = 1, time = timeval(tv_sec: wait, tv_usec: 0)
        // Nobody has to wait for a full packet, a silent other side is noticed, and a broken line is no reason to end.
        setsockopt(handle, Int32(IPPROTO_TCP), TCP_NODELAY, &yes, 4)
        setsockopt(handle, SOL_SOCKET, SO_NOSIGPIPE, &yes, 4)
        for side in [SO_RCVTIMEO, SO_SNDTIMEO] { setsockopt(handle, SOL_SOCKET, side, &time, socklen_t(MemoryLayout<timeval>.size)) }
    }

    deinit { Darwin.close(handle) }

    static func to(_ address: String, port: UInt16) -> Wired? {
        guard inet_addr(address) != INADDR_NONE else { return nil }
        let handle = Darwin.socket(AF_INET, SOCK_STREAM, 0)
        guard handle >= 0 else { return nil }
        // Without this, an address where nobody is would hold up everything for more than a minute.
        let flags = fcntl(handle, F_GETFL)
        _ = fcntl(handle, F_SETFL, flags | O_NONBLOCK)
        var place = Across.place(address, port)
        let now = withUnsafePointer(to: &place) { $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { connect(handle, $0, socklen_t(MemoryLayout<sockaddr_in>.size)) } }
        var look = pollfd(fd: handle, events: Int16(POLLOUT), revents: 0), trouble: Int32 = 0, size = socklen_t(4)
        guard now == 0 || (errno == EINPROGRESS && poll(&look, 1, 1500) == 1 && getsockopt(handle, SOL_SOCKET, SO_ERROR, &trouble, &size) == 0 && trouble == 0) else {
            Darwin.close(handle)
            return nil
        }
        _ = fcntl(handle, F_SETFL, flags)
        return Wired(handle)
    }

    func read(_ count: Int) throws -> Data {
        var bytes = [UInt8](repeating: 0, count: count), have = 0
        while have < count {
            let more = bytes.withUnsafeMutableBytes { Darwin.recv(handle, $0.baseAddress! + have, count - have, 0) }
            if more < 0, errno == EINTR { continue }
            guard more > 0 else { throw Across.Trouble(why: "the line is broken") }
            have += more
        }
        return Data(bytes)
    }

    func write(_ data: Data) throws {
        let bytes = [UInt8](data)
        var sent = 0
        while sent < bytes.count {
            let more = bytes.withUnsafeBytes { Darwin.send(handle, $0.baseAddress! + sent, bytes.count - sent, 0) }
            if more < 0, errno == EINTR { continue }
            guard more > 0 else { throw Across.Trouble(why: "the line is broken") }
            sent += more
        }
    }

    func end() {
        gate.lock()
        defer { gate.unlock() }
        guard !shut else { return }
        shut = true
        Darwin.shutdown(handle, SHUT_RDWR)
    }
}

/// What waits to be said. The mouse goes before what was copied, and steps of the mouse that wait are put together.
final class Outbox {
    private let bell = NSCondition()
    private var quick: [Across.Word] = []
    private var slow: [Across.Word] = []
    private var shut = false

    func say(_ word: Across.Word) {
        bell.lock()
        if case .move(let dx, let dy) = word, case .move(let x, let y) = quick.last {
            quick[quick.count - 1] = .move(x + dx, y + dy)
        } else if quick.count < 5000 {
            quick.append(word)
        } else {
            // Nobody takes anything any more. Better no line than one that leaves out that a key was let go.
            shut = true
        }
        bell.signal()
        bell.unlock()
    }

    func copied(_ data: Data, picture: Bool) {
        bell.lock()
        slow = [.copied(picture, UInt32(data.count))] + stride(from: 0, to: data.count, by: Across.part).map { .part(Data(data[(data.startIndex + $0)..<(data.startIndex + min($0 + Across.part, data.count))])) }
        bell.signal()
        bell.unlock()
    }

    func close() {
        bell.lock()
        shut = true
        bell.broadcast()
        bell.unlock()
    }

    /// Nothing once it is shut. A beat when nobody had anything to say for a second.
    private func next() -> Across.Word? {
        bell.lock()
        defer { bell.unlock() }
        let end = Date() + 1
        while !shut {
            if !quick.isEmpty { return quick.removeFirst() }
            if !slow.isEmpty { return slow.removeFirst() }
            if !bell.wait(until: end) { return .beat }
        }
        return nil
    }

    func speak(_ wire: Wired, _ mouth: Across.Seal) {
        var mouth = mouth
        while let word = next() {
            guard let sealed = try? mouth.close(word.bytes), (try? wire.write(withUnsafeBytes(of: UInt32(sealed.count).littleEndian) { Data($0) } + sealed)) != nil else { break }
        }
        wire.end()
    }
}
