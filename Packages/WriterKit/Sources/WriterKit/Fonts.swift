import Foundation

/// The fonts the page may use: the ones that ship with the app and the ones copied once at a brand's approval.
/// Files are named "<Family>_<weight>.<ext>": weight "400", or "200-900" for a variable font. The page embeds
/// them, so the preview and the PDF never load fonts from Google.
public struct FontLibrary {
    public let folders: [URL]

    public init(folders: [URL]) {
        self.folders = folders
    }

    /// @font-face rules for these families, each with its file inside (a data: URL).
    public func faces(_ families: [String]) -> String {
        let wanted = Set(families.map { $0.lowercased() })
        return files().compactMap { url -> String? in
            let parts = url.deletingPathExtension().lastPathComponent.components(separatedBy: "_")
            guard parts.count == 2, wanted.contains(parts[0].lowercased()),
                  let data = try? Data(contentsOf: url) else { return nil }
            let weight = parts[1].filter { $0.isNumber || $0 == "-" }.replacingOccurrences(of: "-", with: " ")
            return "@font-face { font-family: '\(PageTemplate.safeFont(parts[0]))'; font-weight: \(weight); "
                + "src: url(data:font/\(url.pathExtension.lowercased());base64,\(data.base64EncodedString())); }"
        }.joined(separator: "\n")
    }

    private func files() -> [URL] {
        folders.flatMap { (try? FileManager.default.contentsOfDirectory(at: $0, includingPropertiesForKeys: nil)) ?? [] }
            .filter { ["ttf", "otf", "woff", "woff2"].contains($0.pathExtension.lowercased()) }
            .sorted { $0.lastPathComponent < $1.lastPathComponent }
    }
}

public extension BrandImporter {
    /// At approval: the brand's fonts copied once from Google Fonts into `folder` (regular and bold), named for
    /// `FontLibrary`. From then on the page embeds them from there.
    func copyFonts(of brand: Brand, into folder: URL, download: (URL) async throws -> Data) async throws {
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        for family in [brand.bodyFont, brand.monoFont].map(PageTemplate.safeFont) where !family.isEmpty {
            let query = family.replacingOccurrences(of: " ", with: "+")
            guard let css = URL(string: "https://fonts.googleapis.com/css2?family=\(query):wght@400;700") else { continue }
            for face in Self.fontFiles(try await fetch(css)) {
                let file = folder.appendingPathComponent("\(family)_\(face.weight).\(face.url.pathExtension)")
                try await download(face.url).write(to: file, options: .atomic)
            }
        }
    }

    private static let fontFace = NSRegularExpression(
        constant: "(?s)(?:/\\*\\s*([\\w-]+)\\s*\\*/\\s*)?@font-face\\s*\\{(.*?)\\}")
    private static let faceWeight = NSRegularExpression(constant: "font-weight:\\s*(\\d+)")
    private static let faceFile = NSRegularExpression(constant: "url\\((https://fonts\\.gstatic\\.com/[^)\\s]+)\\)")

    /// Weight and file of each @font-face in Google's CSS: one file per weight, the Latin subset where it is split.
    static func fontFiles(_ css: String) -> [(weight: String, url: URL)] {
        var seen = Set<String>()
        return fontFace.allGroups(css).compactMap { g in
            guard ["", "latin"].contains(g[1]), let weight = faceWeight.groups(g[2])?[1],
                  let url = faceFile.groups(g[2]).flatMap({ URL(string: $0[1]) }),
                  seen.insert(weight).inserted else { return nil }
            return (weight, url)
        }
    }
}
