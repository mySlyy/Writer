import SwiftUI
import UniformTypeIdentifiers
import WriterKit

/// One document window: Markdown on the left, the rendered page on the right; brand, export and share in the toolbar.
struct EditorView: View {
    @Binding var document: MarkdownDocument
    let fileURL: URL?
    @EnvironmentObject private var library: BrandLibrary
    @AppStorage(Prefs.defaultBrand) private var defaultBrand = Brand.slyy.id
    @AppStorage(Prefs.shareRoute) private var shareRoute = ShareRoute.mailClient
    /// This window's brand and branding switch ("" = the brand last picked in any window, which sticks).
    @SceneStorage("brand") private var windowBrand = ""
    @SceneStorage(Prefs.applyBranding) private var applyBranding = true
    @State private var preview = PreviewHandle()
    @State private var problem: String?
    @State private var addingBrand = false

    /// Picking a brand also makes it the default for new windows; a deleted or switched-off one falls back to Slyy.
    private var brandID: Binding<String> {
        Binding {
            library.store.usableBrand(id: windowBrand.isEmpty ? defaultBrand : windowBrand).id
        } set: {
            windowBrand = $0
            defaultBrand = $0
        }
    }

    private var brand: Brand? { applyBranding ? library.store.usableBrand(id: brandID.wrappedValue) : nil }

    private var title: String { fileURL?.deletingPathExtension().lastPathComponent ?? "Untitled" }

    var body: some View {
        HSplitView {
            TextEditor(text: $document.text)
                .font(.system(size: 14, design: .monospaced))
                .frame(minWidth: 280)
            PreviewView(markdown: document.text, title: title, brand: brand, baseURL: fileURL, handle: preview)
                .frame(minWidth: 320)
        }
        .toolbar {
            Picker("Brand", selection: brandID) {
                ForEach(library.store.usable) { Text($0.name).tag($0.id) }
            }
            Button("Brand from Website…", systemImage: "globe") { addingBrand = true }
            Toggle("Apply branding", isOn: $applyBranding)
            Button("Export PDF…", systemImage: "doc.richtext") { run(exportPDF) }
            Menu("Share", systemImage: "square.and.arrow.up") {
                Button("Markdown File") { run { try await share(pdf: false) } }
                Button("PDF") { run { try await share(pdf: true) } }
            }
        }
        .sheet(isPresented: $addingBrand) {
            VStack(alignment: .trailing) {
                ImportSettings { brand in
                    brandID.wrappedValue = brand.id
                    addingBrand = false
                }
                Button("Close") { addingBrand = false }
                    .keyboardShortcut(.cancelAction)
                    .padding()
            }
            .frame(width: 520, height: 400)
        }
        .alert("Slyy Writer", isPresented: Binding { problem != nil } set: { _ in problem = nil }) {
            Button("OK") {}
        } message: {
            Text(problem ?? "")
        }
    }

    private func run(_ action: @escaping () async throws -> Void) {
        Task {
            do {
                try await action()
            } catch {
                problem = error.localizedDescription
            }
        }
    }

    private func exportPDF() async throws {
        let panel = NSSavePanel()
        panel.allowedContentTypes = [.pdf]
        panel.nameFieldStringValue = title + ".pdf"
        guard panel.runModal() == .OK, let url = panel.url else { return }
        try await PDFExport.export(preview.webView, brand: brand, to: url)
    }

    /// Attaches the document (as .md, or as a PDF made like Export PDF) to a new mail.
    private func share(pdf: Bool) async throws {
        let file = try Sharing.temporaryFile(named: title + (pdf ? ".pdf" : ".md"))
        if pdf {
            try await PDFExport.export(preview.webView, brand: brand, to: file)
        } else {
            try Data(document.text.utf8).write(to: file)
        }
        try await Sharing.send(file, subject: title, route: shareRoute)
    }
}
