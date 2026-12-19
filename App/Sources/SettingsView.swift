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

/// A brand from your website link on top; below, all brands (built-in ones read only). "New Brand" copies the
/// selected one to edit.
private struct BrandSettings: View {
    @EnvironmentObject private var library: BrandLibrary
    @State private var selection: String?
    @State private var draft: Brand?

    var body: some View {
        VStack(spacing: 0) {
            ImportSettings { selection = $0.id }
                .fixedSize(horizontal: false, vertical: true)
            Divider()
            brands
        }
    }

    private var brands: some View {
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
            if let brand = Binding($draft) {
                BrandForm(brand: brand)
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
        var brand = draft ?? .slyy
        brand.id = UUID().uuidString
        brand.name += " copy"
        brand.approval = nil
        library.save(brand)
        selection = brand.id
    }
}

private struct BrandForm: View {
    @Binding var brand: Brand
    @EnvironmentObject private var library: BrandLibrary
    @State private var refreshing = false

    private var footer: Binding<String> {
        Binding { brand.footerLines.joined(separator: "\n") } set: { brand.footerLines = $0.components(separatedBy: "\n") }
    }

    var body: some View {
        Form {
            Section(brand.isBuiltIn ? "Built-in brand (read only)" : "Brand") {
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
                TextField("Footer lines", text: footer, axis: .vertical)
                    .lineLimit(3...8)
            }
            .disabled(brand.isBuiltIn)
            if !brand.isBuiltIn {
                Toggle("Active (offered in the brand menus)", isOn: Binding { brand.inactive != true } set: { on in
                    brand.inactive = on ? nil : true
                    library.save(brand)
                })
            }
            if let approval = brand.approval {
                approvalSection(approval)
            }
            if !brand.isBuiltIn {
                HStack {
                    Button("Delete Brand", role: .destructive) { library.remove(brand) }
                    Spacer()
                    Button("Save") { library.save(brand) }
                        .keyboardShortcut(.defaultAction)
                }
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

    /// The record of the one-time approval: what was taken from which page, and when. Revocable, and re-approvable.
    private func approvalSection(_ approval: Approval) -> some View {
        Section("Approval") {
            LabeledContent("Taken from", value: approval.url)
            LabeledContent("Approved", value: approval.date.formatted(date: .abbreviated, time: .shortened))
            ForEach(approval.taken, id: \.self) { line in
                Text(line)
                    .font(.caption)
            }
            if let revoked = approval.revoked {
                LabeledContent("Revoked", value: revoked.formatted(date: .abbreviated, time: .shortened))
                Button("Approve Again") { setApproval(revoked: nil) }
            } else {
                Button("Revoke Approval") { setApproval(revoked: .now) }
            }
        }
    }

    /// The website's colours as they are today, into the form (kept with Save); the approval record notes it.
    private func refreshColours() {
        guard let site = websiteURL(brand.website) else { return }
        refreshing = true
        library.error = nil
        Task {
            do {
                if let c = try await BrandLibrary.importer.colours(of: site) {
                    (brand.primary, brand.secondary, brand.ink) = c
                    let day = Date.now.formatted(date: .abbreviated, time: .omitted)
                    brand.approval?.taken.removeAll { $0.hasPrefix("Colours:") }
                    brand.approval?.taken.append("Colours: \(c.primary), \(c.secondary), \(c.ink) (refreshed \(day))")
                } else {
                    library.error = String(localized: "No colours found on \(site.absoluteString).")
                }
            } catch {
                library.error = error.localizedDescription
            }
            refreshing = false
        }
    }

    private func setApproval(revoked: Date?) {
        brand.approval?.revoked = revoked
        if revoked == nil {
            brand.approval?.date = .now
        }
        library.save(brand)
    }
}

// MARK: Import

/// A typed website ("example.com" or a full link) as a URL with a host; nil if it has none.
private func websiteURL(_ text: String) -> URL? {
    let text = text.trimmed
    return URL(string: text.contains("://") ? text : "https://" + text).flatMap { $0.host == nil ? nil : $0 }
}

/// A brand from a website link: the toggles say what to take; nothing is kept until the user approves it.
/// On top of Settings → Brands, and from a window's toolbar (`onApproved` then picks the new brand there).
struct ImportSettings: View {
    var onApproved: (Brand) -> Void = { _ in }
    @EnvironmentObject private var library: BrandLibrary
    @AppStorage(Prefs.importLogo) private var logo = true
    @AppStorage(Prefs.importColours) private var colours = true
    @AppStorage(Prefs.importFonts) private var fonts = true
    @AppStorage(Prefs.importFooter) private var footer = true
    @State private var address = ""
    @State private var pending: Brand?
    @State private var busy = false
    @State private var problem: String?

    var body: some View {
        Form {
            Section("Your brand from your website") {
                TextField("Website", text: $address, prompt: Text("https://example.com"))
                Text("Only for brands you may use.")
                    .foregroundStyle(.secondary)
                HStack {
                    Toggle("Logo", isOn: $logo)
                    Toggle("Colours", isOn: $colours)
                    Toggle("Free fonts", isOn: $fonts)
                    Toggle("Imprint lines", isOn: $footer)
                }
                .toggleStyle(.checkbox)
            }
            HStack {
                if let problem {
                    Text(problem)
                        .foregroundStyle(.red)
                }
                Spacer()
                if busy {
                    ProgressView()
                        .controlSize(.small)
                }
                Button("Read Website") { read() }
                    .disabled(busy || address.trimmed.isEmpty)
            }
        }
        .formStyle(.grouped)
        .sheet(item: $pending) { brand in
            ApprovalSheet(brand: brand) { approved in
                if approved {
                    var brand = brand
                    brand.approval?.date = .now
                    Task {
                        await library.approve(brand)
                        onApproved(brand)
                    }
                }
                pending = nil
            }
        }
    }

    private func read() {
        var options = BrandImporter.Options()
        (options.logo, options.colours, options.fonts, options.footer) = (logo, colours, fonts, footer)
        guard let url = websiteURL(address) else { return }
        busy = true
        problem = nil
        Task {
            do {
                pending = try await BrandLibrary.importer.importBrand(from: url, options: options)
            } catch {
                problem = error.localizedDescription
            }
            busy = false
        }
    }
}

/// The one-time approval: shows what was taken; Approve keeps the brand with this record.
private struct ApprovalSheet: View {
    let brand: Brand
    let done: (Bool) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Use this brand from \(brand.website)?")
                .font(.headline)
            Text("Slyy Writer took the following from the website. Your approval is recorded with the brand; "
                 + "review or revoke it any time in Settings → Brands.")
                .foregroundStyle(.secondary)
            HStack {
                ForEach([brand.primary, brand.secondary, brand.ink], id: \.self) { Swatch(hex: $0) }
            }
            ForEach(brand.approval?.taken ?? [], id: \.self) { Text($0) }
            if !brand.footerLines.isEmpty {
                GroupBox("Footer") {
                    Text(brand.footerLines.joined(separator: "\n"))
                        .font(.caption)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
            HStack {
                Spacer()
                Button("Discard") { done(false) }
                    .keyboardShortcut(.cancelAction)
                Button("Approve") { done(true) }
                    .keyboardShortcut(.defaultAction)
            }
        }
        .padding(20)
        .frame(width: 500)
    }
}

private struct Swatch: View {
    let hex: String

    var body: some View {
        RoundedRectangle(cornerRadius: 3)
            .fill(Color(nsColor: NSColor(hex: hex)))
            .frame(width: 18, height: 18)
    }
}
