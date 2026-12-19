import Foundation

/// The fonts the page may use: the ones that ship with the app, and ones copied for brands imported earlier.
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
