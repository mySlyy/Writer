import SwiftUI
import Sparkle
import WriterKit
import XPC

@main
struct SlyyWriterApp: App {
    @StateObject private var library = BrandLibrary()
    /// Sparkle checks the appcast on the GitHub releases page; builds without the EdDSA key (SUPublicEDKey) don't.
    private let updater = SPUStandardUpdaterController(startingUpdater: Self.canUpdate, updaterDelegate: nil,
                                                       userDriverDelegate: nil)
    /// Installs or updates Slyy Haven, which comes inside this app (slyy-haven: docs/desktop_apps.md).
    private let haven = xpc_connection_create("ai.slyy.haven.installer", nil)

    init() {
        // Double-clicking a divider (editor | preview) splits the window 50/50 again.
        NSEvent.addLocalMonitorForEvents(matching: .leftMouseDown) { event in
            if event.clickCount == 2, let split = event.window?.contentView?.hitTest(event.locationInWindow) as? NSSplitView,
               split.isVertical, split.subviews.count == 2 {
                split.setPosition(split.bounds.width / 2, ofDividerAt: 0)
            }
            return event
        }
        xpc_connection_set_event_handler(haven) { @Sendable _ in }
        xpc_connection_resume(haven)
        xpc_connection_send_message_with_reply(haven, xpc_dictionary_create(nil, nil, 0), nil) { @Sendable _ in }
    }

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
        .windowResizability(.contentMinSize)
    }

    private static var canUpdate: Bool {
        !(Bundle.main.object(forInfoDictionaryKey: "SUPublicEDKey") as? String ?? "").trimmed.isEmpty
    }
}
