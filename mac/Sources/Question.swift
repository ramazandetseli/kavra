import AppKit
import SwiftUI

/// A question that does not hold up the rest of Kavra: the notch and the settings go on working behind it.
/// NSAlert is not used, because it asks macOS for icons before it shows itself, and Kavra would stand still until they come.
final class Question: NSObject {
    private final class Window: NSWindow {
        override var canBecomeKey: Bool { true }
        override var canBecomeMain: Bool { true }
    }

    private let window: Window
    /// What was written, or nothing if the answer is no.
    private let done: (String?) -> Void

    init(_ title: String, _ text: String, yes: String, no: String, hint: String? = nil, first: String = "", done: @escaping (String?) -> Void) {
        self.done = done
        window = Window(contentRect: .zero, styleMask: [.titled, .fullSizeContentView], backing: .buffered, defer: false)
        super.init()
        let view = QuestionView(title: title, text: text, yes: yes, no: no, hint: hint, written: first) { [weak self] answer in self?.close(answer) }
        let host = NSHostingView(rootView: view)
        host.safeAreaRegions = []
        window.contentView = host
        window.setContentSize(host.fittingSize)
        window.title = title
        window.titleVisibility = .hidden
        window.titlebarAppearsTransparent = true
        window.isMovableByWindowBackground = true
        window.isReleasedWhenClosed = false
        window.appearance = NSAppearance(named: .darkAqua)
        window.backgroundColor = NSColor(red: 0.05, green: 0.06, blue: 0.085, alpha: 1)
        window.level = .floating
        // It comes to the desktop where the person is.
        window.collectionBehavior = [.moveToActiveSpace, .fullScreenAuxiliary]
        window.center()
    }

    func show() {
        NSApp.activate(ignoringOtherApps: true)
        window.makeKeyAndOrderFront(nil)
        window.orderFrontRegardless()
    }

    private func close(_ answer: String?) {
        window.orderOut(nil)
        // The button that was pressed has to come to its end first.
        DispatchQueue.main.async { self.done(answer) }
    }
}

private struct QuestionView: View {
    var title: String
    var text: String
    var yes: String
    var no: String
    /// With a hint there is a line to write in.
    var hint: String?
    @State var written: String
    var done: (String?) -> Void
    @FocusState private var writing: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Image(nsImage: Icons.own).resizable().frame(width: 44, height: 44).accessibilityHidden(true)
            Text(title).font(.system(size: 15, weight: .semibold)).foregroundStyle(Color.light)
            Text(text).font(.system(size: 13)).foregroundStyle(Color.light.opacity(0.8)).lineSpacing(2)
            if let hint {
                TextField(hint, text: $written).textFieldStyle(.plain).font(.system(size: 13)).foregroundStyle(Color.light).focused($writing)
                    .padding(.horizontal, 12).padding(.vertical, 9)
                    .background(RoundedRectangle(cornerRadius: 9).fill(Color.light.opacity(0.08)))
            }
            HStack(spacing: 8) {
                Spacer(minLength: 0)
                Button(no) { done(nil) }.buttonStyle(Pill(strong: false)).keyboardShortcut(.cancelAction)
                Button(yes) { done(written) }.buttonStyle(Pill(strong: true)).keyboardShortcut(.defaultAction)
            }
            .padding(.top, 6)
        }
        .fixedSize(horizontal: false, vertical: true)
        .padding(24)
        .frame(width: 400, alignment: .leading)
        .background(Color(red: 0.05, green: 0.06, blue: 0.085))
        .environment(\.colorScheme, .dark)
        .ignoresSafeArea()
        .onAppear { writing = hint != nil }
    }
}
