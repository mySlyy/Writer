import SwiftUI
import UniformTypeIdentifiers
import WriterKit

/// One document window: Markdown on the left, the rendered page on the right; brand and PDF export in the toolbar.
struct EditorView: View {
    @Binding var document: MarkdownDocument
    let fileURL: URL?
    @EnvironmentObject private var library: BrandLibrary
    @AppStorage(Prefs.defaultBrand) private var defaultBrand = ""
    /// This window's brand and branding switch ("" = the brand last picked in any window, which sticks).
    @SceneStorage("brand") private var windowBrand = ""
    @SceneStorage(Prefs.applyBranding) private var applyBranding = true
    @State private var preview = PreviewHandle()
    @State private var problem: String?

    /// This window's brand; a deleted or switched-off one falls back to the first usable brand; nil when none.
    private var picked: Brand? { library.store.usableBrand(id: windowBrand.isEmpty ? defaultBrand : windowBrand) }

    /// Picking a brand also makes it the default for new windows.
    private var brandID: Binding<String> {
        Binding { picked?.id ?? "" } set: {
            windowBrand = $0
            defaultBrand = $0
        }
    }

    private var brand: Brand? { applyBranding ? picked : nil }

    private var title: String { fileURL?.deletingPathExtension().lastPathComponent ?? "Untitled" }

    var body: some View {
        HSplitView {
            MarkdownEditor(text: $document.text, brand: brand)
                .frame(minWidth: 280)
            PreviewView(markdown: document.text, title: title, brand: brand, baseURL: fileURL, handle: preview)
                .frame(minWidth: 320)
        }
        .toolbar {
            // With no brand yet (Settings → Brands → New Brand), the page is plain.
            if picked != nil {
                Picker("Brand", selection: brandID) {
                    ForEach(library.store.usable) { Text($0.name).tag($0.id) }
                }
                Toggle("Apply branding", isOn: $applyBranding)
            }
            Button("Export PDF", systemImage: "doc.richtext") { run(exportPDF) }
                .keyboardShortcut("p")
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

    /// The PDF goes to Downloads (named as the document, replacing an earlier export) and opens at once;
    /// from there it can be attached to a mail.
    private func exportPDF() async throws {
        let downloads = FileManager.default.urls(for: .downloadsDirectory, in: .userDomainMask)[0]
        let url = downloads.appendingPathComponent(title + ".pdf")
        try await PDFExport.export(preview.webView, brand: brand, to: url)
        // Opened in Preview (else the default PDF app).
        if let viewer = NSWorkspace.shared.urlForApplication(withBundleIdentifier: "com.apple.Preview") {
            _ = try await NSWorkspace.shared.open([url], withApplicationAt: viewer, configuration: .init())
        } else {
            NSWorkspace.shared.open(url)
        }
    }
}
