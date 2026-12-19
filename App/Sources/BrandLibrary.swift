import Foundation
import CoreGraphics
import ImageIO
import WriterKit

/// The app's brands (built-in and the user's own), stored in Application Support.
@MainActor
final class BrandLibrary: ObservableObject {
    @Published private(set) var store: BrandStore
    @Published var error: String?

    init() {
        store = BrandStore(file: Self.folder.appendingPathComponent("brands.json"))
    }

    static let folder = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        .appendingPathComponent("Slyy Writer")
    /// Fonts copied for brands imported from websites in earlier versions; still embedded.
    static let fontFolder = folder.appendingPathComponent("Fonts")
    /// The fonts the page embeds: the app's own (copied flat into Resources, or kept in a Fonts folder) and imported ones.
    static let fonts: FontLibrary = {
        let resources = Bundle.main.resourceURL
        return FontLibrary(folders: [resources, resources?.appendingPathComponent("Fonts"), fontFolder].compactMap { $0 })
    }()

    func save(_ brand: Brand) {
        change { try $0.save(brand) }
    }

    func remove(_ brand: Brand) {
        change { try $0.remove(id: brand.id) }
    }

    /// A change to the stored brands; a failure (e.g. a full disk) shows in Settings.
    private func change(_ work: (inout BrandStore) throws -> Void) {
        do {
            try work(&store)
        } catch {
            self.error = error.localizedDescription
        }
    }

    /// Reads a brand's website (home page and stylesheets) and its logo's pixels for Refresh Colours.
    static let websiteColours = WebsiteColours(fetch: { url in
        String(decoding: try await download(url), as: UTF8.self)
    }, logoPixels: logoPixels)

    private static func download(_ url: URL) async throws -> Data {
        var request = URLRequest(url: url, timeoutInterval: 20)
        request.setValue("Mozilla/5.0 (Macintosh) SlyyWriter", forHTTPHeaderField: "User-Agent")
        return try await URLSession.shared.data(for: request).0
    }

    /// A logo's pixels as 0xRRGGBBAA, scaled to at most 256 px; nil for a format macOS can't read (e.g. SVG).
    private static func logoPixels(_ url: URL) async throws -> [UInt32]? {
        let options = [kCGImageSourceCreateThumbnailFromImageAlways: true,
                       kCGImageSourceThumbnailMaxPixelSize: 256] as CFDictionary
        guard let source = CGImageSourceCreateWithData(try await download(url) as CFData, nil),
              let image = CGImageSourceCreateThumbnailAtIndex(source, 0, options),
              let sRGB = CGColorSpace(name: CGColorSpace.sRGB) else { return nil }
        let (width, height) = (image.width, image.height)
        var bytes = [UInt8](repeating: 0, count: width * height * 4)
        let drawn = bytes.withUnsafeMutableBytes { buffer -> Bool in
            guard let context = CGContext(data: buffer.baseAddress, width: width, height: height, bitsPerComponent: 8,
                                          bytesPerRow: width * 4, space: sRGB,
                                          bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return false }
            context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
            return true
        }
        guard drawn else { return nil }
        return stride(from: 0, to: bytes.count, by: 4).map { i in
            bytes[i..<i + 4].reduce(UInt32(0)) { $0 << 8 | UInt32($1) }
        }
    }
}
