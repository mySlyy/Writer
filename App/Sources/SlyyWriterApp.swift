import SwiftUI
import Sparkle
import WriterKit

@main
struct SlyyWriterApp: App {
    @StateObject private var library = BrandLibrary()
    /// Sparkle checks the appcast on the GitHub releases page; builds without the EdDSA key (SUPublicEDKey) don't.
    private let updater = SPUStandardUpdaterController(startingUpdater: Self.canUpdate, updaterDelegate: nil,
                                                       userDriverDelegate: nil)

    var body: some Scene {
        DocumentGroup(newDocument: MarkdownDocument()) { file in
            EditorView(document: file.$document, fileURL: file.fileURL)
                .environmentObject(library)
        }
        .commands {
            CommandGroup(after: .appInfo) {
                Button("Check for Updates…") { updater.checkForUpdates(nil) }
                    .keyboardShortcut("u", modifiers: [.command, .option])
                    .disabled(!Self.canUpdate)
            }
            // ⌘P is Export PDF (opens in Preview, which prints).
            CommandGroup(replacing: .printItem) {}
        }
        Settings {
            SettingsView()
                .environmentObject(library)
        }
    }

    private static var canUpdate: Bool {
        let key = Bundle.main.object(forInfoDictionaryKey: "SUPublicEDKey") as? String ?? ""
        return !key.trimmingCharacters(in: .whitespaces).isEmpty
    }
}

/// UserDefaults keys of the settings.
enum Prefs {
    static let defaultBrand = "defaultBrand"
    static let applyBranding = "applyBranding"
    static let importLogo = "import.logo"
    static let importColours = "import.colours"
    static let importFonts = "import.fonts"
    static let importFooter = "import.footer"
}
