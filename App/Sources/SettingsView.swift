import SwiftUI
import UniformTypeIdentifiers
import WriterKit

struct SettingsView: View {
    var body: some View {
        TabView {
            GeneralSettings()
                .tabItem { Label("General", systemImage: "gearshape") }
            BrandSettings()
                .tabItem { Label("Brands", systemImage: "paintpalette") }
        }
        .frame(width: 680, height: 640)
        .background {
            // Settings windows ignore Esc by default; a sheet on top keeps its own Cancel.
            Button("Close") { NSApp.keyWindow?.performClose(nil) }
                .keyboardShortcut(.cancelAction)
                .opacity(0)
        }
    }
}

private struct GeneralSettings: View {
    @EnvironmentObject private var library: BrandLibrary
    private let haven: HavenAssistant = HavenUnavailable()

    var body: some View {
        Form {
            LabeledContent("Markdown files") {
                Button("Open .md Files with Slyy Writer") { makeDefaultEditor() }
            }
            LabeledContent("Slyy Haven", value: haven.isAvailable ? "Connected" : "Not connected yet")
        }
        .formStyle(.grouped)
    }

    /// Double-clicked .md files open here (macOS asks the user to confirm).
    private func makeDefaultEditor() {
        Task {
            try? await NSWorkspace.shared.setDefaultApplication(at: Bundle.main.bundleURL, toOpen: .markdownText)
        }
    }
}

// MARK: Brands

/// All brands. "New Brand" copies the selected one to edit (or starts from the template when none is selected).
private struct BrandSettings: View {
    @EnvironmentObject private var library: BrandLibrary
    @State private var selection: String?
    @State private var draft: Brand?

    var body: some View {
        HSplitView {
            VStack(alignment: .leading) {
                List(library.store.all, selection: $selection) { brand in
                    Text(brand.name)
                        .foregroundStyle(brand.isUsable ? .primary : .secondary)
                }
                Button("New Brand", systemImage: "plus") { copySelected() }
                    .padding([.leading, .bottom], 8)
            }
            .frame(minWidth: 170, maxWidth: 210)
            if let shown = draft {
                // Not Binding($draft): that force-unwraps, and crashed when a deleted or deselected brand set draft
                // to nil while its form was still on screen.
                BrandForm(brand: Binding { draft ?? shown } set: { draft = $0 })
            } else {
                Text("Choose a brand")
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .onChange(of: selection) {
            draft = selection.flatMap { library.store.brand(id: $0) }
        }
        .onChange(of: library.store.all) {
            if let id = selection, library.store.brand(id: id) == nil {
                selection = nil
            }
        }
    }

    private func copySelected() {
        var brand = draft ?? .template
        brand.id = UUID().uuidString
        if draft != nil {
            brand.name += " copy"
        }
        library.save(brand)
        selection = brand.id
    }
}

private struct BrandForm: View {
    @Binding var brand: Brand
    @EnvironmentObject private var library: BrandLibrary
    @State private var refreshing = false

    /// One footer part (0 left, 1 middle, 2 right) as text, one line each.
    private func footer(_ column: Int) -> Binding<String> {
        Binding { brand.footerColumns[column].joined(separator: "\n") } set: {
            brand.footerColumns[column] = $0.components(separatedBy: "\n")
        }
    }

    var body: some View {
        Form {
            Section("Brand") {
                TextField("Name", text: $brand.name)
                TextField("Website", text: $brand.website)
                HStack {
                    Spacer()
                    if refreshing {
                        ProgressView()
                            .controlSize(.small)
                    }
                    Button("Refresh Colours from Website", systemImage: "arrow.clockwise") { refreshColours() }
                        .disabled(refreshing || websiteURL(brand.website) == nil)
                }
                colour("Headings colour", $brand.primary)
                colour("Link colour", $brand.secondary)
                colour("Text colour", $brand.ink)
                TextField("Text font", text: $brand.bodyFont)
                TextField("Code font", text: $brand.monoFont)
                TextField("Logo URL", text: $brand.logoURL)
                // One row, three columns, each aligned as it prints: left, centred, right.
                LabeledContent("Footer") {
                    let parts: [LocalizedStringKey] = ["Left", "Middle", "Right"]
                    let alignments: [TextAlignment] = [.leading, .center, .trailing]
                    HStack(alignment: .top) {
                        ForEach(0..<3, id: \.self) { column in
                            TextField(parts[column], text: footer(column), prompt: Text(parts[column]), axis: .vertical)
                                .lineLimit(2...8)
                                .multilineTextAlignment(alignments[column])
                                .textFieldStyle(.roundedBorder)
                                .labelsHidden()
                        }
                    }
                }
            }
            Toggle("Active (offered in the brand menus)", isOn: Binding { brand.inactive != true } set: { on in
                brand.inactive = on ? nil : true
                library.save(brand)
            })
            HStack {
                Button("Delete Brand", role: .destructive) { library.remove(brand) }
                Spacer()
                Button("Save") { library.save(brand) }
                    .keyboardShortcut(.defaultAction)
            }
            if let error = library.error {
                Text(error)
                    .foregroundStyle(.red)
            }
        }
        .formStyle(.grouped)
    }

    private func colour(_ label: String, _ hex: Binding<String>) -> some View {
        HStack {
            TextField(label, text: hex, prompt: Text("#RRGGBB"))
            Swatch(hex: hex.wrappedValue)
        }
    }

    /// The website's colours as they are today, into the form (kept with Save).
    private func refreshColours() {
        guard let site = websiteURL(brand.website) else { return }
        refreshing = true
        library.error = nil
        Task {
            do {
                if let c = try await BrandLibrary.websiteColours.colours(of: site) {
                    (brand.primary, brand.secondary, brand.ink) = c
                } else {
                    library.error = String(localized: "No colours found on \(site.absoluteString).")
                }
            } catch {
                library.error = error.localizedDescription
            }
            refreshing = false
        }
    }
}

// MARK: Website

/// A typed website ("example.com" or a full link) as a URL with a host; nil if it has none.
private func websiteURL(_ text: String) -> URL? {
    let text = text.trimmed
    return URL(string: text.contains("://") ? text : "https://" + text).flatMap { $0.host == nil ? nil : $0 }
}

private struct Swatch: View {
    let hex: String

    var body: some View {
        RoundedRectangle(cornerRadius: 3)
            .fill(Color(nsColor: NSColor(hex: hex)))
            .frame(width: 18, height: 18)
    }
}
