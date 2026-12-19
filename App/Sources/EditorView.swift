import SwiftUI
import UniformTypeIdentifiers
import WriterKit

/// One document window: Markdown on the left, the rendered page on the right; brand and PDF export in the toolbar.
struct EditorView: View {
    @Binding var document: MarkdownDocument
    let fileURL: URL?
    @EnvironmentObject private var library: BrandLibrary
    @AppStorage(Prefs.defaultBrand) private var defaultBrand = Brand.slyy.id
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
            Button("Export PDF", systemImage: "doc.richtext") { run(exportPDF) }
                .keyboardShortcut("p")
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
