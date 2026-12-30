import SwiftUI
import WebKit
import WriterKit

/// One document window: Markdown on the left, the rendered page on the right; brand and PDF export in the toolbar.
struct EditorView: View {
    @Binding var document: MarkdownDocument
    let fileURL: URL?
    @EnvironmentObject private var library: BrandLibrary
    @AppStorage("defaultBrand") private var defaultBrand = ""
    /// This window's brand and branding switch ("" = the brand last picked in any window, which sticks).
    @SceneStorage("brand") private var windowBrand = ""
    @SceneStorage("applyBranding") private var applyBranding = true
    @State private var preview = ViewHandle<WKWebView>()
    @State private var editor = ViewHandle<NSTextView>()
    @State private var passage: Passage?
    @State private var problem: String?
    @State private var untitledID = UUID().uuidString

    /// This window's brand; a deleted or switched-off one falls back to the first usable brand; nil when none.
    private var picked: Brand? { library.store.usableBrand(id: windowBrand.isEmpty ? defaultBrand : windowBrand) }

    /// Picking a brand also makes it the default for new windows.
    private var brandID: Binding<String> {
        Binding { picked?.id ?? "" } set: { (windowBrand, defaultBrand) = ($0, $0) }
    }

    private var brand: Brand? { applyBranding ? picked : nil }

    private var title: String { fileURL?.deletingPathExtension().lastPathComponent ?? "Untitled" }

    var body: some View {
        HSplitView {
            MarkdownEditor(text: $document.text, brand: brand, handle: editor)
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
            Button("Revise with Haven", systemImage: "wand.and.stars") { passage = editor.passage }
                .keyboardShortcut("r", modifiers: [.command, .shift])
                .disabled(document.text.trimmed.isEmpty)
                .help("Let the AI on your Slyy server revise the selected text, or all of it (⇧⌘R)")
            Button("Export PDF", systemImage: "doc.richtext") {
                Task { await exportPDF() }
            }
                .keyboardShortcut("p")
        }
        .sheet(item: $passage) { passage in
            RevisionView(passage: passage, editor: editor)
        }
        .alert("Slyy Writer", isPresented: Binding { problem != nil } set: { _ in problem = nil }) {
            Button("OK") {}
        } message: {
            Text(problem ?? "")
        }
    }

    /// The PDF goes to Downloads, named once it is whole (as the document, replacing this document's earlier export,
    /// never another file: then "<title> 2.pdf"), and opens at once; from there it can be attached to a mail.
    private func exportPDF() async {
        do {
            let downloads = FileManager.default.urls(for: .downloadsDirectory, in: .userDomainMask)[0]
            let mark = (fileURL?.path ?? untitledID).pdfMark
            let pdf = try await PDFExport.export(preview.view, brand: brand, mark: mark)
            let url = try title.writePDF(pdf, in: downloads, mark: mark)
            // Opened in Preview (else the default PDF app).
            if let viewer = NSWorkspace.shared.urlForApplication(withBundleIdentifier: "com.apple.Preview") {
                _ = try await NSWorkspace.shared.open([url], withApplicationAt: viewer, configuration: .init())
            } else {
                NSWorkspace.shared.open(url)
            }
        } catch {
            problem = error.localizedDescription
        }
    }
}
