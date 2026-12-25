import SwiftUI
import UniformTypeIdentifiers
import WriterKit

extension UTType {
    /// Declared in Info.plist (UTImportedTypeDeclarations): .md and .markdown files.
    static let markdownText = UTType(importedAs: "net.daringfireball.markdown")
}

/// A Markdown file as UTF-8 text. The app is the .md files' default editor (CFBundleDocumentTypes, rank Default).
struct MarkdownDocument: FileDocument {
    static var readableContentTypes: [UTType] { [.markdownText, .plainText] }
    static var writableContentTypes: [UTType] { [.markdownText] }

    var text = ""

    init() {}

    init(configuration: ReadConfiguration) throws {
        guard let data = configuration.file.regularFileContents else { throw CocoaError(.fileReadCorruptFile) }
        guard let decoded = String.decoding(file: data) else { throw CocoaError(.fileReadInapplicableStringEncoding) }
        text = decoded
    }

    func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper {
        FileWrapper(regularFileWithContents: Data(text.utf8))
    }
}
