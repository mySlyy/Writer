import Foundation
import WriterKit

/// The app's brands (built-in and the user's approved imports), stored in Application Support.
@MainActor
final class BrandLibrary: ObservableObject {
    @Published private(set) var store: BrandStore
    @Published var error: String?

    init() {
        let support = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        store = BrandStore(file: support.appendingPathComponent("Slyy Writer/brands.json"))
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
