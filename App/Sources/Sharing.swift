import AppKit

/// How documents are sent: the default mail app (Settings → General), or Slyy Mailr.
enum ShareRoute: String, CaseIterable, Identifiable {
    case mailClient
    case mailr

    var id: String { rawValue }

    var title: String {
        switch self {
        case .mailClient: return "Default mail app"
        case .mailr: return "Slyy Mailr"
        }
    }
}

enum ShareError: LocalizedError {
    case noMailApp
    case mailrMissing

    var errorDescription: String? {
        switch self {
        case .noMailApp: return "No mail app is set up to send the file."
        case .mailrMissing: return "Slyy Mailr is not installed. Choose the default mail app in Settings."
        }
    }
}

@MainActor
enum Sharing {
    /// A fresh file in a folder of its own, so the attachment keeps the document's name.
    static func temporaryFile(named name: String) throws -> URL {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        return folder.appendingPathComponent(name)
    }

    static func send(_ file: URL, subject: String, route: ShareRoute) async throws {
        switch route {
        case .mailClient:
            guard let service = NSSharingService(named: .composeEmail), service.canPerform(withItems: [file]) else {
                throw ShareError.noMailApp
            }
            service.subject = subject
            service.perform(withItems: [file])
        case .mailr:
            try await MailrHandoff.send(file)
        }
    }
}

/// Seam to Slyy Mailr. Today the file is opened with Mailr; once Mailr takes files as a new message's attachment
/// (its side is not built yet), only this changes, e.g. to a URL scheme or an App Intent.
enum MailrHandoff {
    static let bundleID = "ai.slyy.mailr"

    static func send(_ file: URL) async throws {
        guard let app = NSWorkspace.shared.urlForApplication(withBundleIdentifier: bundleID) else {
            throw ShareError.mailrMissing
        }
        _ = try await NSWorkspace.shared.open([file], withApplicationAt: app, configuration: .init())
    }
}
