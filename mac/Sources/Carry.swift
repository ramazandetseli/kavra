import AppKit
import SwiftUI

/// Takes a note of a chat over to a new one.
enum Carry {
    /// A small file for Terminal, that opens Claude Code in the project. The note lies in a folder of its own, and that is all it may read besides the project.
    static func write(_ text: String, cwd: String, in notes: URL, turkish: Bool) throws -> URL {
        let files = FileManager.default
        tidy(notes)
        let place = notes.appendingPathComponent(UUID().uuidString)
        try files.createDirectory(at: place, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
        let note = place.appendingPathComponent("notes.md"), command = place.appendingPathComponent("Kavra.command")
        try Data(text.utf8).write(to: note)
        let quote = { (word: String) in "'" + word.replacingOccurrences(of: "'", with: "'\\''") + "'" }
        let first = turkish ? "Önce son sohbetimin notlarını oku: \(note.path) Sonra nerede kaldığımızı iki cümleyle söyle ve beni bekle. Henüz bir şey değiştirme."
            : "Read the notes of my last chat first: \(note.path) Then say in two sentences where we stopped, and wait for me. Change nothing yet."
        // The words stand before --add-dir, which takes all that follows.
        try Data("#!/bin/zsh -il\ncd -- \(quote(cwd)) || exit 1\nclear\nexec claude \(quote(first)) --add-dir \(quote(place.path))\n".utf8).write(to: command)
        try files.setAttributes([.posixPermissions: 0o600], ofItemAtPath: note.path)
        try files.setAttributes([.posixPermissions: 0o700], ofItemAtPath: command.path)
        return command
    }

    /// A small file for Terminal in a folder of its own, that nobody else may read.
    static func command(_ text: String, in notes: URL) throws -> URL {
        tidy(notes)
        let place = notes.appendingPathComponent(UUID().uuidString), command = place.appendingPathComponent("Kavra.command")
        try FileManager.default.createDirectory(at: place, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
        try Data(text.utf8).write(to: command)
        try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: command.path)
        return command
    }

    /// Notes are thrown away after a day.
    static func tidy(_ notes: URL) {
        for old in (try? FileManager.default.contentsOfDirectory(at: notes, includingPropertiesForKeys: [.contentModificationDateKey])) ?? [] {
            let date = (try? old.resourceValues(forKeys: [.contentModificationDateKey]))?.contentModificationDate ?? .distantPast
            if Date().timeIntervalSince(date) > 86_400 { try? FileManager.default.removeItem(at: old) }
        }
    }
}

extension Store {
    private static func level(_ context: Int) -> Int { max(0, context - Doctor.big) / Doctor.step + 1 }

    /// Hears about the biggest chat after each look into the logs.
    func grown(_ found: (line: Doctor.Line, done: Bool)?) {
        guard grownOn, let found else { if swollen != nil { swollen = nil; refit() }; return }
        let level = Self.level(found.line.context), id = found.line.id
        // Only when the AI is done, once for each size, and not about what was there before Kavra opened.
        if found.done, found.line.date >= born, told[id] ?? 0 < level {
            told[id] = level
            tell(L("The chat in \(found.line.name) has grown big. Click for a fresh one", "\(found.line.name) sohbeti şişti. Yenisi için tıkla"))
        }
        let next = hushed[id] ?? 0 >= level ? nil : found.line
        if next != swollen {
            let other = (next == nil) != (swollen == nil)
            swollen = next
            if other { refit() }
        }
    }

    func hush() {
        guard let line = swollen else { return }
        hushed[line.id] = Self.level(line.context)
        swollen = nil
        refit()
    }

    func opens(_ line: Doctor.Line) -> Bool { line.tool == .claude && (hasClaude || posing) }

    /// Opens a new chat with a note of this one, or only copies the note.
    func carry(_ id: String, fresh: Bool) {
        if swollen?.id == id { hush() }
        let notes = folder.appendingPathComponent("notes"), local = turkish
        queue.async { [weak self] in
            guard let self else { return }
            let chat = self.reader.doctor.chats[id]
            let text = chat.flatMap { Handoff.notes(URL(fileURLWithPath: $0.path), $0.tool, $0.cwd, turkish: local) }
            var folder: ObjCBool = false
            let can = fresh && chat?.tool == .claude && FileManager.default.fileExists(atPath: chat?.cwd ?? "", isDirectory: &folder) && folder.boolValue
            let command = can ? text.flatMap { try? Carry.write($0, cwd: chat?.cwd ?? "", in: notes, turkish: local) } : nil
            DispatchQueue.main.async {
                guard let text else { return self.tell(L("There is nothing in this chat to take over.", "Bu sohbette taşınacak bir şey yok.")) }
                if let command, NSWorkspace.shared.open(command) {
                    if self.mode == .home { self.change(.closed) }
                    return
                }
                self.copy(text)
                self.tell(L("The notes are copied. Paste them into a new chat.", "Notlar kopyalandı. Yeni sohbete yapıştır."))
            }
        }
    }

    /// Works out where the tokens went, for the page in the settings.
    func consult() {
        queue.async { [weak self] in
            guard let self else { return }
            if self.checkup == nil { _ = self.reader.read() }
            let next = self.reader.look()
            DispatchQueue.main.async { self.checkup = next }
        }
    }
}

/// Says at the top of the open notch that a chat has grown too big.
struct GrownView: View {
    static let height: CGFloat = 36
    @ObservedObject var store: Store
    var line: Doctor.Line

    var body: some View {
        HStack(spacing: 7) {
            Circle().fill(Color.amber).frame(width: 6, height: 6)
            Text(L("\(line.name): the chat carries \(short(line.context, turkish: false)) tokens", "\(line.name) sohbeti şişti: \(Report.words(line.context)) token"))
                .font(.system(size: 13, weight: .semibold)).foregroundStyle(Color.light).lineLimit(1)
                .help(L("Every new message carries all of it along. See where the tokens go", "Her yeni mesaj bunların hepsini taşır. Token'lar nereye gidiyor, gör"))
                .onTapGesture {
                    store.section = .doctor
                    store.showSettings()
                }
            Spacer(minLength: 4)
            Button(L("Not now", "Kalsın"), action: store.hush).buttonStyle(Pill(strong: false))
            Button(L("Copy notes", "Özeti kopyala")) { store.carry(line.id, fresh: false) }.buttonStyle(Pill(strong: !store.opens(line)))
            if store.opens(line) { Button(L("New chat", "Yeni sohbet")) { store.carry(line.id, fresh: true) }.buttonStyle(Pill(strong: true)) }
        }
        .padding(.leading, 13)
        .padding(.trailing, 6)
        .frame(height: Self.height)
        .background(RoundedRectangle(cornerRadius: 11).fill(Color.amber.opacity(0.13)))
    }
}
