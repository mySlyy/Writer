import Foundation
import WriterKit

/// The app's brands (built-in and the user's approved imports), stored in Application Support.
@MainActor
final class BrandLibrary: ObservableObject {
    @Published private(set) var store: BrandStore
    @Published var error: String?

    init() {
        store = BrandStore(file: Self.folder.appendingPathComponent("brands.json"))
    }

    static let folder = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        .appendingPathComponent("Slyy Writer")
    /// Imported brands' fonts, copied there once at approval.
    static let fontFolder = folder.appendingPathComponent("Fonts")
    /// The fonts the page embeds: the app's own (copied flat into Resources, or kept in a Fonts folder) and imported ones.
    static let fonts: FontLibrary = {
        let resources = Bundle.main.resourceURL
        return FontLibrary(folders: [resources, resources?.appendingPathComponent("Fonts"), fontFolder].compactMap { $0 })
    }()

    /// Approved: the brand's fonts are copied once (Google Fonts is never asked again), then the brand is kept.
    func approve(_ brand: Brand) async {
        do {
            try await Self.importer.copyFonts(of: brand, into: Self.fontFolder) { url in
                try await URLSession.shared.data(from: url).0
            }
        } catch {
            self.error = error.localizedDescription
        }
        save(brand)
    }

    func save(_ brand: Brand) {
        do {
            try store.save(brand)
        } catch {
            self.error = error.localizedDescription
        }
    }

    func remove(_ brand: Brand) {
        do {
            try store.remove(id: brand.id)
        } catch {
            self.error = error.localizedDescription
        }
    }

    /// Reads websites for the brand import (home page, stylesheets, imprint page, Google Fonts check).
    static let importer = BrandImporter { url in
        var request = URLRequest(url: url, timeoutInterval: 20)
        request.setValue("Mozilla/5.0 (Macintosh) SlyyWriter", forHTTPHeaderField: "User-Agent")
        let (data, _) = try await URLSession.shared.data(for: request)
        return String(decoding: data, as: UTF8.self)
    }
}
