import AppKit

/// Says why, before macOS asks. For these two macOS shows a question of its own without any reason in it.
/// The reasons for the camera, the microphone, speech, folders and other apps stand in the question itself, from build.sh.
enum Consent {
    case hands, screen, board

    /// `Kavra --why` only shows both, for the check script.
    static let flag = "--why"
    private static var said: [Consent] = []
    private static var open: [Consent: Question] = [:]

    /// Once each time Kavra runs. After that macOS is asked straight away.
    static func first(_ what: Consent, then ask: @escaping () -> Void) {
        if let question = open[what] { return question.show() }
        guard !said.contains(what) else { return ask() }
        said.append(what)
        let question = Question(what) { yes in
            open[what] = nil
            if yes { ask() }
        }
        open[what] = question
        // Not in the middle of something else: everything goes on while the question waits for somebody.
        RunLoop.main.perform(inModes: [.default]) { question.show() }
    }

    /// A question that does not hold up the rest of Kavra: the notch and the settings go on working behind it.
    private final class Question: NSObject {
        private let alert = NSAlert()
        private let done: (Bool) -> Void

        init(_ what: Consent, done: @escaping (Bool) -> Void) {
            self.done = done
            super.init()
            // Without it, the window stands still until macOS has found the icon.
            alert.icon = Icons.own
            alert.messageText = what.title
            alert.informativeText = what.reason
            for (tag, title) in [L("Continue", "Devam"), L("Not now", "Şimdi değil")].enumerated() {
                let button = alert.addButton(withTitle: title)
                button.tag = tag
                button.target = self
                button.action = #selector(press)
            }
            alert.layout()
            alert.window.level = .floating
            // It comes to the desktop where the person is.
            alert.window.collectionBehavior = [.moveToActiveSpace, .fullScreenAuxiliary]
            alert.window.center()
        }

        func show() {
            NSApp.activate(ignoringOtherApps: true)
            alert.window.makeKeyAndOrderFront(nil)
            alert.window.orderFrontRegardless()
        }

        @objc private func press(_ button: NSButton) {
            alert.window.orderOut(nil)
            done(button.tag == 0)
        }
    }

    private var title: String {
        switch self {
        case .hands: return L("Kavra needs the Accessibility permission for this", "Bunun için Erişilebilirlik izni gerekiyor")
        case .board: return L("Remember what I copy", "Kopyaladıklarımı hatırla")
        case .screen: return L("Kavra needs the Screen Recording permission for this", "Bunun için Ekran Kaydı izni gerekiyor")
        }
    }

    private var reason: String {
        switch self {
        case .hands:
            return L("What for: pressing the music buttons, noticing the ⌥ key, typing and clicking when you ask for it, also from your phone.\n\nWhat it does not do: Kavra does not keep the keys you press and never reads or fills in passwords.\n\nWithout it: tokens, limits and Claude Code's questions work as before.\n\nmacOS asks next. Switch Kavra on there. You can switch it off again at any time under System Settings, Privacy & Security.",
                     "Ne için: müzik düğmelerine basmak, ⌥ tuşunu fark etmek, sen istediğinde yazmak ve tıklamak. Telefonundan yaptıkların da buna dahil.\n\nNe yapmaz: Kavra bastığın tuşları saklamaz, şifre okumaz ve doldurmaz.\n\nVermezsen: token'lar, limitler ve Claude Code'un soruları aynen çalışır.\n\nŞimdi macOS soracak, orada Kavra'yı aç. İstediğin zaman Sistem Ayarları, Gizlilik ve Güvenlik bölümünden kapatabilirsin.")
        case .board:
            return L("What for: showing the last 20 texts you copied, so you can paste one of them again.\n\nWhat it does not do: nothing is written to the disk or sent anywhere. What a password manager marks as secret is not read, and well known kinds of keys are left out. A password that you copy from a plain note looks like any other text, so it would be kept until Kavra quits.\n\nNewer versions of macOS may ask whether Kavra may paste from other apps. If you say no, this list stays empty and the rest of Kavra works as before.",
                     "Ne için: kopyaladığın son 20 yazıyı göstermek, istediğini yeniden yapıştırabilesin diye.\n\nNe yapmaz: diske yazmaz, hiçbir yere göndermez. Şifre yöneticisinin gizli işaretlediği şeyi okumaz, bilinen anahtar türlerini de almaz. Düz bir nottan kopyaladığın şifre ise normal yazı gibi görünür, Kavra kapanana kadar listede durur.\n\nYeni macOS sürümleri Kavra'nın diğer uygulamalardan yapıştırmasına izin verip vermediğini sorabilir. Hayır dersen liste boş kalır, Kavra'nın geri kalanı aynen çalışır.")
        case .screen:
            return L("What for: your phone has asked to see this screen, as a live screen or a photo. Kavra looks at the screen only then, and when you take a screenshot with a tap on the Mac.\n\nWhere it goes: only to your own Telegram account. The live screen passes through Cloudflare, a photo through Telegram.\n\nWithout it: everything else works as before.\n\nIf you did not ask for this on your phone, press Not now.\n\nmacOS asks next. Switch Kavra on there and open Kavra again.",
                     "Ne için: telefonun bu ekranı görmek istedi, canlı ya da fotoğraf olarak. Kavra ekrana sadece o zaman ve sen Mac'e vurarak ekran görüntüsü aldığında bakar.\n\nNereye gider: sadece kendi Telegram hesabına. Canlı ekran Cloudflare'dan, fotoğraf Telegram'dan geçer.\n\nVermezsen: geri kalan her şey aynen çalışır.\n\nTelefonundan bunu sen istemediysen Şimdi değil'e bas.\n\nŞimdi macOS soracak, orada Kavra'yı aç, sonra Kavra'yı yeniden başlat.")
        }
    }
}
